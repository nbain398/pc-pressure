//! Collects a frame's 2D drawing and renders it in one pass.
//!
//! Screens lay themselves out on a fixed 1280 × 720 design canvas. The painter scales that
//! canvas to fit the window and centres it, so layouts look the same at any size.

use bytemuck::{Pod, Zeroable};

use super::geom::{Rect, Vec2};
use super::text::{TextAtlas, Weight};
use crate::color::Color;

pub const DESIGN_WIDTH: f32 = 1280.0;
pub const DESIGN_HEIGHT: f32 = 720.0;

const FLAG_GLYPH: f32 = 1.0;
const FLAG_ADDITIVE: f32 = 2.0;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Instance {
    rect: [f32; 4],
    color: [f32; 4],
    uv: [f32; 4],
    params: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Globals {
    screen: [f32; 2],
    _pad: [f32; 2],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy, Debug)]
pub struct TextStyle {
    pub size: f32,
    pub weight: Weight,
    pub color: Color,
    pub align: Align,
    /// Extra space between letters, in design units.
    pub tracking: f32,
}

impl TextStyle {
    pub fn new(size: f32, weight: Weight, color: Color) -> Self {
        Self {
            size,
            weight,
            color,
            align: Align::Left,
            tracking: 0.0,
        }
    }

    #[must_use]
    pub fn align(self, align: Align) -> Self {
        Self { align, ..self }
    }

    #[must_use]
    pub fn tracking(self, tracking: f32) -> Self {
        Self { tracking, ..self }
    }
}

pub struct Painter {
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::RenderPipeline,
    globals: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    instance_buffer: wgpu::Buffer,
    instances: Vec<Instance>,
    atlas: TextAtlas,
    size: [f32; 2],
    scale: f32,
    offset: Vec2,
}

