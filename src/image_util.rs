use std::fs::File;
use std::io::BufReader;
use std::path::Path;

use anyhow::{Context, Result};
use rayon::prelude::*;
pub(crate) use crate::geometry::{LRect, Vec2};

#[repr(C)]
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, bytemuck::Pod, bytemuck::Zeroable)]
pub struct ColorRGB {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl ColorRGB {
    pub const BLACK: Self = Self { r: 0, g: 0, b: 0 };
    pub const WHITE: Self = Self {
        r: 255,
        g: 255,
        b: 255,
    };
    pub const RED: Self = Self { r: 255, g: 0, b: 0 };

    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }
}

/// Dense row-major image. The pixel buffer itself is private: read it through
/// [`Image::pixels`] and update it through the mutation methods on this type.
#[derive(Clone)]
pub struct Image<T>
where
    T: Clone,
{
    pub width: usize,
    pub height: usize,
    data: Box<[T]>,
}

impl<T> Image<T>
where
    T: Clone,
{
    pub fn filled(width: usize, height: usize, filled: T) -> Self {
        Self {
            width,
            height,
            data: vec![filled; width * height].into_boxed_slice(),
        }
    }

    /// The rectangle covering the whole image.
    pub fn rect(&self) -> LRect {
        LRect::from_size(self.width, self.height)
    }

    /// Whether every pixel equals `value`. Used to skip warp/light passes that
    /// would only rewrite an already-empty image.
    pub fn is_all(&self, value: T) -> bool
    where
        T: PartialEq,
    {
        self.data.iter().all(|pixel| *pixel == value)
    }

    /// Read-only view of the row-major pixel buffer.
    #[inline]
    pub fn pixels(&self) -> &[T] {
        &self.data
    }

    /// Mutable view of the row-major pixel buffer for the central blit kernels.
    /// Prefer the bulk helpers on `Image` for ordinary code.
    #[inline]
    pub(crate) fn pixels_mut(&mut self) -> &mut [T] {
        &mut self.data
    }
}

impl<T: Copy> Image<T> {
    #[inline]
    pub fn fill(&mut self, value: T) {
        self.data.fill(value);
    }

    /// Copy a rectangular region from another image of the same pixel type.
    pub fn copy_rect_from(
        &mut self,
        dest_x: usize,
        dest_y: usize,
        source: &Image<T>,
        source_x: usize,
        source_y: usize,
        width: usize,
        height: usize,
    ) {
        if dest_x >= self.width
            || dest_y >= self.height
            || source_x >= source.width
            || source_y >= source.height
        {
            return;
        }
        let width = width
            .min(self.width - dest_x)
            .min(source.width - source_x);
        let height = height
            .min(self.height - dest_y)
            .min(source.height - source_y);
        for row in 0..height {
            let dst_start = (dest_y + row) * self.width + dest_x;
            let src_start = (source_y + row) * source.width + source_x;
            self.data[dst_start..dst_start + width]
                .copy_from_slice(&source.data[src_start..src_start + width]);
        }
    }

    pub fn fill_rect(&mut self, x: i32, y: i32, width: usize, height: usize, value: T) {
        let x0 = x.max(0) as usize;
        let y0 = y.max(0) as usize;
        let x1 = (x0 + width).min(self.width);
        let y1 = (y0 + height).min(self.height);
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        for py in y0..y1 {
            let start = py * self.width;
            self.data[start + x0..start + x1].fill(value);
        }
    }

    pub fn fill_lrect(&mut self, rect: LRect, value: T) {
        self.fill_rect(
            rect.l,
            rect.t,
            (rect.r - rect.l).max(0) as usize,
            (rect.b - rect.t).max(0) as usize,
            value,
        );
    }

    #[inline]
    pub fn get_pixel(&self, x: i32, y: i32) -> Option<T> {
        if x < 0 || y < 0 || x >= self.width as i32 || y >= self.height as i32 {
            return None;
        }
        Some(self.data[y as usize * self.width + x as usize])
    }

