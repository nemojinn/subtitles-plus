//! What the mod costs, for the log: how long it holds up the game's own threads,
//! and how much its own one works.

use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::{Duration, Instant};

pub struct Cost {
    times: AtomicU64,
    /// In nanoseconds: all of them together, and the longest.
    all: AtomicU64,
    worst: AtomicU64,
}

/// Once per frame on the game's own thread, for every packet of its sound, for
/// what it does with a video, and each round of ours in the background.
pub static FRAMES: Cost = Cost::new();
pub static SOUND: Cost = Cost::new();
pub static VIDEOS: Cost = Cost::new();
pub static ROUNDS: Cost = Cost::new();

impl Cost {
    const fn new() -> Self {
        Self { times: AtomicU64::new(0), all: AtomicU64::new(0), worst: AtomicU64::new(0) }
    }

    pub fn measure<T>(&self, work: impl FnOnce() -> T) -> T {
        let began = Instant::now();
        let done = work();
        self.add(began.elapsed());
        done
    }

    fn add(&self, took: Duration) {
        let took = took.as_nanos() as u64;
        self.times.fetch_add(1, Relaxed);
        self.all.fetch_add(took, Relaxed);
        self.worst.fetch_max(took, Relaxed);
    }

    /// How often, on average and at worst, and which part of that time it was.
    /// Starts again from nothing.
    fn sum(&self, over: Duration) -> String {
        let [times, all, worst] = [&self.times, &self.all, &self.worst].map(|n| n.swap(0, Relaxed) as f64);
        let share = all / over.as_nanos().max(1) as f64 * 100.0;
        let (each, second) = (all / times.max(1.0) / 1000.0, times / over.as_secs_f64().max(0.001));
        format!("{second:.0} a second, {each:.1} µs each, {:.2} ms at most, {share:.2}% of one core", worst / 1e6)
    }
}

/// All of it since the last time, for the log.
pub fn sum_up(over: Duration) -> String {
    format!(
        "What the mod costs: in the game's frames {}; in its sound {}; in its videos {}; in the background {}",
        FRAMES.sum(over),
        SOUND.sum(over),
        VIDEOS.sum(over),
        ROUNDS.sum(over)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sums_up_and_starts_again() {
        let cost = Cost::new();
        [1, 3].into_iter().for_each(|ms| cost.add(Duration::from_millis(ms)));
        let sum = cost.sum(Duration::from_secs(2));
        assert_eq!(sum, "1 a second, 2000.0 µs each, 3.00 ms at most, 0.20% of one core");
        assert_eq!(cost.sum(Duration::ZERO), "0 a second, 0.0 µs each, 0.00 ms at most, 0.00% of one core");
    }
}
