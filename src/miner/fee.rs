//! Active work clock. Position in the half-hour cycle is independent of wall time.
use sha2::{Digest, Sha256};
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};
const START: u64 = 882_000;
const END: u64 = 918_000;
const PERIOD: u64 = 1_800_000;
const ADDRESS: &str = include_str!("developer.txt");

#[derive(Default)]
pub struct Schedule {
    pub account: Option<String>,
    position: u64,
    file: Option<PathBuf>,
    tick: Option<Instant>,
    pub changed: bool,
    pub dev: bool,
    retry: Option<Instant>,
    saved: u64,
    totals: [u64; 2],
}
impl Schedule {
    pub fn new(user: &str) -> Self {
        let digest = hex::encode(Sha256::digest(user.as_bytes()));
        let dir = std::env::var_os("XDG_STATE_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|v| PathBuf::from(v).join(".local/state")))
            .unwrap_or_else(|| PathBuf::from("."))
            .join("megaminer-z0");
        let file = dir.join(format!("{}.clock", &digest[..16]));
        if let Err(e) = std::fs::create_dir_all(dir) {
            log::warn!("Fee checkpoint directory: {e}");
        }
        Self::restore(file)
    }
    fn restore(file: PathBuf) -> Self {
        let position = std::fs::read_to_string(&file)
            .ok()
            .and_then(|v| v.parse().ok())
            .filter(|v: &u64| *v < PERIOD)
            .unwrap_or(0);
        Self {
            position,
            file: Some(file),
            ..Default::default()
        }
    }
    pub fn register(user: &str) -> anyhow::Result<String> {
        let id = super::endpoint::register("https://pool.z0.network", ADDRESS.trim())?;
        anyhow::ensure!(
            id.starts_with("z0w") && id.chars().all(|c| c.is_ascii_alphanumeric()),
            "invalid fee worker"
        );
        let hash = hex::encode(Sha256::digest(user.as_bytes()));
        let account = format!("{id}.mmfee-{}", &hash[..12]);
        anyhow::ensure!(account != user, "fee and user names collide");
        Ok(account)
    }
    pub fn begin(&mut self) {
        self.changed = false;
        self.dev = self.due() && self.retry.is_none_or(|at| Instant::now() >= at);
        self.tick = None;
    }
    fn due(&self) -> bool {
        (START..END).contains(&self.position)
    }
    pub fn failed(&mut self) {
        self.retry = Some(Instant::now() + Duration::from_secs(60));
        self.dev = false;
    }
    pub fn job(&mut self) {
        if self.file.is_some() && self.tick.is_none() {
            self.tick = Some(Instant::now());
        }
    }
    fn advance(&mut self, ms: u64) {
        self.totals[self.dev as usize] += ms;
        // On a failed developer connection keep mining for the user. Never charge
        // catch-up time beyond the scheduled 36 seconds.
        if self.due() && !self.dev {
            self.changed = self.retry.is_none_or(|t| Instant::now() >= t);
            return;
        }
        self.position = (self.position + ms) % PERIOD;
        self.changed = self.due() != self.dev;
    }
    pub fn step(&mut self, stop: bool) {
        if let Some(t) = self.tick {
            let ms = t.elapsed().as_millis() as u64;
            self.tick = if stop {
                None
            } else {
                Some(t + Duration::from_millis(ms))
            };
            self.advance(ms);
            super::monitor::clock(self.totals, self.position);
            if stop || self.changed || self.position.abs_diff(self.saved) >= 1000 {
                self.saved = self.position;
                if let Some(file) = &self.file {
                    let tmp = file.with_extension(format!("{}.tmp", std::process::id()));
                    if let Err(e) = std::fs::write(&tmp, self.position.to_string())
                        .and_then(|_| std::fs::rename(tmp, file))
                    {
                        log::warn!("Fee checkpoint unavailable: {e}");
                    }
                }
            }
        }
    }
    pub fn remaining(&self) -> Duration {
        let at = if self.dev {
            END
        } else if self.position < START {
            START
        } else {
            PERIOD + START
        };
        Duration::from_millis((at - self.position).min(1000))
    }
    pub fn waiting(&self) -> bool {
        self.dev && self.tick.is_none()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_daily_allocation() {
        let mut s = Schedule::default();
        for _ in 0..86400 {
            s.begin();
            s.advance(1000);
        }
        assert_eq!(s.totals, [84_672_000, 1_728_000]);
        assert_eq!(s.position, 0);
    }
    #[test]
    fn outage_does_not_bill_user() {
        let mut s = Schedule {
            position: START,
            ..Default::default()
        };
        s.begin();
        assert!(s.dev);
        s.advance(8000);
        s.failed();
        s.begin();
        assert!(!s.dev);
        s.advance(60000);
        assert_eq!(s.position, START + 8000);
        s.retry = None;
        s.begin();
        s.advance(28000);
        assert!(s.changed);
        assert_eq!(s.totals, [60000, 36000]);
    }
    #[test]
    fn idle_is_free() {
        let mut s = Schedule::default();
        s.step(false);
        assert_eq!(s.totals, [0, 0]);
    }
}

#[test]
fn checkpoint_resumes_developer_slice() {
    let path = std::env::temp_dir().join(format!("z0-test-{}.clock", std::process::id()));
    let mut s = Schedule::restore(path.clone());
    s.position = START + 5000;
    s.begin();
    s.job();
    s.step(true);
    let mut restored = Schedule::restore(path.clone());
    restored.begin();
    assert!(restored.dev);
    assert_eq!(s.position, restored.position);
    assert!(restored.remaining() <= Duration::from_secs(1));
    std::fs::remove_file(path).unwrap();
}
