//! Transport-specific pool login and share correlation. Mining and fee scheduling
//! consume the same validated jobs and receipts on both transports.
use super::{proto, PoolJob, PoolMessage};
use crate::proto::stratum::{open_stream, PoolStream, Requests};
use anyhow::{anyhow, bail, ensure, Context};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::net::SocketAddr;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::sync::mpsc;
use tokio::time::timeout;
use url::Url;

pub(super) enum Route<'a> {
    Quic(SocketAddr, &'a str, &'a str),
    Stratum(&'a Url, &'a str),
}

pub(super) enum Link {
    Quic {
        send: quinn::SendStream,
        recv: mpsc::Receiver<std::io::Result<PoolMessage>>,
        _connection: quinn::Connection,
    },
    Stratum(Box<JsonSession>),
}

impl Link {
    pub async fn connect(route: Route<'_>, account: &str) -> anyhow::Result<Self> {
        match route {
            Route::Quic(addr, pin, token) => {
                let conn = crate::tls::connect(addr, pin, proto::ALPN).await?;
                let (mut tx, rx) = conn.open_bi().await?;
                proto::write_message(
                    &mut tx,
                    &PoolMessage::Hello {
                        token: token.into(),
                        account: account.into(),
                    },
                )
                .await?;
                Ok(Self::Quic {
                    send: tx,
                    recv: proto::spawn_reader(rx),
                    _connection: conn,
                })
            }
            Route::Stratum(url, password) => {
                let stream = open_stream(url).await?;
                let session = timeout(
                    Duration::from_secs(20),
                    JsonSession::login(stream, account, password),
                )
                .await??;
                Ok(Self::Stratum(Box::new(session)))
            }
        }
    }
    pub async fn receive(&mut self) -> anyhow::Result<(PoolMessage, bool)> {
        match self {
            Self::Quic { recv: rx, .. } => Ok((proto::next_message(rx).await?, false)),
            Self::Stratum(s) => s.receive().await,
        }
    }
    pub async fn submit(&mut self, job: u64, nonce: String) -> anyhow::Result<()> {
        match self {
            Self::Quic { send: tx, .. } => {
                Ok(proto::write_message(tx, &PoolMessage::Share { job_id: job, nonce }).await?)
            }
            Self::Stratum(s) => {
                let wire = s.jobs.get(&job).context("unknown pool job")?;
                let id = s
                    .requests
                    .reserve(job)
                    .map_err(|_| anyhow!("pool request queue full"))?;
                s.line(&json!({"id":id,"method":"submit","params":{"id":s.session,"job_id":wire,"nonce":nonce}})).await
            }
        }
    }
    pub fn retain_jobs(&mut self, alive: impl Fn(&u64) -> bool) {
        if let Self::Stratum(s) = self {
            s.jobs.retain(|k, _| alive(k));
        }
    }
}

