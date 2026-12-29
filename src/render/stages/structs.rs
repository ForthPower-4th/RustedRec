use crate::geometry::{IVec2, Vec2};
use crate::image_util::{ColorRGB, Image8, ImageRGB, LRect};
use crate::render::image::{
    copy_pixels32, copy_pixels32_quad, copy_pixels32_quad_to_gradient,
    copy_pixels32_quad_transparent, copy_pixels32_transparent,
};
use std::array::from_fn;
pub const RENDER_COLS: usize = 100;
pub const RENDER_ROWS: usize = 60;
pub const LAYER_COUNT: usize = 30;
/// The three logical tile layers (back, middle, front).
pub const LOGICAL_LAYER_COUNT: usize = 3;

/// Bit-packed mask of BlackGoo pixels. A set bit means "goo": the original
/// RGB overlay was non-white there, so it blocks light, clears its decal, and
/// paints the layer with the corresponding goo tint. Unset bits are the
/// blob-shaped holes left untouched.
#[derive(Clone, Debug)]
pub(crate) struct BlackGooMask {
    pub(crate) width: usize,
    pub(crate) height: usize,
    row_words: usize,
    words: Vec<u32>,
}

impl BlackGooMask {
    pub(crate) fn new(width: usize, height: usize) -> Self {
        let row_words = width.div_ceil(32);
        Self {
            width,
            height,
            row_words,
            words: vec![0; row_words * height],
        }
    }

    #[inline]
    pub(crate) fn set(&mut self, x: usize, y: usize) {
        let word = y * self.row_words + x / 32;
        self.words[word] |= 1u32 << (x % 32);
    }

    #[inline]
    pub(crate) fn get(&self, x: usize, y: usize) -> bool {
        if x >= self.width || y >= self.height {
            return false;
        }
        let word = y * self.row_words + x / 32;
        (self.words[word] >> (x % 32)) & 1 != 0
    }

    /// Apply the current blackgoo decal-copy semantics: goo pixels clear the
    /// decal layer to white, holes leave it untouched.
    pub(crate) fn clear_pixels_white(&self, image: &mut ImageRGB) {
        let image_width = image.width;
        let width = self.width.min(image.width);
        let height = self.height.min(image.height);
        let data = image.pixels_mut();
        for y in 0..height {
            for x in 0..width {
                if self.get(x, y) {
                    data[y * image_width + x] = ColorRGB::WHITE;
                }
            }
        }
    }
}
#[derive(Clone)]
pub(crate) struct LayerFrames {
    pub layers: [ImageRGB; LAYER_COUNT],
    pub gradient_a: [Image8; LAYER_COUNT],
    pub gradient_b: [Image8; LAYER_COUNT],
    pub decals: Option<[ImageRGB; LAYER_COUNT]>,
    pub vert_img: ImageRGB,
    pub hori_img: ImageRGB,
}
impl LayerFrames {
    pub fn layer_mut(&mut self, layer: usize, depth: usize) -> &mut ImageRGB {
        &mut self.layers[layer * 10 + depth]
    }


    pub fn new(width: usize, height: usize) -> Self {
        Self {
            layers: from_fn(|_| ImageRGB::filled(width, height, ColorRGB::WHITE)),
            gradient_a: from_fn(|_| Image8::filled(width, height, 255)),
            gradient_b: from_fn(|_| Image8::filled(width, height, 255)),
            decals: None,
            vert_img: ImageRGB::filled(width, height, ColorRGB::WHITE),
            hori_img: ImageRGB::filled(width, height, ColorRGB::WHITE),
        }
    }

    fn layer_at_mut<D: LayerDepth>(&mut self, depth: D) -> Option<&mut ImageRGB> {
        self.layers.get_mut(depth.index()?)
    }

