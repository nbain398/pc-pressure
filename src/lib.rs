//! PC Pressure: a GPU and CPU benchmark. This crate holds the code shared by the desktop
//! and web builds.

mod bench;
mod color;
mod gpu;
mod input;
mod screens;
mod settings;
mod system_info;
mod ui;

#[cfg(not(target_arch = "wasm32"))]
#[doc(hidden)]
pub mod snapshot;

use std::sync::Arc;

use web_time::Instant;
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop, EventLoopProxy, OwnedDisplayHandle};
use winit::window::{Window, WindowId};

use color::palette;
use gpu::{Gpu, InitError};
use input::{Controllers, Input};
use screens::{Context, Nav, Screen};
use ui::{Painter, Vec2};

const TITLE: &str = "PC Pressure";

/// Sent back to the event loop once the GPU is ready (or has failed).
type GpuReady = Result<Gpu, InitError>;

/// Everything that exists once the window and GPU are ready.
struct Running {
    gpu: Gpu,
    painter: Painter,
    screen: Screen,
    cx: Context,
    controllers: Controllers,
    started: Instant,
    last_frame: Instant,
    pointer: Vec2,
}

impl Running {
    fn new(gpu: Gpu) -> Self {
        let painter = Painter::new(&gpu.device, &gpu.queue, gpu.format());
        let settings = settings::Settings::load();
        let cx = Context {
            time: 0.0,
            info: system_info::SystemInfo::collect(&gpu.adapter_info),
            settings,
            last_result: None,
        };
        let screen = if settings.skip_intro {
            Screen::Menu(screens::Menu::new(0))
        } else {
            Screen::Boot(screens::Boot::new(&cx))
        };
        let now = Instant::now();
        Self {
            gpu,
            painter,
            screen,
            cx,
            controllers: Controllers::new(),
            started: now,
            last_frame: now,
            pointer: Vec2::default(),
        }
    }

    fn handle(&mut self, input: Input) {
        let nav = self.screen.input(&mut self.cx, input);
        self.go(nav);
    }

    fn go(&mut self, nav: Nav) {
        // The menu reopens with the tile you came from selected.
        let menu_focus = match self.screen {
            Screen::Results(_) => 1,
            Screen::Info(_) => 2,
            Screen::Settings(_) => 3,
            _ => 0,
        };
        self.screen = match nav {
            Nav::Stay => return,
            Nav::Menu => Screen::Menu(screens::Menu::new(menu_focus)),
            Nav::Setup => Screen::Setup(screens::Setup::new()),
            Nav::Run(length) => Screen::Run(Box::new(screens::Run::new(
                &self.gpu.device,
                self.gpu.format(),
                length,
            ))),
            Nav::Results => Screen::Results(screens::Results::new()),
            Nav::Info => Screen::Info(screens::Info),
            Nav::Settings => Screen::Settings(screens::SettingsScreen::new()),
        };
    }

    fn redraw(&mut self) {
        let now = Instant::now();
        let dt = now.duration_since(self.last_frame).as_secs_f32().min(0.1);
        self.last_frame = now;
        self.cx.time = now.duration_since(self.started).as_secs_f32();

        for action in self.controllers.poll() {
            self.handle(Input::Action(action));
        }
        let nav = self
            .screen
            .update(&mut self.cx, dt, &self.gpu.device, &self.gpu.queue);
        self.go(nav);
        self.gpu.set_vsync(self.screen.gpu_test().is_none());

        let Some(frame) = self.gpu.begin_frame() else {
            return;
        };
        let (width, height) = self.gpu.size();
        let mut encoder = self
            .gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("frame"),
            });
        let clear = match self.screen.gpu_test() {
            Some(test) => {
                test.draw_preview(&self.gpu.queue, &mut encoder, &frame.view, (width, height));
                None
            }
            None => Some(palette::background()),
        };
        self.painter.begin(width, height);
        self.screen.draw(&mut self.painter, &self.cx);
        self.painter.render(&mut encoder, &frame.view, clear);
        self.gpu.queue.submit([encoder.finish()]);
        self.gpu.present(frame);
    }
}

struct App {
    /// Taken on the first resume, so the window is only created once.
    proxy: Option<EventLoopProxy<GpuReady>>,
    display: OwnedDisplayHandle,
    running: Option<Running>,
}

impl ApplicationHandler<GpuReady> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        let Some(proxy) = self.proxy.take() else {
            return;
        };
        let window = match event_loop.create_window(window_attributes()) {
            Ok(window) => Arc::new(window),
            Err(e) => {
                log::error!("Could not open a window: {e}");
                event_loop.exit();
                return;
            }
        };

        let setup = Gpu::new(window, self.display.clone());
        // The browser cannot block while the GPU starts, so the web build waits asynchronously.
        #[cfg(not(target_arch = "wasm32"))]
        let _ = proxy.send_event(pollster::block_on(setup));
        #[cfg(target_arch = "wasm32")]
        wasm_bindgen_futures::spawn_local(async move {
            let _ = proxy.send_event(setup.await);
        });
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, ready: GpuReady) {
        match ready {
            Ok(gpu) => {
                gpu.window().request_redraw();
                self.running = Some(Running::new(gpu));
            }
            Err(e) => {
                log::error!("Graphics setup failed: {e}");
                event_loop.exit();
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let Some(app) = self.running.as_mut() else {
            return;
        };
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => app.gpu.resize(size.width, size.height),
            WindowEvent::KeyboardInput { event, .. } => {
                if let Some(action) = input::from_key(&event) {
                    app.handle(Input::Action(action));
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                app.pointer = app
                    .painter
                    .to_design(Vec2::new(position.x as f32, position.y as f32));
                app.handle(Input::PointerMoved(app.pointer));
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } => app.handle(Input::PointerClicked(app.pointer)),
            WindowEvent::RedrawRequested => {
                app.redraw();
                app.gpu.window().request_redraw();
            }
            _ => {}
        }
    }
}

fn window_attributes() -> winit::window::WindowAttributes {
    let attributes = Window::default_attributes()
        .with_title(TITLE)
        .with_inner_size(LogicalSize::new(1280, 720));
    #[cfg(target_arch = "wasm32")]
    let attributes = {
        use winit::platform::web::WindowAttributesExtWebSys;
        attributes.with_append(true)
    };
    attributes
}

/// Opens the window and runs until it closes.
///
/// # Errors
///
/// Returns an error if the operating system's event loop cannot start.
pub fn run() -> Result<(), winit::error::EventLoopError> {
    let event_loop = EventLoop::<GpuReady>::with_user_event().build()?;
    let app = App {
        proxy: Some(event_loop.create_proxy()),
        display: event_loop.owned_display_handle(),
        running: None,
    };

    #[cfg(not(target_arch = "wasm32"))]
    {
        let mut app = app;
        event_loop.run_app(&mut app)
    }
    #[cfg(target_arch = "wasm32")]
    {
        use winit::platform::web::EventLoopExtWebSys;
        event_loop.spawn_app(app);
        Ok(())
    }
}

/// Entry point for the web build, called automatically when the page loads the module.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn start() {
    console_error_panic_hook::set_once();
    let _ = console_log::init_with_level(log::Level::Info);
    if let Err(e) = run() {
        log::error!("Could not start: {e}");
    }
}