    /// Crate-internal single-pixel write. Prefer the bulk helpers above when
    /// they fit; this remains for algorithms that genuinely visit pixels one
    /// at a time.
    #[inline]
    pub(crate) fn set_pixel(&mut self, x: i32, y: i32, value: T) {
        if x < 0 || y < 0 || x >= self.width as i32 || y >= self.height as i32 {
            return;
        }
        self.data[y as usize * self.width + x as usize] = value;
    }

    pub fn fill_triangle(&mut self, a: Vec2, b: Vec2, c: Vec2, color: T) {
        let area = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
        if area.abs() < f32::EPSILON {
            return;
        }
        let min_x = a.x.min(b.x).min(c.x).floor() as i32;
        let min_y = a.y.min(b.y).min(c.y).floor() as i32;
        let max_x = a.x.max(b.x).max(c.x).ceil() as i32;
        let max_y = a.y.max(b.y).max(c.y).ceil() as i32;
        for y in min_y.max(0)..max_y.min(self.height as i32) {
            for x in min_x.max(0)..max_x.min(self.width as i32) {
                let p = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                let e0 = (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x);
                let e1 = (c.x - b.x) * (p.y - b.y) - (c.y - b.y) * (p.x - b.x);
                let e2 = (a.x - c.x) * (p.y - c.y) - (a.y - c.y) * (p.x - c.x);
                if (e0 >= 0.0 && e1 >= 0.0 && e2 >= 0.0) || (e0 <= 0.0 && e1 <= 0.0 && e2 <= 0.0) {
                    self.data[y as usize * self.width + x as usize] = color;
                }
            }
        }
    }
}

/// During rendering, drizzle always treats white as transparent; alpha is ignored.
pub type ImageRGB = Image<ColorRGB>;
pub type Image8 = Image<u8>;
pub type Image1 = Image<bool>;

impl Image<bool> {
    pub fn new(width: usize, height: usize, white: bool) -> Self {
        Self::filled(width, height, white)
    }

    pub fn get(&self, x: i32, y: i32) -> bool {
        if x < 0 || y < 0 || x >= self.width as i32 || y >= self.height as i32 {
            return true;
        }
        self.data[y as usize * self.width + x as usize]
    }

    pub fn invert(&self) -> Self {
        Self {
            width: self.width,
            height: self.height,
            data: self
                .data
                .iter()
                .map(|value| !*value)
                .collect::<Vec<_>>()
                .into_boxed_slice(),
        }
    }

    pub fn silhouette32(image: &ImageRGB, inverted: bool) -> Self {
        let mut result = Self::new(image.width, image.height, false);
        for (index, pixel) in image.data.iter().enumerate() {
            let white = *pixel == ColorRGB::WHITE;
            if white != inverted {
                result.data[index] = true;
            }
        }
        result
    }

    pub fn silhouette1(image: &Image1, inverted: bool) -> Self {
        if inverted {
            image.invert()
        } else {
            image.clone()
        }
    }

    /// Rebuild this image as the white/non-white silhouette of `image`.
    /// Reusing a destination avoids allocating and copying a full-size mask on
    /// every depth layer.
    pub fn silhouette32_into(&mut self, image: &ImageRGB, inverted: bool) {
        debug_assert_eq!((self.width, self.height), (image.width, image.height));
        for (dst, pixel) in self.data.iter_mut().zip(image.data.iter()) {
            *dst = (*pixel == ColorRGB::WHITE) != inverted;
        }
    }

    /// Parallel version of `silhouette32_into` used by the multithreaded light
    /// benchmark. The produced image is identical.
    pub fn silhouette32_into_par(&mut self, image: &ImageRGB, inverted: bool) {
        debug_assert_eq!((self.width, self.height), (image.width, image.height));
        self.data
            .par_iter_mut()
            .zip(image.data.par_iter())
            .for_each(|(dst, pixel)| {
                *dst = (*pixel == ColorRGB::WHITE) != inverted;
            });
    }