    /// Allocate the decal layers when a colored tile/prop first marks the frame
    /// as using decals. `None` is the lazy equivalent of the old
    /// `any_decals == false`; paint helpers do not allocate on their own.
    pub(super) fn ensure_decals(&mut self) -> &mut [ImageRGB; LAYER_COUNT] {
        if self.decals.is_none() {
            let width = self.layers[0].width;
            let height = self.layers[0].height;
            self.decals = Some(from_fn(|_| {
                ImageRGB::filled(width, height, ColorRGB::WHITE)
            }));
        }
        self.decals.as_mut().expect("decals were just initialized")
    }

    fn decal_at_mut<D: LayerDepth>(&mut self, depth: D) -> Option<&mut ImageRGB> {
        self.decals.as_mut()?.get_mut(depth.index()?)
    }

    /// Read a decal pixel. Missing decal layers read as white, matching the old
    /// always-allocated array.
    pub(super) fn decal_pixel(&self, index: usize, point: Vec2) -> ColorRGB {
        self.decals
            .as_ref()
            .and_then(|decals| decals.get(index))
            .map_or(ColorRGB::WHITE, |decal| decal.pixel(point))
    }

    /// Integer-coordinate variant of [`Self::decal_pixel`].
    pub(super) fn decal_pixel_at(&self, index: usize, x: i32, y: i32) -> ColorRGB {
        self.decals
            .as_ref()
            .and_then(|decals| decals.get(index))
            .map_or(ColorRGB::WHITE, |decal| decal.get_or_white(x, y))
    }

    pub(super) fn decal_mut(&mut self, index: usize) -> Option<&mut ImageRGB> {
        self.decals.as_mut()?.get_mut(index)
    }

    fn gradient_at_mut<D: LayerDepth>(&mut self, a: bool, depth: D) -> Option<&mut Image8> {
        let target = if a {
            &mut self.gradient_a
        } else {
            &mut self.gradient_b
        };
        target.get_mut(depth.index()?)
    }

    pub(super) fn paint_layer<D: LayerDepth>(
        &mut self,
        depth: D,
        source: &ImageRGB,
        source_rect: LRect,
        dest_rect: LRect,
        color: Option<ColorRGB>,
    ) {
        if let Some(layer) = self.layer_at_mut(depth) {
            layer.paint(source, source_rect, dest_rect, color);
        }
    }

    pub(super) fn paint_layer_quad<D: LayerDepth>(
        &mut self,
        depth: D,
        source: &ImageRGB,
        quad: [Vec2; 4],
        source_rect: LRect,
        color: Option<ColorRGB>,
    ) {
        if let Some(layer) = self.layer_at_mut(depth) {
            layer.paint_quad(source, quad, source_rect, color);
        }
    }

    pub(super) fn paint_layer_opaque<D: LayerDepth>(
        &mut self,
        depth: D,
        source: &ImageRGB,
        source_rect: LRect,
        dest_rect: LRect,
        color: Option<ColorRGB>,
    ) {
        if let Some(layer) = self.layer_at_mut(depth) {
            copy_pixels32(layer, source, dest_rect, source_rect, color);
        }
    }

    pub(super) fn paint_layer_transparent<D: LayerDepth>(
        &mut self,
        depth: D,
        source: &ImageRGB,
        source_rect: LRect,
        dest_rect: LRect,
        color: Option<ColorRGB>,
    ) {
        if let Some(layer) = self.layer_at_mut(depth) {
            copy_pixels32_transparent(layer, source, dest_rect, source_rect, color);
        }
    }

    pub(super) fn paint_layer_quad_opaque<D: LayerDepth>(
        &mut self,
        depth: D,
        source: &ImageRGB,
        quad: [Vec2; 4],
        source_rect: LRect,
        color: Option<ColorRGB>,
    ) {
        if let Some(layer) = self.layer_at_mut(depth) {
            copy_pixels32_quad(layer, source, quad, source_rect, color);
        }
    }

