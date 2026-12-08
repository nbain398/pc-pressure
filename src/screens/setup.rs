//! Picks how long the benchmark runs before it starts.

use super::choices::Choices;
use super::{Context, Nav};
use crate::bench::Length;
use crate::color::palette;
use crate::input::{Action, Input};
use crate::ui::widgets::{self, Icon};
use crate::ui::{Align, Painter, Rect, TextStyle, Vec2, Weight};

const OPTIONS: [Length; 2] = [Length::Quick, Length::Full];

pub struct Setup {
    choices: Choices,
}

impl Setup {
    pub fn new() -> Self {
        let rects = vec![
            Rect::new(240.0, 170.0, 380.0, 280.0),
            Rect::new(660.0, 170.0, 380.0, 280.0),
        ];
        Self {
            choices: Choices::new(rects, 2, 0),
        }
    }

    pub fn update(&mut self, dt: f32) -> Nav {
        self.choices.update(dt);
        Nav::Stay
    }

    pub fn input(&mut self, input: Input) -> Nav {
        if input == Input::Action(Action::Back) {
            return Nav::Menu;
        }
        self.choices
            .input(input)
            .map_or(Nav::Stay, |i| Nav::Run(OPTIONS[i]))
    }

    pub fn draw(&mut self, p: &mut Painter, cx: &Context) {
        widgets::backdrop(p, cx.time, 1.0);
        widgets::header(p, "Run benchmark");

        for (i, length) in OPTIONS.into_iter().enumerate() {
            let (icon, note) = match length {
                Length::Quick => (Icon::Bolt, "A fast check"),
                Length::Full => (Icon::Clock, "Steadiest, most accurate score"),
            };
            let subtitle = format!("About {} min · {note}", length.minutes());
            widgets::tile(
                p,
                self.choices.rect(i),
                self.choices.glow(i),
                icon,
                length.label(),
                &subtitle,
            );
        }

        let note = TextStyle::new(15.0, Weight::Regular, palette::text_dim()).align(Align::Center);
        p.text(
            "Close games and other heavy apps first for the steadiest results.",
            Vec2::new(640.0, 494.0),
            note,
        );
        p.text(
            "You can stop a test at any time with Esc.",
            Vec2::new(640.0, 518.0),
            note,
        );
        widgets::hints(
            p,
            &[("Arrows", "Move"), ("Enter", "Start"), ("Esc", "Back")],
        );
    }
}
