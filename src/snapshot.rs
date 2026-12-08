//! Renders each screen to an image without opening a window, so the look of the app can be
//! checked automatically. Used by `examples/snapshot.rs`; not part of the app itself.

use crate::bench::{CpuResult, GpuResult, Length, RunResult};
use crate::screens::{self, Context, Screen, boot};
use crate::settings::Settings;
use crate::system_info::SystemInfo;
use crate::ui::Painter;

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
/// Time at which every screen is captured, in seconds since a pretend app start.
const NOW: f32 = 10.0;

/// A rendered screen: its name and RGBA pixels, row by row.
pub struct Shot {
    pub name: String,
    pub pixels: Vec<u8>,
}

struct Renderer {
    device: wgpu::Device,
    queue: wgpu::Queue,
    painter: Painter,
    size: (u32, u32),
}

/// Renders every screen at `width` × `height`.
///
/// # Errors
///
/// Returns a message if no GPU (including a software one) can be used.
pub fn render_all(width: u32, height: u32) -> Result<Vec<Shot>, String> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter =
        pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
            .map_err(|e| format!("no adapter: {e}"))?;
    let (device, queue) =
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
            .map_err(|e| format!("no device: {e}"))?;
    let painter = Painter::new(&device, &queue, FORMAT);
    let mut r = Renderer {
        device,
        queue,
        painter,
        size: (width, height),
    };
    let mut cx = Context {
        time: NOW,
        info: SystemInfo::collect(&adapter.get_info()),
        settings: Settings::default(),
        last_result: Some(sample_result()),
    };

    let mut shots = Vec::new();
    for t in [0.6, 1.8, 2.9, 3.25, 3.7, 4.6] {
        cx.time = NOW - t;
        let mut intro = Screen::Boot(boot::Boot::new(&cx));
        cx.time = NOW;
        shots.push(r.shot(&format!("intro-{t:.2}s"), &mut intro, &mut cx, false));
    }
    let settled = [
        ("menu", Screen::Menu(screens::Menu::new(0))),
        ("setup", Screen::Setup(screens::Setup::new())),
        ("results", Screen::Results(screens::Results::new())),
        ("info", Screen::Info(screens::Info)),
        ("settings", Screen::Settings(screens::SettingsScreen::new())),
    ];
    for (name, mut screen) in settled {
        shots.push(r.shot(name, &mut screen, &mut cx, true));
    }

    if let Some(result) = cx.last_result.as_mut() {
        result.cpu_multi = None;
    }
    let mut web_results = Screen::Results(screens::Results::new());
    shots.push(r.shot("results-web", &mut web_results, &mut cx, true));

    let mut run = Screen::Run(Box::new(screens::Run::new(
        &r.device,
        FORMAT,
        Length::Quick,
    )));
    run.update(&mut cx, 0.0, &r.device, &r.queue);
    let _ = r.device.poll(wgpu::PollType::wait_indefinitely());
    shots.push(r.shot("gpu-test", &mut run, &mut cx, false));
    Ok(shots)
}

impl Renderer {
    /// Draws `screen` and reads the image back. With `settle`, the screen is first drawn a
    /// few seconds earlier so opening animations have finished.
    fn shot(&mut self, name: &str, screen: &mut Screen, cx: &mut Context, settle: bool) -> Shot {
        let (width, height) = self.size;
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("snapshot"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());

        let start = cx.time;
        let times: &[f32] = if settle {
            &[start - 3.0, start]
        } else {
            &[start]
        };
        for &time in times {
            cx.time = time;
            if settle {
                for _ in 0..30 {
                    screen.update(cx, 0.1, &self.device, &self.queue);
                }
            }
            let mut encoder = self
                .device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
            let clear = if let Some(test) = screen.gpu_test() {
                test.draw_preview(&self.queue, &mut encoder, &view, (width, height));
                None
            } else {
                Some(crate::color::palette::background())
            };
            self.painter.begin(width, height);
            screen.draw(&mut self.painter, cx);
            self.painter.render(&mut encoder, &view, clear);
            self.queue.submit([encoder.finish()]);
        }

        let row = width * 4;
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("snapshot readback"),
            size: u64::from(row * height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        encoder.copy_texture_to_buffer(
            texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: None,
                },
            },
            texture.size(),
        );
        self.queue.submit([encoder.finish()]);
        buffer.slice(..).map_async(wgpu::MapMode::Read, |_| {});
        let _ = self.device.poll(wgpu::PollType::wait_indefinitely());
        let pixels = match buffer.slice(..).get_mapped_range() {
            Ok(view) => view.to_vec(),
            Err(e) => {
                log::error!("Could not read back {name}: {e}");
                Vec::new()
            }
        };
        Shot {
            name: name.to_string(),
            pixels,
        }
    }
}

fn sample_result() -> RunResult {
    RunResult {
        length: Length::Quick,
        gpu: GpuResult {
            average_fps: 142.36,
            low_1pct_fps: 104.81,
            frames: 3559,
        },
        cpu_single: CpuResult {
            units_per_second: 21_236.0,
            threads: 1,
        },
        cpu_multi: Some(CpuResult {
            units_per_second: 172_480.0,
            threads: 12,
        }),
    }
}
