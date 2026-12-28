use crate::image_util::{
    ColorRGB, Image1, Image8, ImageRGB, LRect, blend_channel, equal_size_region, inv_bilinear,
    quantize_555_trunc,
};
use crate::geometry::{Vec2, lerp_f32};
use rayon::prelude::*;

/// Compile-time white-transparency policy for the shared blit loops. The
/// public functions below are split by behaviour, so callers never pass an
/// ink/mode value.
trait CopyMode {
    const SKIP_WHITE: bool;
}

struct Opaque;
struct Transparent;

impl CopyMode for Opaque {
    const SKIP_WHITE: bool = false;
}

impl CopyMode for Transparent {
    const SKIP_WHITE: bool = true;
}

pub(crate) fn palette8_color(index: u8) -> ColorRGB {
    match index {
        0 => ColorRGB::WHITE,
        6 => ColorRGB::RED,
        255 => ColorRGB::BLACK,
        _ => ColorRGB::WHITE,
    }
}

fn palette8_index(color: ColorRGB) -> u8 {
    match (color.r, color.g, color.b) {
        (255, 0, 0) => 6,
        (0, 0, 0) => 255,
        _ => 0,
    }
}

fn calc_src_box(src: &ImageRGB, src_rect: LRect) -> (f32, f32, f32, f32) {
    calc_src_box_dims(src.width, src.height, src_rect)
}

fn calc_src_box_dims(width: usize, height: usize, rect: LRect) -> (f32, f32, f32, f32) {
    (
        rect.l as f32 / width as f32,
        rect.t as f32 / height as f32,
        rect.r as f32 / width as f32,
        rect.b as f32 / height as f32,
    )
}

fn calc_sample_coords(
    src_box: (f32, f32, f32, f32),
    dst_l: i32,
    dst_t: i32,
    dst_r: i32,
    dst_b: i32,
) -> (f32, f32, f32, f32) {
    let (src_l, src_t, src_r, src_b) = src_box;
    let src_w = src_r - src_l;
    let src_h = src_b - src_t;
    let dst_w = (dst_r - dst_l) as f32;
    let dst_h = (dst_b - dst_t) as f32;
    (
        src_w / (dst_w * 2.0) + src_l,
        src_h / (dst_h * 2.0) + src_t,
        src_w / dst_w,
        src_h / dst_h,
    )
}

fn clamp_dst(dst0: &mut i32, dst1: &mut i32, init_tex: &mut f32, inc_src_tex: f32, dst_img: i32) {
    if *dst0 < 0 {
        *init_tex += -*dst0 as f32 * inc_src_tex;
        *dst0 = 0;
    }
    *dst1 = (*dst1).min(dst_img);
}

fn sample32(src: &ImageRGB, s: f32, t: f32, img_row: i32) -> ColorRGB {
    if s < 0.0 || s >= 1.0 || t < 0.0 || t >= 1.0 {
        return ColorRGB::WHITE;
    }
    let img_x = (s * src.width as f32) as i32;
    src.pixels()[(img_row + img_x) as usize]
}

fn mask_skips(mask: &Image1, s: f32, t: f32, src_width: usize, src_height: usize) -> bool {
    let mask_x = (s * src_width as f32) as i32;
    let mask_y = (t * src_height as f32) as i32;
    if mask_x < 0 || mask_y < 0 || mask_x >= mask.width as i32 || mask_y >= mask.height as i32 {
        return true;
    }
    mask.get(mask_x, mask_y)
}

#[inline]
fn add_color(a: ColorRGB, b: ColorRGB) -> ColorRGB {
    ColorRGB::new(
        a.r.saturating_add(b.r),
        a.g.saturating_add(b.g),
        a.b.saturating_add(b.b),
    )
}

