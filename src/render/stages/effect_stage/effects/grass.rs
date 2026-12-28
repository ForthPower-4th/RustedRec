use anyhow::Result;

use crate::database::effects_database::{EffectLayerMode, PlantColor};
use crate::geometry::{IVec2, LRect};
use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::effect_stage::effect_parameter_enum::EffectParams;
use crate::render::stages::effect_stage::tiles::for_each_effect_tile;

use super::plant_common::{copy_gradient_asset_rect, give_ground_pos};

pub(in crate::render::stages::effect_stage) fn render_grass(
    context: &mut EffectContext<'_>,
    _params: EffectParams,
) -> Result<()> {
    for_each_effect_tile(context, |context, world_tile, strength| {
        let view_tile = context.view_tile(world_tile);
        let frames = &mut *context.frames;
        let rng = &mut *context.rng;
        let level = context.level_on_render.level;
        let level_on_render = context.level_on_render;
        let solid_matrix = context.solid_matrix;
        let effect = context.effect;

        let plant_color = effect.plant_color.unwrap_or(PlantColor::Color2);
        let color = plant_color.rgb();
        let gradient_layer = plant_color.gradient_layer();
        let layer_mode = effect.layer.unwrap_or(EffectLayerMode::All);
        let source = level_on_render
            .load_member("GrassGraf")
            .ok_or_else(|| anyhow::anyhow!("GrassGraf asset missing"))?;
        let gradient = if gradient_layer < 2 {
            Some(
                level_on_render
                    .load_member("GrassGrad")
                    .ok_or_else(|| anyhow::anyhow!("GrassGrad asset missing"))?,
            )
        } else {
            None
        };

        // `grass` halves its amount whenever a lower diagonal neighbour is
        // open, and the C# loop checks the bound again after every point.
        let mut amount = 10.0f32;
        for layer in layer_mode.layer_indices() {
            if solid_matrix.solid_at(world_tile, *layer)
                || !solid_matrix.solid_at(world_tile + IVec2::new(0, 1), *layer)
            {
                continue;
            }
            let mut cntr = 1i32;
            while cntr as f32 <= strength * 0.01 * amount {
                let point = give_ground_pos(level, view_tile, world_tile, *layer, rng);
                let depth = (rng.random(9) + (*layer as i32) * 10) as usize;

                if !solid_matrix.solid_at(world_tile + IVec2::new(-1, 1), *layer) {
                    amount /= 2.0;
                }
                if !solid_matrix.solid_at(world_tile + IVec2::new(1, 1), *layer) {
                    amount /= 2.0;
                }

                let rect = LRect::from_point_offset(point, -10, -20, 10, 10);
                let rnd = rng.random(20);
                let flip = rng.random(2) == 2;
                let source_rect = LRect {
                    l: (rnd - 1) * 20 + 1,
                    t: 0,
                    r: rnd * 20 + 1,
                    b: 30,
                };
                if flip {
                    let quad = rect.vert_flip_quad();
                    frames.paint_layer_quad(
                        depth,
                        source.as_ref(),
                        quad,
                        source_rect,
                        Some(color),
                    );
                    if let Some(gradient) = gradient.as_ref() {
                        frames.paint_effect_color_quad(
                            gradient_layer == 0,
                            depth,
                            gradient.as_ref(),
                            quad,
                            source_rect,
                            0.5,
                            1.0,
                        );
                    }
                } else {
                    frames.paint_layer(depth, source.as_ref(), source_rect, rect, Some(color));
                    if let Some(gradient) = gradient.as_ref() {
                        copy_gradient_asset_rect(
                            frames,
                            gradient_layer,
                            depth,
                            gradient.as_ref(),
                            source_rect,
                            rect,
                            0.5,
                        );
                    }
                }
                cntr += 1;
            }
        }
        Ok(())
    })
}
