//! Shows the scores from the latest run.

use super::choices::Choices;
use super::{Context, Nav};
use crate::bench::{RunResult, gpu};
use crate::color::palette;
use crate::input::{Action, Input};
use crate::ui::painter::DESIGN_WIDTH;
use crate::ui::widgets;
use crate::ui::{Align, Painter, Rect, TextStyle, Vec2, Weight, ease_out, progress};

const CARD_W: f32 = 360.0;
const CARD_H: f32 = 250.0;
const CARD_GAP: f32 = 28.0;
const CARD_TOP: f32 = 150.0;

pub struct Results {
    buttons: Choices,
    opened: Option<f32>,
}

impl Results {
    pub fn new() -> Self {
        let buttons = vec![
            Rect::new(436.0, 470.0, 190.0, 50.0),
            Rect::new(654.0, 470.0, 190.0, 50.0),
        ];
        Self {
            buttons: Choices::new(buttons, 2, 1),
            opened: None,
        }
    }

    pub fn update(&mut self, dt: f32) -> Nav {
        self.buttons.update(dt);
        Nav::Stay
    }

    pub fn input(&mut self, input: Input) -> Nav {
        if input == Input::Action(Action::Back) {
            return Nav::Menu;
        }
        match self.buttons.input(input) {
            Some(0) => Nav::Setup,
            Some(1) => Nav::Menu,
            _ => Nav::Stay,
        }
    }

    pub fn draw(&mut self, p: &mut Painter, cx: &Context) {
        let opened = *self.opened.get_or_insert(cx.time);
        let age = cx.time - opened;
        widgets::backdrop(p, cx.time, 1.0);
        widgets::header(p, "Results");

        match &cx.last_result {
            Some(result) => draw_cards(p, result, age),
            None => {
                p.text(
                    "No runs yet. Run the benchmark to see your PC's scores here.",
                    Vec2::new(DESIGN_WIDTH / 2.0, 260.0),
                    TextStyle::new(18.0, Weight::Regular, palette::text_dim()).align(Align::Center),
                );
            }
        }

        for (i, label) in ["Run again", "Main menu"].into_iter().enumerate() {
            widgets::button(p, self.buttons.rect(i), self.buttons.glow(i), label);
        }
        p.text(
            "PSI = Performance Strength Index. Higher means a stronger PC.",
            Vec2::new(DESIGN_WIDTH / 2.0, 548.0),
            TextStyle::new(14.0, Weight::Regular, palette::text_dim()).align(Align::Center),
        );
        widgets::hints(
            p,
            &[("Arrows", "Move"), ("Enter", "Select"), ("Esc", "Back")],
        );
    }
}

fn draw_cards(p: &mut Painter, result: &RunResult, age: f32) {
    let left = (DESIGN_WIDTH - (CARD_W * 3.0 + CARD_GAP * 2.0)) / 2.0;
    let multi = result.cpu_multi.map_or_else(
        || {
            (
                "—".to_string(),
                "Needs the download version".to_string(),
                String::new(),
            )
        },
        |multi| {
            (
                widgets::thousands(multi.psi()),
                format!(
                    "{} units/s",
                    widgets::thousands(multi.units_per_second.round() as u64)
                ),
                format!("{} threads", multi.threads),
            )
        },
    );
    let cards = [
        (
            "GPU",
            widgets::thousands(result.gpu.psi()),
            format!("Average {:.1} fps", result.gpu.average_fps),
            format!("1% low {:.1} fps", result.gpu.low_1pct_fps),
        ),
        (
            "CPU · SINGLE-CORE",
            widgets::thousands(result.cpu_single.psi()),
            format!(
                "{} units/s",
                widgets::thousands(result.cpu_single.units_per_second.round() as u64)
            ),
            "1 thread".to_string(),
        ),
        ("CPU · MULTI-CORE", multi.0, multi.1, multi.2),
    ];
    p.text(
        &format!(
            "{} run · {} GPU frames measured at {}×{}",
            result.length.label(),
            widgets::thousands(result.gpu.frames as u64),
            gpu::WIDTH,
            gpu::HEIGHT
        ),
        Vec2::new(DESIGN_WIDTH / 2.0, CARD_TOP - 36.0),
        TextStyle::new(15.0, Weight::Regular, palette::text_dim()).align(Align::Center),
    );

    for (i, (label, score, detail, detail2)) in cards.iter().enumerate() {
        let appear = ease_out(progress(age, i as f32 * 0.12, 0.5 + i as f32 * 0.12));
        let rect = Rect::new(
            left + i as f32 * (CARD_W + CARD_GAP),
            CARD_TOP + (1.0 - appear) * 30.0,
            CARD_W,
            CARD_H,
        );
        p.rect(rect, palette::panel().alpha(appear), 18.0);
        p.stroke(rect, palette::line().alpha(appear), 18.0, 1.0);
        let x = rect.center().x;
        p.text(
            label,
            Vec2::new(x, rect.y + 30.0),
            TextStyle::new(13.0, Weight::Bold, palette::accent().alpha(appear))
                .align(Align::Center)
                .tracking(3.0),
        );
        p.text(
            score,
            Vec2::new(x, rect.y + 64.0),
            TextStyle::new(64.0, Weight::Bold, palette::text().alpha(appear)).align(Align::Center),
        );
        p.text(
            "PSI",
            Vec2::new(x, rect.y + 142.0),
            TextStyle::new(14.0, Weight::SemiBold, palette::text_dim().alpha(appear))
                .align(Align::Center)
                .tracking(4.0),
        );
        let detail_style = TextStyle::new(15.0, Weight::Regular, palette::text_dim().alpha(appear))
            .align(Align::Center);
        p.text(detail, Vec2::new(x, rect.y + 182.0), detail_style);
        p.text(detail2, Vec2::new(x, rect.y + 204.0), detail_style);
    }
}
