//! The GPU test: renders a fixed 1920 × 1080 scene as fast as the GPU allows and times
//! every frame.
//!
//! Frames are drawn off-screen, so the window's size and refresh rate don't change the
//! result. A frame's time runs from when the GPU could start it (the later of its
//! submission and the previous frame finishing) to when it finished.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, PoisonError};

use bytemuck::{Pod, Zeroable};
use web_time::{Duration, Instant};

use super::stats::frame_stats;
use super::{GpuResult, Length};

pub const WIDTH: u32 = 1920;
pub const HEIGHT: u32 = 1080;
const INSTANCES: u32 = 160 * 160;
/// Scene time advances by this much per frame, whatever the real frame rate.
const STEP: f32 = 1.0 / 60.0;
const HDR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const OUTPUT_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

/// Must match `FAR` in common.wgsl.
const FAR_PLANE: f64 = 250.0;

const SCENE_SHADER: &str = concat!(
    include_str!("shaders/common.wgsl"),
    include_str!("shaders/scene.wgsl")
);
const POST_SHADER: &str = concat!(
    include_str!("shaders/common.wgsl"),
    include_str!("shaders/post.wgsl")
);
const PREVIEW_SHADER: &str = include_str!("shaders/preview.wgsl");

/// Frames queued on the GPU at once. Enough to keep it busy; few enough to stay responsive.
#[cfg(not(target_arch = "wasm32"))]
const MAX_IN_FLIGHT: usize = 2;
/// The browser can't wait for the GPU, so it queues more frames between page updates.
#[cfg(target_arch = "wasm32")]
const MAX_IN_FLIGHT: usize = 6;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct FrameUniforms {
    time: f32,
    aspect: f32,
    _pad: [f32; 2],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct PreviewUniforms {
    extent: [f32; 2],
    _pad: [f32; 2],
}

struct Pending {
    submitted: Instant,
    measured: bool,
    /// Lets the desktop wait for this frame; the browser can't, so it is `None` there.
    #[cfg_attr(
        target_arch = "wasm32",
        expect(dead_code, reason = "the browser never waits")
    )]
    index: Option<wgpu::SubmissionIndex>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    WarmingUp,
    Measuring,
    Finishing,
    Done,
}

pub struct GpuTest {
    scene: wgpu::RenderPipeline,
    post: wgpu::RenderPipeline,
    preview: wgpu::RenderPipeline,
    frame_uniforms: wgpu::Buffer,
    preview_uniforms: wgpu::Buffer,
    scene_bind: wgpu::BindGroup,
    post_bind: wgpu::BindGroup,
    preview_bind: wgpu::BindGroup,
    hdr: wgpu::TextureView,
    depth: wgpu::TextureView,
    output: wgpu::TextureView,

    frame: u32,
    started: Instant,
    warmup: Duration,
    measure: Duration,
    pending: VecDeque<Pending>,
    /// Finish times reported by the GPU, in submission order.
    completions: Arc<Mutex<VecDeque<Instant>>>,
    last_completion: Option<Instant>,
    frame_times: Vec<f64>,
    /// Smoothed frame rate for the on-screen counter.
    live_fps: f64,
}

