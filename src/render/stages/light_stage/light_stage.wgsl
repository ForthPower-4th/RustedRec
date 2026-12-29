// GPU LightStage kernel.
//
// The kernel finds the first opaque layer and computes the final 5-tap shadow.
// The CPU turns the returned hit layer back into the current ImageRGB ray_image.

const LAYER_COUNT: u32 = 30u;

struct Params {
    final_width: u32,
    final_height: u32,
    layer_width: u32,
    layer_height: u32,
    lightmap_width: u32,
    lightmap_height: u32,
    lightmap_offset_x: i32,
    lightmap_offset_y: i32,
    toward_light_x: f32,
    toward_light_y: f32,
    flatness: i32,
    half_width: i32,
    pad0: u32,
    pad1: u32,
    pad2: u32,
    pad3: u32,
};

@group(0) @binding(0) var<storage, read> layer_mask: array<u32>;
@group(0) @binding(1) var<storage, read> lightmap: array<u32>;
@group(0) @binding(2) var<storage, read> projection_x: array<i32>;
@group(0) @binding(3) var<storage, read> projection_y: array<i32>;
@group(0) @binding(4) var<storage, read_write> packed_output: array<u32>;
@group(0) @binding(5) var<uniform> params: Params;

fn layer_opaque(layer: u32, x: i32, y: i32) -> bool {
    if (x < 0 || y < 0 || x >= i32(params.layer_width) || y >= i32(params.layer_height)) {
        return false;
    }
    let word = layer_mask[u32(y) * params.layer_width + u32(x)];
    return ((word >> layer) & 1u) != 0u;
}

fn blackgoo_blocked(x: i32, y: i32) -> bool {
    if (x < 0 || y < 0 || x >= i32(params.layer_width) || y >= i32(params.layer_height)) {
        return false;
    }
    let word = layer_mask[u32(y) * params.layer_width + u32(x)];
    return ((word >> 30u) & 1u) != 0u;
}

fn light_sample(x: i32, y: i32) -> u32 {
    let cx = x + params.lightmap_offset_x;
    let cy = y + params.lightmap_offset_y;
    if (cx < 0 || cy < 0 || cx >= i32(params.lightmap_width) || cy >= i32(params.lightmap_height)) {
        return 255u;
    }
    let index = u32(cy) * params.lightmap_width + u32(cx);
    let word = lightmap[index / 4u];
    return (word >> ((index % 4u) * 8u)) & 0xffu;
}

fn base_light_band_dark(layer: u32, hx: i32, hy: i32) -> bool {
    let f = params.flatness;
    if (f <= 0) {
        return false;
    }
    let toward = vec2<f32>(params.toward_light_x, params.toward_light_y);
    let start = vec2<f32>(f32(hx), f32(hy)) + toward * (f32(f) * f32(layer));
    var offset = 0;
    loop {
        if (offset >= f) {
            break;
        }
        let point = start + toward * f32(offset);
        if (light_sample(i32(round(point.x)), i32(round(point.y))) != 255u) {
            return true;
        }
        offset += 1;
    }
    return false;
}

fn band_point_opaque(layer: u32, center_x: f32, center_y: f32, offset: i32) -> bool {
    let toward = vec2<f32>(params.toward_light_x, params.toward_light_y);
    let point = vec2<f32>(center_x, center_y) + toward * f32(offset);
    return layer_opaque(layer, i32(round(point.x)), i32(round(point.y)));
}

fn band_has_opacity(layer: u32, center_x: f32, center_y: f32) -> bool {
    if (band_point_opaque(layer, center_x, center_y, 0)) {
        return true;
    }
    var offset = 1;
    loop {
        if (offset > params.half_width) {
            break;
        }
        if (band_point_opaque(layer, center_x, center_y, offset)
            || band_point_opaque(layer, center_x, center_y, -offset)) {
            return true;
        }
        offset += 1;
    }
    return false;
}

fn band_occluder(layer: u32, hx: i32, hy: i32) -> bool {
    if (params.flatness <= 0) {
        return false;
    }
    let toward = vec2<f32>(params.toward_light_x, params.toward_light_y);
    var front = layer;
    loop {
        if (front == 0u) {
            break;
        }
        front -= 1u;
        let delta = layer - front;
        let axis = vec2<f32>(f32(hx), f32(hy))
            + toward * (f32(params.flatness) * f32(delta));
        if (band_has_opacity(front, axis.x, axis.y)) {
            return true;
        }
    }
    return false;
}

fn target_shadowed(layer: u32, hx: i32, hy: i32) -> bool {
    if (base_light_band_dark(layer, hx, hy)) {
        return true;
    }
    if (blackgoo_blocked(hx, hy)) {
        return true;
    }
    return band_occluder(layer, hx, hy);
}

fn encode_pixel(hit: u32, shadow: bool) -> u32 {
    let shadow_bit = select(0u, 1u, shadow);
    return hit | (shadow_bit << 6u);
}

@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
    let total = params.final_width * params.final_height;
    let word_index = gid.x;
    let first_pixel = word_index * 4u;
    if (first_pixel >= total) {
        return;
    }

    var packed = 0u;
    for (var k = 0u; k < 4u; k += 1u) {
        let pixel_index = first_pixel + k;
        var hit = LAYER_COUNT;
        var shadow = false;

        if (pixel_index < total) {
            let x = pixel_index % params.final_width;
            let y = pixel_index / params.final_width;
            var x_layer = 0;
            var y_layer = 0;
            var hit_layer = LAYER_COUNT;

            for (var layer = 0u; layer < LAYER_COUNT; layer += 1u) {
                let lx = projection_x[layer * params.final_width + x];
                let ly = projection_y[layer * params.final_height + y];
                if (layer_opaque(layer, lx, ly)) {
                    hit_layer = layer;
                    x_layer = lx;
                    y_layer = ly;
                    break;
                }
            }

            hit = hit_layer;
            if (hit < LAYER_COUNT) {
                let base_dark = base_light_band_dark(hit, x_layer, y_layer);
                let goo = blackgoo_blocked(x_layer, y_layer);
                let band = band_occluder(hit, x_layer, y_layer);
                let centered = base_dark || goo || band;

                if (centered) {
                    shadow = true;
                    if (!target_shadowed(hit, x_layer - 1, y_layer)) {
                        shadow = false;
                    }
                    if (!target_shadowed(hit, x_layer + 1, y_layer)) {
                        shadow = false;
                    }
                    if (!target_shadowed(hit, x_layer, y_layer - 1)) {
                        shadow = false;
                    }
                    if (!target_shadowed(hit, x_layer, y_layer + 1)) {
                        shadow = false;
                    }
                }
            }
        }

        packed |= encode_pixel(hit, shadow) << (k * 7u);
    }

    packed_output[word_index] = packed;
}
