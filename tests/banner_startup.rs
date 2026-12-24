//! Verify actual terminal timing and useful work during the banner on Linux.
#![cfg(target_os = "linux")]
use proto::{PoolJob, PoolMessage};
use std::{path::Path, process::Command, time::Duration};
use z0_miner::{proto, tls};

#[tokio::test]
async fn startup_banner_allows_accepted_work_before_dashboard() {
    let cert = rcgen::generate_simple_self_signed(vec!["localhost".into()]).unwrap();
    use sha2::{Digest, Sha256};
    let fingerprint = hex::encode(Sha256::digest(cert.cert.der()));
    let id = tls::Identity {
        cert: cert.cert.der().clone(),
        key: rustls::pki_types::PrivatePkcs8KeyDer::from(cert.signing_key.serialize_der()),
        fingerprint: fingerprint.clone(),
    };
    let pool = tls::server("127.0.0.1:0".parse().unwrap(), &id, proto::ALPN).unwrap();
    let address = pool.local_addr().unwrap();
    let (finish, finished) = tokio::sync::oneshot::channel();
    let peer = tokio::spawn(async move {
        let conn = pool.accept().await.unwrap().await.unwrap();
        let (mut tx, mut rx) = conn.accept_bi().await.unwrap();
        assert!(matches!(
            proto::read_message(&mut rx).await.unwrap(),
            PoolMessage::Hello { .. }
        ));
        let job = PoolJob {
            job_id: 81,
            pre_hash: hex::encode([1; 32]),
            nonce_prefix: hex::encode([2; 32]),
            share_target: hex::encode([0xff; 64]),
        };
        proto::write_message(&mut tx, &PoolMessage::Job(job))
            .await
            .unwrap();
        assert!(matches!(
            proto::read_message(&mut rx).await.unwrap(),
            PoolMessage::Share { job_id: 81, .. }
        ));
        proto::write_message(
            &mut tx,
            &PoolMessage::ShareAck {
                job_id: 81,
                accepted: true,
                reason: None,
                found: vec![],
            },
        )
        .await
        .unwrap();
        let _ = finished.await;
        conn.close(0u32.into(), b"fixture finished");
    });
    let result = tokio::task::spawn_blocking(move || {
        let binary = std::env::var_os("Z0_TEST_BINARY")
            .unwrap_or_else(|| env!("CARGO_BIN_EXE_z0-miner").into());
        Command::new("python3")
            .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/banner_window.py"))
            .args([binary, address.to_string().into(), fingerprint.into()])
            .status()
            .unwrap()
    })
    .await
    .unwrap();
    let _ = finish.send(());
    assert!(result.success());
    tokio::time::timeout(Duration::from_secs(10), peer)
        .await
        .unwrap()
        .unwrap();
}