/// Same-size pixels32 blit: an integer translation with no resampling. The
/// destination and source rectangles have already been clipped by
/// [`equal_size_region`], so the inner loops need no bounds checks.
#[allow(clippy::too_many_arguments)]
fn copy_pixels32_same_size<M: CopyMode>(
    dst: &mut ImageRGB,
    src: &ImageRGB,
    dl: usize,
    dt: usize,
    dr: usize,
    db: usize,
    sx0: usize,
    sy0: usize,
    tint: Option<ColorRGB>,
) {
    let len = dr - dl;
    let rows = db - dt;
    let dst_width = dst.width;
    let fg = tint.unwrap_or(ColorRGB::BLACK);
    let dst_data = dst.pixels_mut();
    let src_data = src.pixels();
    if !M::SKIP_WHITE && tint.is_none() {
        for y in 0..rows {
            let src_start = (sy0 + y) * src.width + sx0;
            let dst_start = (dt + y) * dst_width + dl;
            dst_data[dst_start..dst_start + len]
                .copy_from_slice(&src_data[src_start..src_start + len]);
        }
        return;
    }
    for y in 0..rows {
        let src_start = (sy0 + y) * src.width + sx0;
        let dst_start = (dt + y) * dst_width + dl;
        let src_row = &src_data[src_start..src_start + len];
        let dst_row = &mut dst_data[dst_start..dst_start + len];
        for (d, s) in dst_row.iter_mut().zip(src_row) {
            if M::SKIP_WHITE && *s == ColorRGB::WHITE {
                continue;
            }
            *d = add_color(*s, fg);
        }
    }
}

fn copy_pixels32_impl<M: CopyMode>(
    dst: &mut ImageRGB,
    src: &ImageRGB,
    dst_rect: LRect,
    src_rect: LRect,
    tint: Option<ColorRGB>,
    mask: Option<&Image1>,
) {
    if dst_rect.l > dst.width as i32
        || dst_rect.t > dst.height as i32
        || dst_rect.r < 0
        || dst_rect.b < 0
    {
        return;
    }
    if mask.is_none() {
        if let Some((dl, dt, dr, db, sx0, sy0)) = equal_size_region(
            dst.width,
            dst.height,
            src.width,
            src.height,
            dst_rect,
            src_rect,
        ) {
            // Transparent copies skip out-of-bounds source pixels because
            // `sample32` reports them as white. Opaque copies would write white
            // there, so only take the clipped fast path when the source
            // rectangle is fully inside the source image.
            let source_in_bounds = src_rect.l >= 0
                && src_rect.t >= 0
                && src_rect.r <= src.width as i32
                && src_rect.b <= src.height as i32;
            if M::SKIP_WHITE || source_in_bounds {
                copy_pixels32_same_size::<M>(dst, src, dl, dt, dr, db, sx0, sy0, tint);
                return;
            }
        }
    }
    let src_box = calc_src_box(src, src_rect);
    let (mut s, mut t, inc_s, inc_t) =
        calc_sample_coords(src_box, dst_rect.l, dst_rect.t, dst_rect.r, dst_rect.b);
    let (mut dl, mut dr) = (dst_rect.l, dst_rect.r);
    let (mut dt, mut db) = (dst_rect.t, dst_rect.b);
    clamp_dst(&mut dl, &mut dr, &mut s, inc_s, dst.width as i32);
    clamp_dst(&mut dt, &mut db, &mut t, inc_t, dst.height as i32);
    let transparent = M::SKIP_WHITE;
    let fg = tint.unwrap_or(ColorRGB::BLACK);
    let src_width = src.width;
    let src_height = src.height;
    let dst_width = dst.width;
    let src_w = src_width as i32;
    let src_h = src_height as i32;
    let dst_data = dst.pixels_mut();
    let src_data = src.pixels();
    let mut y = dt;
    while y < db {
        let img_row = (t * src_h as f32) as i32 * src_w;
        let mut x = dl;
        let mut s_now = s;
        while x < dr {
            let masked =
                mask.is_some_and(|mask| mask_skips(mask, s_now, t, src_width, src_height));
            if !masked {
                let color = if s_now < 0.0 || s_now >= 1.0 || t < 0.0 || t >= 1.0 {
                    ColorRGB::WHITE
                } else {
                    src_data[(img_row + (s_now * src_width as f32) as i32) as usize]
                };
                if !(transparent && color == ColorRGB::WHITE) {
                    dst_data[y as usize * dst_width + x as usize] = add_color(color, fg);
                }
            }
            x += 1;
            s_now += inc_s;
        }
        y += 1;
        t += inc_t;
    }
}

/// Opaque rectangle copy: writes the source pixels (plus an optional tint) over
/// the destination.
pub(crate) fn copy_pixels32(
    dst: &mut ImageRGB,
    src: &ImageRGB,
    dst_rect: LRect,
    src_rect: LRect,
    tint: Option<ColorRGB>,
) {
    copy_pixels32_impl::<Opaque>(dst, src, dst_rect, src_rect, tint, None);
}

