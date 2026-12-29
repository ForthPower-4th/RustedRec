struct QuadifyParams {
    width: u32,
    height: u32,
    bound_l: i32,
    bound_t: i32,
    bound_r: i32,
    bound_b: i32,
    a_x: f32,
    a_y: f32,
    k1_x: f32,
    k1_y: f32,
    k2: f32,
    k3: f32,
    k4_x: f32,
    k4_y: f32,
    k5_x: f32,
    k5_y: f32,
}

@group(0) @binding(0) var<storage, read> src: array<u32>;
@group(0) @binding(1) var<storage, read_write> dst: array<u32>;
@group(0) @binding(2) var<uniform> params: QuadifyParams;

fn cross2(a: vec2<f32>, b: vec2<f32>) -> f32 {
    return a.x * b.y - a.y * b.x;
}

fn dot2(a: vec2<f32>, b: vec2<f32>) -> f32 {
    return a.x * b.x + a.y * b.y;
}

fn inv_bilinear(point: vec2<f32>) -> vec2<f32> {
    let a = vec2<f32>(params.a_x, params.a_y);
    let k1 = vec2<f32>(params.k1_x, params.k1_y);
    let k4 = vec2<f32>(params.k4_x, params.k4_y);
    let k5 = vec2<f32>(params.k5_x, params.k5_y);

    let p = point - a;
    let b = params.k3 - cross2(k1, p);
    let c = cross2(p, k4);
    let rad = sqrt(b * b + params.k2 * c);
    let v1 = -2.0 * c / (b + rad);
    let e1 = point - a - k5 * v1;
    let u1 = dot2(e1, e1) / dot2(k4 + k1 * v1, e1);
    if (max(abs(u1 - 0.5), abs(v1 - 0.5)) <= 0.5) {
        return vec2<f32>(u1, v1);
    }

    let v2 = -2.0 * c / (b - rad);
    let e2 = point - a - k5 * v2;
    let u2 = dot2(e2, e2) / dot2(k4 + k1 * v2, e2);
    return vec2<f32>(u2, v2);
}

struct WarpSample {
    valid: bool,
    uv: vec2<f32>,
}

fn warp_uv(x: i32, y: i32) -> WarpSample {
    var out: WarpSample;
    out.valid = false;
    out.uv = vec2<f32>(0.0, 0.0);
    if (
        x < params.bound_l || x >= params.bound_r
        || y < params.bound_t || y >= params.bound_b
    ) {
        return out;
    }

    let st = inv_bilinear(vec2<f32>(f32(x) + 0.5, f32(y) + 0.5));
    if (max(abs(st.x - 0.5), abs(st.y - 0.5)) >= 0.5) {
        return out;
    }
    out.valid = true;
    out.uv = st;
    return out;
}

fn load_byte(index: u32) -> u32 {
    let word = src[index / 4u];
    return (word >> ((index % 4u) * 8u)) & 0xFFu;
}

fn sample_rgb(pixel: u32) -> u32 {
    let base = pixel * 3u;
    let r = load_byte(base);
    let g = load_byte(base + 1u);
    let b = load_byte(base + 2u);
    return r | (g << 8u) | (b << 16u);
}

fn sample_gradient(pixel: u32) -> u32 {
    return load_byte(pixel);
}

fn warp_pixel_rgb(x: i32, y: i32, self_pixel: u32) -> u32 {
    let sample = warp_uv(x, y);
    if (!sample.valid) {
        return sample_rgb(self_pixel);
    }
    let uv = sample.uv;
    if (uv.x < 0.0 || uv.x >= 1.0 || uv.y < 0.0 || uv.y >= 1.0) {
        return 0x00FFFFFFu;
    }
    let sx = u32(uv.x * f32(params.width));
    let sy = u32(uv.y * f32(params.height));
    return sample_rgb(sy * params.width + sx);
}

fn warp_pixel_gradient(x: i32, y: i32, self_pixel: u32) -> u32 {
    let sample = warp_uv(x, y);
    if (!sample.valid) {
        return sample_gradient(self_pixel);
    }
    let uv = sample.uv;
    if (uv.x < 0.0 || uv.x >= 1.0 || uv.y < 0.0 || uv.y >= 1.0) {
        return 255u;
    }
    let sx = u32(uv.x * f32(params.width));
    let sy = u32(uv.y * f32(params.height));
    return sample_gradient(sy * params.width + sx);
}

@compute @workgroup_size(64)
fn main_rgb(@builtin(global_invocation_id) gid: vec3<u32>) {
    let thread = gid.x;
    let base = thread * 4u;
    let total = params.width * params.height;
    if (base >= total) {
        return;
    }

    let p0 = base;
    let p1 = base + 1u;
    let p2 = base + 2u;
    let p3 = base + 3u;
    let c0 = warp_pixel_rgb(i32(p0 % params.width), i32(p0 / params.width), p0);
    let c1 = warp_pixel_rgb(i32(p1 % params.width), i32(p1 / params.width), p1);
    let c2 = warp_pixel_rgb(i32(p2 % params.width), i32(p2 / params.width), p2);
    let c3 = warp_pixel_rgb(i32(p3 % params.width), i32(p3 / params.width), p3);

    let word = thread * 3u;
    dst[word] = (c0 & 0x00FFFFFFu) | ((c1 & 0xFFu) << 24u);
    dst[word + 1u] = ((c1 >> 8u) & 0xFFFFu) | ((c2 & 0xFFFFu) << 16u);
    dst[word + 2u] = ((c2 >> 16u) & 0xFFu) | (c3 << 8u);
}

@compute @workgroup_size(64)
fn main_gradient(@builtin(global_invocation_id) gid: vec3<u32>) {
    let thread = gid.x;
    let base = thread * 4u;
    let total = params.width * params.height;
    if (base >= total) {
        return;
    }

    let p0 = base;
    let p1 = base + 1u;
    let p2 = base + 2u;
    let p3 = base + 3u;
    let v0 = warp_pixel_gradient(i32(p0 % params.width), i32(p0 / params.width), p0);
    let v1 = warp_pixel_gradient(i32(p1 % params.width), i32(p1 / params.width), p1);
    let v2 = warp_pixel_gradient(i32(p2 % params.width), i32(p2 / params.width), p2);
    let v3 = warp_pixel_gradient(i32(p3 % params.width), i32(p3 / params.width), p3);

    dst[thread] = v0 | (v1 << 8u) | (v2 << 16u) | (v3 << 24u);
}