    /// Parallel version of `silhouette1_into` for the multithreaded light
    /// benchmark. The produced image is identical.
    pub fn silhouette1_into_par(&mut self, image: &Image1, inverted: bool) {
        debug_assert_eq!((self.width, self.height), (image.width, image.height));
        self.data
            .par_iter_mut()
            .zip(image.data.par_iter())
            .for_each(|(dst, src)| {
                *dst = *src != inverted;
            });
    }

    /// Rebuild this image as the (optionally inverted) copy of a 1-bit mask.
    pub fn silhouette1_into(&mut self, image: &Image1, inverted: bool) {
        debug_assert_eq!((self.width, self.height), (image.width, image.height));
        for (dst, src) in self.data.iter_mut().zip(image.data.iter()) {
            *dst = *src != inverted;
        }
    }

    pub fn to_rgb(&self) -> ImageRGB {
        let mut image = ImageRGB::filled(self.width, self.height, ColorRGB::BLACK);
        for y in 0..self.height {
            for x in 0..self.width {
                if self.get(x as i32, y as i32) {
                    image.data[y * self.width + x] = ColorRGB::WHITE;
                }
            }
        }
        image
    }
}

impl Image<ColorRGB> {
    /// Out-of-bounds pixels are white; rendering treats white as transparent.
    pub fn get_or_white(&self, x: i32, y: i32) -> ColorRGB {
        self.get_pixel(x, y).unwrap_or(ColorRGB::WHITE)
    }

    /// Rounded-point variant of [`Self::get_or_white`].
    pub fn pixel(&self, point: Vec2) -> ColorRGB {
        self.get_or_white(point.x.round() as i32, point.y.round() as i32)
    }

    pub fn blend_rect(
        &mut self,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        rhs: ColorRGB,
        blend: f32,
    ) {
        let x0 = x.max(0) as usize;
        let y0 = y.max(0) as usize;
        let x1 = (x + width).min(self.width as i32).max(0) as usize;
        let y1 = (y + height).min(self.height as i32).max(0) as usize;
        let rhs_r = rhs.r as f32 * blend;
        let rhs_g = rhs.g as f32 * blend;
        let rhs_b = rhs.b as f32 * blend;
        let inv = 1.0 - blend;
        for py in y0..y1 {
            let row_start = py * self.width;
            let row = &mut self.data[row_start + x0..row_start + x1];
            for pixel in row {
                pixel.r = (rhs_r + pixel.r as f32 * inv) as i32 as u8;
                pixel.g = (rhs_g + pixel.g as f32 * inv) as i32 as u8;
                pixel.b = (rhs_b + pixel.b as f32 * inv) as i32 as u8;
            }
        }
    }

    pub fn load_png(path: &Path) -> Self {
        let (width, height, rgba) = read_png_rgba(path);
        let data = rgba
            .chunks_exact(4)
            .map(|pixel| ColorRGB::new(pixel[0], pixel[1], pixel[2]))
            .collect::<Vec<_>>()
            .into_boxed_slice();
        Self {
            width,
            height,
            data,
        }
    }

    /// C# `LingoImage.Trimmed`: remove all-white borders around a bitmap.
    pub fn trimmed(&self) -> Self {
        self.clone().into_trimmed()
    }

    /// Consuming variant of [`Self::trimmed`]. Assets are usually already
    /// trimmed, so this returns the original buffer instead of cloning it.
    pub fn into_trimmed(self) -> Self {
        let mut min_x = usize::MAX;
        let mut min_y = usize::MAX;
        let mut max_x = 0usize;
        let mut max_y = 0usize;
        let mut any = false;
        for y in 0..self.height {
            for x in 0..self.width {
                if self.data[y * self.width + x] != ColorRGB::WHITE {
                    min_x = min_x.min(x);
                    min_y = min_y.min(y);
                    max_x = max_x.max(x + 1);
                    max_y = max_y.max(y + 1);
                    any = true;
                }
            }
        }
        if !any {
            return Self::filled(1, 1, ColorRGB::WHITE);
        }
        if min_x == 0 && min_y == 0 && max_x == self.width && max_y == self.height {
            return self;
        }

        let width = max_x - min_x;
        let height = max_y - min_y;
        let mut data = vec![ColorRGB::WHITE; width * height].into_boxed_slice();
        for y in 0..height {
            let src_start = (min_y + y) * self.width + min_x;
            let dst_start = y * width;
            data[dst_start..dst_start + width]
                .copy_from_slice(&self.data[src_start..src_start + width]);
        }
        Self {
            width,
            height,
            data,
        }
    }

