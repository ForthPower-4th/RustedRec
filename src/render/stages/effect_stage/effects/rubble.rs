use anyhow::Result;

use crate::geometry::rotate_to_quad;
use crate::image_util::{ColorRGB, LRect};
use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::effect_stage::effect_parameter_enum::EffectParams;
use crate::render::stages::effect_stage::tiles::for_each_effect_tile;

use super::plant_common::for_each_standard_plant_point;

pub(in crate::render::stages::effect_stage) fn render_rubble(
    context: &mut EffectContext<'_>,
    _params: EffectParams,
) -> Result<()> {
    for_each_effect_tile(context, |context, world_tile, strength| {
        let level_on_render = context.level_on_render;

        for_each_standard_plant_point(
            context,
            world_tile,
            strength,
            11.0,
            |frames, rng, point, depth| {
                let l = point.x.round() as i32 - 3 - rng.random(3);
                let t = point.y.round() as i32 - 3 - rng.random(3);
                let r = point.x.round() as i32 + 3 + rng.random(3);
                let b = point.y.round() as i32 + 3 + rng.random(3);
                let rect = LRect { l, t, r, b };
                let quad = rotate_to_quad(
                    rect.l as f32,
                    rect.t as f32,
                    rect.r as f32,
                    rect.b as f32,
                    rng.random(360) as f32,
                );
                let variant = rng.random(4);
                let source = level_on_render
                    .load_member(&format!("rubbleGraf{variant}"))
                    .ok_or_else(|| anyhow::anyhow!("rubbleGraf{variant} asset missing"))?;
                let full = LRect {
                    l: 0,
                    t: 0,
                    r: source.width as i32,
                    b: source.height as i32,
                };
                for rep in 1..=4 {
                    let target_depth = depth + (rep - 1);
                    if target_depth > 29 {
                        break;
                    }
                    frames.paint_layer_quad(
                        target_depth,
                        source.as_ref(),
                        quad,
                        full,
                        Some(ColorRGB::new(0, 255, 0)),
                    );
                }
                Ok(())
            },
        )
    })
}
