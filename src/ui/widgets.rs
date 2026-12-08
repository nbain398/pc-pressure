//! Pieces shared by several screens: the backdrop, tiles, icons, progress bars and hints.

use std::f32::consts::{PI, TAU};

use super::painter::{DESIGN_HEIGHT, DESIGN_WIDTH};
use super::{Align, Painter, Rect, TextStyle, Vec2, Weight, hash01};
use crate::color::{Color, palette};

/// The slowly drifting dust and warm floor glow behind every menu screen.
pub fn backdrop(p: &mut Painter, time: f32, intensity: f32) {
    let screen = p.screen();
    let accent = palette::accent();
    p.glow(
        Rect::centered(
            Vec2::new(DESIGN_WIDTH / 2.0, DESIGN_HEIGHT + 120.0),
            900.0,
            160.0,
        ),
        accent.alpha(0.10 * intensity),
        80.0,
        420.0,
    );
    for i in 0..70 {
        let speed = 6.0 + hash01(i * 3 + 1) * 14.0;
        let drift = (time * 0.2 + hash01(i * 3 + 2) * TAU).sin() * 18.0;
        let x = screen.x + hash01(i * 3) * screen.w + drift;
        let y = screen.y + (hash01(i * 7 + 5) * screen.h - time * speed).rem_euclid(screen.h);
        let size = 0.8 + hash01(i * 5 + 3) * 1.6;
        let twinkle = 0.5 + 0.5 * (time * (0.6 + hash01(i) * 0.8) + hash01(i * 11) * TAU).sin();
        p.glow_circle(
            Vec2::new(x, y),
            size,
            accent
                .lerp(palette::text(), 0.6)
                .alpha(0.25 * twinkle * intensity),
            size * 2.0,
        );
    }
}

/// The small brand mark and screen title in the top-left corner.
pub fn header(p: &mut Painter, title: &str) {
    p.text(
        "PC PRESSURE",
        Vec2::new(64.0, 44.0),
        TextStyle::new(13.0, Weight::Bold, palette::accent()).tracking(4.0),
    );
    p.text(
        title,
        Vec2::new(64.0, 64.0),
        TextStyle::new(34.0, Weight::SemiBold, palette::text()),
    );
}