    pub fn write_png(&self, path: &Path) -> Result<()> {
        let file =
            File::create(path).with_context(|| format!("failed to create {}", path.display()))?;
        let mut encoder = png::Encoder::new(
            std::io::BufWriter::new(file),
            self.width as u32,
            self.height as u32,
        );
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder
            .write_header()
            .with_context(|| format!("failed to write PNG header {}", path.display()))?;
        let mut rgba = Vec::with_capacity(self.width * self.height * 4);
        for pixel in self.data.iter() {
            rgba.extend_from_slice(&[pixel.r, pixel.g, pixel.b, 255]);
        }
        writer
            .write_image_data(&rgba)
            .with_context(|| format!("failed to write PNG data {}", path.display()))?;
        Ok(())
    }

    pub fn paint(
        &mut self,
        source: &ImageRGB,
        source_rect: LRect,
        dest_rect: LRect,
        color: Option<ColorRGB>,
    ) {
        let src_w = source_rect.r - source_rect.l;
        let src_h = source_rect.b - source_rect.t;
        let dst_w = dest_rect.r - dest_rect.l;
        let dst_h = dest_rect.b - dest_rect.t;
        if src_w <= 0 || src_h <= 0 || dst_w <= 0 || dst_h <= 0 {
            return;
        }
        if src_w == dst_w && src_h == dst_h {
            // Same-size blits are pure integer translations. Avoid the
            // per-pixel float sampling used by the scaled path.
            if let Some((dl, dt, dr, db, sx0, sy0)) = equal_size_region(
                self.width,
                self.height,
                source.width,
                source.height,
                dest_rect,
                source_rect,
            ) {
                let len = dr - dl;
                for y in 0..db - dt {
                    let src_start = (sy0 + y) * source.width + sx0;
                    let dst_start = (dt + y) * self.width + dl;
                    let src_row = &source.data[src_start..src_start + len];
                    let dst_row = &mut self.data[dst_start..dst_start + len];
                    for (dst, src) in dst_row.iter_mut().zip(src_row) {
                        if *src == ColorRGB::WHITE {
                            continue;
                        }
                        *dst = match color {
                            Some(c) => ColorRGB::new(
                                src.r.saturating_add(c.r),
                                src.g.saturating_add(c.g),
                                src.b.saturating_add(c.b),
                            ),
                            None => *src,
                        };
                    }
                }
            }
            return;
        }
        let dl = dest_rect.l.max(0);
        let dt = dest_rect.t.max(0);
        let dr = dest_rect.r.min(self.width as i32);
        let db = dest_rect.b.min(self.height as i32);
        for y in dt..db {
            let sy = source_rect.t
                + (((y - dest_rect.t) as f32 + 0.5) * src_h as f32 / dst_h as f32).floor() as i32;
            if sy < 0 || sy >= source.height as i32 {
                continue;
            }
            for x in dl..dr {
                let sx = source_rect.l
                    + (((x - dest_rect.l) as f32 + 0.5) * src_w as f32 / dst_w as f32).floor()
                        as i32;
                if sx < 0 || sx >= source.width as i32 {
                    continue;
                }
                let pixel = source.data[sy as usize * source.width + sx as usize];
                if pixel == ColorRGB::WHITE {
                    continue;
                }
                let pixel = match color {
                    Some(c) => ColorRGB::new(
                        (pixel.r as i32 + c.r as i32).min(255) as u8,
                        (pixel.g as i32 + c.g as i32).min(255) as u8,
                        (pixel.b as i32 + c.b as i32).min(255) as u8,
                    ),
                    None => pixel,
                };
                self.data[y as usize * self.width + x as usize] = pixel;
            }
        }
    }