/// Opaque rectangle copy with a 1-bit mask; masked-out destination pixels are
/// left untouched.
pub(crate) fn copy_pixels32_masked(
    dst: &mut ImageRGB,
    src: &ImageRGB,
    dst_rect: LRect,
    src_rect: LRect,
    tint: Option<ColorRGB>,
    mask: &Image1,
) {
    copy_pixels32_impl::<Opaque>(dst, src, dst_rect, src_rect, tint, Some(mask));
}

/// Rectangle copy that treats white source pixels as transparent.
pub(crate) fn copy_pixels32_transparent(
    dst: &mut ImageRGB,
    src: &ImageRGB,
    dst_rect: LRect,
    src_rect: LRect,
    tint: Option<ColorRGB>,
) {
    copy_pixels32_impl::<Transparent>(dst, src, dst_rect, src_rect, tint, None);
}

/// White-transparent rectangle copy with a 1-bit mask.
pub(crate) fn copy_pixels32_transparent_masked(
    dst: &mut ImageRGB,
    src: &ImageRGB,
    dst_rect: LRect,
    src_rect: LRect,
    tint: Option<ColorRGB>,
    mask: &Image1,
) {
    copy_pixels32_impl::<Transparent>(dst, src, dst_rect, src_rect, tint, Some(mask));
}

fn copy_pixels32_quad_impl<M: CopyMode>(
    dst: &mut ImageRGB,
    src: &ImageRGB,
    quad: [Vec2; 4],
    src_rect: LRect,
    tint: Option<ColorRGB>,
) {
    let src_box = calc_src_box(src, src_rect);
    let [a, b, c, d] = quad;
    let min_x = a.x.min(b.x).min(c.x).min(d.x);
    let min_y = a.y.min(b.y).min(c.y).min(d.y);
    let max_x = a.x.max(b.x).max(c.x).max(d.x);
    let max_y = a.y.max(b.y).max(c.y).max(d.y);
    let bound_l = (min_x as i32).clamp(0, dst.width as i32);
    let bound_t = (min_y as i32).clamp(0, dst.height as i32);
    let bound_r = (max_x.ceil() as i32).clamp(0, dst.width as i32);
    let bound_b = (max_y.ceil() as i32).clamp(0, dst.height as i32);
    let transparent = M::SKIP_WHITE;
    let fg = tint.unwrap_or(ColorRGB::BLACK);
    let k1 = c - d + a - b;
    let k2 = -4.0 * k1.cross(d - a);
    let k3 = (a - d).cross(b - a);
    let k4 = b - a;
    let k5 = d - a;
    let dst_width = dst.width;
    let src_width = src.width;
    let src_height = src.height;
    let dst_data = dst.pixels_mut();
    let src_data = src.pixels();
    for y in bound_t..bound_b {
        for x in bound_l..bound_r {
            let point = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
            let st = inv_bilinear(point, a, k1, k2, k3, k4, k5);
            if (st.x - 0.5).abs().max((st.y - 0.5).abs()) >= 0.5 {
                continue;
            }
            let sx = lerp_f32(src_box.0, src_box.2, st.x);
            let sy = lerp_f32(src_box.1, src_box.3, st.y);
            let color = if sx < 0.0 || sx >= 1.0 || sy < 0.0 || sy >= 1.0 {
                ColorRGB::WHITE
            } else {
                src_data[(sy * src_height as f32) as usize * src_width
                    + (sx * src_width as f32) as usize]
            };
            if transparent && color == ColorRGB::WHITE {
                continue;
            }
            let index = y as usize * dst_width + x as usize;
            dst_data[index] = add_color(color, fg);
        }
    }
}

/// Opaque quad copy.
pub(crate) fn copy_pixels32_quad(
    dst: &mut ImageRGB,
    src: &ImageRGB,
    quad: [Vec2; 4],
    src_rect: LRect,
    tint: Option<ColorRGB>,
) {
    copy_pixels32_quad_impl::<Opaque>(dst, src, quad, src_rect, tint);
}

/// Quad copy that treats white source pixels as transparent.
pub(crate) fn copy_pixels32_quad_transparent(
    dst: &mut ImageRGB,
    src: &ImageRGB,
    quad: [Vec2; 4],
    src_rect: LRect,
    tint: Option<ColorRGB>,
) {
    copy_pixels32_quad_impl::<Transparent>(dst, src, quad, src_rect, tint);
}

