// Adds volumetric haze lit by the core, then maps the HDR image to the screen.
// Appended to common.wgsl.

const STEPS: i32 = 64;
const MAX_DISTANCE: f32 = 140.0;

// Lit colour, with each pixel's distance in front of the camera in alpha.
@group(0) @binding(1) var scene: texture_2d<f32>;

struct VsOut {
    @builtin(position) position: vec4<f32>,
    @location(0) ndc: vec2<f32>,
};

// One triangle that covers the whole screen.
@vertex
fn vs_main(@builtin(vertex_index) vertex: u32) -> VsOut {
    let uv = vec2(f32((vertex << 1u) & 2u), f32(vertex & 2u));
    let ndc = uv * 2.0 - 1.0;
    var out: VsOut;
    out.position = vec4(ndc, 0.0, 1.0);
    out.ndc = ndc;
    return out;
}

fn haze_density(p: vec3<f32>, t: f32) -> f32 {
    let drift = vec3(t * 0.6, -t * 0.25, t * 0.4);
    let cloud = noise3(p * 0.18 + drift) * 0.5 + 0.5;
    let low = exp(-max(p.y, 0.0) * 0.12);
    return cloud * cloud * low * 0.05;
}

// Fitted ACES filmic curve.
fn tonemap(x: vec3<f32>) -> vec3<f32> {
    return clamp((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14), vec3(0.0), vec3(1.0));
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let pixel = vec2<i32>(in.position.xy);
    let texel = textureLoad(scene, pixel, 0);
    let color = texel.rgb;
    let view_z = texel.a;

    let cam = camera(frame.time);
    let view_dir = vec3(in.ndc.x * frame.aspect * TAN_HALF_FOV, in.ndc.y * TAN_HALF_FOV, 1.0);
    let dir = normalize(cam.right * view_dir.x + cam.up * view_dir.y + cam.forward * view_dir.z);
    // Distance along the ray to the scene surface.
    let surface = min(view_z * length(view_dir), MAX_DISTANCE);

    let step = surface / f32(STEPS);
    // A per-pixel offset hides banding between steps.
    let jitter = hash13(vec3(in.position.xy, frame.time));
    var transmittance = 1.0;
    var light = vec3(0.0);
    for (var i = 0; i < STEPS; i++) {
        let p = cam.eye + dir * (f32(i) + jitter) * step;
        let density = haze_density(p, frame.time);
        let to_core = CORE - p;
        let core_glow = 1.0 / (1.0 + dot(to_core, to_core) * 0.02);
        let scatter = vec3(1.0, 0.45, 0.12) * core_glow * 14.0 + vec3(0.03, 0.05, 0.08);
        light += transmittance * density * scatter * step;
        transmittance *= exp(-density * step);
    }

    // The core itself: a bright sphere with a soft halo.
    let along = max(dot(CORE - cam.eye, dir), 0.0);
    let closest = distance(cam.eye + dir * along, CORE);
    let core_visible = select(0.0, 1.0, along < view_z * length(view_dir) + 2.0);
    let pulse = 0.85 + 0.15 * sin(frame.time * 3.0);
    let core = (smoothstep(2.2, 1.6, closest) * 30.0 + exp(-closest * 0.55) * 4.0) * pulse * core_visible;

    var hdr = color * transmittance + light + vec3(1.0, 0.55, 0.2) * core;
    var mapped = tonemap(hdr * 0.8);
    let vignette = 1.0 - 0.35 * dot(in.ndc * 0.7, in.ndc * 0.7);
    return vec4(mapped * vignette, 1.0);
}
