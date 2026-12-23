use crate::image_util::{
    ColorRGB, Image1, Image8, ImageRGB, LRect, blend_channel, inv_bilinear, quantize_555_trunc,
};
use crate::geometry::{Vec2, lerp_f32};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Ink {
    Copy = 0,
    BackgroundTransparent = 36,
    Darkest = 39,
}

#[derive(Clone, Copy)]
pub(crate) struct CopyParams<'a> {
    pub ink: Ink,
    pub blend: f32,
    pub color: Option<ColorRGB>,
    pub mask: Option<&'a Image1>,
}

impl<'a> CopyParams<'a> {
    pub fn new(ink: Ink, color: Option<ColorRGB>) -> Self {
        Self {
            ink,
            blend: 1.0,
            color,
            mask: None,
        }
    }

    pub fn with_mask(mut self, mask: &'a Image1) -> Self {
        self.mask = Some(mask);
        self
    }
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
    src.data[(img_row + img_x) as usize]
}

fn mask_skips(mask: &Image1, s: f32, t: f32, src_width: usize, src_height: usize) -> bool {
    let mask_x = (s * src_width as f32) as i32;
    let mask_y = (t * src_height as f32) as i32;
    if mask_x < 0 || mask_y < 0 || mask_x >= mask.width as i32 || mask_y >= mask.height as i32 {
        return true;
    }
    mask.get(mask_x, mask_y)
}

fn resolve_color(
    color: ColorRGB,
    fg: ColorRGB,
    blend: f32,
    existing: ColorRGB,
    ink: Ink,
) -> ColorRGB {
    let mut r = (color.r as i32 + fg.r as i32).min(255);
    let mut g = (color.g as i32 + fg.g as i32).min(255);
    let mut b = (color.b as i32 + fg.b as i32).min(255);
    if blend != 1.0 {
        r = blend_channel(r, existing.r as i32, blend);
        g = blend_channel(g, existing.g as i32, blend);
        b = blend_channel(b, existing.b as i32, blend);
    } else if ink == Ink::Darkest {
        r = r.min(existing.r as i32);
        g = g.min(existing.g as i32);
        b = b.min(existing.b as i32);
    }
    ColorRGB::new(r as u8, g as u8, b as u8)
}

pub(crate) fn copy_pixels32(
    dst: &mut ImageRGB,
    src: &ImageRGB,
    dst_rect: LRect,
    src_rect: LRect,
    p: &CopyParams<'_>,
) {
    if dst_rect.l > dst.width as i32
        || dst_rect.t > dst.height as i32
        || dst_rect.r < 0
        || dst_rect.b < 0
    {
        return;
    }
    let src_box = calc_src_box(src, src_rect);
    let (mut s, mut t, inc_s, inc_t) =
        calc_sample_coords(src_box, dst_rect.l, dst_rect.t, dst_rect.r, dst_rect.b);
    let (mut dl, mut dr) = (dst_rect.l, dst_rect.r);
    let (mut dt, mut db) = (dst_rect.t, dst_rect.b);
    clamp_dst(&mut dl, &mut dr, &mut s, inc_s, dst.width as i32);
    clamp_dst(&mut dt, &mut db, &mut t, inc_t, dst.height as i32);
    let transparent = p.ink == Ink::BackgroundTransparent;
    let fg = p.color.unwrap_or(ColorRGB::BLACK);
    let src_w = src.width as i32;
    let src_h = src.height as i32;
    let dst_w = dst.width as i32;
    let mut y = dt;
    while y < db {
        let img_row = (t * src_h as f32) as i32 * src_w;
        let mut x = dl;
        let mut s_now = s;
        while x < dr {
            let masked = p
                .mask
                .is_some_and(|mask| mask_skips(mask, s_now, t, src.width, src.height));
            if !masked {
                let color = sample32(src, s_now, t, img_row);
                if !(transparent && color == ColorRGB::WHITE) {
                    let index = (dst_w * y + x) as usize;
                    dst.data[index] = resolve_color(color, fg, p.blend, dst.data[index], p.ink);
                }
            }
            x += 1;
            s_now += inc_s;
        }
        y += 1;
        t += inc_t;
    }
}

