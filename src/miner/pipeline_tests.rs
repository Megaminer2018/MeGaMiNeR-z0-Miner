use super::*;

fn share(job_id: u64, gpu: usize) -> Share {
    let job = ActiveJob::parse(
        &PoolJob {
            job_id,
            pre_hash: hex::encode([job_id as u8; 32]),
            nonce_prefix: hex::encode([0; 32]),
            share_target: hex::encode([0xff; 64]),
        },
        1,
    )
    .unwrap();
    Share {
        device: Some(gpu),
        job: Arc::new(job),
        nonce: [gpu as u8; 64],
    }
}

#[test]
fn same_job_shares_are_serialized_and_keep_gpu_attribution() {
    let mut p = SharePipeline::default();
    let first = p
        .enqueue(share(10, 0))
        .expect("first job share should send");
    assert_eq!(first.device, Some(0));
    assert!(p.enqueue(share(10, 1)).is_none());
    assert!(p.enqueue(share(10, 0)).is_none());
    assert_eq!(p.len(), 3);

    let (receipt, next) = p.ack(10);
    assert_eq!(receipt.unwrap().0, Some(0));
    assert_eq!(next.unwrap().device, Some(1));
    let (receipt, next) = p.ack(10);
    assert_eq!(receipt.unwrap().0, Some(1));
    assert_eq!(next.unwrap().device, Some(0));
    let (receipt, next) = p.ack(10);
    assert_eq!(receipt.unwrap().0, Some(0));
    assert!(next.is_none());
    assert!(
        p.ack(10).0.is_none(),
        "a duplicate startup/job ack has no receipt to count twice"
    );
    assert_eq!(p.len(), 0);
}

#[test]
fn different_jobs_can_be_in_flight_and_ack_out_of_order() {
    let mut p = SharePipeline::default();
    assert_eq!(p.enqueue(share(10, 0)).unwrap().device, Some(0));
    assert_eq!(p.enqueue(share(11, 1)).unwrap().device, Some(1));
    assert_eq!(p.ack(11).0.unwrap().0, Some(1));
    assert_eq!(p.ack(10).0.unwrap().0, Some(0));
    assert!(p.ack(10).0.is_none());
    assert_eq!(p.len(), 0);
}

#[test]
fn share_ack_preserves_nonconsecutive_nvidia_device_ids() {
    let mut p = SharePipeline::default();
    assert_eq!(p.enqueue(share(20, 5)).unwrap().device, Some(5));
    assert_eq!(p.enqueue(share(21, 2)).unwrap().device, Some(2));
    assert_eq!(p.ack(21).0.unwrap().0, Some(2));
    assert_eq!(p.ack(20).0.unwrap().0, Some(5));
    assert_eq!(p.len(), 0);
}

#[test]
fn invalidated_queued_job_is_not_submitted() {
    let mut p = SharePipeline::default();
    assert!(p.enqueue(share(10, 0)).is_some());
    let stale = share(10, 1);
    stale.job.valid.store(false, Ordering::SeqCst);
    assert!(p.enqueue(stale).is_none());
    let (receipt, next) = p.ack(10);
    assert_eq!(receipt.unwrap().0, Some(0));
    assert!(next.is_none());
    assert_eq!(p.len(), 0);
}

#[test]
fn invalidated_queued_share_is_skipped_and_next_valid_share_keeps_gpu() {
    let mut p = SharePipeline::default();
    assert_eq!(p.enqueue(share(10, 0)).unwrap().device, Some(0));

    let invalidated = share(10, 1);
    let invalidated_job = Arc::clone(&invalidated.job);
    assert!(p.enqueue(invalidated).is_none());
    assert!(p.enqueue(share(10, 0)).is_none());
    invalidated_job.valid.store(false, Ordering::SeqCst);

    let (receipt, next) = p.ack(10);
    assert_eq!(receipt.unwrap().0, Some(0));
    assert_eq!(next.unwrap().device, Some(0));
    let (receipt, next) = p.ack(10);
    assert_eq!(receipt.unwrap().0, Some(0));
    assert!(next.is_none());
    assert!(p.ack(10).0.is_none());
    assert_eq!(p.len(), 0);
}

#[test]
fn startup_low_difficulty_burst_retains_each_originating_gpu() {
    // Simulate the burst after the first startup job when a low target yields
    // many shares for one job before its first acknowledgement completes.
    let mut p = SharePipeline::default();
    let total = 78;
    for i in 0..total {
        let share = share(17, i % 2);
        let submitted = p.enqueue(share);
        assert_eq!(submitted.is_some(), i == 0);
    }
    for i in 0..total {
        let (receipt, next) = p.ack(17);
        assert_eq!(receipt.unwrap().0, Some(i % 2));
        assert_eq!(next.is_some(), i + 1 < total);
    }
    assert!(p.ack(17).0.is_none());
    assert_eq!(p.len(), 0);
}

#[test]
fn receipt_keeps_the_submitted_target_when_job_id_is_reused() {
    let mut p = SharePipeline::default();
    let first = share(44, 0);
    let target = first.job.share_target;
    assert!(p.enqueue(first).is_some());
    let mut second = share(44, 1);
    Arc::get_mut(&mut second.job).unwrap().share_target = target / 2;
    assert!(p.enqueue(second).is_none());
    assert_eq!(p.ack(44).0.unwrap().2, target);
    assert_eq!(p.ack(44).0.unwrap().2, target / 2);
    assert!(p.ack(44).0.is_none());
}
