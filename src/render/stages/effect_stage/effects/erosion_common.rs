use anyhow::{Result, bail};

use crate::database::effects_database::{EffectKind, EffectLayerMode};
use crate::geometry::{IVec2, Vec2, tile_origin};
use crate::image_util::{ColorRGB, Image8, ImageRGB, LRect};
use crate::level::Effect;
use crate::render::rng::Rng;
use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::structs::LayerFrames;

/// Shared loop for the standard-erosion family. It only walks the 30 layers
/// and produces the random tile point; the sampling and write rules remain in
/// each effect's own `apply_*` function.
pub(super) fn for_each_standard_erosion_point(
    context: &mut EffectContext<'_>,
    world_tile: IVec2,
    strength: f32,
    mut visit: impl FnMut(
        &mut LayerFrames,
        &mut Rng,
        &Effect,
        usize,
        Vec2,
        i32,
        i32,
    ) -> Result<()>,
) -> Result<()> {
    let view_tile = context.view_tile(world_tile);
    let frames = &mut *context.frames;
    let rng = &mut *context.rng;
    let solid_matrix = context.solid_matrix;
    let effect = context.effect;

    let (repeats, affect_open_areas) = match &effect.init.kind {
        EffectKind::StandardErosion {
            repeats,
            affect_open_areas,
        } => (*repeats as f32, *affect_open_areas),
        _ => bail!("effect {} is not standard erosion", effect.init.name),
    };
    let layer_mode = effect.layer.unwrap_or(EffectLayerMode::All);
    let mut fc = affect_open_areas
        + (1.0 - affect_open_areas)
            * if solid_matrix.solid_at(world_tile, 2) {
                1.0
            } else {
                0.0
            };
    let mut sld = false;

    for d in 1..=30 {
        let lr = (30 - d) as usize;
        if lr == 9 || lr == 19 {
            let layer = 1 + usize::from(d > 9) + usize::from(d > 19);
            sld = solid_matrix.solid_at(world_tile, layer - 1);
            fc = affect_open_areas
                + (1.0 - affect_open_areas)
                    * if solid_matrix.solid_at(world_tile, layer - 1) {
                        1.0
                    } else {
                        0.0
                    };
        }
        let deep_effect = lr == 0 || lr == 10 || lr == 20 || !sld;
        let count =
            (strength * (0.2 + if deep_effect { 0.8 } else { 0.0 }) * 0.01 * repeats * fc)
                .floor() as i32;
        let (dmin, dmax) = layer_mode.depth_range();

        for _ in 0..count {
            let point = if deep_effect {
                tile_origin(view_tile) + Vec2::new(rng.random(20) as f32, rng.random(20) as f32)
            } else if rng.random(2) == 1 {
                tile_origin(view_tile)
                    + Vec2::new(
                        1.0 + 19.0 * (rng.random(2) - 1) as f32,
                        rng.random(20) as f32,
                    )
            } else {
                tile_origin(view_tile)
                    + Vec2::new(
                        rng.random(20) as f32,
                        1.0 + 19.0 * (rng.random(2) - 1) as f32,
                    )
            };
            visit(frames, rng, effect, lr, point, dmin, dmax)?;
        }
    }
    Ok(())
}

pub(super) fn pixel_gradient(image: &Image8, point: Vec2) -> Option<u8> {
    let value = image.get_pixel(point.x.round() as i32, point.y.round() as i32)?;
    (value != 255).then_some(value)
}

/// C# `get3DLr` from the standard erosion family.
pub(super) fn get_3d_lr(lr: usize, mode: EffectLayerMode, rng: &mut Rng) -> usize {
    let mut next = lr as i32 - 2 + rng.random(3);
    let (min, max) = mode.depth_range();
    next = next.clamp(min, max);
    if lr == 6 && next == 5 {
        next = 6;
    } else if lr == 5 && next == 6 {
        next = 5;
    }
    next as usize
}

pub(super) fn erosion_rgb_patch(image: &ImageRGB, rect: LRect) -> ImageRGB {
    let mut patch = ImageRGB::filled(4, 4, ColorRGB::WHITE);
    for y in 0..4 {
        for x in 0..4 {
            patch.set_pixel(x, y, image.get_or_white(rect.l + x, rect.t + y));
        }
    }
    for (x, y) in [(0, 0), (3, 0), (0, 3), (3, 3)] {
        patch.set_pixel(x, y, ColorRGB::WHITE);
    }
    patch
}

pub(super) fn erosion_gradient_patch(image: &Image8, rect: LRect) -> ImageRGB {
    let mut patch = ImageRGB::filled(4, 4, ColorRGB::WHITE);
    for y in 0..4 {
        for x in 0..4 {
            let value = image
                .get_pixel(rect.l + x, rect.t + y)
                .unwrap_or(255);
            patch.set_pixel(x, y, ColorRGB::new(value, value, value));
        }
    }
    for (x, y) in [(0, 0), (3, 0), (0, 3), (3, 3)] {
        patch.set_pixel(x, y, ColorRGB::WHITE);
    }
    patch
}