impl Painter {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        let atlas = TextAtlas::new(device);
        let shader = device.create_shader_module(wgpu::include_wgsl!("ui.wgsl"));
        let globals = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ui globals"),
            size: std::mem::size_of::<Globals>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("glyph sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });

        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ui"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ui"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: globals.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(atlas.view()),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("ui"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("ui"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Instance>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &wgpu::vertex_attr_array![
                        0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4
                    ],
                })],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });

        Self {
            device: device.clone(),
            queue: queue.clone(),
            pipeline,
            globals,
            bind_group,
            instance_buffer: Self::instance_buffer(device, 1024),
            instances: Vec::new(),
            atlas,
            size: [1.0, 1.0],
            scale: 1.0,
            offset: Vec2::default(),
        }
    }

    fn instance_buffer(device: &wgpu::Device, capacity: usize) -> wgpu::Buffer {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ui instances"),
            size: (capacity * std::mem::size_of::<Instance>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    /// Starts a new frame for a target of the given size in pixels.
    pub fn begin(&mut self, width: u32, height: u32) {
        self.instances.clear();
        self.atlas.start_frame();
        let (w, h) = (width.max(1) as f32, height.max(1) as f32);
        self.size = [w, h];
        self.scale = (w / DESIGN_WIDTH).min(h / DESIGN_HEIGHT);
        self.offset = Vec2::new(
            (w - DESIGN_WIDTH * self.scale) / 2.0,
            (h - DESIGN_HEIGHT * self.scale) / 2.0,
        );
    }

    /// The whole window in design units, including any area beyond the 1280 × 720 canvas.
    pub fn screen(&self) -> Rect {
        let top_left = self.to_design(Vec2::default());
        Rect::new(
            top_left.x,
            top_left.y,
            self.size[0] / self.scale,
            self.size[1] / self.scale,
        )
    }

    /// Converts a window position in pixels to design units.
    pub fn to_design(&self, pixel: Vec2) -> Vec2 {
        Vec2::new(
            (pixel.x - self.offset.x) / self.scale,
            (pixel.y - self.offset.y) / self.scale,
        )
    }

    fn to_pixels(&self, r: Rect) -> [f32; 4] {
        [
            r.x * self.scale + self.offset.x,
            r.y * self.scale + self.offset.y,
            r.w * self.scale,
            r.h * self.scale,
        ]
    }

    fn shape(&mut self, r: Rect, color: Color, radius: f32, glow: f32, stroke: f32, flags: f32) {
        if color.a <= 0.0 {
            return;
        }
        self.instances.push(Instance {
            rect: self.to_pixels(r),
            color: color.to_array(),
            uv: [0.0; 4],
            params: [
                radius * self.scale,
                glow * self.scale,
                stroke * self.scale,
                flags,
            ],
        });
    }

    pub fn rect(&mut self, r: Rect, color: Color, radius: f32) {
        self.shape(r, color, radius, 0.0, 0.0, 0.0);
    }

    /// The outline of a rounded rectangle, drawn just inside its edge.
    pub fn stroke(&mut self, r: Rect, color: Color, radius: f32, width: f32) {
        self.shape(r, color, radius, 0.0, width, 0.0);
    }

    /// Soft light that fades out over `spread` beyond the shape's edge and adds to what is behind.
    pub fn glow(&mut self, r: Rect, color: Color, radius: f32, spread: f32) {
        self.shape(r, color, radius, spread, 0.0, FLAG_ADDITIVE);
    }

    pub fn circle(&mut self, center: Vec2, radius: f32, color: Color) {
        let r = Rect::centered(center, radius * 2.0, radius * 2.0);
        self.shape(r, color, radius, 0.0, 0.0, 0.0);
    }

    pub fn glow_circle(&mut self, center: Vec2, radius: f32, color: Color, spread: f32) {
        let r = Rect::centered(center, radius * 2.0, radius * 2.0);
        self.shape(r, color, radius, spread, 0.0, FLAG_ADDITIVE);
    }

    pub fn ring(&mut self, center: Vec2, radius: f32, width: f32, color: Color) {
        let r = Rect::centered(center, radius * 2.0, radius * 2.0);
        self.shape(r, color, radius, 0.0, width, 0.0);
    }

    /// Width of a line of text in design units.
    pub fn measure(&mut self, text: &str, style: TextStyle) -> f32 {
        let (_, width) = self.atlas.layout(
            &self.queue,
            text,
            style.weight,
            style.size * self.scale,
            style.tracking * self.scale,
            (0.0, 0.0),
        );
        width / self.scale
    }

    /// Draws one line of text. `at.y` is the top of the line; `at.x` is its left edge,
    /// centre or right edge depending on the style's alignment. Returns the width.
    pub fn text(&mut self, text: &str, at: Vec2, style: TextStyle) -> f32 {
        let px = style.size * self.scale;
        let tracking = style.tracking * self.scale;
        let origin = self.to_pixels(Rect::new(at.x, at.y, 0.0, 0.0));
        let baseline = origin[1] + self.atlas.ascent(style.weight, px.round());

        let (mut glyphs, width) = self.atlas.layout(
            &self.queue,
            text,
            style.weight,
            px,
            tracking,
            (origin[0], baseline),
        );
        let shift = match style.align {
            Align::Left => 0.0,
            Align::Center => (-width / 2.0).round(),
            Align::Right => -width,
        };
        for glyph in &mut glyphs {
            glyph.x += shift;
        }

        let color = style.color.to_array();
        self.instances.extend(glyphs.iter().map(|g| Instance {
            rect: [g.x, g.y, g.image.size[0], g.image.size[1]],
            color,
            uv: g.image.uv,
            params: [0.0, 0.0, 0.0, FLAG_GLYPH],
        }));
        width / self.scale
    }

    /// Renders everything drawn since `begin` into `view`, clearing it first if `clear` is set.
    pub fn render(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        clear: Option<Color>,
    ) {
        self.queue.write_buffer(
            &self.globals,
            0,
            bytemuck::bytes_of(&Globals {
                screen: self.size,
                _pad: [0.0; 2],
            }),
        );
        let needed = (self.instances.len() * std::mem::size_of::<Instance>()) as u64;
        if needed > self.instance_buffer.size() {
            self.instance_buffer =
                Self::instance_buffer(&self.device, self.instances.len().next_power_of_two());
        }
        if !self.instances.is_empty() {
            self.queue.write_buffer(
                &self.instance_buffer,
                0,
                bytemuck::cast_slice(&self.instances),
            );
        }

        let load = clear.map_or(wgpu::LoadOp::Load, |c| wgpu::LoadOp::Clear(c.to_wgpu()));
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("ui"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        if !self.instances.is_empty() {
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.bind_group, &[]);
            pass.set_vertex_buffer(0, self.instance_buffer.slice(..needed));
            pass.draw(0..6, 0..self.instances.len() as u32);
        }
    }
}
