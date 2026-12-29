struct BlackGooParams {
    canvas_w: u32,
    canvas_h: u32,
    blob_w: u32,
    blob_h: u32,
};

@group(0) @binding(0) var blob_tex: texture_2d<f32>;
@group(0) @binding(1) var<uniform> params: BlackGooParams;

struct VertexOut {
    @builtin(position) position: vec4<f32>,
    @location(0) @interpolate(flat) rect: vec4<f32>,
};

@vertex
fn vs_main(
    @builtin(vertex_index) vertex_index: u32,
    @location(0) xy: u32,
    @location(1) wh: u32,
) -> VertexOut {
    // Coordinates are stored biased by +64 in the instance buffer.
    let l = f32(xy & 0xFFFFu) - 64.0;
    let t = f32(xy >> 16u) - 64.0;
    let w = f32(wh & 0xFFFFu);
    let h = f32(wh >> 16u);

    // Four vertices of a quad in triangle-strip order.
    var p = vec2<f32>(l, t);
    if (vertex_index == 1u || vertex_index == 3u) {
        p.x = l + w;
    }
    if (vertex_index >= 2u) {
        p.y = t + h;
    }

    let nx = p.x / f32(params.canvas_w) * 2.0 - 1.0;
    let ny = 1.0 - p.y / f32(params.canvas_h) * 2.0;

    var out: VertexOut;
    out.position = vec4<f32>(nx, ny, 0.0, 1.0);
    out.rect = vec4<f32>(l, t, w, h);
    return out;
}

@fragment
fn fs_main(in: VertexOut) -> @location(0) f32 {
    // `in.position` is a pixel center (x + 0.5, y + 0.5).  The CPU `paint`
    // path maps a destination pixel through floor((x - left + 0.5) * src / dst).
    // Keep the same f32 operation order so undersized/oversized blobs round
    // the same way.
    let px = i32(floor(in.position.x));
    let py = i32(floor(in.position.y));
    let l = i32(in.rect.x);
    let t = i32(in.rect.y);
    let w = i32(in.rect.z);
    let h = i32(in.rect.w);

    let sx = i32(floor((f32(px - l) + 0.5) * f32(params.blob_w) / f32(w)));
    let sy = i32(floor((f32(py - t) + 0.5) * f32(params.blob_h) / f32(h)));
    if (sx < 0 || sy < 0 || sx >= i32(params.blob_w) || sy >= i32(params.blob_h)) {
        discard;
    }

    let covered = textureLoad(blob_tex, vec2<i32>(sx, sy), 0).r;
    if (covered < 0.5) {
        discard;
    }
    return 1.0;
}
