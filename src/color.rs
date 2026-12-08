//! Colours and the app's palette.
//!
//! Every frame is drawn through an sRGB view, so colours are kept in linear space and
//! converted from the familiar sRGB hex codes once, when they are created.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Color {
    /// An opaque colour from an sRGB hex code such as `0xFF8A1F`.
    pub fn hex(rgb: u32) -> Self {
        let channel = |shift: u32| srgb_to_linear(f32::from(((rgb >> shift) & 0xFF) as u8) / 255.0);
        Self {
            r: channel(16),
            g: channel(8),
            b: channel(0),
            a: 1.0,
        }
    }

    #[must_use]
    pub fn alpha(self, a: f32) -> Self {
        Self { a, ..self }
    }

    #[must_use]
    pub fn lerp(self, other: Self, t: f32) -> Self {
        let mix = |a: f32, b: f32| a + (b - a) * t;
        Self {
            r: mix(self.r, other.r),
            g: mix(self.g, other.g),
            b: mix(self.b, other.b),
            a: mix(self.a, other.a),
        }
    }

    pub fn to_array(self) -> [f32; 4] {
        [self.r, self.g, self.b, self.a]
    }

    pub fn to_wgpu(self) -> wgpu::Color {
        wgpu::Color {
            r: f64::from(self.r),
            g: f64::from(self.g),
            b: f64::from(self.b),
            a: f64::from(self.a),
        }
    }
}

fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.040_45 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// The app's colours. Amber is the single accent: it stands for heat and pressure.
pub mod palette {
    use super::Color;

    pub fn background() -> Color {
        Color::hex(0x07_090C)
    }
    pub fn panel() -> Color {
        Color::hex(0x12_161C)
    }
    pub fn panel_raised() -> Color {
        Color::hex(0x1B_2129)
    }
    pub fn line() -> Color {
        Color::hex(0x2A_323C)
    }
    pub fn text() -> Color {
        Color::hex(0xE8_ECF1)
    }
    pub fn text_dim() -> Color {
        Color::hex(0x8A_94A1)
    }
    pub fn accent() -> Color {
        Color::hex(0xFF_8A1F)
    }
    pub fn accent_hot() -> Color {
        Color::hex(0xFF_C56B)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_converts_to_linear() {
        let white = Color::hex(0xFF_FFFF);
        assert!((white.r - 1.0).abs() < 1e-6);
        let black = Color::hex(0);
        assert!(black.g.abs() < 1e-6);
        // Mid-grey in sRGB is about 21% in linear light.
        let grey = Color::hex(0x80_8080);
        assert!((grey.b - 0.2158).abs() < 1e-3);
    }
}