/// Copy an RGB prop/image quad into an 8-bit effect-color gradient image.
/// This is the legacy C# darkest-ink operation: the red channel is combined
/// with the existing gradient by taking the darker value, retaining the red
/// channel as the gradient mask.
pub(crate) fn copy_pixels32_quad_to_gradient(
    dst: &mut Image8,
    src: &ImageRGB,
    quad: [Vec2; 4],
    src_rect: LRect,
    blend: f32,
    white_blend: f32,
) {
    let src_box = calc_src_box(src, src_rect);
    let [a, b, c, d] = quad;
    let min_x = a.x.min(b.x).min(c.x).min(d.x);
    let min_y = a.y.min(b.y).min(c.y).min(d.y);
    let max_x = a.x.max(b.x).max(c.x).max(d.x);
    let max_y = a.y.max(b.y).max(c.y).max(d.y);
    let bound_l = (min_x as i32).clamp(0, dst.width as i32);
    let bound_t = (min_y as i32).clamp(0, dst.height as i32);
    let bound_r = (max_x.ceil() as i32).clamp(0, dst.width as i32);
    let bound_b = (max_y.ceil() as i32).clamp(0, dst.height as i32);
    let k1 = c - d + a - b;
    let k2 = -4.0 * k1.cross(d - a);
    let k3 = (a - d).cross(b - a);
    let k4 = b - a;
    let k5 = d - a;
    for y in bound_t..bound_b {
        for x in bound_l..bound_r {
            let point = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
            let st = inv_bilinear(point, a, k1, k2, k3, k4, k5);
            if (st.x - 0.5).abs().max((st.y - 0.5).abs()) >= 0.5 {
                continue;
            }
            let sx = lerp_f32(src_box.0, src_box.2, st.x);
            let sy = lerp_f32(src_box.1, src_box.3, st.y);
            let img_row = (sy * src.height as f32) as i32 * src.width as i32;
            let color = sample32(src, sx, sy, img_row);
            // Gradient layers are B5G5R5A1 images. The final color stage reads
            // their red channel, and ImageSharp truncates each channel to five
            // bits when converting from Bgra32.
            let mut r = color.r as i32;
            if white_blend < 1.0 {
                r = blend_channel(255, r, 1.0 - white_blend);
            }
            let index = y as usize * dst.width + x as usize;
            if blend != 1.0 {
                r = blend_channel(r, dst.pixels()[index] as i32, blend);
            } else {
                r = r.min(dst.pixels()[index] as i32);
            }
            dst.set_pixel(x, y, quantize_555_trunc(r.clamp(0, 255) as u8));
        }
    }
}

pub(crate) fn copy_gradient_quad(dst: &mut Image8, src: &Image8, quad: [Vec2; 4], src_rect: LRect) {
    let src_box = calc_src_box_dims(src.width, src.height, src_rect);
    let [a, b, c, d] = quad;
    let min_x = a.x.min(b.x).min(c.x).min(d.x);
    let min_y = a.y.min(b.y).min(c.y).min(d.y);
    let max_x = a.x.max(b.x).max(c.x).max(d.x);
    let max_y = a.y.max(b.y).max(c.y).max(d.y);
    let bound_l = (min_x as i32).clamp(0, dst.width as i32);
    let bound_t = (min_y as i32).clamp(0, dst.height as i32);
    let bound_r = (max_x.ceil() as i32).clamp(0, dst.width as i32);
    let bound_b = (max_y.ceil() as i32).clamp(0, dst.height as i32);
    let k1 = c - d + a - b;
    let k2 = -4.0 * k1.cross(d - a);
    let k3 = (a - d).cross(b - a);
    let k4 = b - a;
    let k5 = d - a;
    let dst_width = dst.width;
    let src_width = src.width;
    let src_height = src.height;
    let dst_data = dst.pixels_mut();
    let src_data = src.pixels();
    for y in bound_t..bound_b {
        for x in bound_l..bound_r {
            let point = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
            let st = inv_bilinear(point, a, k1, k2, k3, k4, k5);
            if (st.x - 0.5).abs().max((st.y - 0.5).abs()) >= 0.5 {
                continue;
            }
            let sx = lerp_f32(src_box.0, src_box.2, st.x);
            let sy = lerp_f32(src_box.1, src_box.3, st.y);
            let value = if sx < 0.0 || sx >= 1.0 || sy < 0.0 || sy >= 1.0 {
                255
            } else {
                src_data[(sy * src_height as f32) as usize * src_width
                    + (sx * src_width as f32) as usize]
            };
            dst_data[y as usize * dst_width + x as usize] = value;
        }
    }
}

