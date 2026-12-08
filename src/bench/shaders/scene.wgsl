// The GPU test scene: a field of pressure pistons pumping around a glowing core, lit by
// many moving lights. Appended to common.wgsl.

const GRID: u32 = 160u;
const SPACING: f32 = 1.0;
const LIGHTS: i32 = 24;

struct VsOut {
    @builtin(position) position: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    // How hard this piston is pushing, from 0 to 1.
    @location(2) @interpolate(flat) pressure: f32,
    @location(3) @interpolate(flat) seed: f32,
    // Distance in front of the camera, handed to the post pass in the alpha channel.
    @location(4) view_depth: f32,
};

// One unit box centred on the origin, built from the vertex index (36 vertices, 6 faces).
fn box_vertex(vertex: u32) -> array<vec3<f32>, 2> {
    var normals = array<vec3<f32>, 6>(
        vec3(1.0, 0.0, 0.0), vec3(-1.0, 0.0, 0.0),
        vec3(0.0, 1.0, 0.0), vec3(0.0, -1.0, 0.0),
        vec3(0.0, 0.0, 1.0), vec3(0.0, 0.0, -1.0),
    );
    var corners = array<vec2<f32>, 6>(
        vec2(-0.5, -0.5), vec2(0.5, -0.5), vec2(-0.5, 0.5),
        vec2(-0.5, 0.5), vec2(0.5, -0.5), vec2(0.5, 0.5),
    );
    let n = normals[vertex / 6u];
    let c = corners[vertex % 6u];
    // Two directions across the face, perpendicular to its normal.
    let a = select(vec3(0.0, 1.0, 0.0), vec3(1.0, 0.0, 0.0), abs(n.y) > 0.5);
    let b = cross(n, a);
    return array<vec3<f32>, 2>(n * 0.5 + a * c.x + b * c.y, n);
}

@vertex
fn vs_main(@builtin(vertex_index) vertex: u32, @builtin(instance_index) instance: u32) -> VsOut {
    let cell = vec2(f32(instance % GRID), f32(instance / GRID));
    let base = (cell - f32(GRID) * 0.5 + 0.5) * SPACING;
    let seed = hash13(vec3(cell, 7.0));
    let distance = length(base);

    // Pressure waves roll outward from the core.
    let wave = 0.5 + 0.5 * sin(distance * 0.45 - frame.time * 2.0 + seed * 0.8);
    let pressure = wave * wave;
    // Pistons fade out near the core to leave room for it.
    let clearance = smoothstep(7.0, 11.0, distance);
    let height = (0.6 + 5.5 * pressure + seed * 1.5) * clearance;

    let corner = box_vertex(vertex);
    let local = corner[0];
    let world = vec3(
        base.x + local.x * 0.82,
        (local.y + 0.5) * height,
        base.y + local.z * 0.82,
    );

    let cam = camera(frame.time);
    let rel = world - cam.eye;
    let view = vec3(dot(rel, cam.right), dot(rel, cam.up), dot(rel, cam.forward));
    let focal = 1.0 / TAN_HALF_FOV;

    var out: VsOut;
    out.position = vec4(
        view.x * focal / frame.aspect,
        view.y * focal,
        view.z * FAR / (FAR - NEAR) - FAR * NEAR / (FAR - NEAR),
        view.z,
    );
    out.world = world;
    out.normal = corner[1];
    out.pressure = pressure * clearance;
    out.seed = seed;
    out.view_depth = view.z;
    return out;
}

fn light_position(i: i32, t: f32) -> vec3<f32> {
    let fi = f32(i);
    let radius = 9.0 + fi * 2.4;
    let speed = 0.25 + f32(i % 3) * 0.12;
    let angle = t * speed * select(1.0, -1.0, i % 2 == 0) + fi * 2.39996;
    return vec3(cos(angle) * radius, 2.5 + f32(i % 4) * 1.6, sin(angle) * radius);
}

fn light_color(i: i32) -> vec3<f32> {
    // Mostly hot amber, with a few cool lights for contrast.
    if i % 5 == 0 {
        return vec3(0.25, 0.55, 1.0) * 6.0;
    }
    return vec3(1.0, 0.45, 0.12) * 7.0;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let cam = camera(frame.time);
    let n = normalize(in.normal);
    let to_eye = normalize(cam.eye - in.world);

    // Brushed, worn metal.
    let grain = fbm(in.world * vec3(6.0, 1.5, 6.0) + in.seed * 13.0, 4);
    let albedo = vec3(0.16, 0.17, 0.19) * (0.75 + 0.35 * grain);
    let roughness_power = mix(24.0, 96.0, 0.5 + 0.5 * grain);

    var color = albedo * 0.02;
    for (var i = 0; i < LIGHTS; i++) {
        let to_light = light_position(i, frame.time) - in.world;
        let distance2 = dot(to_light, to_light);
        let l = to_light * inverseSqrt(distance2);
        let attenuation = 1.0 / (1.0 + distance2 * 0.08);
        let diffuse = max(dot(n, l), 0.0);
        let h = normalize(l + to_eye);
        let specular = pow(max(dot(n, h), 0.0), roughness_power) * 0.6;
        color += (albedo * diffuse + specular) * light_color(i) * attenuation;
    }

    // The core lights everything around it.
    let to_core = CORE - in.world;
    let core_distance2 = dot(to_core, to_core);
    let core_light = max(dot(n, normalize(to_core)), 0.0) / (1.0 + core_distance2 * 0.004);
    color += albedo * vec3(1.0, 0.5, 0.15) * core_light * 9.0;

    // Glowing seams that brighten with pressure.
    let seam = smoothstep(0.92, 1.0, sin(in.world.y * 7.0 + in.seed * 20.0));
    let cap = select(0.0, 1.0, n.y > 0.5);
    let glow = (seam * 0.6 + cap * 1.2) * in.pressure * in.pressure;
    color += vec3(1.0, 0.42, 0.1) * glow * 4.0;

    return vec4(color, in.view_depth);
}
