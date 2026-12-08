//! The app's screens and how they hand over to each other.

pub mod boot;
mod choices;
mod info;
mod menu;
mod results;
mod run;
mod settings;
mod setup;

pub use boot::Boot;
pub use info::Info;
pub use menu::Menu;
pub use results::Results;
pub use run::Run;
pub use settings::SettingsScreen;
pub use setup::Setup;

use crate::bench::{Length, RunResult};
use crate::input::Input;
use crate::settings::Settings;
use crate::system_info::SystemInfo;
use crate::ui::Painter;

/// State shared by all screens.
pub struct Context {
    /// Seconds since the app started; drives every animation.
    pub time: f32,
    pub info: SystemInfo,
    pub settings: Settings,
    pub last_result: Option<RunResult>,
}

/// Where to go next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nav {
    Stay,
    Menu,
    Setup,
    Run(Length),
    Results,
    Info,
    Settings,
}

pub enum Screen {
    Boot(Boot),
    Menu(Menu),
    Setup(Setup),
    Run(Box<Run>),
    Results(Results),
    Info(Info),
    Settings(SettingsScreen),
}

impl Screen {
    pub fn update(
        &mut self,
        cx: &mut Context,
        dt: f32,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) -> Nav {
        match self {
            Self::Boot(s) => s.update(cx),
            Self::Menu(s) => s.update(dt),
            Self::Setup(s) => s.update(dt),
            Self::Run(s) => s.update(cx, device, queue),
            Self::Results(s) => s.update(dt),
            Self::Settings(s) => s.update(dt),
            Self::Info(_) => Nav::Stay,
        }
    }

    pub fn input(&mut self, cx: &mut Context, input: Input) -> Nav {
        match self {
            Self::Boot(s) => s.input(input),
            Self::Menu(s) => s.input(input),
            Self::Setup(s) => s.input(input),
            Self::Run(s) => s.input(input),
            Self::Results(s) => s.input(input),
            Self::Info(s) => s.input(input),
            Self::Settings(s) => s.input(cx, input),
        }
    }

    pub fn draw(&mut self, p: &mut Painter, cx: &Context) {
        match self {
            Self::Boot(s) => s.draw(p, cx),
            Self::Menu(s) => s.draw(p, cx),
            Self::Setup(s) => s.draw(p, cx),
            Self::Run(s) => s.draw(p, cx),
            Self::Results(s) => s.draw(p, cx),
            Self::Info(s) => s.draw(p, cx),
            Self::Settings(s) => s.draw(p, cx),
        }
    }

    /// The GPU test, while it is running, so the window can show its frames.
    pub fn gpu_test(&self) -> Option<&crate::bench::gpu::GpuTest> {
        match self {
            Self::Run(run) => run.gpu_test(),
            _ => None,
        }
    }
}