pub(crate) fn copy_gradient_masked(
    dst: &mut Image8,
    src: &Image8,
    dst_rect: LRect,
    src_rect: LRect,
    mask: &Image1,
) {
    if dst_rect.l > dst.width as i32
        || dst_rect.t > dst.height as i32
        || dst_rect.r < 0
        || dst_rect.b < 0
    {
        return;
    }
    let src_box = calc_src_box_dims(src.width, src.height, src_rect);
    let (mut s, mut t, inc_s, inc_t) =
        calc_sample_coords(src_box, dst_rect.l, dst_rect.t, dst_rect.r, dst_rect.b);
    let (mut dl, mut dr) = (dst_rect.l, dst_rect.r);
    let (mut dt, mut db) = (dst_rect.t, dst_rect.b);
    clamp_dst(&mut dl, &mut dr, &mut s, inc_s, dst.width as i32);
    clamp_dst(&mut dt, &mut db, &mut t, inc_t, dst.height as i32);
    let src_width = src.width;
    let src_height = src.height;
    let mask_width = mask.width;
    let mask_height = mask.height;
    let dst_width = dst.width;
    let dst_data = dst.pixels_mut();
    let src_data = src.pixels();
    let mask_data = mask.pixels();
    let mut y = dt;
    while y < db {
        let mask_y = (t * src_height as f32) as i32;
        let src_y = (t * src_height as f32) as usize;
        let mut x = dl;
        let mut s_now = s;
        while x < dr {
            let mask_x = (s_now * src_width as f32) as i32;
            let blocked = mask_x < 0
                || mask_y < 0
                || mask_x >= mask_width as i32
                || mask_y >= mask_height as i32
                || mask_data[mask_y as usize * mask_width + mask_x as usize];
            if !blocked {
                let value = if s_now < 0.0 || s_now >= 1.0 || t < 0.0 || t >= 1.0 {
                    255
                } else {
                    src_data[src_y * src_width + (s_now * src_width as f32) as usize]
                };
                dst_data[y as usize * dst_width + x as usize] = value;
            }
            x += 1;
            s_now += inc_s;
        }
        y += 1;
        t += inc_t;
    }
}

#[derive(Clone, Copy)]
struct SampleGrid {
    dl: i32,
    dr: i32,
    dt: i32,
    db: i32,
    init_s: f32,
    init_t: f32,
    inc_s: f32,
    inc_t: f32,
}

fn sample_bit(src: &Image1, s: f32, t: f32) -> bool {
    if s < 0.0 || s >= 1.0 || t < 0.0 || t >= 1.0 {
        return true;
    }
    src.get(
        (s * src.width as f32) as i32,
        (t * src.height as f32) as i32,
    )
}

/// Opaque 1-bit copy. Out-of-bounds source pixels are white, matching the
/// original `src.get` semantics.
pub(crate) fn copy_image1_to_image1(
    dst: &mut Image1,
    src: &Image1,
    dst_rect: LRect,
    src_rect: LRect,
) {
    if equal_size(src_rect, dst_rect) {
        let dl = dst_rect.l.max(0);
        let dr = dst_rect.r.min(dst.width as i32);
        let dt = dst_rect.t.max(0);
        let db = dst_rect.b.min(dst.height as i32);
        for y in dt..db {
            let sy = src_rect.t + (y - dst_rect.t);
            for x in dl..dr {
                let sx = src_rect.l + (x - dst_rect.l);
                dst.set_pixel(x, y, src.get(sx, sy));
            }
        }
        return;
    }
    let Some(grid) = sample_grid(
        src.width, src.height, dst.width, dst.height, dst_rect, src_rect,
    ) else {
        return;
    };
    let mut t = grid.init_t;
    for y in grid.dt..grid.db {
        let mut s = grid.init_s;
        for x in grid.dl..grid.dr {
            dst.set_pixel(x, y, sample_bit(src, s, t));
            s += grid.inc_s;
        }
        t += grid.inc_t;
    }
}

