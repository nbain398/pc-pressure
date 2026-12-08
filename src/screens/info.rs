//! Lists the PC's hardware and drivers.

use super::{Context, Nav};
use crate::color::palette;
use crate::input::{Action, Input};
use crate::ui::painter::DESIGN_WIDTH;
use crate::ui::widgets;
use crate::ui::{Painter, Rect, TextStyle, Vec2, Weight};

const ROW_H: f32 = 52.0;

pub struct Info;

impl Info {
    pub fn input(&mut self, input: Input) -> Nav {
        match input {
            Input::Action(Action::Back | Action::Select) | Input::PointerClicked(_) => Nav::Menu,
            _ => Nav::Stay,
        }
    }

    pub fn draw(&mut self, p: &mut Painter, cx: &Context) {
        widgets::backdrop(p, cx.time, 0.8);
        widgets::header(p, "System info");

        let rows = cx.info.rows();
        let panel = Rect::new(
            64.0,
            140.0,
            DESIGN_WIDTH - 128.0,
            ROW_H * rows.len() as f32 + 24.0,
        );
        p.rect(panel, palette::panel(), 18.0);
        p.stroke(panel, palette::line(), 18.0, 1.0);

        let label_style = TextStyle::new(16.0, Weight::Regular, palette::text_dim());
        let value_style = TextStyle::new(18.0, Weight::SemiBold, palette::text());
        for (i, (label, value)) in rows.iter().enumerate() {
            let y = panel.y + 12.0 + i as f32 * ROW_H;
            if i > 0 {
                p.rect(
                    Rect::new(panel.x + 28.0, y, panel.w - 56.0, 1.0),
                    palette::line(),
                    0.0,
                );
            }
            p.text(label, Vec2::new(panel.x + 32.0, y + 16.0), label_style);
            p.text(value, Vec2::new(panel.x + 300.0, y + 14.0), value_style);
        }
        widgets::hints(p, &[("Esc", "Back")]);
    }
}