    pub fn paint_quad(
        &mut self,
        source: &ImageRGB,
        quad: [Vec2; 4],
        source_rect: LRect,
        color: Option<ColorRGB>,
    ) {
        let [a, b, c, d] = quad;
        let min_x = a.x.min(b.x).min(c.x).min(d.x);
        let min_y = a.y.min(b.y).min(c.y).min(d.y);
        let max_x = a.x.max(b.x).max(c.x).max(d.x);
        let max_y = a.y.max(b.y).max(c.y).max(d.y);
        let bound_l = (min_x as i32).clamp(0, self.width as i32);
        let bound_t = (min_y as i32).clamp(0, self.height as i32);
        let bound_r = (max_x.ceil() as i32).clamp(0, self.width as i32);
        let bound_b = (max_y.ceil() as i32).clamp(0, self.height as i32);
        let k1 = c - d + a - b;
        let k2 = -4.0 * k1.cross(d - a);
        let k3 = (a - d).cross(b - a);
        let k4 = b - a;
        let k5 = d - a;
        let src_box = (
            source_rect.l as f32 / source.width as f32,
            source_rect.t as f32 / source.height as f32,
            source_rect.r as f32 / source.width as f32,
            source_rect.b as f32 / source.height as f32,
        );
        for y in bound_t..bound_b {
            for x in bound_l..bound_r {
                let point = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                let st = inv_bilinear(point, a, k1, k2, k3, k4, k5);
                if (st.x - 0.5).abs().max((st.y - 0.5).abs()) >= 0.5 {
                    continue;
                }
                let sx = src_box.0 + (src_box.2 - src_box.0) * st.x;
                let sy = src_box.1 + (src_box.3 - src_box.1) * st.y;
                if sx < 0.0 || sx >= 1.0 || sy < 0.0 || sy >= 1.0 {
                    continue;
                }
                let pixel = source.data[(sy * source.height as f32) as usize * source.width
                    + (sx * source.width as f32) as usize];
                if pixel == ColorRGB::WHITE {
                    continue;
                }
                let pixel = match color {
                    Some(c) => ColorRGB::new(
                        (pixel.r as i32 + c.r as i32).min(255) as u8,
                        (pixel.g as i32 + c.g as i32).min(255) as u8,
                        (pixel.b as i32 + c.b as i32).min(255) as u8,
                    ),
                    None => pixel,
                };
                self.data[y as usize * self.width + x as usize] = pixel;
            }
        }
    }
}

impl Image<u8> {
    pub fn paint_gradient(&mut self, dest_rect: LRect, source: &ImageRGB) {
        let source_rect = source.rect();
        self.paint_gradient_rect(dest_rect, source, source_rect);
    }

    pub fn paint_gradient_rect(&mut self, dest_rect: LRect, source: &ImageRGB, source_rect: LRect) {
        self.paint_gradient_rect_blend(dest_rect, source, source_rect, 1.0);
    }