/// White-transparent 1-bit copy. Source black pixels write a constant value
/// derived from `tint`; source white pixels leave the destination unchanged.
pub(crate) fn copy_image1_to_image1_transparent(
    dst: &mut Image1,
    src: &Image1,
    dst_rect: LRect,
    src_rect: LRect,
    tint: ColorRGB,
) {
    let written = tint == ColorRGB::WHITE;
    if let Some((dl, dt, dr, db, sx0, sy0)) = equal_size_region(
        dst.width,
        dst.height,
        src.width,
        src.height,
        dst_rect,
        src_rect,
    ) {
        let len = dr - dl;
        let dst_width = dst.width;
        let dst_data = dst.pixels_mut();
        let src_data = src.pixels();
        for y in 0..db - dt {
            let src_start = (sy0 + y) * src.width + sx0;
            let dst_start = (dt + y) * dst_width + dl;
            let src_row = &src_data[src_start..src_start + len];
            let dst_row = &mut dst_data[dst_start..dst_start + len];
            for (d, s) in dst_row.iter_mut().zip(src_row) {
                if !*s {
                    *d = written;
                }
            }
        }
        return;
    }
    let Some(grid) = sample_grid(
        src.width, src.height, dst.width, dst.height, dst_rect, src_rect,
    ) else {
        return;
    };
    let mut t = grid.init_t;
    for y in grid.dt..grid.db {
        let mut s = grid.init_s;
        for x in grid.dl..grid.dr {
            if !sample_bit(src, s, t) {
                dst.set_pixel(x, y, written);
            }
            s += grid.inc_s;
        }
        t += grid.inc_t;
    }
}

/// Parallel row split of `copy_image1_to_image1_transparent` used by the
/// multithreaded light benchmark. Falls back to the sequential sampler for
/// non-equal-size, resampling copies.
pub(crate) fn copy_image1_to_image1_transparent_par(
    dst: &mut Image1,
    src: &Image1,
    dst_rect: LRect,
    src_rect: LRect,
    tint: ColorRGB,
) {
    let Some((dl, dt, dr, db, sx0, sy0)) = equal_size_region(
        dst.width, dst.height, src.width, src.height, dst_rect, src_rect,
    ) else {
        copy_image1_to_image1_transparent(dst, src, dst_rect, src_rect, tint);
        return;
    };
    let written = tint == ColorRGB::WHITE;
    let width = dst.width;
    let len = dr - dl;
    let src_width = src.width;
    let src_data = src.pixels();
    dst.pixels_mut()[dt * width..db * width]
        .par_chunks_mut(width)
        .enumerate()
        .for_each(|(row, dst_row)| {
            let sy = sy0 + row;
            let src_start = sy * src_width + sx0;
            let src_row = &src_data[src_start..src_start + len];
            for (d, s) in dst_row[dl..dr].iter_mut().zip(src_row) {
                if !*s {
                    *d = written;
                }
            }
        });
}

/// Parallel row split of `copy_image1_to_image8_transparent` used by the
/// multithreaded light benchmark. Falls back to the sequential sampler for
/// non-equal-size, resampling copies.
pub(crate) fn copy_image1_to_image8_transparent_par(
    dst: &mut Image8,
    src: &Image1,
    dst_rect: LRect,
    src_rect: LRect,
    tint: ColorRGB,
) {
    let Some((dl, dt, dr, db, sx0, sy0)) = equal_size_region(
        dst.width, dst.height, src.width, src.height, dst_rect, src_rect,
    ) else {
        copy_image1_to_image8_transparent(dst, src, dst_rect, src_rect, tint);
        return;
    };
    let written = palette8_index(tint);
    let width = dst.width;
    let len = dr - dl;
    let src_width = src.width;
    let src_data = src.pixels();
    dst.pixels_mut()[dt * width..db * width]
        .par_chunks_mut(width)
        .enumerate()
        .for_each(|(row, dst_row)| {
            let sy = sy0 + row;
            let src_start = sy * src_width + sx0;
            let src_row = &src_data[src_start..src_start + len];
            for (d, s) in dst_row[dl..dr].iter_mut().zip(src_row) {
                if !*s {
                    *d = written;
                }
            }
        });
}

pub(crate) fn copy_image1_to_image8_transparent(
    dst: &mut Image8,
    src: &Image1,
    dst_rect: LRect,
    src_rect: LRect,
    tint: ColorRGB,
) {
    let written = palette8_index(tint);
    if let Some((dl, dt, dr, db, sx0, sy0)) = equal_size_region(
        dst.width,
        dst.height,
        src.width,
        src.height,
        dst_rect,
        src_rect,
    ) {
        let len = dr - dl;
        let dst_width = dst.width;
        let dst_data = dst.pixels_mut();
        let src_data = src.pixels();
        for y in 0..db - dt {
            let src_start = (sy0 + y) * src.width + sx0;
            let dst_start = (dt + y) * dst_width + dl;
            let src_row = &src_data[src_start..src_start + len];
            let dst_row = &mut dst_data[dst_start..dst_start + len];
            for (d, s) in dst_row.iter_mut().zip(src_row) {
                if !*s {
                    *d = written;
                }
            }
        }
        return;
    }
    let Some(grid) = sample_grid(
        src.width, src.height, dst.width, dst.height, dst_rect, src_rect,
    ) else {
        return;
    };
    let mut t = grid.init_t;
    for y in grid.dt..grid.db {
        let mut s = grid.init_s;
        for x in grid.dl..grid.dr {
            if !sample_bit(src, s, t) {
                dst.set_pixel(x, y, written);
            }
            s += grid.inc_s;
        }
        t += grid.inc_t;
    }
}

