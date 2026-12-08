// Shows the finished GPU test frame in the window, letterboxed to keep its shape.

struct Preview {
    // Fraction of the window the image covers, on each axis.
    extent: vec2<f32>,
    _pad: vec2<f32>,
};

@group(0) @binding(0) var<uniform> preview: Preview;
@group(0) @binding(1) var image: texture_2d<f32>;
@group(0) @binding(2) var image_sampler: sampler;

struct VsOut {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) vertex: u32) -> VsOut {
    let uv = vec2(f32((vertex << 1u) & 2u), f32(vertex & 2u));
    var out: VsOut;
    out.position = vec4(uv * 2.0 - 1.0, 0.0, 1.0);
    out.uv = vec2(uv.x, 1.0 - uv.y);
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let uv = (in.uv - 0.5) / preview.extent + 0.5;
    let inside = all(uv >= vec2(0.0)) && all(uv <= vec2(1.0));
    let color = textureSampleLevel(image, image_sampler, clamp(uv, vec2(0.0), vec2(1.0)), 0.0);
    return select(vec4(0.0, 0.0, 0.0, 1.0), color, inside);
}
