//! The CPU test: a fixed unit of mixed work, run on one thread and then on all of them.
//!
//! Each work unit sorts integers, simulates a small cluster of bodies under gravity and
//! compresses some bytes, roughly the mix of work games and apps do. The score counts how
//! many units finish per second.

use std::hint::black_box;

use web_time::{Duration, Instant};

use super::CpuResult;

const SORT_LEN: usize = 4096;
const BODIES: usize = 40;
const STEPS: usize = 6;

/// One fixed slice of work. Returns a checksum so the compiler can't skip any of it.
pub fn work_unit(seed: u64) -> u64 {
    let mut rng = seed ^ 0x9E37_79B9_7F4A_7C15;
    let mut next = move || {
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        rng
    };

    // Integer work: sorting.
    let mut values = [0u32; SORT_LEN];
    for v in &mut values {
        *v = next() as u32;
    }
    values.sort_unstable();
    let mut checksum = u64::from(values[0]) ^ u64::from(values[SORT_LEN / 2]) << 1;

    // Floating-point work: every body pulls on every other body.
    let mut position = [[0.0f64; 3]; BODIES];
    let mut velocity = [[0.0f64; 3]; BODIES];
    for p in &mut position {
        for axis in p.iter_mut() {
            *axis = (next() % 10_000) as f64 / 1000.0;
        }
    }
    for _ in 0..STEPS {
        for i in 0..BODIES {
            let mut pull = [0.0f64; 3];
            for j in 0..BODIES {
                if i == j {
                    continue;
                }
                let d = [
                    position[j][0] - position[i][0],
                    position[j][1] - position[i][1],
                    position[j][2] - position[i][2],
                ];
                let distance2 = d[0] * d[0] + d[1] * d[1] + d[2] * d[2] + 0.01;
                let strength = 1.0 / (distance2 * distance2.sqrt());
                for axis in 0..3 {
                    pull[axis] += d[axis] * strength;
                }
            }
            for axis in 0..3 {
                velocity[i][axis] += pull[axis] * 0.001;
            }
        }
        for (p, v) in position.iter_mut().zip(&velocity) {
            for axis in 0..3 {
                p[axis] += v[axis] * 0.01;
            }
        }
    }
    checksum ^= position
        .iter()
        .map(|p| p[0] + p[1] + p[2])
        .sum::<f64>()
        .to_bits();

    // Branch-heavy work: run-length encode bytes taken from the sorted values.
    let bytes: Vec<u8> = values.iter().map(|v| (v >> 29) as u8).collect();
    let mut runs = 0u64;
    let mut i = 0;
    while i < bytes.len() {
        let start = i;
        while i < bytes.len() && bytes[i] == bytes[start] && i - start < 255 {
            i += 1;
        }
        runs = runs
            .wrapping_mul(31)
            .wrapping_add(u64::from(bytes[start]) + (i - start) as u64);
    }
    checksum ^ runs
}

/// Whether this platform can run the test on more than one thread.
pub fn threads_available() -> bool {
    cfg!(not(target_arch = "wasm32"))
}

/// Number of threads the multi-core test uses.
pub fn thread_count() -> usize {
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::thread::available_parallelism().map_or(1, std::num::NonZero::get)
    }
    #[cfg(target_arch = "wasm32")]
    {
        1
    }
}

/// A CPU test in progress. Call [`CpuTest::update`] every frame until it returns a result.
pub struct CpuTest {
    threads: usize,
    started: Instant,
    warmup: Duration,
    measure: Duration,
    runner: Runner,
}

impl CpuTest {
    pub fn start(threads: usize, warmup: Duration, measure: Duration) -> Self {
        Self {
            threads,
            started: Instant::now(),
            warmup,
            measure,
            runner: Runner::start(threads),
        }
    }

    pub fn threads(&self) -> usize {
        self.threads
    }

    /// From 0 to 1.
    pub fn progress(&self) -> f32 {
        (self.started.elapsed().as_secs_f32() / (self.warmup + self.measure).as_secs_f32()).min(1.0)
    }

    /// Units per second so far in the measured part of the test.
    pub fn live_rate(&self) -> f64 {
        self.runner.rate()
    }

    /// Advances the test. Returns the result once it has finished.
    pub fn update(&mut self) -> Option<CpuResult> {
        let elapsed = self.started.elapsed();
        if elapsed >= self.warmup {
            self.runner.begin_measuring();
        }
        self.runner.work();
        if elapsed < self.warmup + self.measure {
            return None;
        }
        Some(CpuResult {
            units_per_second: self.runner.finish(),
            threads: self.threads,
        })
    }
}

