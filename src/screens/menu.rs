//! The main menu: four large tiles.

use super::choices::Choices;
use super::{Context, Nav};
use crate::bench::Length;
use crate::color::palette;
use crate::input::Input;
use crate::ui::painter::DESIGN_HEIGHT;
use crate::ui::widgets::{self, Icon};
use crate::ui::{Align, Painter, Rect, TextStyle, Vec2, Weight, ease_out, progress};

const TILE_W: f32 = 250.0;
const TILE_H: f32 = 310.0;
const GAP: f32 = 28.0;
const TOP: f32 = 170.0;

pub struct Menu {
    choices: Choices,
    opened: Option<f32>,
}

impl Menu {
    pub fn new(focus: usize) -> Self {
        let left = (crate::ui::painter::DESIGN_WIDTH - (TILE_W * 4.0 + GAP * 3.0)) / 2.0;
        let rects = (0..4)
            .map(|i| Rect::new(left + i as f32 * (TILE_W + GAP), TOP, TILE_W, TILE_H))
            .collect();
        Self {
            choices: Choices::new(rects, 4, focus),
            opened: None,
        }
    }

    pub fn update(&mut self, dt: f32) -> Nav {
        self.choices.update(dt);
        Nav::Stay
    }

    pub fn input(&mut self, input: Input) -> Nav {
        match self.choices.input(input) {
            Some(0) => Nav::Setup,
            Some(1) => Nav::Results,
            Some(2) => Nav::Info,
            Some(3) => Nav::Settings,
            _ => Nav::Stay,
        }
    }

    pub fn draw(&mut self, p: &mut Painter, cx: &Context) {
        let opened = *self.opened.get_or_insert(cx.time);
        let age = cx.time - opened;
        widgets::backdrop(p, cx.time, 1.0);
        widgets::header(p, "Main menu");

        let results_line = cx.last_result.map_or_else(
            || "No runs yet".to_string(),
            |r| format!("Last GPU score {} PSI", widgets::thousands(r.gpu.psi())),
        );
        let run_line = format!("GPU + CPU, about {} min", Length::Quick.minutes());
        let tiles = [
            (Icon::Gauge, "Run Benchmark", run_line.as_str()),
            (Icon::Bars, "Results", results_line.as_str()),
            (Icon::Chip, "System Info", "Hardware and drivers"),
            (Icon::Sliders, "Settings", "Intro and preferences"),
        ];
        for (i, (icon, title, subtitle)) in tiles.into_iter().enumerate() {
            // Tiles rise into place one after another when the menu opens.
            let appear = ease_out(progress(age, i as f32 * 0.06, 0.45 + i as f32 * 0.06));
            if appear <= 0.0 {
                continue;
            }
            let mut rect = self.choices.rect(i);
            rect.y += (1.0 - appear) * 40.0;
            widgets::tile(
                p,
                rect,
                self.choices.glow(i) * appear,
                icon,
                title,
                subtitle,
            );
        }

        widgets::hints(p, &[("Arrows", "Move"), ("Enter", "Select")]);
        p.text(
            concat!("v", env!("CARGO_PKG_VERSION"), " · early build"),
            Vec2::new(1216.0, DESIGN_HEIGHT - 56.0),
            TextStyle::new(13.0, Weight::Regular, palette::text_dim()).align(Align::Right),
        );
    }
}