pub(crate) fn copy_pixels32_quad(
    dst: &mut ImageRGB,
    src: &ImageRGB,
    quad: [Vec2; 4],
    src_rect: LRect,
    p: &CopyParams<'_>,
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
    let transparent = p.ink == Ink::BackgroundTransparent;
    let fg = p.color.unwrap_or(ColorRGB::BLACK);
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
            if transparent && color == ColorRGB::WHITE {
                continue;
            }
            let index = y as usize * dst.width + x as usize;
            dst.data[index] = resolve_color(color, fg, p.blend, dst.data[index], p.ink);
        }
    }
}

/// Copy an RGB prop/image quad into an 8-bit effect-color gradient image.
/// C# uses ink 39 (`Darkest`) for these copies, retaining the red channel as
/// the gradient mask.
pub(crate) fn copy_pixels32_quad_to_gradient(
    dst: &mut Image8,
    src: &ImageRGB,
    quad: [Vec2; 4],
    src_rect: LRect,
    ink: Ink,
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
                r = blend_channel(r, dst.data[index] as i32, blend);
            } else if ink == Ink::Darkest {
                r = r.min(dst.data[index] as i32);
            }
            dst.data[index] = quantize_555_trunc(r.clamp(0, 255) as u8);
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
                src.data[(sy * src.height as f32) as usize * src.width
                    + (sx * src.width as f32) as usize]
            };
            dst.data[y as usize * dst.width + x as usize] = value;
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
    let mut y = dt;
    while y < db {
        let mut x = dl;
        let mut s_now = s;
        while x < dr {
            if !mask_skips(mask, s_now, t, src.width, src.height) {
                let value = if s_now < 0.0 || s_now >= 1.0 || t < 0.0 || t >= 1.0 {
                    255
                } else {
                    src.data[(t * src.height as f32) as usize * src.width
                        + (s_now * src.width as f32) as usize]
                };
                dst.data[y as usize * dst.width + x as usize] = value;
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

fn bit_color(white: bool) -> ColorRGB {
    if white {
        ColorRGB::WHITE
    } else {
        ColorRGB::BLACK
    }
}

pub(crate) fn copy_image1_to_image1(
    dst: &mut Image1,
    src: &Image1,
    dst_rect: LRect,
    src_rect: LRect,
    p: &CopyParams<'_>,
) {
    let fg = p.color.unwrap_or(ColorRGB::BLACK);
    let transparent = p.ink == Ink::BackgroundTransparent;
    if equal_size(src_rect, dst_rect) {
        let dl = dst_rect.l.max(0);
        let dr = dst_rect.r.min(dst.width as i32);
        let dt = dst_rect.t.max(0);
        let db = dst_rect.b.min(dst.height as i32);
        for y in dt..db {
            let sy = src_rect.t + (y - dst_rect.t);
            for x in dl..dr {
                let sx = src_rect.l + (x - dst_rect.l);
                let source_white = src.get(sx, sy);
                if transparent && source_white {
                    continue;
                }
                let result = resolve_color(
                    bit_color(source_white),
                    fg,
                    p.blend,
                    bit_color(dst.get(x, y)),
                    p.ink,
                );
                dst.set(x, y, result == ColorRGB::WHITE);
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
            let source_white = sample_bit(src, s, t);
            if !(transparent && source_white) {
                let result = resolve_color(
                    bit_color(source_white),
                    fg,
                    p.blend,
                    bit_color(dst.get(x, y)),
                    p.ink,
                );
                dst.set(x, y, result == ColorRGB::WHITE);
            }
            s += grid.inc_s;
        }
        t += grid.inc_t;
    }
}

pub(crate) fn copy_image1_to_image8(
    dst: &mut Image8,
    src: &Image1,
    dst_rect: LRect,
    src_rect: LRect,
    p: &CopyParams<'_>,
) {
    let fg = p.color.unwrap_or(ColorRGB::BLACK);
    let transparent = p.ink == Ink::BackgroundTransparent;
    if equal_size(src_rect, dst_rect) {
        let dl = dst_rect.l.max(0);
        let dr = dst_rect.r.min(dst.width as i32);
        let dt = dst_rect.t.max(0);
        let db = dst_rect.b.min(dst.height as i32);
        for y in dt..db {
            let sy = src_rect.t + (y - dst_rect.t);
            for x in dl..dr {
                let sx = src_rect.l + (x - dst_rect.l);
                let source_white = src.get(sx, sy);
                if transparent && source_white {
                    continue;
                }
                let index = y as usize * dst.width + x as usize;
                let result = resolve_color(
                    bit_color(source_white),
                    fg,
                    p.blend,
                    palette8_color(dst.data[index]),
                    p.ink,
                );
                dst.data[index] = palette8_index(result);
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
            let source_white = sample_bit(src, s, t);
            if !(transparent && source_white) {
                let index = y as usize * dst.width + x as usize;
                let result = resolve_color(
                    bit_color(source_white),
                    fg,
                    p.blend,
                    palette8_color(dst.data[index]),
                    p.ink,
                );
                dst.data[index] = palette8_index(result);
            }
            s += grid.inc_s;
        }
        t += grid.inc_t;
    }
}

pub(crate) fn copy_image1_to_image32(
    dst: &mut ImageRGB,
    src: &Image1,
    dst_rect: LRect,
    src_rect: LRect,
    p: &CopyParams<'_>,
) {
    let fg = p.color.unwrap_or(ColorRGB::BLACK);
    let transparent = p.ink == Ink::BackgroundTransparent;
    if equal_size(src_rect, dst_rect) {
        let dl = dst_rect.l.max(0);
        let dr = dst_rect.r.min(dst.width as i32);
        let dt = dst_rect.t.max(0);
        let db = dst_rect.b.min(dst.height as i32);
        for y in dt..db {
            let sy = src_rect.t + (y - dst_rect.t);
            for x in dl..dr {
                let sx = src_rect.l + (x - dst_rect.l);
                let source_white = src.get(sx, sy);
                if transparent && source_white {
                    continue;
                }
                let index = y as usize * dst.width + x as usize;
                dst.data[index] =
                    resolve_color(bit_color(source_white), fg, p.blend, dst.data[index], p.ink);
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
            let source_white = sample_bit(src, s, t);
            if !(transparent && source_white) {
                let index = y as usize * dst.width + x as usize;
                dst.data[index] =
                    resolve_color(bit_color(source_white), fg, p.blend, dst.data[index], p.ink);
            }
            s += grid.inc_s;
        }
        t += grid.inc_t;
    }
}

pub(crate) fn copy_palette8_to_image32(
    dst: &mut ImageRGB,
    src: &Image8,
    dst_rect: LRect,
    src_rect: LRect,
    p: &CopyParams<'_>,
) {
    let fg = p.color.unwrap_or(ColorRGB::BLACK);
    let transparent = p.ink == Ink::BackgroundTransparent;
    if equal_size(src_rect, dst_rect) {
        let dl = dst_rect.l.max(0);
        let dr = dst_rect.r.min(dst.width as i32);
        let dt = dst_rect.t.max(0);
        let db = dst_rect.b.min(dst.height as i32);
        for y in dt..db {
            let sy = src_rect.t + (y - dst_rect.t);
            for x in dl..dr {
                let sx = src_rect.l + (x - dst_rect.l);
                let color = if sx < 0 || sy < 0 || sx >= src.width as i32 || sy >= src.height as i32
                {
                    ColorRGB::WHITE
                } else {
                    palette8_color(src.data[sy as usize * src.width + sx as usize])
                };
                if transparent && color == ColorRGB::WHITE {
                    continue;
                }
                let index = y as usize * dst.width + x as usize;
                dst.data[index] = resolve_color(color, fg, p.blend, dst.data[index], p.ink);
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
            let color = if s < 0.0 || s >= 1.0 || t < 0.0 || t >= 1.0 {
                ColorRGB::WHITE
            } else {
                palette8_color(
                    src.data[(t * src.height as f32) as usize * src.width
                        + (s * src.width as f32) as usize],
                )
            };
            if !(transparent && color == ColorRGB::WHITE) {
                let index = y as usize * dst.width + x as usize;
                dst.data[index] = resolve_color(color, fg, p.blend, dst.data[index], p.ink);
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
