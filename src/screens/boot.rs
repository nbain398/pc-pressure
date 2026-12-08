//! The startup animation: sparks gather into a core, pressure builds until it bursts,
//! and the logo forms. Any key or click skips it.

use std::f32::consts::TAU;

use super::{Context, Nav};
use crate::color::{Color, palette};
use crate::input::Input;
use crate::ui::painter::{DESIGN_HEIGHT, DESIGN_WIDTH};
use crate::ui::{
    Align, Painter, Rect, TextStyle, Vec2, Weight, ease_in_out, ease_out, hash01, progress, widgets,
};

const SPARKS: u32 = 240;
/// When the core bursts, in seconds from the start.
const BURST: f32 = 3.2;
pub const DURATION: f32 = 5.0;

pub struct Boot {
    started: f32,
}

impl Boot {
    pub fn new(cx: &Context) -> Self {
        Self { started: cx.time }
    }

    pub fn update(&mut self, cx: &Context) -> Nav {
        if cx.time - self.started >= DURATION {
            Nav::Menu
        } else {
            Nav::Stay
        }
    }

    pub fn input(&mut self, input: Input) -> Nav {
        match input {
            Input::Action(_) | Input::PointerClicked(_) => Nav::Menu,
            Input::PointerMoved(_) => Nav::Stay,
        }
    }

    pub fn draw(&mut self, p: &mut Painter, cx: &Context) {
        draw_at(p, cx.time - self.started);
    }
}

/// Draws the intro as it looks `t` seconds in.
pub fn draw_at(p: &mut Painter, t: f32) {
    let center = Vec2::new(DESIGN_WIDTH / 2.0, DESIGN_HEIGHT / 2.0 - 20.0);
    let accent = palette::accent();
    let fade_out = 1.0 - progress(t, DURATION - 0.4, DURATION);

    // Sparks spiral inward with short trails.
    for i in 0..SPARKS {
        let delay = hash01(i * 4) * 0.7;
        let start_radius = 220.0 + hash01(i * 4 + 1) * 520.0;
        let start_angle = hash01(i * 4 + 2) * TAU;
        let spin = (1.2 + hash01(i * 4 + 3) * 1.6) * if i % 2 == 0 { 1.0 } else { -1.0 };
        let appear = progress(t, delay, delay + 0.5);
        let absorbed = 1.0 - progress(t, 2.6 + delay * 0.4, 3.0 + delay * 0.4);
        let alpha = appear * absorbed;
        if alpha <= 0.0 {
            continue;
        }
        let color = accent.lerp(palette::accent_hot(), hash01(i * 9));
        for trail in 0..3 {
            let lag = trail as f32 * 0.035;
            let gather = ease_in_out(progress(t - lag, 0.2 + delay, 2.9 + delay * 0.4));
            let radius = start_radius * (1.0 - gather) + 8.0 * gather;
            let angle = start_angle + spin * gather * 2.2;
            let at = Vec2::new(
                center.x + angle.cos() * radius,
                center.y + angle.sin() * radius * 0.82,
            );
            let size = (1.6 + hash01(i * 13) * 1.4) * (1.0 - trail as f32 * 0.25);
            let trail_alpha = alpha * (1.0 - trail as f32 * 0.35);
            p.glow_circle(at, size, color.alpha(0.9 * trail_alpha), size * 3.0);
        }
    }

    // The core grows as sparks arrive, then shakes as pressure builds.
    let build = progress(t, 2.0, BURST);
    let shake = (t * t * 9.0).sin() * 4.0 * build * build;
    let grow = ease_out(progress(t, 0.9, 3.0));
    let collapse = 1.0 - ease_out(progress(t, BURST, BURST + 0.5));
    let core_radius = (6.0 + 30.0 * grow + 8.0 * build) * collapse;
    widgets::core(
        p,
        Vec2::new(center.x + shake, center.y),
        core_radius,
        progress(t, 0.5, 1.4),
        t * 2.0,
    );

    // The burst: a flash and a shock ring racing outward.
    let flash = 1.0 - ease_out(progress(t, BURST, BURST + 0.7));
    if t >= BURST && flash > 0.0 {
        // A bright bloom from the core, over a faint wash across the whole screen.
        p.glow(p.screen(), accent.alpha(0.08 * flash), 0.0, 1.0);
        p.glow_circle(
            center,
            30.0,
            palette::accent_hot().alpha(0.9 * flash),
            700.0 * flash,
        );
        let ring = ease_out(progress(t, BURST, BURST + 1.0));
        let ring_radius = 30.0 + 760.0 * ring;
        p.ring(
            center,
            ring_radius,
            3.0 + 6.0 * (1.0 - ring),
            palette::accent_hot().alpha(1.0 - ring),
        );
        p.glow_circle(
            center,
            18.0,
            Color::hex(0xFF_F4E0).alpha(flash),
            120.0 * flash,
        );
    }

    // The logo settles in as the letters close up.
    let logo = ease_out(progress(t, BURST + 0.1, BURST + 0.9)) * fade_out;
    if logo > 0.0 {
        let tracking = 4.0 + 26.0 * (1.0 - logo);
        p.glow(
            Rect::centered(center, 420.0 * logo, 10.0),
            accent.alpha(0.07 * logo),
            5.0,
            90.0,
        );
        p.text(
            "PC PRESSURE",
            Vec2::new(center.x, center.y - 44.0),
            TextStyle::new(74.0, Weight::Bold, palette::text().alpha(logo))
                .align(Align::Center)
                .tracking(tracking),
        );
        let line = ease_out(progress(t, BURST + 0.5, BURST + 1.1));
        p.rect(
            Rect::centered(Vec2::new(center.x, center.y + 50.0), 260.0 * line, 3.0),
            accent.alpha(fade_out),
            2.0,
        );
        let tagline = progress(t, BURST + 0.8, BURST + 1.3) * fade_out;
        p.text(
            "PERFORMANCE STRENGTH INDEX",
            Vec2::new(center.x, center.y + 66.0),
            TextStyle::new(15.0, Weight::SemiBold, palette::text_dim().alpha(tagline))
                .align(Align::Center)
                .tracking(6.0),
        );
    }
}
