use anyhow::Result;

use crate::database::effects_database::EffectLayerMode;
use crate::geometry::{IVec2, Vec2, tile_center};
use crate::image_util::{Image8, ImageRGB, LRect, blend_channel, quantize_555};
use crate::level::{GeoType, Level};
use crate::render::rng::Rng;
use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::structs::LayerFrames;

/// Shared ground-point loop for the standard-plant family. The effect-specific
/// sprite/drawing rules stay in each plant's own `apply_*` function.
pub(super) fn for_each_standard_plant_point(
    context: &mut EffectContext<'_>,
    world_tile: IVec2,
    strength: f32,
    amount: f32,
    mut visit: impl FnMut(&mut LayerFrames, &mut Rng, Vec2, usize) -> Result<()>,
) -> Result<()> {
    let view_tile = context.view_tile(world_tile);
    let frames = &mut *context.frames;
    let rng = &mut *context.rng;
    let level = context.level_on_render.level;
    let solid_matrix = context.solid_matrix;
    let effect = context.effect;

    let layer_mode = effect.layer.unwrap_or(EffectLayerMode::All);
    let count = (strength * 0.01 * amount).floor() as i32;

    for layer in layer_mode.layer_indices() {
        if solid_matrix.solid_at(world_tile, *layer)
            || !solid_matrix.solid_at(world_tile + IVec2::new(0, 1), *layer)
        {
            continue;
        }
        for _ in 0..count {
            let point = give_ground_pos(level, view_tile, world_tile, *layer, rng);
            let depth = (rng.random(9) + (*layer as i32) * 10) as usize;
            visit(frames, rng, point, depth)?;
        }
    }
    Ok(())
}

pub(super) fn give_ground_pos(
    level: &Level,
    view_tile: IVec2,
    world_tile: IVec2,
    layer: usize,
    rng: &mut Rng,
) -> Vec2 {
    let middle = tile_center(view_tile);
    let mut point = middle + Vec2::new(-11.0 + rng.random(21) as f32, 10.0);
    let geo = level.cell_geo(world_tile, layer);
    if geo == GeoType::SlopeLeftUp {
        point.y -= (point.x - middle.x) - 5.0;
    } else if geo == GeoType::SlopeRightUp {
        point.y -= (middle.x - point.x) - 5.0;
    }
    point
}

fn gradient_rect_with_blend(
    target: &mut Image8,
    source: &ImageRGB,
    source_rect: LRect,
    dest_rect: LRect,
    white_blend: f32,
) {
    let sw = source_rect.r - source_rect.l;
    let sh = source_rect.b - source_rect.t;
    let dw = dest_rect.r - dest_rect.l;
    let dh = dest_rect.b - dest_rect.t;
    if sw <= 0 || sh <= 0 || dw <= 0 || dh <= 0 {
        return;
    }
    for y in dest_rect.t.max(0)..dest_rect.b.min(target.height as i32) {
        let sy = source_rect.t
            + (((y - dest_rect.t) as f32 + 0.5) * sh as f32 / dh as f32).floor() as i32;
        if sy < 0 || sy >= source.height as i32 {
            continue;
        }
        for x in dest_rect.l.max(0)..dest_rect.r.min(target.width as i32) {
            let sx = source_rect.l
                + (((x - dest_rect.l) as f32 + 0.5) * sw as f32 / dw as f32).floor() as i32;
            if sx < 0 || sx >= source.width as i32 {
                continue;
            }
            let source_value = source.data[sy as usize * source.width + sx as usize].r as i32;
            let mut value = source_value;
            if white_blend < 1.0 {
                value = blend_channel(255, source_value, white_blend);
            }
            let index = y as usize * target.width + x as usize;
            let existing = target.data[index] as i32;
            target.data[index] = quantize_555(value.min(existing).clamp(0, 255) as u8);
        }
    }
}

/// Copy an RGB mask/graphic into a gradient layer using C#'s `ink:39`
/// (darkest) behavior. `color_layer` is 0 for A, 1 for B, and 2 for "C"
/// (no gradient).
pub(super) fn copy_gradient_asset_rect(
    frames: &mut LayerFrames,
    color_layer: usize,
    depth: usize,
    source: &ImageRGB,
    source_rect: LRect,
    dest_rect: LRect,
    zbleed: f32,
) {
    copy_gradient_asset_rect_bleed(
        frames,
        color_layer,
        depth,
        source,
        source_rect,
        dest_rect,
        zbleed,
        1,
    );
}

/// `copyPixelsToRootEffectColor`: the bleed reaches three depths.
pub(super) fn copy_root_gradient_asset_rect(
    frames: &mut LayerFrames,
    color_layer: usize,
    depth: usize,
    source: &ImageRGB,
    source_rect: LRect,
    dest_rect: LRect,
    zbleed: f32,
) {
    copy_gradient_asset_rect_bleed(
        frames,
        color_layer,
        depth,
        source,
        source_rect,
        dest_rect,
        zbleed,
        3,
    );
}

fn copy_gradient_asset_rect_bleed(
    frames: &mut LayerFrames,
    color_layer: usize,
    depth: usize,
    source: &ImageRGB,
    source_rect: LRect,
    dest_rect: LRect,
    zbleed: f32,
    bleed: i32,
) {
    if color_layer >= 2 {
        return;
    }
    let target = if color_layer == 0 {
        &mut frames.gradient_a[depth.min(29)]
    } else {
        &mut frames.gradient_b[depth.min(29)]
    };
    gradient_rect_with_blend(target, source, source_rect, dest_rect, 1.0);
    if zbleed > 0.0 {
        for offset in 1..=bleed {
            for neighbor in [depth as i32 - offset, depth as i32 + offset] {
                let neighbor = neighbor.clamp(0, 29) as usize;
                let target = if color_layer == 0 {
                    &mut frames.gradient_a[neighbor]
                } else {
                    &mut frames.gradient_b[neighbor]
                };
                gradient_rect_with_blend(
                    target,
                    source,
                    source_rect,
                    dest_rect,
                    zbleed.min(1.0),
                );
            }
        }
    }
}
