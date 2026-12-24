use anyhow::Result;

use crate::image_util::ColorRGB;
use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::effect_stage::effect_parameter_enum::EffectParams;
use crate::render::stages::effect_stage::tiles::for_each_effect_tile;

use super::erosion_common::for_each_standard_erosion_point;

pub(in crate::render::stages::effect_stage) fn render_roughen(
    context: &mut EffectContext<'_>,
    _params: EffectParams,
) -> Result<()> {
    let roughen_texture = context
        .load_asset("roughenTexture")
        .ok_or_else(|| anyhow::anyhow!("roughenTexture asset missing"))?;
    let green = ColorRGB::new(0, 255, 0);

    for_each_effect_tile(context, |context, world_tile, strength| {
        for_each_standard_erosion_point(
            context,
            world_tile,
            strength,
            |frames, rng, _effect, lr, point, dmin, dmax| {
                if (lr as i32) < dmin || (lr as i32) > dmax {
                    return Ok(());
                }
                if frames.layers[lr].pixel(point) != green {
                    return Ok(());
                }
                let texture = roughen_texture.as_ref();
                let variant = rng.random(20);
                let base_x = point.x.round() as i32 - 3;
                let base_y = point.y.round() as i32 - 3;
                for lch in 0..=6 {
                    for lcv in 0..=6 {
                        let x = base_x + lch;
                        let y = base_y + lcv;
                        if frames.layers[lr].get_or_white(x, y) == green {
                            let gtcl = texture.get_or_white(lch + (variant - 1) * 7, lcv);
                            if gtcl != ColorRGB::WHITE {
                                frames.layers[lr].set_pixel(x, y, gtcl);
                            }
                        }
                    }
                }
                Ok(())
            },
        )
    })
}