/// Key hints along the bottom of the screen, such as `[Enter] Select`.
pub fn hints(p: &mut Painter, items: &[(&str, &str)]) {
    let key_style = TextStyle::new(13.0, Weight::SemiBold, palette::text());
    let label_style = TextStyle::new(14.0, Weight::Regular, palette::text_dim());
    let mut x = 64.0;
    let y = DESIGN_HEIGHT - 56.0;
    for (key, label) in items {
        let key_width = p.measure(key, key_style) + 16.0;
        let cap = Rect::new(x, y - 3.0, key_width, 24.0);
        p.rect(cap, palette::panel_raised(), 6.0);
        p.stroke(cap, palette::line(), 6.0, 1.0);
        p.text(
            key,
            Vec2::new(cap.center().x, y + 1.0),
            key_style.align(Align::Center),
        );
        x += key_width + 8.0;
        x += p.text(label, Vec2::new(x, y), label_style) + 28.0;
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Icon {
    Gauge,
    Bars,
    Chip,
    Sliders,
    Bolt,
    Clock,
}

/// A large selectable card. `focus` runs from 0 (resting) to 1 (selected) so it can animate.
pub fn tile(p: &mut Painter, rect: Rect, focus: f32, icon: Icon, title: &str, subtitle: &str) {
    let accent = palette::accent();
    let r = rect.scale(1.0 + 0.035 * focus);
    if focus > 0.0 {
        p.glow(r, accent.alpha(0.22 * focus), 18.0, 34.0);
    }
    p.rect(
        r,
        palette::panel().lerp(palette::panel_raised(), focus),
        18.0,
    );
    p.stroke(r, palette::line().lerp(accent, focus), 18.0, 1.0 + focus);

    let icon_color = palette::text_dim().lerp(accent, focus);
    draw_icon(
        p,
        icon,
        Vec2::new(r.center().x, r.y + r.h * 0.40),
        r.w * 0.24,
        icon_color,
    );

    p.text(
        title,
        Vec2::new(r.center().x, r.y + r.h * 0.66),
        TextStyle::new(24.0, Weight::SemiBold, palette::text()).align(Align::Center),
    );
    p.text(
        subtitle,
        Vec2::new(r.center().x, r.y + r.h * 0.66 + 36.0),
        TextStyle::new(14.0, Weight::Regular, palette::text_dim()).align(Align::Center),
    );
}

/// Simple line icons built from rounded shapes, `size` wide and centred on `center`.
pub fn draw_icon(p: &mut Painter, icon: Icon, center: Vec2, size: f32, color: Color) {
    let half = size / 2.0;
    let line = (size * 0.06).max(2.0);
    match icon {
        Icon::Gauge => {
            p.ring(center, half, line, color);
            for i in 0..7 {
                let angle = PI * 0.75 + (i as f32 / 6.0) * PI * 1.5;
                let tick = Vec2::new(
                    center.x + angle.cos() * half * 0.72,
                    center.y + angle.sin() * half * 0.72,
                );
                p.circle(tick, line * 0.6, color);
            }
            // The needle points at about three quarters of full pressure.
            let angle = PI * 0.75 + PI * 1.5 * 0.75;
            for step in 0..8 {
                let d = half * 0.62 * step as f32 / 7.0;
                p.circle(
                    Vec2::new(center.x + angle.cos() * d, center.y + angle.sin() * d),
                    line * 0.7,
                    color,
                );
            }
            p.circle(center, line * 1.4, color);
        }
        Icon::Bars => {
            let bar = half * 0.38;
            for (i, height) in [0.55, 0.95, 0.75].iter().enumerate() {
                let x = center.x - half * 0.75 + i as f32 * half * 0.6;
                let h = half * 1.6 * height;
                p.rect(
                    Rect::new(x, center.y + half * 0.8 - h, bar, h),
                    color,
                    bar / 3.0,
                );
            }
            p.rect(
                Rect::new(center.x - half, center.y + half * 0.9, half * 2.0, line),
                color,
                line,
            );
        }
        Icon::Chip => {
            let body = Rect::centered(center, half * 1.3, half * 1.3);
            p.stroke(body, color, half * 0.18, line);
            p.rect(
                Rect::centered(center, half * 0.55, half * 0.55),
                color,
                half * 0.08,
            );
            for i in 0..3 {
                let offset = (i as f32 - 1.0) * half * 0.4;
                let pin = half * 0.22;
                p.rect(
                    Rect::centered(
                        Vec2::new(center.x + offset, body.y - pin / 2.0 - 2.0),
                        line,
                        pin,
                    ),
                    color,
                    1.0,
                );
                p.rect(
                    Rect::centered(
                        Vec2::new(center.x + offset, body.y + body.h + pin / 2.0 + 2.0),
                        line,
                        pin,
                    ),
                    color,
                    1.0,
                );
                p.rect(
                    Rect::centered(
                        Vec2::new(body.x - pin / 2.0 - 2.0, center.y + offset),
                        pin,
                        line,
                    ),
                    color,
                    1.0,
                );
                p.rect(
                    Rect::centered(
                        Vec2::new(body.x + body.w + pin / 2.0 + 2.0, center.y + offset),
                        pin,
                        line,
                    ),
                    color,
                    1.0,
                );
            }
        }
        Icon::Sliders => {
            for (i, knob) in [0.3, 0.75, 0.5].iter().enumerate() {
                let y = center.y + (i as f32 - 1.0) * half * 0.6;
                p.rect(
                    Rect::new(center.x - half, y - line / 2.0, half * 2.0, line),
                    color,
                    line,
                );
                p.circle(
                    Vec2::new(center.x - half + half * 2.0 * knob, y),
                    line * 2.2,
                    color,
                );
            }
        }
        Icon::Bolt => {
            // A zig-zag of dots reads as a quick spark at icon sizes.
            let points = [(0.25, -0.9), (-0.25, 0.05), (0.25, 0.05), (-0.25, 0.9)];
            for pair in points.windows(2) {
                let (from, to) = (pair[0], pair[1]);
                for step in 0..=8 {
                    let along = step as f32 / 8.0;
                    let x = center.x + (from.0 + (to.0 - from.0) * along) * half;
                    let y = center.y + (from.1 + (to.1 - from.1) * along) * half;
                    p.circle(Vec2::new(x, y), line * 0.75, color);
                }
            }
        }
        Icon::Clock => {
            p.ring(center, half * 0.9, line, color);
            p.rect(
                Rect::new(
                    center.x - line / 2.0,
                    center.y - half * 0.6,
                    line,
                    half * 0.6,
                ),
                color,
                line,
            );
            p.rect(
                Rect::new(
                    center.x - line / 2.0,
                    center.y - line / 2.0,
                    half * 0.45,
                    line,
                ),
                color,
                line,
            );
            p.circle(center, line, color);
        }
    }
}

/// A horizontal bar showing how far along something is, with a glowing leading edge.
pub fn progress_bar(p: &mut Painter, rect: Rect, value: f32) {
    let value = value.clamp(0.0, 1.0);
    p.rect(rect, palette::panel_raised(), rect.h / 2.0);
    if value > 0.0 {
        let filled = Rect::new(rect.x, rect.y, (rect.w * value).max(rect.h), rect.h);
        p.glow(filled, palette::accent().alpha(0.35), rect.h / 2.0, 14.0);
        p.rect(filled, palette::accent(), rect.h / 2.0);
        p.glow_circle(
            Vec2::new(filled.x + filled.w - rect.h / 2.0, filled.center().y),
            rect.h / 2.0,
            palette::accent_hot().alpha(0.8),
            rect.h * 2.0,
        );
    }
}

/// A pill-shaped button.
pub fn button(p: &mut Painter, rect: Rect, focus: f32, label: &str) {
    let accent = palette::accent();
    let radius = rect.h / 2.0;
    if focus > 0.0 {
        p.glow(rect, accent.alpha(0.25 * focus), radius, 18.0);
    }
    p.rect(
        rect,
        palette::panel().lerp(accent.alpha(0.22), focus),
        radius,
    );
    p.stroke(
        rect,
        palette::line().lerp(accent, focus),
        radius,
        1.0 + focus,
    );
    p.text(
        label,
        Vec2::new(rect.center().x, rect.center().y - 10.0),
        TextStyle::new(17.0, Weight::SemiBold, palette::text()).align(Align::Center),
    );
}

/// An on/off switch.
pub fn switch(p: &mut Painter, rect: Rect, on: f32) {
    let radius = rect.h / 2.0;
    p.rect(
        rect,
        palette::panel_raised().lerp(palette::accent(), on),
        radius,
    );
    p.stroke(rect, palette::line(), radius, 1.0);
    let knob_x = rect.x + radius + (rect.w - rect.h) * on;
    p.circle(
        Vec2::new(knob_x, rect.center().y),
        radius - 4.0,
        palette::text(),
    );
}

/// The glowing core from the intro: layered light that pulses with `time`.
pub fn core(p: &mut Painter, center: Vec2, radius: f32, intensity: f32, time: f32) {
    if radius <= 0.0 || intensity <= 0.0 {
        return;
    }
    let pulse = 1.0 + 0.06 * (time * 3.0).sin();
    let r = radius * pulse;
    let accent = palette::accent();
    p.glow_circle(center, r * 1.6, accent.alpha(0.18 * intensity), r * 4.0);
    p.glow_circle(center, r, accent.alpha(0.55 * intensity), r * 1.4);
    p.glow_circle(
        center,
        r * 0.62,
        palette::accent_hot().alpha(0.9 * intensity),
        r * 0.6,
    );
    p.glow_circle(
        center,
        r * 0.3,
        Color::hex(0xFF_F4E0).alpha(intensity),
        r * 0.35,
    );
}

/// Formats a whole number with thousands separators, such as `12,345`.
pub fn thousands(value: u64) -> String {
    let digits = value.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::thousands;

    #[test]
    fn formats_thousands() {
        assert_eq!(thousands(0), "0");
        assert_eq!(thousands(999), "999");
        assert_eq!(thousands(1000), "1,000");
        assert_eq!(thousands(8_412_345), "8,412,345");
    }
}