pub(crate) fn copy_image1_to_image32_transparent(
    dst: &mut ImageRGB,
    src: &Image1,
    dst_rect: LRect,
    src_rect: LRect,
    tint: ColorRGB,
) {
    if let Some((dl, dt, dr, db, sx0, sy0)) = equal_size_region(
        dst.width,
        dst.height,
        src.width,
        src.height,
        dst_rect,
        src_rect,
    ) {
        let len = dr - dl;
        let dst_width = dst.width;
        let dst_data = dst.pixels_mut();
        let src_data = src.pixels();
        for y in 0..db - dt {
            let src_start = (sy0 + y) * src.width + sx0;
            let dst_start = (dt + y) * dst_width + dl;
            let src_row = &src_data[src_start..src_start + len];
            let dst_row = &mut dst_data[dst_start..dst_start + len];
            for (d, s) in dst_row.iter_mut().zip(src_row) {
                if !*s {
                    *d = tint;
                }
            }
        }
        return;
    }
    let Some(grid) = sample_grid(
        src.width, src.height, dst.width, dst.height, dst_rect, src_rect,
    ) else {
        return;
    };
    let mut t = grid.init_t;
    for y in grid.dt..grid.db {
        let mut s = grid.init_s;
        for x in grid.dl..grid.dr {
            if !sample_bit(src, s, t) {
                dst.set_pixel(x, y, tint);
            }
            s += grid.inc_s;
        }
        t += grid.inc_t;
    }
}

pub(crate) fn copy_palette8_to_image32_transparent(
    dst: &mut ImageRGB,
    src: &Image8,
    dst_rect: LRect,
    src_rect: LRect,
) {
    if let Some((dl, dt, dr, db, sx0, sy0)) = equal_size_region(
        dst.width,
        dst.height,
        src.width,
        src.height,
        dst_rect,
        src_rect,
    ) {
        let len = dr - dl;
        let dst_width = dst.width;
        let dst_data = dst.pixels_mut();
        let src_data = src.pixels();
        for y in 0..db - dt {
            let src_start = (sy0 + y) * src.width + sx0;
            let dst_start = (dt + y) * dst_width + dl;
            let src_row = &src_data[src_start..src_start + len];
            let dst_row = &mut dst_data[dst_start..dst_start + len];
            for (d, s) in dst_row.iter_mut().zip(src_row) {
                let color = palette8_color(*s);
                if color != ColorRGB::WHITE {
                    *d = color;
                }
            }
        }
        return;
    }
    let Some(grid) = sample_grid(
        src.width, src.height, dst.width, dst.height, dst_rect, src_rect,
    ) else {
        return;
    };
    let src_width = src.width;
    let src_height = src.height;
    let dst_width = dst.width;
    let dst_data = dst.pixels_mut();
    let src_data = src.pixels();
    let mut t = grid.init_t;
    for y in grid.dt..grid.db {
        let mut s = grid.init_s;
        let row_start = y as usize * dst_width;
        for x in grid.dl..grid.dr {
            let color = if s < 0.0 || s >= 1.0 || t < 0.0 || t >= 1.0 {
                ColorRGB::WHITE
            } else {
                palette8_color(
                    src_data[(t * src_height as f32) as usize * src_width
                        + (s * src_width as f32) as usize],
                )
            };
            if color != ColorRGB::WHITE {
                dst_data[row_start + x as usize] = color;
            }
            s += grid.inc_s;
        }
        t += grid.inc_t;
    }
}

