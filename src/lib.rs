//! Shared app code for the desktop and web builds.

mod gpu;

use std::sync::Arc;

use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoop, EventLoopProxy, OwnedDisplayHandle};
use winit::window::{Window, WindowId};

use gpu::{Gpu, InitError};

const TITLE: &str = "PC Pressure";

/// Sent back to the event loop once the GPU is ready (or has failed).
type GpuReady = Result<Gpu, InitError>;

struct App {
    /// Taken on the first resume, so the window is only created once.
    proxy: Option<EventLoopProxy<GpuReady>>,
    display: OwnedDisplayHandle,
    gpu: Option<Gpu>,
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
                self.gpu = Some(gpu);
            }
            Err(e) => {
                log::error!("Graphics setup failed: {e}");
                event_loop.exit();
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let Some(gpu) = self.gpu.as_mut() else {
            return;
        };
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => gpu.resize(size.width, size.height),
            WindowEvent::RedrawRequested => {
                gpu.render();
                gpu.window().request_redraw();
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
        gpu: None,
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