pub(super) struct JsonSession {
    io: BufReader<Box<dyn PoolStream>>,
    // Keep partially received bytes across cancellations in the mining select loop.
    partial: Vec<u8>,
    session: String,
    jobs: HashMap<u64, String>,
    serial: u64,
    requests: Requests<u64>,
    first: Option<PoolJob>,
}
impl JsonSession {
    async fn login(io: Box<dyn PoolStream>, account: &str, password: &str) -> anyhow::Result<Self> {
        let mut s = Self {
            io: BufReader::new(io),
            partial: Vec::new(),
            session: String::new(),
            jobs: HashMap::new(),
            serial: 0,
            requests: Default::default(),
            first: None,
        };
        let id = s.requests.reserve(0).unwrap();
        s.line(&json!({"id":id,"method":"login","params":{"login":account,"pass":password,"agent":concat!("MeGaMiNeR/",env!("CARGO_PKG_VERSION"))}})).await?;
        let reply = s.read().await?;
        ensure!(
            reply["id"].as_u64() == Some(id)
                && reply["error"].is_null()
                && reply["result"]["status"] == "OK",
            "pool declined Stratum login"
        );
        s.requests.complete(id);
        s.session = field(&reply["result"], "id")?.to_owned();
        s.first = Some(s.job(&reply["result"]["job"])?);
        Ok(s)
    }
    fn job(&mut self, j: &Value) -> anyhow::Result<PoolJob> {
        let (hash_key, prefix_key, target_key) = match j["algo"].as_str() {
            Some("z0") => ("pre_hash", "nonce_prefix", "share_target"),
            Some("qpow-poseidon2") => ("mining_hash", "extranonce", "target"),
            _ => bail!("unexpected pool job algorithm"),
        };
        let wire = field(j, "job_id")?;
        let pre_hash = field(j, hash_key)?;
        let nonce_prefix = field(j, prefix_key)?;
        let share_target = field(j, target_key)?;
        ensure!(
            proto::hex32(pre_hash).is_some()
                && proto::hex32(nonce_prefix).is_some()
                && proto::hex64(share_target).is_some_and(|t| t.iter().any(|&b| b != 0)),
            "invalid QPoW job"
        );
        let id = if let Some((&k, _)) = self.jobs.iter().find(|(_, s)| s.as_str() == wire) {
            k
        } else {
            ensure!(self.jobs.len() < 4096, "too many active pool jobs");
            self.serial = self
                .serial
                .checked_add(1)
                .context("job sequence exhausted")?;
            self.jobs.insert(self.serial, wire.to_owned());
            self.serial
        };
        Ok(PoolJob {
            job_id: id,
            pre_hash: pre_hash.into(),
            nonce_prefix: nonce_prefix.into(),
            share_target: share_target.into(),
        })
    }
    async fn line(&mut self, msg: &Value) -> anyhow::Result<()> {
        let mut data = serde_json::to_vec(msg)?;
        ensure!(data.len() <= 65536, "outgoing pool frame too large");
        data.push(b'\n');
        timeout(Duration::from_secs(15), self.io.get_mut().write_all(&data)).await??;
        Ok(())
    }
    async fn read(&mut self) -> anyhow::Result<Value> {
        loop {
            let bytes = self.io.fill_buf().await?;
            ensure!(!bytes.is_empty(), "Stratum connection closed");
            let newline = bytes.iter().position(|b| *b == b'\n');
            let n = newline.unwrap_or(bytes.len());
            ensure!(self.partial.len() + n <= 65536, "pool frame too large");
            self.partial.extend_from_slice(&bytes[..n]);
            self.io.consume(n + usize::from(newline.is_some()));
            if newline.is_some() {
                let msg = serde_json::from_slice(&self.partial).context("invalid pool JSON")?;
                self.partial.clear();
                return Ok(msg);
            }
        }
    }
    async fn receive(&mut self) -> anyhow::Result<(PoolMessage, bool)> {
        if let Some(j) = self.first.take() {
            return Ok((PoolMessage::Job(j), false));
        }
        loop {
            let msg = self.read().await?;
            if let Some(method) = msg["method"].as_str() {
                ensure!(method == "job", "unsupported Stratum notification");
                let p = &msg["params"];
                let clean = p["clean_jobs"].as_bool().context("missing clean_jobs")?;
                return Ok((PoolMessage::Job(self.job(&p["job"])?), clean));
            }
            let id = msg["id"].as_u64().context("missing pool reply ID")?;
            let Some(job_id) = self.requests.complete(id) else {
                continue;
            };
            let (accepted, reason) = if !msg["error"].is_null() {
                let stale = msg["error"]["message"]
                    .as_str()
                    .is_some_and(|s| s.to_ascii_lowercase().contains("stale"));
                (
                    false,
                    Some(
                        if stale {
                            "stale share"
                        } else {
                            "pool rejected share"
                        }
                        .into(),
                    ),
                )
            } else if msg["result"]["status"] == "OK" {
                (true, None)
            } else {
                bail!("unrecognized share verdict")
            };
            return Ok((
                PoolMessage::ShareAck {
                    job_id,
                    accepted,
                    reason,
                    found: vec![],
                },
                false,
            ));
        }
    }
}
fn field<'a>(v: &'a Value, k: &str) -> anyhow::Result<&'a str> {
    v[k].as_str()
        .filter(|s| !s.is_empty() && s.len() <= 1024)
        .context("missing or invalid Stratum field")
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{duplex, AsyncBufReadExt, AsyncWriteExt};

    fn fixture_job(id: &str) -> Value {
        json!({"algo":"z0","job_id":id,"pre_hash":"12".repeat(32),
               "nonce_prefix":"34".repeat(32),"share_target":"0f".repeat(64)})
    }
    #[tokio::test]
    async fn stratum_replay_login_replacement_reordered_ack_stale_and_disconnect() {
        let (client, server) = duplex(16384);
        let peer = tokio::spawn(async move {
            let mut socket = BufReader::new(server);
            let mut line = String::new();
            socket.read_line(&mut line).await.unwrap();
            let req: Value = serde_json::from_str(&line).unwrap();
            assert_eq!(req["method"], "login");
            assert_eq!(req["params"]["login"], "sample.Z0V4");
            let reply = json!({"id":req["id"],"result":{"id":"opaque-session","job":fixture_job("a-1"),"status":"OK"},"error":null});
            let change =
                json!({"method":"job","params":{"job":fixture_job("b-2"),"clean_jobs":true}});
            socket
                .get_mut()
                .write_all(format!("{reply}\n{change}\n").as_bytes())
                .await
                .unwrap();
            let mut ids = vec![];
            for job in ["a-1", "b-2"] {
                line.clear();
                socket.read_line(&mut line).await.unwrap();
                let submit: Value = serde_json::from_str(&line).unwrap();
                assert_eq!(submit["method"], "submit");
                assert_eq!(submit["params"]["id"], "opaque-session");
                assert_eq!(submit["params"]["job_id"], job);
                ids.push(submit["id"].clone());
            }
            let yes = json!({"id":ids[1],"error":null,"result":{"status":"OK"}});
            let no = json!({"id":ids[0],"error":{"message":"stale job"}});
            socket
                .get_mut()
                .write_all(format!("{yes}\n{yes}\n{no}\n").as_bytes())
                .await
                .unwrap();
        });
        let session = JsonSession::login(Box::new(client), "sample.Z0V4", "x")
            .await
            .unwrap();
        let mut link = Link::Stratum(Box::new(session));
        let (PoolMessage::Job(a), false) = link.receive().await.unwrap() else {
            panic!()
        };
        link.submit(a.job_id, "00".repeat(64)).await.unwrap();
        let (PoolMessage::Job(b), true) = link.receive().await.unwrap() else {
            panic!()
        };
        link.submit(b.job_id, "11".repeat(64)).await.unwrap();
        for (id, ok) in [(b.job_id, true), (a.job_id, false)] {
            let (
                PoolMessage::ShareAck {
                    job_id, accepted, ..
                },
                _,
            ) = link.receive().await.unwrap()
            else {
                panic!()
            };
            assert_eq!((job_id, accepted), (id, ok));
        }
        assert!(link.receive().await.is_err());
        peer.await.unwrap();
    }

    fn him_job(id: &str, header: &str, prefix: &str, target: &str) -> Value {
        json!({"algo":"qpow-poseidon2","job_id":id,"mining_hash":header,"extranonce":prefix,
               "target":target,"difficulty":64,"seq":1})
    }

    #[tokio::test]
    async fn himpool_login_and_replacement_preserve_header_prefix_target_and_share_id() {
        let hash = "1a".repeat(32);
        let prefix = "b3".repeat(32);
        let target = format!("00{}7f", "12".repeat(62));
        let first = him_job("00000001", &hash, &prefix, &target);
        let second = him_job("00000002", &"ef".repeat(32), &prefix, &target);
        let (client, mut server) = duplex(8192);
        let login = json!({"id":1,"result":{"id":"session","status":"OK","job":first,"extensions":["keepalive"]}});
        let change =
            json!({"jsonrpc":"2.0","method":"job","params":{"clean_jobs":true,"job":second}});
        server
            .write_all(format!("{login}\n{change}\n").as_bytes())
            .await
            .unwrap();
        let mut session = JsonSession::login(Box::new(client), "sample.Z0V4", "x")
            .await
            .unwrap();
        let (PoolMessage::Job(a), false) = session.receive().await.unwrap() else {
            panic!()
        };
        assert_eq!(
            (&a.pre_hash, &a.nonce_prefix, &a.share_target),
            (&hash, &prefix, &target)
        );
        let (PoolMessage::Job(b), true) = session.receive().await.unwrap() else {
            panic!()
        };
        assert_ne!(a.job_id, b.job_id);
        assert_eq!(b.pre_hash, "ef".repeat(32));
        let nonce = format!("{prefix}{}", "a1".repeat(32));
        let mut link = Link::Stratum(Box::new(session));
        link.submit(b.job_id, nonce.clone()).await.unwrap();
        let mut peer = BufReader::new(server);
        let mut line = String::new();
        peer.read_line(&mut line).await.unwrap(); // login
        line.clear();
        peer.read_line(&mut line).await.unwrap();
        let submit: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(
            submit["params"],
            json!({"id":"session","job_id":"00000002","nonce":nonce})
        );
        let ack = json!({"id":submit["id"],"result":{"status":"OK"}});
        peer.get_mut()
            .write_all(format!("{ack}\n").as_bytes())
            .await
            .unwrap();
        assert!(
            matches!(link.receive().await.unwrap(),(PoolMessage::ShareAck {job_id,accepted:true,..},false) if job_id==b.job_id)
        );
    }

    #[tokio::test]
    async fn himpool_rejects_unknown_algorithm_short_prefix_and_invalid_target() {
        let valid = him_job(
            "00000001",
            &"12".repeat(32),
            &"34".repeat(32),
            &"01".repeat(64),
        );
        for (key, bad) in [
            ("algo", "other".into()),
            ("mining_hash", "ab".repeat(31)),
            ("extranonce", "ab".repeat(4)),
            ("target", "00".repeat(64)),
            ("target", "xy".repeat(64)),
            ("target", "01".repeat(63)),
        ] {
            let mut job = valid.clone();
            job[key] = Value::String(bad);
            let (client, mut peer) = duplex(4096);
            let reply = json!({"id":1,"result":{"id":"session","status":"OK","job":job}});
            peer.write_all(format!("{reply}\n").as_bytes())
                .await
                .unwrap();
            assert!(JsonSession::login(Box::new(client), "fixture", "x")
                .await
                .is_err());
        }
    }

    #[tokio::test]
    async fn denied_stratum_login_never_enables_mining() {
        let (client, mut server) = duplex(1024);
        server
            .write_all(b"{\"id\":1,\"error\":{\"message\":\"denied\"}}\n")
            .await
            .unwrap();
        assert!(JsonSession::login(Box::new(client), "sample.Z0V4", "x")
            .await
            .is_err());
    }
}
