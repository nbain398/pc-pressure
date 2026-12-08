//! Turns keyboard, mouse and controller input into a few simple actions.

use gilrs::{Axis, Button, EventType, Gilrs};
use winit::event::{ElementState, KeyEvent};
use winit::keyboard::{Key, NamedKey};

use crate::ui::Vec2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Up,
    Down,
    Left,
    Right,
    Select,
    Back,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Input {
    Action(Action),
    /// Pointer position in design units.
    PointerMoved(Vec2),
    PointerClicked(Vec2),
}

pub fn from_key(event: &KeyEvent) -> Option<Action> {
    if event.state != ElementState::Pressed {
        return None;
    }
    match &event.logical_key {
        Key::Named(NamedKey::ArrowUp) => Some(Action::Up),
        Key::Named(NamedKey::ArrowDown) => Some(Action::Down),
        Key::Named(NamedKey::ArrowLeft) => Some(Action::Left),
        Key::Named(NamedKey::ArrowRight) => Some(Action::Right),
        Key::Named(NamedKey::Enter | NamedKey::Space) => Some(Action::Select),
        Key::Named(NamedKey::Escape | NamedKey::Backspace) => Some(Action::Back),
        Key::Character(c) => match c.to_lowercase().as_str() {
            "w" => Some(Action::Up),
            "s" => Some(Action::Down),
            "a" => Some(Action::Left),
            "d" => Some(Action::Right),
            _ => None,
        },
        _ => None,
    }
}

/// Reads game controllers. Missing controller support never stops the app.
pub struct Controllers {
    gilrs: Option<Gilrs>,
    /// Direction the left stick is currently pushed, so one push gives one move.
    stick: Option<Action>,
}

impl Controllers {
    pub fn new() -> Self {
        let gilrs = match Gilrs::new() {
            Ok(gilrs) => Some(gilrs),
            Err(e) => {
                log::warn!("Controller support unavailable: {e}");
                None
            }
        };
        Self { gilrs, stick: None }
    }

    /// Returns the actions from controller events since the last call.
    pub fn poll(&mut self) -> Vec<Action> {
        let mut actions = Vec::new();
        let Some(gilrs) = self.gilrs.as_mut() else {
            return actions;
        };
        while let Some(event) = gilrs.next_event() {
            match event.event {
                EventType::ButtonPressed(button, _) => {
                    if let Some(action) = button_action(button) {
                        actions.push(action);
                    }
                }
                EventType::AxisChanged(axis, value, _) => match stick_direction(axis, value) {
                    StickDirection::Pushed(action) if self.stick != Some(action) => {
                        self.stick = Some(action);
                        actions.push(action);
                    }
                    // Release only when the axis that was pushed returns to rest.
                    StickDirection::Rest(rest_axis)
                        if self.stick.is_some_and(|held| axis_of(held) == rest_axis) =>
                    {
                        self.stick = None;
                    }
                    _ => {}
                },
                _ => {}
            }
        }
        actions
    }
}

fn button_action(button: Button) -> Option<Action> {
    match button {
        Button::DPadUp => Some(Action::Up),
        Button::DPadDown => Some(Action::Down),
        Button::DPadLeft => Some(Action::Left),
        Button::DPadRight => Some(Action::Right),
        Button::South | Button::Start => Some(Action::Select),
        Button::East | Button::Select => Some(Action::Back),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StickAxis {
    Horizontal,
    Vertical,
}

enum StickDirection {
    Pushed(Action),
    Rest(StickAxis),
    Ignored,
}

const STICK_PUSH: f32 = 0.6;
const STICK_REST: f32 = 0.3;

fn stick_direction(axis: Axis, value: f32) -> StickDirection {
    let stick_axis = match axis {
        Axis::LeftStickX => StickAxis::Horizontal,
        Axis::LeftStickY => StickAxis::Vertical,
        _ => return StickDirection::Ignored,
    };
    if value.abs() < STICK_REST {
        return StickDirection::Rest(stick_axis);
    }
    if value.abs() < STICK_PUSH {
        return StickDirection::Ignored;
    }
    StickDirection::Pushed(match (stick_axis, value > 0.0) {
        (StickAxis::Horizontal, true) => Action::Right,
        (StickAxis::Horizontal, false) => Action::Left,
        (StickAxis::Vertical, true) => Action::Up,
        (StickAxis::Vertical, false) => Action::Down,
    })
}

fn axis_of(action: Action) -> StickAxis {
    match action {
        Action::Left | Action::Right => StickAxis::Horizontal,
        _ => StickAxis::Vertical,
    }
}
