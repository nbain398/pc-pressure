//! Turns raw frame times into the numbers shown to the user.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrameStats {
    pub frames: usize,
    pub average_fps: f64,
    /// Frame rate of the slowest 1% of frames: a measure of stutter.
    pub low_1pct_fps: f64,
}

/// Summarises frame times given in seconds. Returns `None` for an empty run.
pub fn frame_stats(frame_times: &[f64]) -> Option<FrameStats> {
    let total: f64 = frame_times.iter().sum();
    if frame_times.is_empty() || total <= 0.0 {
        return None;
    }
    let mut slowest = frame_times.to_vec();
    slowest.sort_unstable_by(|a, b| b.total_cmp(a));
    let count = frame_times.len().div_ceil(100);
    let slow_mean = slowest[..count].iter().sum::<f64>() / count as f64;

    Some(FrameStats {
        frames: frame_times.len(),
        average_fps: frame_times.len() as f64 / total,
        low_1pct_fps: 1.0 / slow_mean,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_run_has_no_stats() {
        assert_eq!(frame_stats(&[]), None);
    }

    #[test]
    fn steady_frames() {
        let stats = frame_stats(&[0.01; 500]).unwrap();
        assert_eq!(stats.frames, 500);
        assert!((stats.average_fps - 100.0).abs() < 1e-9);
        assert!((stats.low_1pct_fps - 100.0).abs() < 1e-9);
    }

    #[test]
    fn stutter_shows_in_lows_not_average() {
        // 198 fast frames and 2 slow ones: the slowest 1% is exactly those 2.
        let mut times = vec![0.01; 198];
        times.extend([0.05, 0.05]);
        let stats = frame_stats(&times).unwrap();
        assert!((stats.low_1pct_fps - 20.0).abs() < 1e-9);
        assert!(stats.average_fps > 90.0);
    }
}
