//! Bounded JSON-line transport primitives for transcript replay.
//! Pool-specific login, job, difficulty and submission formats are separate.
use serde_json::Value;
use std::collections::HashMap;
use std::io::{self, BufRead};

const FRAME_LIMIT: usize = 65536;

/// Read one complete object. EOF between frames ends a session cleanly.
pub fn read_object(reader: &mut impl BufRead) -> io::Result<Option<Value>> {
    let mut data = Vec::new();
    loop {
        let chunk = reader.fill_buf()?;
        if chunk.is_empty() {
            return if data.is_empty() {
                Ok(None)
            } else {
                Err(io::Error::new(
                    io::ErrorKind::UnexpectedEof,
                    "incomplete pool frame",
                ))
            };
        }
        let end = chunk.iter().position(|b| *b == b'\n');
        let length = end.unwrap_or(chunk.len());
        if length > FRAME_LIMIT - data.len() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "pool frame too large",
            ));
        }
        data.extend_from_slice(&chunk[..length]);
        reader.consume(length + usize::from(end.is_some()));
        if end.is_some() {
            let value: Value = serde_json::from_slice(&data)
                .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "malformed pool frame"))?;
            if !value.is_object() {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "expected pool object",
                ));
            }
            return Ok(Some(value));
        }
    }
}

/// A fresh table belongs to each connection. Removing a request consumes its receipt once.
#[derive(Default)]
pub struct Requests<T> {
    sequence: u64,
    pending: HashMap<u64, T>,
}

impl<T> Requests<T> {
    pub fn reserve(&mut self, item: T) -> Result<u64, T> {
        if self.pending.len() == 4096 || self.sequence == u64::MAX {
            return Err(item);
        }
        self.sequence += 1;
        self.pending.insert(self.sequence, item);
        Ok(self.sequence)
    }

    pub fn complete(&mut self, id: u64) -> Option<T> {
        self.pending.remove(&id)
    }

    pub fn disconnected(self) -> impl Iterator<Item = T> {
        self.pending.into_values()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufReader, Cursor};

    #[test]
    fn fragments_multiple_lines_and_bounded_errors() {
        let mut stream = BufReader::with_capacity(3, Cursor::new(b"{\"id\":2}\r\n{\"id\":1}\n"));
        assert_eq!(read_object(&mut stream).unwrap().unwrap()["id"], 2);
        assert_eq!(read_object(&mut stream).unwrap().unwrap()["id"], 1);
        assert!(read_object(&mut stream).unwrap().is_none());
        for bytes in [
            &b"{\"id\":1}"[..],
            b"[]\n",
            b"abc\n",
            &vec![b' '; FRAME_LIMIT + 1],
        ] {
            assert!(read_object(&mut Cursor::new(bytes)).is_err());
        }
    }

    #[test]
    fn replies_out_of_order_duplicates_and_session_close() {
        let mut session = Requests::default();
        let user = session.reserve(("user", 17)).unwrap();
        let next = session.reserve(("user", 22)).unwrap();
        assert_eq!(session.complete(next), Some(("user", 22)));
        assert_eq!(session.complete(next), None);
        assert_eq!(session.complete(903), None);
        assert_eq!(session.disconnected().collect::<Vec<_>>(), [("user", 17)]);
        let mut fee: Requests<(&str, u64)> = Requests::default();
        assert_eq!(fee.complete(user), None);
    }

    #[test]
    fn backpressure_preserves_unsubmitted_item() {
        let mut session = Requests::default();
        for i in 0..4096 {
            session.reserve(i).unwrap();
        }
        assert_eq!(session.reserve(4096), Err(4096));
        assert_eq!(session.complete(1), Some(0));
        assert_eq!(session.reserve(4096), Ok(4097));
    }
}

/// Select the stream before credentials are serialized. TLS failures return an
/// error on the original connection. There is no plaintext retry path.
pub async fn open_stream(url: &url::Url) -> anyhow::Result<Box<dyn PoolStream>> {
    let roots = rustls::RootCertStore::from_iter(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    open_with_roots(url, roots).await
}

pub trait PoolStream: tokio::io::AsyncRead + tokio::io::AsyncWrite + Send + Unpin {}
impl<T: tokio::io::AsyncRead + tokio::io::AsyncWrite + Send + Unpin> PoolStream for T {}

async fn open_with_roots(
    url: &url::Url,
    roots: rustls::RootCertStore,
) -> anyhow::Result<Box<dyn PoolStream>> {
    use std::sync::Arc;
    use std::time::Duration;
    use tokio::net::TcpStream;
    use tokio::time::timeout;

    anyhow::ensure!(
        matches!(url.scheme(), "stratum+tcp" | "stratum+ssl")
            && url.username().is_empty()
            && url.password().is_none()
            && url.query().is_none()
            && url.fragment().is_none()
            && matches!(url.path(), "" | "/"),
        "invalid Stratum endpoint"
    );
    let host = url
        .host()
        .ok_or_else(|| anyhow::anyhow!("missing pool host"))?;
    let host = match host {
        url::Host::Ipv6(ip) => ip.to_string(),
        other => other.to_string(),
    };
    let port = url
        .port()
        .filter(|p| *p != 0)
        .ok_or_else(|| anyhow::anyhow!("missing pool port"))?;
    timeout(Duration::from_secs(15), async {
        let socket = TcpStream::connect((host.as_str(), port)).await?;
        if url.scheme() == "stratum+tcp" {
            return Ok(Box::new(socket) as Box<dyn PoolStream>);
        }
        let config = rustls::ClientConfig::builder()
            .with_root_certificates(roots)
            .with_no_client_auth();
        let server = rustls::pki_types::ServerName::try_from(host)?;
        let tls = tokio_rustls::TlsConnector::from(Arc::new(config))
            .connect(server, socket)
            .await?;
        Ok(Box::new(tls) as Box<dyn PoolStream>)
    })
    .await?
}

#[cfg(test)]
mod transport_tests {
    use super::*;
    use rustls::pki_types::PrivatePkcs8KeyDer;
    use std::sync::Arc;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    #[tokio::test]
    async fn tls_checks_chain_and_hostname_before_application_bytes() {
        for (name, trusted, valid) in [
            ("127.0.0.1", true, true),
            ("other.invalid", true, false),
            ("127.0.0.1", false, false),
        ] {
            let id = rcgen::generate_simple_self_signed(vec![name.to_owned()]).unwrap();
            let cert = id.cert.der().clone();
            let mut roots = rustls::RootCertStore::empty();
            if trusted {
                roots.add(cert.clone()).unwrap();
            }
            let key = PrivatePkcs8KeyDer::from(id.signing_key.serialize_der());
            let server = rustls::ServerConfig::builder()
                .with_no_client_auth()
                .with_single_cert(vec![cert], key.into())
                .unwrap();
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let endpoint =
                url::Url::parse(&format!("stratum+ssl://{}", listener.local_addr().unwrap()))
                    .unwrap();
            let server = tokio::spawn(async move {
                let (tcp, _) = listener.accept().await.unwrap();
                let Ok(mut tls) = tokio_rustls::TlsAcceptor::from(Arc::new(server))
                    .accept(tcp)
                    .await
                else {
                    return false;
                };
                let mut b = [0; 1];
                tls.read_exact(&mut b).await.is_ok() && b == [42]
            });
            let client = open_with_roots(&endpoint, roots).await;
            assert_eq!(client.is_ok(), valid);
            if let Ok(mut c) = client {
                c.write_all(&[42]).await.unwrap();
                c.flush().await.unwrap();
            }
            assert_eq!(server.await.unwrap(), valid);
        }
    }
}
