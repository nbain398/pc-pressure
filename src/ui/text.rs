//! Turns text into glyph images packed into one GPU texture (the atlas).
//!
//! Glyphs are rasterised on first use at the exact pixel size they are drawn at, so text
//! stays sharp at any window size.

use std::collections::HashMap;

use ab_glyph::{Font, FontVec, PxScale, ScaleFont, VariableFont, point};

const FONT_DATA: &[u8] = include_bytes!("../../assets/fonts/Exo2.ttf");
const ATLAS_SIZE: u32 = 2048;
/// Empty pixels around each glyph so neighbours never bleed into each other when sampled.
const PADDING: u32 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Weight {
    Regular,
    SemiBold,
    Bold,
}

impl Weight {
    fn index(self) -> usize {
        self as usize
    }

    fn axis_value(self) -> f32 {
        match self {
            Self::Regular => 400.0,
            Self::SemiBold => 600.0,
            Self::Bold => 800.0,
        }
    }
}

/// Where one rasterised glyph sits in the atlas and how to place it.
#[derive(Clone, Copy, Debug)]
pub struct GlyphImage {
    /// Atlas coordinates: left, top, right, bottom, from 0 to 1.
    pub uv: [f32; 4],
    /// Offset from the pen position on the baseline to the glyph's top-left corner, in pixels.
    pub offset: [f32; 2],
    pub size: [f32; 2],
}

/// A glyph ready to draw: its image and where its top-left corner goes, in pixels.
pub struct PlacedGlyph {
    pub image: GlyphImage,
    pub x: f32,
    pub y: f32,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Key {
    ch: char,
    weight: Weight,
    px: u32,
}

pub struct TextAtlas {
    fonts: [FontVec; 3],
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    /// `None` marks glyphs with no visible pixels, such as spaces.
    cache: HashMap<Key, Option<GlyphImage>>,
    cursor_x: u32,
    cursor_y: u32,
    row_height: u32,
    /// Set when the atlas runs out of room; it is emptied before the next frame starts.
    full: bool,
}

impl TextAtlas {
    pub fn new(device: &wgpu::Device) -> Self {
        let fonts = [Weight::Regular, Weight::SemiBold, Weight::Bold].map(|weight| {
            let mut font =
                FontVec::try_from_vec(FONT_DATA.to_vec()).expect("bundled font is valid");
            font.set_variation(b"wght", weight.axis_value());
            font
        });
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("glyph atlas"),
            size: wgpu::Extent3d {
                width: ATLAS_SIZE,
                height: ATLAS_SIZE,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        Self {
            fonts,
            texture,
            view,
            cache: HashMap::new(),
            cursor_x: 0,
            cursor_y: 0,
            row_height: 0,
            full: false,
        }
    }

    pub fn view(&self) -> &wgpu::TextureView {
        &self.view
    }

    /// Empties the atlas if it filled up during the last frame.
    pub fn start_frame(&mut self) {
        if self.full {
            log::info!("Glyph atlas full; starting over");
            self.cache.clear();
            self.cursor_x = 0;
            self.cursor_y = 0;
            self.row_height = 0;
            self.full = false;
        }
    }

    /// Height from the top of a line to its baseline, in pixels.
    pub fn ascent(&self, weight: Weight, px: f32) -> f32 {
        self.fonts[weight.index()]
            .as_scaled(PxScale::from(px))
            .ascent()
    }

    /// Lays out one line of text starting at `x`, with the baseline at `baseline`.
    /// Returns the glyphs to draw and the line's width.
    pub fn layout(
        &mut self,
        queue: &wgpu::Queue,
        text: &str,
        weight: Weight,
        px: f32,
        tracking: f32,
        (x, baseline): (f32, f32),
    ) -> (Vec<PlacedGlyph>, f32) {
        let px = px.round().max(1.0);
        let mut glyphs = Vec::with_capacity(text.len());
        let mut pen = x;
        let mut previous = None;
        for ch in text.chars() {
            let font = self.fonts[weight.index()].as_scaled(PxScale::from(px));
            let id = font.glyph_id(ch);
            if let Some(prev) = previous {
                pen += font.kern(prev, id);
            }
            let advance = font.h_advance(id);
            if let Some(image) = self.glyph(queue, ch, weight, px) {
                glyphs.push(PlacedGlyph {
                    image,
                    x: (pen + image.offset[0]).round(),
                    y: (baseline + image.offset[1]).round(),
                });
            }
            pen += advance + tracking;
            previous = Some(id);
        }
        let width = if text.is_empty() {
            0.0
        } else {
            pen - x - tracking
        };
        (glyphs, width)
    }

    fn glyph(
        &mut self,
        queue: &wgpu::Queue,
        ch: char,
        weight: Weight,
        px: f32,
    ) -> Option<GlyphImage> {
        // Pixel sizes are whole numbers after rounding in `layout`.
        let key = Key {
            ch,
            weight,
            px: px as u32,
        };
        if let Some(cached) = self.cache.get(&key) {
            return *cached;
        }
        let image = self.rasterise(queue, key);
        // A glyph that did not fit is left out of the cache so it is retried after the reset.
        if image.is_some() || !self.full {
            self.cache.insert(key, image);
        }
        image
    }

    fn rasterise(&mut self, queue: &wgpu::Queue, key: Key) -> Option<GlyphImage> {
        let font = &self.fonts[key.weight.index()];
        let glyph = font
            .glyph_id(key.ch)
            .with_scale_and_position(PxScale::from(key.px as f32), point(0.0, 0.0));
        let outline = font.outline_glyph(glyph)?;
        let bounds = outline.px_bounds();
        let width = bounds.width() as u32;
        let height = bounds.height() as u32;
        if width == 0 || height == 0 {
            return None;
        }

        let (x, y) = self.allocate(width + PADDING * 2, height + PADDING * 2)?;
        let mut pixels = vec![0u8; (width * height) as usize];
        outline.draw(|gx, gy, coverage| {
            pixels[(gy * width + gx) as usize] = (coverage.clamp(0.0, 1.0) * 255.0).round() as u8;
        });
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.texture,
                mip_level: 0,
                origin: wgpu::Origin3d {
                    x: x + PADDING,
                    y: y + PADDING,
                    z: 0,
                },
                aspect: wgpu::TextureAspect::All,
            },
            &pixels,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(width),
                rows_per_image: None,
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );

        let size = ATLAS_SIZE as f32;
        let left = (x + PADDING) as f32;
        let top = (y + PADDING) as f32;
        Some(GlyphImage {
            uv: [
                left / size,
                top / size,
                (left + width as f32) / size,
                (top + height as f32) / size,
            ],
            offset: [bounds.min.x, bounds.min.y],
            size: [width as f32, height as f32],
        })
    }

    /// Finds room for a `width` × `height` block, filling the atlas row by row.
    fn allocate(&mut self, width: u32, height: u32) -> Option<(u32, u32)> {
        if self.cursor_x + width > ATLAS_SIZE {
            self.cursor_x = 0;
            self.cursor_y += self.row_height;
            self.row_height = 0;
        }
        if self.cursor_y + height > ATLAS_SIZE || width > ATLAS_SIZE {
            self.full = true;
            return None;
        }
        let spot = (self.cursor_x, self.cursor_y);
        self.cursor_x += width;
        self.row_height = self.row_height.max(height);
        Some(spot)
    }
}