impl GpuTest {
    pub fn new(device: &wgpu::Device, surface_format: wgpu::TextureFormat, length: Length) -> Self {
        let scene_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("gpu test scene"),
            source: wgpu::ShaderSource::Wgsl(SCENE_SHADER.into()),
        });
        let post_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("gpu test post"),
            source: wgpu::ShaderSource::Wgsl(POST_SHADER.into()),
        });
        let preview_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("gpu test preview"),
            source: wgpu::ShaderSource::Wgsl(PREVIEW_SHADER.into()),
        });

        let target = |label, format, usage| {
            device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some(label),
                    size: wgpu::Extent3d {
                        width: WIDTH,
                        height: HEIGHT,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage,
                    view_formats: &[],
                    texture_binding_view_dimension: None,
                })
                .create_view(&wgpu::TextureViewDescriptor::default())
        };
        let attach_and_read =
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
        let hdr = target("gpu test hdr", HDR_FORMAT, attach_and_read);
        let depth = target(
            "gpu test depth",
            DEPTH_FORMAT,
            wgpu::TextureUsages::RENDER_ATTACHMENT,
        );
        let output = target("gpu test output", OUTPUT_FORMAT, attach_and_read);

        let uniform_buffer = |label, size: usize| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: size as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let frame_uniforms = uniform_buffer("gpu test frame", std::mem::size_of::<FrameUniforms>());
        let preview_uniforms =
            uniform_buffer("gpu test preview", std::mem::size_of::<PreviewUniforms>());

        let uniform_entry = |visibility| wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let texture_entry = |binding, sample_type| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type,
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let vertex_and_fragment = wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT;

        let scene_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("gpu test scene"),
            entries: &[uniform_entry(vertex_and_fragment)],
        });
        let post_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("gpu test post"),
            entries: &[
                uniform_entry(vertex_and_fragment),
                texture_entry(1, wgpu::TextureSampleType::Float { filterable: false }),
            ],
        });
        let preview_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("gpu test preview"),
            entries: &[
                uniform_entry(wgpu::ShaderStages::FRAGMENT),
                texture_entry(1, wgpu::TextureSampleType::Float { filterable: true }),
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });

        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("gpu test preview"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let scene_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("gpu test scene"),
            layout: &scene_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: frame_uniforms.as_entire_binding(),
            }],
        });
        let post_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("gpu test post"),
            layout: &post_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: frame_uniforms.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&hdr),
                },
            ],
        });
        let preview_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("gpu test preview"),
            layout: &preview_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: preview_uniforms.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&output),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        });

        let pipeline = |label: &str,
                        layout: &wgpu::BindGroupLayout,
                        shader: &wgpu::ShaderModule,
                        format: wgpu::TextureFormat,
                        depth: Option<wgpu::DepthStencilState>| {
            let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(label),
                bind_group_layouts: &[Some(layout)],
                immediate_size: 0,
            });
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: shader,
                    entry_point: Some("vs_main"),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    buffers: &[],
                },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: depth,
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module: shader,
                    entry_point: Some("fs_main"),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    targets: &[Some(format.into())],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let scene = pipeline(
            "gpu test scene",
            &scene_layout,
            &scene_shader,
            HDR_FORMAT,
            Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
        );
        let post = pipeline(
            "gpu test post",
            &post_layout,
            &post_shader,
            OUTPUT_FORMAT,
            None,
        );
        let preview = pipeline(
            "gpu test preview",
            &preview_layout,
            &preview_shader,
            surface_format,
            None,
        );

        Self {
            scene,
            post,
            preview,
            frame_uniforms,
            preview_uniforms,
            scene_bind,
            post_bind,
            preview_bind,
            hdr,
            depth,
            output,
            frame: 0,
            started: Instant::now(),
            warmup: length.gpu_warmup(),
            measure: length.gpu_measure(),
            pending: VecDeque::new(),
            completions: Arc::new(Mutex::new(VecDeque::new())),
            last_completion: None,
            frame_times: Vec::new(),
            live_fps: 0.0,
        }
    }

    pub fn phase(&self) -> Phase {
        let elapsed = self.started.elapsed();
        if elapsed < self.warmup {
            Phase::WarmingUp
        } else if elapsed < self.warmup + self.measure {
            Phase::Measuring
        } else if self.pending.is_empty() {
            Phase::Done
        } else {
            Phase::Finishing
        }
    }

    /// From 0 to 1 across warm-up and measuring.
    pub fn progress(&self) -> f32 {
        (self.started.elapsed().as_secs_f32() / (self.warmup + self.measure).as_secs_f32()).min(1.0)
    }

    pub fn seconds_left(&self) -> u64 {
        (self.warmup + self.measure)
            .saturating_sub(self.started.elapsed())
            .as_secs_f32()
            .ceil() as u64
    }

    pub fn live_fps(&self) -> f64 {
        self.live_fps
    }

    /// The final numbers, once the test is done.
    pub fn result(&self) -> Option<GpuResult> {
        if self.phase() != Phase::Done {
            return None;
        }
        frame_stats(&self.frame_times).map(|stats| GpuResult {
            average_fps: stats.average_fps,
            low_1pct_fps: stats.low_1pct_fps,
            frames: stats.frames,
        })
    }

    /// Keeps the GPU fed with frames for up to `budget`, then returns so the window can update.
    pub fn pump(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, budget: Duration) {
        let start = Instant::now();
        loop {
            self.collect_completions();
            let submitting = matches!(self.phase(), Phase::WarmingUp | Phase::Measuring);
            if submitting && self.pending.len() < MAX_IN_FLIGHT {
                self.submit_frame(device, queue);
                continue;
            }
            if self.pending.is_empty() || start.elapsed() >= budget {
                break;
            }
            // On the desktop, wait for the oldest frame so the next can be queued right away.
            // The browser can't block, so it collects finished frames on the next update.
            #[cfg(not(target_arch = "wasm32"))]
            {
                let index = self.pending.front().and_then(|p| p.index.clone());
                let _ = device.poll(wgpu::PollType::Wait {
                    submission_index: index,
                    timeout: Some(Duration::from_secs(5)),
                });
            }
            #[cfg(target_arch = "wasm32")]
            break;
        }
    }

    fn submit_frame(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        let uniforms = FrameUniforms {
            time: self.frame as f32 * STEP,
            aspect: WIDTH as f32 / HEIGHT as f32,
            _pad: [0.0; 2],
        };
        queue.write_buffer(&self.frame_uniforms, 0, bytemuck::bytes_of(&uniforms));

        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("gpu test frame"),
        });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("gpu test scene"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.hdr,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        // Empty sky is as far away as the camera can see.
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            a: FAR_PLANE,
                            ..wgpu::Color::BLACK
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.depth,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            pass.set_pipeline(&self.scene);
            pass.set_bind_group(0, &self.scene_bind, &[]);
            pass.draw(0..36, 0..INSTANCES);
        }
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("gpu test post"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.output,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(&self.post);
            pass.set_bind_group(0, &self.post_bind, &[]);
            pass.draw(0..3, 0..1);
        }

        let submitted = Instant::now();
        let measured = self.phase() == Phase::Measuring;
        let index = queue.submit([encoder.finish()]);
        let completions = Arc::clone(&self.completions);
        queue.on_submitted_work_done(move || {
            completions
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push_back(Instant::now());
        });
        self.pending.push_back(Pending {
            submitted,
            measured,
            index,
        });
        self.frame += 1;
    }

    fn collect_completions(&mut self) {
        let finished: Vec<Instant> = self
            .completions
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .drain(..)
            .collect();
        for done in finished {
            let Some(frame) = self.pending.pop_front() else {
                break;
            };
            let began = self
                .last_completion
                .map_or(frame.submitted, |last| last.max(frame.submitted));
            let seconds = done.saturating_duration_since(began).as_secs_f64();
            self.last_completion = Some(done);
            if seconds > 0.0 {
                let fps = 1.0 / seconds;
                self.live_fps = if self.live_fps == 0.0 {
                    fps
                } else {
                    self.live_fps * 0.95 + fps * 0.05
                };
                if frame.measured {
                    self.frame_times.push(seconds);
                }
            }
        }
    }

    /// Draws the latest finished frame into the window, keeping its 16:9 shape.
    pub fn draw_preview(
        &self,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        size: (u32, u32),
    ) {
        let window_aspect = size.0.max(1) as f32 / size.1.max(1) as f32;
        let image_aspect = WIDTH as f32 / HEIGHT as f32;
        let extent = if window_aspect > image_aspect {
            [image_aspect / window_aspect, 1.0]
        } else {
            [1.0, window_aspect / image_aspect]
        };
        queue.write_buffer(
            &self.preview_uniforms,
            0,
            bytemuck::bytes_of(&PreviewUniforms {
                extent,
                _pad: [0.0; 2],
            }),
        );
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("gpu test preview"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        pass.set_pipeline(&self.preview);
        pass.set_bind_group(0, &self.preview_bind, &[]);
        pass.draw(0..3, 0..1);
    }
}

#[cfg(test)]
mod tests {
    use super::{POST_SHADER, PREVIEW_SHADER, SCENE_SHADER};

    /// Checks a shader the way the GPU driver would, without needing a GPU.
    pub fn validate(name: &str, source: &str) {
        let module = naga::front::wgsl::parse_str(source)
            .unwrap_or_else(|e| panic!("{name}: {}", e.emit_to_string(source)));
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::empty(),
        )
        .validate(&module)
        .unwrap_or_else(|e| panic!("{name}: {}", e.emit_to_string(source)));
    }

    #[test]
    fn shaders_are_valid() {
        validate("scene", SCENE_SHADER);
        validate("post", POST_SHADER);
        validate("preview", PREVIEW_SHADER);
        validate("ui", include_str!("../ui/ui.wgsl"));
    }
}
