//! Owns the GPU connection and the window surface, and hands out frames to draw into.

use std::fmt;
use std::sync::Arc;

use winit::event_loop::OwnedDisplayHandle;
use winit::window::Window;

/// Why the GPU could not be set up.
#[derive(Debug)]
pub enum InitError {
    Surface(wgpu::CreateSurfaceError),
    Adapter(wgpu::RequestAdapterError),
    Device(wgpu::RequestDeviceError),
    UnsupportedSurface,
}

impl fmt::Display for InitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Surface(e) => write!(f, "could not create a drawing surface: {e}"),
            Self::Adapter(e) => write!(f, "no compatible graphics card found: {e}"),
            Self::Device(e) => write!(f, "the graphics card refused to start: {e}"),
            Self::UnsupportedSurface => f.write_str("the graphics card cannot draw to this window"),
        }
    }
}

impl std::error::Error for InitError {}

/// A window image being drawn this frame.
pub struct Frame {
    texture: wgpu::SurfaceTexture,
    pub view: wgpu::TextureView,
}

pub struct Gpu {
    window: Arc<Window>,
    instance: wgpu::Instance,
    surface: wgpu::Surface<'static>,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub adapter_info: wgpu::AdapterInfo,
    config: wgpu::SurfaceConfiguration,
    /// The sRGB format every frame is drawn in.
    view_format: wgpu::TextureFormat,
}

impl Gpu {
    pub async fn new(window: Arc<Window>, display: OwnedDisplayHandle) -> Result<Self, InitError> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_with_display_handle(
            Box::new(display),
        ));
        let surface = instance
            .create_surface(Arc::clone(&window))
            .map_err(InitError::Surface)?;

        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: Some(&surface),
                ..Default::default()
            })
            .await
            .map_err(InitError::Adapter)?;
        let adapter_info = adapter.get_info();
        log::info!("Using {adapter_info:?}");

        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor::default())
            .await
            .map_err(InitError::Device)?;

        // The web canvas can report a zero size before layout; the first resize fixes it.
        let size = window.inner_size();
        let mut config = surface
            .get_default_config(&adapter, size.width.max(1), size.height.max(1))
            .ok_or(InitError::UnsupportedSurface)?;
        config.present_mode = wgpu::PresentMode::AutoVsync;
        // Always draw through an sRGB view so colours match on every backend. Browsers only
        // offer plain formats for the canvas, so there the sRGB view is added on top.
        let view_format = config.format.add_srgb_suffix();
        if surface
            .get_capabilities(&adapter)
            .formats
            .contains(&view_format)
        {
            config.format = view_format;
        } else if view_format != config.format {
            config.view_formats.push(view_format);
        }
        surface.configure(&device, &config);

        Ok(Self {
            window,
            instance,
            surface,
            device,
            queue,
            adapter_info,
            config,
            view_format,
        })
    }

    pub fn window(&self) -> &Window {
        &self.window
    }

    pub fn format(&self) -> wgpu::TextureFormat {
        self.view_format
    }

    pub fn size(&self) -> (u32, u32) {
        (self.config.width, self.config.height)
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        // A minimised window has no size; keep the old configuration until it returns.
        if width == 0 || height == 0 {
            return;
        }
        self.config.width = width;
        self.config.height = height;
        self.surface.configure(&self.device, &self.config);
    }

    /// Turns waiting for the display's refresh on or off. The GPU test turns it off so a
    /// slow refresh never holds the GPU back.
    pub fn set_vsync(&mut self, on: bool) {
        let mode = if on {
            wgpu::PresentMode::AutoVsync
        } else {
            wgpu::PresentMode::AutoNoVsync
        };
        if self.config.present_mode != mode {
            self.config.present_mode = mode;
            self.surface.configure(&self.device, &self.config);
        }
    }

    /// Gets the next window image to draw into, or `None` if this frame should be skipped.
    pub fn begin_frame(&mut self) -> Option<Frame> {
        let texture = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(texture) => texture,
            wgpu::CurrentSurfaceTexture::Suboptimal(texture) => {
                // Draw this frame, then match the surface's new properties for the next one.
                self.surface.configure(&self.device, &self.config);
                texture
            }
            wgpu::CurrentSurfaceTexture::Outdated => {
                self.surface.configure(&self.device, &self.config);
                return None;
            }
            wgpu::CurrentSurfaceTexture::Lost => {
                self.recreate_surface();
                return None;
            }
            wgpu::CurrentSurfaceTexture::Timeout
            | wgpu::CurrentSurfaceTexture::Occluded
            | wgpu::CurrentSurfaceTexture::Validation => return None,
        };
        let view = texture.texture.create_view(&wgpu::TextureViewDescriptor {
            format: Some(self.view_format),
            ..Default::default()
        });
        Some(Frame { texture, view })
    }

    pub fn present(&self, frame: Frame) {
        self.window.pre_present_notify();
        self.queue.present(frame.texture);
    }

    fn recreate_surface(&mut self) {
        match self.instance.create_surface(Arc::clone(&self.window)) {
            Ok(surface) => {
                self.surface = surface;
                self.surface.configure(&self.device, &self.config);
            }
            Err(e) => log::error!("Could not recreate the drawing surface: {e}"),
        }
    }
}
