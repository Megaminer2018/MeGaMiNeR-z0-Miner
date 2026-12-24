//! Supervision tracks completed searches independently of pool messages and share difficulty.
use std::time::{Duration, Instant};

pub(super) const STALL: Duration = Duration::from_secs(45);

#[derive(Default)]
pub(super) struct Worker {
    pub identity: String,
    pub failed: bool,
    pub retrying: bool,
    pub since_progress: Option<Instant>,
}

impl Worker {
    pub fn status(&self, now: Instant) -> &'static str {
        if self.failed {
            "failed"
        } else if self
            .since_progress
            .is_some_and(|at| now.duration_since(at) >= STALL)
        {
            "stalled"
        } else if self.retrying {
            "recovering"
        } else {
            "available"
        }
    }
}

/// Union of successful search intervals in a single connection. Overlapping
/// devices contribute wall time once. Late results from a previous account
/// or a driver call exceeding the watchdog interval cannot advance the clock.
#[derive(Default)]
pub(super) struct Activity {
    epoch: u64,
    recent: Vec<(Instant, Instant)>,
    credit: Duration,
}
impl Activity {
    pub fn reset(&mut self, epoch: u64) {
        *self = Self {
            epoch,
            ..Default::default()
        };
    }

    pub fn complete(&mut self, epoch: u64, start: Instant, end: Instant) {
        if epoch != self.epoch || end <= start || end - start >= STALL {
            return;
        }
        let mut new = end - start;
        let (mut lo, mut hi) = (start, end);
        self.recent.retain(|&(a, b)| {
            if end.saturating_duration_since(b) > STALL {
                return false;
            }
            if b < start || a > end {
                return true;
            }
            new -= b.min(end) - a.max(start);
            lo = lo.min(a);
            hi = hi.max(b);
            false
        });
        self.recent.push((lo, hi));
        self.credit += new;
    }
    pub fn take_ms(&mut self) -> u64 {
        let ms = self.credit.as_millis() as u64;
        self.credit -= Duration::from_millis(ms);
        ms
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn overlapping_workers_out_of_order_resets_and_idle_gaps() {
        let t = Instant::now();
        let ms = Duration::from_millis;
        let mut a = Activity::default();
        a.complete(0, t + ms(8), t + ms(18));
        assert_eq!(a.take_ms(), 10);
        a.complete(0, t, t + ms(10));
        a.complete(0, t + ms(30), t + ms(34));
        assert_eq!(a.take_ms(), 12);
        a.reset(1);
        a.complete(0, t, t + ms(50));
        a.complete(1, t, t + STALL);
        assert_eq!(a.take_ms(), 0);
    }
}
