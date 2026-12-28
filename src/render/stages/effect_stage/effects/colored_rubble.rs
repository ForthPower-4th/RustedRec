use anyhow::Result;

use crate::database::effects_database::PlantColor;
use crate::geometry::{rotate_to_quad, LRect};
use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::effect_stage::effect_parameter_enum::EffectParams;
use crate::render::stages::effect_stage::tiles::for_each_effect_tile;

use super::plant_common::for_each_standard_plant_point;

pub(in crate::render::stages::effect_stage) fn render_colored_rubble(
    context: &mut EffectContext<'_>,
    _params: EffectParams,
) -> Result<()> {
    let effect_color = match _params {
        EffectParams::EffectColor(color) => color,
        _ => PlantColor::Color2,
    };

    for_each_effect_tile(context, |context, world_tile, strength| {
        let color = effect_color.rgb();
        let gradient_layer = effect_color.gradient_layer();
        let level_on_render = context.level_on_render;

        for_each_standard_plant_point(
            context,
            world_tile,
            strength,
            11.0,
            |frames, rng, point, depth| {
                let base = LRect::from_point_offset(point, -3, -3, 3, 3);
                let rect = LRect {
                    l: base.l - rng.random(3),
                    t: base.t - rng.random(3),
                    r: base.r + rng.random(3),
                    b: base.b + rng.random(3),
                };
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
                let full = source.rect();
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
                        Some(color),
                    );
                    if gradient_layer < 2 {
                        frames.paint_effect_color_quad(
                            gradient_layer == 0,
                            target_depth,
                            source.as_ref(),
                            quad,
                            full,
                            0.0,
                            1.0,
                        );
                    }
                }
                Ok(())
            },
        )
    })
}
