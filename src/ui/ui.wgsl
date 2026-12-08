// Draws every 2D element (rounded boxes, rings, glows and text) as instanced quads.

struct Globals {
    screen: vec2<f32>,
    _pad: vec2<f32>,
};

@group(0) @binding(0) var<uniform> globals: Globals;
@group(0) @binding(1) var atlas: texture_2d<f32>;
@group(0) @binding(2) var atlas_sampler: sampler;

const FLAG_GLYPH: u32 = 1u;
const FLAG_ADDITIVE: u32 = 2u;

struct Instance {
    // x, y, width, height in pixels.
    @location(0) rect: vec4<f32>,
    // Linear colour with straight alpha.
    @location(1) color: vec4<f32>,
    // Atlas rectangle for glyphs: left, top, right, bottom.
    @location(2) uv: vec4<f32>,
    // Corner radius, glow distance, stroke width, flags.
    @location(3) params: vec4<f32>,
};

struct VsOut {
    @builtin(position) position: vec4<f32>,
    // Position relative to the shape's centre, in pixels.
    @location(0) local: vec2<f32>,
    @location(1) @interpolate(flat) half_size: vec2<f32>,
    @location(2) color: vec4<f32>,
    @location(3) uv: vec2<f32>,
    @location(4) @interpolate(flat) params: vec4<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) vertex: u32, instance: Instance) -> VsOut {
    var corners = array<vec2<f32>, 6>(
        vec2(0.0, 0.0), vec2(1.0, 0.0), vec2(0.0, 1.0),
        vec2(0.0, 1.0), vec2(1.0, 0.0), vec2(1.0, 1.0),
    );
    let corner = corners[vertex];
    let flags = u32(instance.params.w);
    let is_glyph = (flags & FLAG_GLYPH) != 0u;

    // Shapes get room around them for their glow and anti-aliased edge.
    let margin = select(instance.params.y + 1.0, 0.0, is_glyph);
    let half_size = instance.rect.zw * 0.5;
    let local = (corner * 2.0 - 1.0) * (half_size + margin);
    let pixel = instance.rect.xy + half_size + local;

    var out: VsOut;
    out.position = vec4(
        pixel.x / globals.screen.x * 2.0 - 1.0,
        1.0 - pixel.y / globals.screen.y * 2.0,
        0.0,
        1.0,
    );
    out.local = local;
    out.half_size = half_size;
    out.color = instance.color;
    out.uv = mix(instance.uv.xy, instance.uv.zw, corner);
    out.params = instance.params;
    return out;
}

// Signed distance from `p` to a rounded box centred on the origin: negative inside.
fn rounded_box(p: vec2<f32>, half_size: vec2<f32>, radius: f32) -> f32 {
    let r = min(radius, min(half_size.x, half_size.y));
    let q = abs(p) - half_size + vec2(r);
    return length(max(q, vec2(0.0))) + min(max(q.x, q.y), 0.0) - r;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let flags = u32(in.params.w);
    var coverage: f32;
    if (flags & FLAG_GLYPH) != 0u {
        coverage = textureSampleLevel(atlas, atlas_sampler, in.uv, 0.0).r;
    } else {
        var d = rounded_box(in.local, in.half_size, in.params.x);
        let stroke = in.params.z;
        if stroke > 0.0 {
            // Keep only a band of the given width just inside the edge.
            d = abs(d + stroke * 0.5) - stroke * 0.5;
        }
        let glow = in.params.y;
        if glow > 0.0 {
            let falloff = clamp(1.0 - max(d, 0.0) / glow, 0.0, 1.0);
            coverage = falloff * falloff;
        } else {
            coverage = clamp(0.5 - d, 0.0, 1.0);
        }
    }

    // Premultiplied output; additive elements leave the alpha at zero so they only add light.
    let a = in.color.a * coverage;
    let additive = (flags & FLAG_ADDITIVE) != 0u;
    return vec4(in.color.rgb * a, select(a, 0.0, additive));
}
