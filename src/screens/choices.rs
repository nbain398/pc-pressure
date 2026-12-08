//! Focus and selection for a grid of on-screen items, shared by every menu.

use crate::input::{Action, Input};
use crate::ui::Rect;

pub struct Choices {
    rects: Vec<Rect>,
    columns: usize,
    focus: usize,
    /// How focused each item looks right now, easing towards 0 or 1.
    glow: Vec<f32>,
}

impl Choices {
    pub fn new(rects: Vec<Rect>, columns: usize, focus: usize) -> Self {
        let glow = (0..rects.len())
            .map(|i| if i == focus { 1.0 } else { 0.0 })
            .collect();
        Self {
            rects,
            columns: columns.max(1),
            focus,
            glow,
        }
    }

    #[cfg(test)]
    pub fn focus(&self) -> usize {
        self.focus
    }

    pub fn rect(&self, index: usize) -> Rect {
        self.rects[index]
    }

    pub fn glow(&self, index: usize) -> f32 {
        self.glow[index]
    }

    pub fn update(&mut self, dt: f32) {
        // Frame-rate independent easing: covers most of the distance in about 0.15 s.
        let blend = 1.0 - (-dt * 18.0).exp();
        for (i, glow) in self.glow.iter_mut().enumerate() {
            let target = if i == self.focus { 1.0 } else { 0.0 };
            *glow += (target - *glow) * blend;
        }
    }

    /// Moves focus or picks an item. Returns the picked item's index.
    pub fn input(&mut self, input: Input) -> Option<usize> {
        let count = self.rects.len();
        match input {
            Input::Action(Action::Select) => return Some(self.focus),
            Input::Action(Action::Left) if !self.focus.is_multiple_of(self.columns) => {
                self.focus -= 1;
            }
            Input::Action(Action::Right)
                if self.focus % self.columns < self.columns - 1 && self.focus + 1 < count =>
            {
                self.focus += 1;
            }
            Input::Action(Action::Up) if self.focus >= self.columns => self.focus -= self.columns,
            Input::Action(Action::Down) if self.focus + self.columns < count => {
                self.focus += self.columns;
            }
            Input::PointerMoved(at) => {
                if let Some(hit) = self.rects.iter().position(|r| r.contains(at)) {
                    self.focus = hit;
                }
            }
            Input::PointerClicked(at) => {
                if let Some(hit) = self.rects.iter().position(|r| r.contains(at)) {
                    self.focus = hit;
                    return Some(hit);
                }
            }
            Input::Action(_) => {}
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::Vec2;

    fn grid() -> Choices {
        let rects = (0..4)
            .map(|i| Rect::new((i % 2) as f32 * 100.0, (i / 2) as f32 * 100.0, 90.0, 90.0))
            .collect();
        Choices::new(rects, 2, 0)
    }

    #[test]
    fn arrows_move_within_the_grid() {
        let mut c = grid();
        c.input(Input::Action(Action::Left));
        assert_eq!(c.focus(), 0);
        c.input(Input::Action(Action::Right));
        assert_eq!(c.focus(), 1);
        c.input(Input::Action(Action::Right));
        assert_eq!(c.focus(), 1);
        c.input(Input::Action(Action::Down));
        assert_eq!(c.focus(), 3);
        c.input(Input::Action(Action::Down));
        assert_eq!(c.focus(), 3);
    }

    #[test]
    fn select_and_click_pick_items() {
        let mut c = grid();
        assert_eq!(c.input(Input::Action(Action::Select)), Some(0));
        assert_eq!(
            c.input(Input::PointerClicked(Vec2::new(150.0, 150.0))),
            Some(3)
        );
        assert_eq!(c.input(Input::PointerClicked(Vec2::new(95.0, 95.0))), None);
    }
}
