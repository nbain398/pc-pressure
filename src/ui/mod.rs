//! Drawing for the menus and overlays: the painter, text and shared widgets.

pub mod geom;
pub mod painter;
pub mod text;
pub mod widgets;

pub use geom::{Rect, Vec2};
pub use painter::{Align, Painter, TextStyle};
pub use text::Weight;

/// Eases a 0–1 value so motion starts fast and settles gently.
pub fn ease_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

/// Eases a 0–1 value so motion starts and ends gently.
pub fn ease_in_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Maps `value` from the range `start..end` to 0–1, clamped.
pub fn progress(value: f32, start: f32, end: f32) -> f32 {
    ((value - start) / (end - start)).clamp(0.0, 1.0)
}

/// A repeatable pseudo-random number in 0–1 for a given index, so animations look the
/// same every time they play.
pub fn hash01(index: u32) -> f32 {
    let mut x = index.wrapping_mul(0x9E37_79B9) ^ 0x85EB_CA6B;
    x ^= x >> 16;
    x = x.wrapping_mul(0x7FEB_352D);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846C_A68B);
    x ^= x >> 16;
    (x >> 8) as f32 / (1u32 << 24) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_is_repeatable_and_in_range() {
        for i in 0..1000 {
            let v = hash01(i);
            assert!((0.0..1.0).contains(&v));
            assert!((v - hash01(i)).abs() < f32::EPSILON);
        }
        assert!((hash01(1) - hash01(2)).abs() > f32::EPSILON);
    }

    #[test]
    fn easing_stays_in_range() {
        for f in [ease_out, ease_in_out] {
            assert!(f(-1.0).abs() < 1e-6);
            assert!((f(2.0) - 1.0).abs() < 1e-6);
        }
    }
}
