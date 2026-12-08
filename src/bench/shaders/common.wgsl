// Shared by the GPU test's scene and post-processing passes.

struct Frame {
    // Scene time in seconds. It advances by a fixed step per frame, so every run renders
    // the same sequence of images no matter how fast the GPU is.
    time: f32,
    aspect: f32,
    _pad: vec2<f32>,
};

@group(0) @binding(0) var<uniform> frame: Frame;

const NEAR: f32 = 0.1;
const FAR: f32 = 250.0;
const TAN_HALF_FOV: f32 = 0.57735; // 60 degree vertical field of view
const CORE: vec3<f32> = vec3(0.0, 9.0, 0.0);

struct Camera {
    eye: vec3<f32>,
    // Right, up and forward directions.
    right: vec3<f32>,
    up: vec3<f32>,
    forward: vec3<f32>,
};

// A slow orbit around the glowing core that rises and falls over the pillars.
fn camera(t: f32) -> Camera {
    let angle = t * 0.12;
    let radius = 46.0 + sin(t * 0.21) * 8.0;
    let eye = vec3(cos(angle) * radius, 15.0 + sin(t * 0.33) * 5.0, sin(angle) * radius);
    let focus = CORE + vec3(sin(t * 0.17) * 6.0, -3.0, cos(t * 0.13) * 6.0);
    let forward = normalize(focus - eye);
    let right = normalize(cross(forward, vec3(0.0, 1.0, 0.0)));
    let up = cross(right, forward);
    return Camera(eye, right, up, forward);
}

fn hash13(p: vec3<f32>) -> f32 {
    var q = fract(p * 0.1031);
    q += dot(q, q.zyx + 31.32);
    return fract((q.x + q.y) * q.z);
}

// Smooth value noise in 3D, from about -1 to 1.
fn noise3(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let n000 = hash13(i);
    let n100 = hash13(i + vec3(1.0, 0.0, 0.0));
    let n010 = hash13(i + vec3(0.0, 1.0, 0.0));
    let n110 = hash13(i + vec3(1.0, 1.0, 0.0));
    let n001 = hash13(i + vec3(0.0, 0.0, 1.0));
    let n101 = hash13(i + vec3(1.0, 0.0, 1.0));
    let n011 = hash13(i + vec3(0.0, 1.0, 1.0));
    let n111 = hash13(i + vec3(1.0, 1.0, 1.0));
    let x00 = mix(n000, n100, u.x);
    let x10 = mix(n010, n110, u.x);
    let x01 = mix(n001, n101, u.x);
    let x11 = mix(n011, n111, u.x);
    return mix(mix(x00, x10, u.y), mix(x01, x11, u.y), u.z) * 2.0 - 1.0;
}

fn fbm(p: vec3<f32>, octaves: i32) -> f32 {
    var sum = 0.0;
    var amplitude = 0.5;
    var q = p;
    for (var i = 0; i < octaves; i++) {
        sum += noise3(q) * amplitude;
        q = q * 2.03 + vec3(1.7, 9.2, 4.1);
        amplitude *= 0.5;
    }
    return sum;
}
