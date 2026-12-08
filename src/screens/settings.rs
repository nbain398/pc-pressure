//! Preferences. Changes save straight away.

use super::choices::Choices;
use super::{Context, Nav};
use crate::color::palette;
use crate::input::{Action, Input};
use crate::ui::painter::DESIGN_WIDTH;
use crate::ui::widgets;
use crate::ui::{Painter, Rect, TextStyle, Vec2, Weight};

pub struct SettingsScreen {
    choices: Choices,
    /// The switch's position, easing between off (0) and on (1).
    switch: Option<f32>,
}

impl SettingsScreen {
    pub fn new() -> Self {
        Self {
            choices: Choices::new(
                vec![Rect::new(64.0, 140.0, DESIGN_WIDTH - 128.0, 96.0)],
                1,
                0,
            ),
            switch: None,
        }
    }

    pub fn update(&mut self, dt: f32) -> Nav {
        self.choices.update(dt);
        Nav::Stay
    }

    pub fn input(&mut self, cx: &mut Context, input: Input) -> Nav {
        if input == Input::Action(Action::Back) {
            return Nav::Menu;
        }
        if self.choices.input(input) == Some(0) {
            cx.settings.skip_intro = !cx.settings.skip_intro;
            cx.settings.save();
        }
        Nav::Stay
    }

    pub fn draw(&mut self, p: &mut Painter, cx: &Context) {
        widgets::backdrop(p, cx.time, 0.8);
        widgets::header(p, "Settings");

        let target = if cx.settings.skip_intro { 1.0 } else { 0.0 };
        let switch = self.switch.get_or_insert(target);
        *switch += (target - *switch) * 0.25;

        let row = self.choices.rect(0);
        let focus = self.choices.glow(0);
        p.rect(
            row,
            palette::panel().lerp(palette::panel_raised(), focus),
            18.0,
        );
        p.stroke(
            row,
            palette::line().lerp(palette::accent(), focus),
            18.0,
            1.0 + focus,
        );
        p.text(
            "Skip intro",
            Vec2::new(row.x + 32.0, row.y + 22.0),
            TextStyle::new(20.0, Weight::SemiBold, palette::text()),
        );
        p.text(
            "Go straight to the menu when the app starts.",
            Vec2::new(row.x + 32.0, row.y + 54.0),
            TextStyle::new(15.0, Weight::Regular, palette::text_dim()),
        );
        widgets::switch(
            p,
            Rect::new(row.x + row.w - 100.0, row.center().y - 16.0, 64.0, 32.0),
            *switch,
        );
        widgets::hints(p, &[("Enter", "Toggle"), ("Esc", "Back")]);
    }
}
