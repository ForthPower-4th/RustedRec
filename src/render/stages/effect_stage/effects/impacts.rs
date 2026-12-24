use anyhow::Result;

use crate::image_util::ColorRGB;
use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::effect_stage::effect_parameter_enum::EffectParams;
use crate::render::stages::effect_stage::tiles::for_each_effect_tile;

use super::erosion_common::for_each_standard_erosion_point;

pub(in crate::render::stages::effect_stage) fn render_impacts(
    context: &mut EffectContext<'_>,
    _params: EffectParams,
) -> Result<()> {
    let impact1 = context
        .load_asset("Impact1")
        .ok_or_else(|| anyhow::anyhow!("Impact1 asset missing"))?;
    let impact2 = context
        .load_asset("Impact2")
        .ok_or_else(|| anyhow::anyhow!("Impact2 asset missing"))?;
    let impact3 = context
        .load_asset("Impact3")
        .ok_or_else(|| anyhow::anyhow!("Impact3 asset missing"))?;

    for_each_effect_tile(context, |context, world_tile, strength| {
        for_each_standard_erosion_point(
            context,
            world_tile,
            strength,
            |frames, rng, _effect, lr, point, dmin, dmax| {
                if (lr as i32) < dmin || (lr as i32) > dmax {
                    return Ok(());
                }
                // C# always consumes random(110) first, then replaces the
                // value with a layer-range-specific roll.
                let mut chance = rng.random(110);
                if lr <= 9 {
                    chance = rng.random(6);
                } else if lr <= 19 {
                    chance = rng.random(90);
                }
                if chance != 1 {
                    return Ok(());
                }

                // The impact sampler turns white pixels into the "W" marker,
                // which is never equal to DRWhite, so this branch always runs.
                let variant = rng.random(8);
                let base_x = point.x.round() as i32 - 15;
                let base_y = point.y.round() as i32 - 15;
                let variant_offset = (variant - 1) * 20;
                let lr_i = lr as i32;
                for lch in 0..=19 {
                    let x = base_x + lch;
                    for lcv in 1..=20 {
                        let y = base_y + lcv;
                        if frames.layers[lr].get_or_white(x, y) != ColorRGB::WHITE {
                            for ivar in 1..=3 {
                                let target = (lr_i + ivar - 1).clamp(dmin, dmax) as usize;
                                let impact = match ivar {
                                    1 => impact1.as_ref(),
                                    2 => impact2.as_ref(),
                                    _ => impact3.as_ref(),
                                };
                                if impact.get_or_white(lch + variant_offset, lcv) != ColorRGB::WHITE
                                {
                                    frames.layers[target].set_pixel(x, y, ColorRGB::WHITE);
                                }
                            }
                        }
                    }
                }
                Ok(())
            },
        )
    })
}