    /// Gradient copy with a configurable white blend. `1.0` keeps the source
    /// red channel unchanged; smaller values pull it toward white. This is the
    /// single implementation behind the per-effect gradient helpers.
    pub fn paint_gradient_rect_blend(
        &mut self,
        dest_rect: LRect,
        source: &ImageRGB,
        source_rect: LRect,
        white_blend: f32,
    ) {
        let src_w = source_rect.r - source_rect.l;
        let src_h = source_rect.b - source_rect.t;
        let dst_w = dest_rect.r - dest_rect.l;
        let dst_h = dest_rect.b - dest_rect.t;
        if src_w <= 0 || src_h <= 0 || dst_w <= 0 || dst_h <= 0 {
            return;
        }
        if src_w == dst_w && src_h == dst_h {
            if let Some((dl, dt, dr, db, sx0, sy0)) = equal_size_region(
                self.width,
                self.height,
                source.width,
                source.height,
                dest_rect,
                source_rect,
            ) {
                let len = dr - dl;
                for y in 0..db - dt {
                    let src_start = (sy0 + y) * source.width + sx0;
                    let dst_start = (dt + y) * self.width + dl;
                    let src_row = &source.data[src_start..src_start + len];
                    let dst_row = &mut self.data[dst_start..dst_start + len];
                    for (dst, src) in dst_row.iter_mut().zip(src_row) {
                        let mut value = src.r as i32;
                        if white_blend < 1.0 {
                            value = blend_channel(255, value, white_blend);
                        }
                        *dst = quantize_555(value.min(*dst as i32).clamp(0, 255) as u8);
                    }
                }
            }
            return;
        }
        let dl = dest_rect.l.max(0);
        let dt = dest_rect.t.max(0);
        let dr = dest_rect.r.min(self.width as i32);
        let db = dest_rect.b.min(self.height as i32);
        for y in dt..db {
            let sy = source_rect.t
                + (((y - dest_rect.t) as f32 + 0.5) * src_h as f32 / dst_h as f32).floor() as i32;
            if sy < 0 || sy >= source.height as i32 {
                continue;
            }
            for x in dl..dr {
                let sx = source_rect.l
                    + (((x - dest_rect.l) as f32 + 0.5) * src_w as f32 / dst_w as f32).floor()
                        as i32;
                if sx < 0 || sx >= source.width as i32 {
                    continue;
                }
                let source_color = source.data[sy as usize * source.width + sx as usize];
                let mut value = source_color.r as i32;
                if white_blend < 1.0 {
                    value = blend_channel(255, value, white_blend);
                }
                let index = y as usize * self.width + x as usize;
                self.data[index] = quantize_555(value.min(self.data[index] as i32).clamp(0, 255) as u8);
            }
        }
    }
}

/// Intersect a same-size source/destination rect pair with both images and
/// return the clipped destination bounds plus the first source coordinates.
///
/// The blit kernels use this for the common "copy a rect to an equal-size
/// rect" case, which is an integer translation and needs no sampling.
pub(crate) fn equal_size_region(
    dst_width: usize,
    dst_height: usize,
    src_width: usize,
    src_height: usize,
    dest_rect: LRect,
    source_rect: LRect,
) -> Option<(usize, usize, usize, usize, usize, usize)> {
    if dest_rect.r - dest_rect.l != source_rect.r - source_rect.l
        || dest_rect.b - dest_rect.t != source_rect.b - source_rect.t
    {
        return None;
    }
    let left = dest_rect
        .l
        .max(0)
        .max(dest_rect.l.saturating_sub(source_rect.l));
    let right = dest_rect
        .r
        .min(dst_width as i32)
        .min(dest_rect.l - source_rect.l + src_width as i32);
    let top = dest_rect
        .t
        .max(0)
        .max(dest_rect.t.saturating_sub(source_rect.t));
    let bottom = dest_rect
        .b
        .min(dst_height as i32)
        .min(dest_rect.t - source_rect.t + src_height as i32);
    if left >= right || top >= bottom {
        return None;
    }
    let sx = source_rect.l + (left - dest_rect.l);
    let sy = source_rect.t + (top - dest_rect.t);
    Some((
        left as usize,
        top as usize,
        right as usize,
        bottom as usize,
        sx as usize,
        sy as usize,
    ))
}

#[inline]
pub(crate) fn inv_bilinear(
    point: Vec2,
    a: Vec2,
    k1: Vec2,
    k2: f32,
    k3: f32,
    k4: Vec2,
    k5: Vec2,
) -> Vec2 {
    let p = point - a;
    let b = k3 - k1.cross(p);
    let c = p.cross(k4);
    let rad = (b * b + k2 * c).sqrt();
    let v1 = -2.0 * c / (b + rad);
    let e1 = point - a - k5 * v1;
    let u1 = e1.dot(e1) / (k4 + k1 * v1).dot(e1);
    if (u1 - 0.5).abs().max((v1 - 0.5).abs()) <= 0.5 {
        return Vec2::new(u1, v1);
    }
    // The second root is only needed when the first falls outside the unit
    // square, which is rare for the mild deformations used by level cameras.
    let v2 = -2.0 * c / (b - rad);
    let e2 = point - a - k5 * v2;
    let u2 = e2.dot(e2) / (k4 + k1 * v2).dot(e2);
    Vec2::new(u2, v2)
}

