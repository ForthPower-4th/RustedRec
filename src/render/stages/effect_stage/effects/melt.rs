use anyhow::Result;

use crate::image_util::{ColorRGB, LRect};
use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::effect_stage::effect_parameter_enum::EffectParams;
use crate::render::stages::effect_stage::tiles::for_each_effect_tile;

use super::erosion_common::{
    erosion_gradient_patch, erosion_rgb_patch, for_each_standard_erosion_point,
};

pub(in crate::render::stages::effect_stage) fn render_melt(
    context: &mut EffectContext<'_>,
    _params: EffectParams,
) -> Result<()> {
    for_each_effect_tile(context, |context, world_tile, strength| {
        let grad_af = context.effect.affect_gradient_and_decals.unwrap_or(false);

        for_each_standard_erosion_point(
            context,
            world_tile,
            strength,
            |frames, _rng, _effect, lr, point, dmin, dmax| {
                if (lr as i32) < dmin || (lr as i32) > dmax {
                    return Ok(());
                }
                if frames.layers[lr].pixel(point) == ColorRGB::WHITE {
                    return Ok(());
                }
                let rct = LRect::from_point_offset(point, -2, -2, 2, 2);
                let full = LRect {
                    l: 0,
                    t: 0,
                    r: 4,
                    b: 4,
                };
                let shifted = LRect {
                    l: rct.l,
                    t: rct.t + 1,
                    r: rct.r,
                    b: rct.b + 1,
                };
                let patch = erosion_rgb_patch(&frames.layers[lr], rct);
                frames.layers[lr].paint(&patch, full, shifted, None);
                if grad_af {
                    let patch_a = erosion_gradient_patch(&frames.gradient_a[lr], rct);
                    frames.gradient_a[lr].paint_gradient_rect(shifted, &patch_a, full);
                    let patch_b = erosion_gradient_patch(&frames.gradient_b[lr], rct);
                    frames.gradient_b[lr].paint_gradient_rect(shifted, &patch_b, full);
                    if let Some(decal) = frames.decal_mut(lr) {
                        let patch_dc = erosion_rgb_patch(decal, rct);
                        decal.paint(&patch_dc, full, shifted, None);
                    }
                }
                Ok(())
            },
        )
    })
}