    pub(super) fn paint_layer_quad_transparent<D: LayerDepth>(
        &mut self,
        depth: D,
        source: &ImageRGB,
        quad: [Vec2; 4],
        source_rect: LRect,
        color: Option<ColorRGB>,
    ) {
        if let Some(layer) = self.layer_at_mut(depth) {
            copy_pixels32_quad_transparent(layer, source, quad, source_rect, color);
        }
    }

    pub(super) fn paint_decal<D: LayerDepth>(
        &mut self,
        depth: D,
        source: &ImageRGB,
        source_rect: LRect,
        dest_rect: LRect,
        color: Option<ColorRGB>,
    ) {
        if let Some(decal) = self.decal_at_mut(depth) {
            decal.paint(source, source_rect, dest_rect, color);
        }
    }

    pub(super) fn paint_decal_quad<D: LayerDepth>(
        &mut self,
        depth: D,
        source: &ImageRGB,
        quad: [Vec2; 4],
        source_rect: LRect,
        color: Option<ColorRGB>,
    ) {
        if let Some(decal) = self.decal_at_mut(depth) {
            decal.paint_quad(source, quad, source_rect, color);
        }
    }

    pub(super) fn paint_decal_quad_transparent<D: LayerDepth>(
        &mut self,
        depth: D,
        source: &ImageRGB,
        quad: [Vec2; 4],
        source_rect: LRect,
        color: Option<ColorRGB>,
    ) {
        if let Some(decal) = self.decal_at_mut(depth) {
            copy_pixels32_quad_transparent(decal, source, quad, source_rect, color);
        }
    }

    pub(super) fn paint_gradient_quad<D: LayerDepth>(
        &mut self,
        a: bool,
        depth: D,
        source: &ImageRGB,
        quad: [Vec2; 4],
        source_rect: LRect,
    ) {
        if let Some(gradient) = self.gradient_at_mut(a, depth) {
            copy_pixels32_quad_to_gradient(
                gradient,
                source,
                quad,
                source_rect,
                1.0,
                1.0,
            );
        }
    }

    pub(super) fn paint_effect_color_quad<D: LayerDepth>(
        &mut self,
        a: bool,
        depth: D,
        source: &ImageRGB,
        quad: [Vec2; 4],
        source_rect: LRect,
        zbleed: f32,
        blend: f32,
    ) {
        self.paint_effect_color_quad_bleed(a, depth, source, quad, source_rect, zbleed, blend, 1);
    }

    /// `copyPixelsToRootEffectColor`: same as effect color, but the bleed
    /// reaches three neighboring depths instead of one.
    pub(super) fn paint_root_effect_color_quad<D: LayerDepth>(
        &mut self,
        a: bool,
        depth: D,
        source: &ImageRGB,
        quad: [Vec2; 4],
        source_rect: LRect,
        zbleed: f32,
        blend: f32,
    ) {
        self.paint_effect_color_quad_bleed(a, depth, source, quad, source_rect, zbleed, blend, 3);
    }

    fn paint_effect_color_quad_bleed<D: LayerDepth>(
        &mut self,
        a: bool,
        depth: D,
        source: &ImageRGB,
        quad: [Vec2; 4],
        source_rect: LRect,
        zbleed: f32,
        blend: f32,
        bleed: i32,
    ) {
        if blend <= 0.0 {
            return;
        }
        let Some(depth) = depth.index() else {
            return;
        };
        let depth = depth.min(LAYER_COUNT - 1);
        self.paint_effect_color_at(a, depth, source, quad, source_rect, blend);
        if zbleed > 0.0 {
            for offset in 1..=bleed {
                for neighbor in [depth as i32 - offset, depth as i32 + offset] {
                    let neighbor = neighbor.clamp(0, (LAYER_COUNT - 1) as i32) as usize;
                    self.paint_effect_color_at(
                        a,
                        neighbor,
                        source,
                        quad,
                        source_rect,
                        blend * zbleed,
                    );
                }
            }
        }
    }