pub(crate) fn blend_channel(src: i32, dst: i32, blend: f32) -> i32 {
    (src as f32 * blend + dst as f32 * (1.0 - blend)) as i32
}

pub(crate) fn quantize_555(value: u8) -> u8 {
    let five = (value as u32 * 31 + 127) / 255;
    ((five * 255 + 15) / 31) as u8
}

/// ImageSharp's `Bgra5551.FromBgra32` truncates each channel to five bits;
/// `LingoImage.getpixel` expands it back with the usual 5-to-8-bit scaling.
/// This is the conversion used when C# writes into the gradient layers.
pub(crate) fn quantize_555_trunc(value: u8) -> u8 {
    let five = (value >> 3) as u32;
    ((five * 255 + 15) / 31) as u8
}

/// Decodes any PNG supported by the `png` crate into non-premultiplied RGBA8.
pub(crate) fn read_png_rgba(path: &Path) -> (usize, usize, Vec<u8>) {
    let file =
        File::open(path).unwrap_or_else(|err| panic!("failed to open {}: {err}", path.display()));
    let mut decoder = png::Decoder::new(BufReader::new(file));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder
        .read_info()
        .unwrap_or_else(|err| panic!("failed to read PNG header {}: {err}", path.display()));
    let mut buffer = vec![
        0;
        reader
            .output_buffer_size()
            .unwrap_or_else(|| panic!("PNG too large: {}", path.display()))
    ];
    let info = reader
        .next_frame(&mut buffer)
        .unwrap_or_else(|err| panic!("failed to decode PNG {}: {err}", path.display()));
    buffer.truncate(info.buffer_size());
    let rgba = match info.color_type {
        png::ColorType::Rgba => buffer,
        png::ColorType::Rgb => buffer
            .chunks_exact(3)
            .flat_map(|p| [p[0], p[1], p[2], 255])
            .collect(),
        png::ColorType::Grayscale => buffer.iter().flat_map(|&v| [v, v, v, 255]).collect(),
        png::ColorType::GrayscaleAlpha => buffer
            .chunks_exact(2)
            .flat_map(|p| [p[0], p[0], p[0], p[1]])
            .collect(),
        png::ColorType::Indexed => {
            panic!("indexed PNG was not expanded: {}", path.display())
        }
    };
    (info.width as usize, info.height as usize, rgba)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trimming_removes_white_border() {
        let mut image = ImageRGB::filled(5, 4, ColorRGB::WHITE);
        image.set_pixel(2, 1, ColorRGB::RED);
        image.set_pixel(3, 2, ColorRGB::new(0, 0, 200));

        let trimmed = image.trimmed();

        assert_eq!((trimmed.width, trimmed.height), (2, 2));
        assert_eq!(trimmed.pixels()[0], ColorRGB::RED);
        assert_eq!(trimmed.pixels()[3], ColorRGB::new(0, 0, 200));
    }

    #[test]
    fn trimming_matches_csharp_empty_bitmap() {
        let trimmed = ImageRGB::filled(4, 3, ColorRGB::WHITE).trimmed();

        assert_eq!((trimmed.width, trimmed.height), (1, 1));
        assert_eq!(trimmed.pixels()[0], ColorRGB::WHITE);
    }

    #[test]
    fn copying_a_rect_copies_only_the_requested_region() {
        let mut dest = Image8::filled(4, 3, 0);
        let mut source = Image8::filled(3, 2, 0);
        source.set_pixel(1, 1, 7);
        source.set_pixel(2, 0, 9);

        dest.copy_rect_from(1, 1, &source, 0, 0, 3, 2);

        assert_eq!(dest.pixels(), &[0, 0, 0, 0, 0, 0, 0, 9, 0, 0, 7, 0]);
    }
}
