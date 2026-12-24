use crate::image_util::Image1;
use crate::image_util::{ColorRGB, Image8, ImageRGB, LRect};
use crate::render::image::{
    CopyParams, Ink, copy_pixels32, copy_pixels32_quad, copy_pixels32_quad_to_gradient,
};
use crate::geometry::Vec2;
use std::array::from_fn;
pub const RENDER_COLS: usize = 100;
pub const RENDER_ROWS: usize = 60;
pub const LAYER_COUNT: usize = 30;
/// The three logical tile layers (back, middle, front).
pub const LOGICAL_LAYER_COUNT: usize = 3;
pub(super) struct LayerFrames {
    pub layers: [ImageRGB; LAYER_COUNT],
    pub gradient_a: [Image8; LAYER_COUNT],
    pub gradient_b: [Image8; LAYER_COUNT],
    pub decals: [ImageRGB; LAYER_COUNT],
    pub any_decals: bool,
    /// Drizzle keeps `blackOutImg2` alive after `BlackGoo`/`Super BlackGoo`.
    /// `renderLightStart` then uses it as both the layer-0 decal source and an
    /// extra input to the active-light mask.
    pub black_goo_overlay: Option<ImageRGB>,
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
            decals: from_fn(|_| ImageRGB::filled(width, height, ColorRGB::WHITE)),
            any_decals: false,
            black_goo_overlay: None,
            vert_img: ImageRGB::filled(width, height, ColorRGB::WHITE),
            hori_img: ImageRGB::filled(width, height, ColorRGB::WHITE),
        }
    }

    fn layer_at_mut<D: LayerDepth>(&mut self, depth: D) -> Option<&mut ImageRGB> {
        self.layers.get_mut(depth.index()?)
    }

    fn decal_at_mut<D: LayerDepth>(&mut self, depth: D) -> Option<&mut ImageRGB> {
        self.decals.get_mut(depth.index()?)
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

    pub(super) fn paint_layer_copy<D: LayerDepth>(
        &mut self,
        depth: D,
        source: &ImageRGB,
        source_rect: LRect,
        dest_rect: LRect,
        ink: Ink,
        color: Option<ColorRGB>,
    ) {
        if let Some(layer) = self.layer_at_mut(depth) {
            copy_pixels32(
                layer,
                source,
                dest_rect,
                source_rect,
                &CopyParams::new(ink, color),
            );
        }
    }

    pub(super) fn paint_layer_quad_copy<D: LayerDepth>(
        &mut self,
        depth: D,
        source: &ImageRGB,
        quad: [Vec2; 4],
        source_rect: LRect,
        ink: Ink,
        color: Option<ColorRGB>,
    ) {
        if let Some(layer) = self.layer_at_mut(depth) {
            copy_pixels32_quad(
                layer,
                source,
                quad,
                source_rect,
                &CopyParams::new(ink, color),
            );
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

    pub(super) fn paint_decal_quad_copy<D: LayerDepth>(
        &mut self,
        depth: D,
        source: &ImageRGB,
        quad: [Vec2; 4],
        source_rect: LRect,
        ink: Ink,
        color: Option<ColorRGB>,
    ) {
        if let Some(decal) = self.decal_at_mut(depth) {
            copy_pixels32_quad(
                decal,
                source,
                quad,
                source_rect,
                &CopyParams::new(ink, color),
            );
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
                Ink::Darkest,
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
                Ink::Darkest,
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
pub(super) struct LightFrames {
    pub layer_shadows: [Image8; LAYER_COUNT],
}

pub(super) struct FinalFrames {
    pub final_image: ImageRGB,
    pub final_decal_image: ImageRGB,
    pub shadow_image: ImageRGB,
    pub fog_image: ImageRGB,
    pub flattened_gradient_a: Image8,
    pub flattened_gradient_b: Image8,
    pub fog_dpts_l: Vec<ColorRGB>,
    pub decal_colors: Vec<ColorRGB>,
    pub rain_bow_mask: Image1,
    pub any_decals: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ShortcutKind {
    ShortCut,
    PlayerHole,
    LizardHole,
    Whamh,
    ScavengerHole,
}