    fn paint_effect_color_at(
        &mut self,
        a: bool,
        depth: usize,
        source: &ImageRGB,
        quad: [Vec2; 4],
        source_rect: LRect,
        white_blend: f32,
    ) {
        if let Some(gradient) = self.gradient_at_mut(a, depth) {
            copy_pixels32_quad_to_gradient(
                gradient,
                source,
                quad,
                source_rect,
                1.0,
                white_blend,
            );
        }
    }

    pub(super) fn paint_gradient<D: LayerDepth>(
        &mut self,
        a: bool,
        depth: D,
        source: &ImageRGB,
        dest_rect: LRect,
    ) {
        if let Some(gradient) = self.gradient_at_mut(a, depth) {
            gradient.paint_gradient(dest_rect, source);
        }
    }

    pub(super) fn paint_gradient_rect<D: LayerDepth>(
        &mut self,
        a: bool,
        depth: D,
        source: &ImageRGB,
        source_rect: LRect,
        dest_rect: LRect,
    ) {
        if let Some(gradient) = self.gradient_at_mut(a, depth) {
            gradient.paint_gradient_rect(dest_rect, source, source_rect);
        }
    }
}

/// Layer depths are stored as usize, while C#-style rope/spec code uses i32
/// and clamps depths itself. Both are accepted by the LayerFrames methods.
pub(super) trait LayerDepth {
    fn index(self) -> Option<usize>;
}

impl LayerDepth for usize {
    fn index(self) -> Option<usize> {
        Some(self)
    }
}

impl LayerDepth for i32 {
    fn index(self) -> Option<usize> {
        usize::try_from(self).ok()
    }
}
/// Output of the finalize stage and the actual input set of the color stage.
/// Everything the color stage needs only while it runs lives there, not here.


#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShortcutKind {
    ShortCut,
    PlayerHole,
    LizardHole,
    Whamh,
    ScavengerHole,
}

/// Render-configured solidity of a [`Level`](crate::level::Level).
///
/// This is deliberately separate from `Level`: solidity is derived from
/// materials and render settings, not stored in [`LevelCell`](crate::level::LevelCell).
pub(crate) struct SolidMatrix {
    width: usize,
    height: usize,
    cells: Box<[bool]>,
}

impl SolidMatrix {
    pub(crate) fn new(width: usize, height: usize, cells: Box<[bool]>) -> Self {
        debug_assert_eq!(cells.len(), width * height * 3);
        Self {
            width,
            height,
            cells,
        }
    }

    pub(crate) fn solid_at(&self, world_tile: IVec2, layer: usize) -> bool {
        if world_tile.x < 0
            || world_tile.y < 0
            || world_tile.x >= self.width as i32
            || world_tile.y >= self.height as i32
            || layer >= 3
        {
            return true;
        }
        self.cells[layer * self.width * self.height
            + world_tile.x as usize * self.height
            + world_tile.y as usize]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn goo_mask_roundtrips_bits_across_words() {
        let mut mask = BlackGooMask::new(65, 3);
        for (x, y) in [(0, 0), (31, 0), (32, 0), (64, 2)] {
            mask.set(x, y);
        }
        assert!(mask.get(0, 0));
        assert!(mask.get(31, 0));
        assert!(mask.get(32, 0));
        assert!(mask.get(64, 2));
        assert!(!mask.get(1, 0));
        assert!(!mask.get(33, 0));
        assert!(!mask.get(0, 1));

        let mut image = ImageRGB::filled(65, 3, ColorRGB::BLACK);
        mask.clear_pixels_white(&mut image);
        assert_eq!(image.pixels()[0], ColorRGB::WHITE);
        assert_eq!(image.pixels()[1], ColorRGB::BLACK);
        assert_eq!(image.pixels()[2 * 65 + 64], ColorRGB::WHITE);
    }
}