fn sample_grid(
    src_w: usize,
    src_h: usize,
    dst_w: usize,
    dst_h: usize,
    dst_rect: LRect,
    src_rect: LRect,
) -> Option<SampleGrid> {
    if dst_rect.l > dst_w as i32
        || dst_rect.t > dst_h as i32
        || dst_rect.r < 0
        || dst_rect.b < 0
        || dst_rect.r <= dst_rect.l
        || dst_rect.b <= dst_rect.t
    {
        return None;
    }
    let src_box = calc_src_box_dims(src_w, src_h, src_rect);
    let (mut init_s, mut init_t, inc_s, inc_t) =
        calc_sample_coords(src_box, dst_rect.l, dst_rect.t, dst_rect.r, dst_rect.b);
    let (mut dl, mut dr) = (dst_rect.l, dst_rect.r);
    let (mut dt, mut db) = (dst_rect.t, dst_rect.b);
    clamp_dst(&mut dl, &mut dr, &mut init_s, inc_s, dst_w as i32);
    clamp_dst(&mut dt, &mut db, &mut init_t, inc_t, dst_h as i32);
    if dl >= dr || dt >= db {
        return None;
    }
    Some(SampleGrid {
        dl,
        dr,
        dt,
        db,
        init_s,
        init_t,
        inc_s,
        inc_t,
    })
}

fn equal_size(src_rect: LRect, dst_rect: LRect) -> bool {
    dst_rect.r - dst_rect.l == src_rect.r - src_rect.l
        && dst_rect.b - dst_rect.t == src_rect.b - src_rect.t
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::image_util::{Image1, Image8, ImageRGB};

    fn src_rect(width: usize, height: usize) -> LRect {
        LRect::from_size(width, height)
    }

    #[test]
    fn same_size_pixels_copy_applies_transparency_and_tint() {
        let mut source = ImageRGB::filled(2, 2, ColorRGB::WHITE);
        source.set_pixel(1, 0, ColorRGB::RED);
        source.set_pixel(0, 1, ColorRGB::new(1, 2, 3));
        let mut dest = ImageRGB::filled(4, 4, ColorRGB::new(9, 9, 9));
        copy_pixels32_transparent(
            &mut dest,
            &source,
            LRect {
                l: 1,
                t: 1,
                r: 3,
                b: 3,
            },
            src_rect(2, 2),
            Some(ColorRGB::RED),
        );
        // White source pixels are transparent; the others are copied with red
        // added (saturating).
        assert_eq!(dest.get_pixel(1, 1), Some(ColorRGB::new(9, 9, 9)));
        assert_eq!(dest.get_pixel(2, 1), Some(ColorRGB::RED));
        assert_eq!(dest.get_pixel(1, 2), Some(ColorRGB::new(255, 2, 3)));
        assert_eq!(dest.get_pixel(2, 2), Some(ColorRGB::new(9, 9, 9)));
    }

    #[test]
    fn same_size_mask_copies_write_the_constant_tint() {
        let mut source = Image1::new(2, 2, true);
        source.set_pixel(1, 0, false);
        source.set_pixel(0, 1, false);

        let mut mask_dest = Image1::new(2, 2, false);
        copy_image1_to_image1_transparent(
            &mut mask_dest,
            &source,
            src_rect(2, 2),
            src_rect(2, 2),
            ColorRGB::WHITE,
        );
        // Source black pixels become white; source white pixels keep the
        // destination value.
        assert_eq!(mask_dest.get(0, 0), false);
        assert_eq!(mask_dest.get(1, 0), true);
        assert_eq!(mask_dest.get(0, 1), true);
        assert_eq!(mask_dest.get(1, 1), false);

        let mut gradient_dest = Image8::filled(2, 2, 9);
        copy_image1_to_image8_transparent(
            &mut gradient_dest,
            &source,
            src_rect(2, 2),
            src_rect(2, 2),
            ColorRGB::RED,
        );
        assert_eq!(gradient_dest.pixels(), &[9, 6, 6, 9]);
    }

    #[test]
    fn same_size_gradient_copy_matches_the_scaled_formula() {
        let mut source = ImageRGB::filled(2, 1, ColorRGB::WHITE);
        source.set_pixel(0, 0, ColorRGB::new(200, 0, 0));
        source.set_pixel(1, 0, ColorRGB::new(90, 0, 0));
        let mut dest = Image8::filled(2, 1, 120);
        dest.paint_gradient_rect_blend(src_rect(2, 1), &source, src_rect(2, 1), 0.5);
        // ceil/floor behavior of the shared helper: quantize_555(min(blend, existing)).
        let expected0 = crate::image_util::quantize_555(blend_channel(255, 200, 0.5).min(120) as u8);
        let expected1 = crate::image_util::quantize_555(blend_channel(255, 90, 0.5).min(120) as u8);
        assert_eq!(dest.pixels(), &[expected0, expected1]);
    }
}