#[cfg(not(target_arch = "wasm32"))]
use native::Runner;
#[cfg(target_arch = "wasm32")]
use web::Runner;

/// Runs work units on background threads while the window keeps drawing.
#[cfg(not(target_arch = "wasm32"))]
mod native {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
    use std::thread::JoinHandle;

    use web_time::Instant;

    use super::{black_box, work_unit};

    #[derive(Default)]
    struct Shared {
        stop: AtomicBool,
        measuring: AtomicBool,
        units: AtomicU64,
    }

    pub struct Runner {
        shared: Arc<Shared>,
        workers: Vec<JoinHandle<()>>,
        measure_start: Option<Instant>,
        result: Option<f64>,
    }

    impl Runner {
        pub fn start(threads: usize) -> Self {
            let shared = Arc::new(Shared::default());
            let workers = (0..threads)
                .map(|index| {
                    let shared = Arc::clone(&shared);
                    std::thread::spawn(move || {
                        let mut seed = index as u64 * 1_000_003;
                        while !shared.stop.load(Ordering::Relaxed) {
                            black_box(work_unit(black_box(seed)));
                            seed += 1;
                            if shared.measuring.load(Ordering::Relaxed) {
                                shared.units.fetch_add(1, Ordering::Relaxed);
                            }
                        }
                    })
                })
                .collect();
            Self {
                shared,
                workers,
                measure_start: None,
                result: None,
            }
        }

        pub fn begin_measuring(&mut self) {
            if self.measure_start.is_none() {
                self.shared.measuring.store(true, Ordering::Relaxed);
                self.measure_start = Some(Instant::now());
            }
        }

        /// The threads do the work; nothing to do here.
        pub fn work(&mut self) {}

        pub fn rate(&self) -> f64 {
            if let Some(result) = self.result {
                return result;
            }
            let Some(start) = self.measure_start else {
                return 0.0;
            };
            let seconds = start.elapsed().as_secs_f64();
            if seconds <= 0.0 {
                return 0.0;
            }
            self.shared.units.load(Ordering::Relaxed) as f64 / seconds
        }

        pub fn finish(&mut self) -> f64 {
            if let Some(result) = self.result {
                return result;
            }
            let rate = self.rate();
            self.stop();
            self.result = Some(rate);
            rate
        }

        fn stop(&mut self) {
            self.shared.stop.store(true, Ordering::Relaxed);
            for worker in self.workers.drain(..) {
                let _ = worker.join();
            }
        }
    }

    impl Drop for Runner {
        fn drop(&mut self) {
            self.stop();
        }
    }
}

/// The browser has one thread for this page, so work runs in short slices between frames.
/// Only the time spent working counts, so drawing doesn't lower the score.
#[cfg(target_arch = "wasm32")]
mod web {
    use web_time::{Duration, Instant};

    use super::{black_box, work_unit};

    /// Work per frame, short enough that the page stays smooth.
    const SLICE: Duration = Duration::from_millis(12);

    pub struct Runner {
        measuring: bool,
        seed: u64,
        units: u64,
        busy: Duration,
    }

    impl Runner {
        pub fn start(_threads: usize) -> Self {
            Self {
                measuring: false,
                seed: 0,
                units: 0,
                busy: Duration::ZERO,
            }
        }

        pub fn begin_measuring(&mut self) {
            self.measuring = true;
        }

        pub fn work(&mut self) {
            let start = Instant::now();
            while start.elapsed() < SLICE {
                black_box(work_unit(black_box(self.seed)));
                self.seed += 1;
                if self.measuring {
                    self.units += 1;
                }
            }
            if self.measuring {
                self.busy += start.elapsed();
            }
        }

        pub fn rate(&self) -> f64 {
            let seconds = self.busy.as_secs_f64();
            if seconds <= 0.0 {
                0.0
            } else {
                self.units as f64 / seconds
            }
        }

        pub fn finish(&mut self) -> f64 {
            self.rate()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn work_unit_is_deterministic() {
        assert_eq!(work_unit(42), work_unit(42));
        assert_ne!(work_unit(1), work_unit(2));
    }

    /// Prints how fast this machine runs work units. Run with
    /// `cargo test --release work_unit_speed -- --ignored --nocapture`.
    #[test]
    #[ignore = "timing only"]
    fn work_unit_speed() {
        let start = Instant::now();
        let mut units = 0u64;
        while start.elapsed().as_secs_f64() < 3.0 {
            black_box(work_unit(units));
            units += 1;
        }
        println!(
            "{:.1} units/s",
            units as f64 / start.elapsed().as_secs_f64()
        );
    }
}
