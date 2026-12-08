//! The benchmarks themselves and the results they produce.
//!
//! How each PSI (Performance Strength Index) score is calculated is documented in
//! `SCORING.md`; the formulas there and in this module must stay in step.

pub mod cpu;
pub mod gpu;
pub mod stats;

use web_time::Duration;

/// How long a full benchmark run takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Length {
    Quick,
    Full,
}

impl Length {
    pub fn label(self) -> &'static str {
        match self {
            Self::Quick => "Quick",
            Self::Full => "Full",
        }
    }

    pub fn gpu_warmup(self) -> Duration {
        Duration::from_secs(match self {
            Self::Quick => 5,
            Self::Full => 10,
        })
    }

    pub fn gpu_measure(self) -> Duration {
        Duration::from_secs(match self {
            Self::Quick => 25,
            Self::Full => 90,
        })
    }

    pub fn cpu_warmup(self) -> Duration {
        Duration::from_secs(1)
    }

    pub fn cpu_measure(self) -> Duration {
        Duration::from_secs(match self {
            Self::Quick => 10,
            Self::Full => 30,
        })
    }

    /// Total running time, rounded to whole minutes for display.
    pub fn minutes(self) -> u64 {
        let cpu_tests = if cpu::threads_available() { 2 } else { 1 };
        let total = self.gpu_warmup()
            + self.gpu_measure()
            + (self.cpu_warmup() + self.cpu_measure()) * cpu_tests;
        total.as_secs().div_ceil(60)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct GpuResult {
    pub average_fps: f64,
    pub low_1pct_fps: f64,
    pub frames: usize,
}

impl GpuResult {
    /// GPU PSI is the average frame rate × 100.
    pub fn psi(&self) -> u64 {
        (self.average_fps * 100.0).round() as u64
    }
}

#[derive(Clone, Copy, Debug)]
pub struct CpuResult {
    /// Work units finished per second, across all threads used.
    pub units_per_second: f64,
    pub threads: usize,
}

impl CpuResult {
    /// CPU PSI is work units per second ÷ 10.
    pub fn psi(&self) -> u64 {
        (self.units_per_second / 10.0).round() as u64
    }
}

#[derive(Clone, Copy, Debug)]
pub struct RunResult {
    pub length: Length,
    pub gpu: GpuResult,
    pub cpu_single: CpuResult,
    /// Missing in the browser, which can't run work on several threads.
    pub cpu_multi: Option<CpuResult>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn psi_formulas() {
        let gpu = GpuResult {
            average_fps: 84.004,
            low_1pct_fps: 60.0,
            frames: 1000,
        };
        assert_eq!(gpu.psi(), 8400);
        let cpu = CpuResult {
            units_per_second: 21_236.0,
            threads: 1,
        };
        assert_eq!(cpu.psi(), 2124);
    }
}
