use anyhow::{Result, bail};

use crate::database::effects_database::{EffectKind, EffectLayerMode};
use crate::geometry::{Vec2, tile_origin};
use crate::image_util::{ColorRGB, LRect};
use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::effect_stage::effect_parameter_enum::EffectParams;
use crate::render::stages::effect_stage::tiles::for_each_effect_tile;

use super::erosion_common::get_3d_lr;

/// `LSlime.ls` / `DRFSlimeApply`: the same downward slime trail as Slime, but
/// restricted to the pixel layers (no gradients, decals, or layer option).
pub(in crate::render::stages::effect_stage) fn render_l_slime(
    context: &mut EffectContext<'_>,
    _params: EffectParams,
) -> Result<()> {
    for_each_effect_tile(context, |context, world_tile, strength| {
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
            let count = (strength
                * (0.2 + if deep_effect { 0.8 } else { 0.0 })
                * 0.01
                * repeats
                * fc)
                .floor() as i32;

            for _ in 0..count {
                let point = if deep_effect {
                    tile_origin(view_tile)
                        + Vec2::new(rng.random(20) as f32, rng.random(20) as f32)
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
                let cl = frames.layers[lr].pixel(point);
                if cl == ColorRGB::WHITE {
                    continue;
                }

                let ofst = rng.random(2) - 1;
                let r1 = rng.random(6);
                let r2 = rng.random(r1);
                let lgt = 3 + rng.random(r2);
                let nw_lr = if effect.is_3d {
                    get_3d_lr(lr, EffectLayerMode::All, rng)
                } else {
                    (lr as i32 - 1 + rng.random(2)).clamp(0, 29) as usize
                };
                let first = LRect::from_point_offset(point, ofst, 0, 1 + ofst, lgt);
                frames.layers[nw_lr].fill_lrect(first, cl);
                let second = if rng.random(2) == 1 {
                    LRect::from_point_offset(point, ofst + 1, 1, 2 + ofst, lgt - 1)
                } else {
                    LRect::from_point_offset(point, ofst - 1, 1, ofst, lgt - 1)
                };
                frames.layers[nw_lr].fill_lrect(second, cl);
            }
        }
        Ok(())
    })
}
