use anyhow::Result;

use crate::database::effects_database::{EffectLayerMode, PlantColor};
use crate::geometry::{Vec2, depth_pnt, tile_center};
use crate::image_util::LRect;
use crate::level::GeoType;
use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::effect_stage::effect_parameter_enum::EffectParams;
use crate::render::stages::effect_stage::tiles::for_each_effect_tile;

use super::plant_common::copy_gradient_asset_rect;

pub(in crate::render::stages::effect_stage) fn render_giant_mushroom(
    context: &mut EffectContext<'_>,
    _params: EffectParams,
) -> Result<()> {
    let mut remaining: Vec<u8> = (1..=7).collect();
    let mut frame_order = Vec::with_capacity(7);
    while !remaining.is_empty() {
        let index = (context.rng.random(remaining.len() as i32) - 1) as usize;
        frame_order.push(remaining.remove(index));
    }
    let mut list_pos = 0usize;
    let layer_mode = context.effect.layer.unwrap_or(EffectLayerMode::All);
    let plant_color = context.effect.plant_color.unwrap_or(PlantColor::Color2);
    let color = plant_color.rgb();
    let gradient_layer = plant_color.gradient_layer();

    for_each_effect_tile(context, |tile_context, world_tile, _strength| {
        let view_tile = tile_context.view_tile(world_tile);
        let frames = &mut *tile_context.frames;
        let rng = &mut *tile_context.rng;
        let level = tile_context.level_on_render.level;
        let layer = match layer_mode {
            EffectLayerMode::All => (rng.random(3) - 1) as usize,
            EffectLayerMode::First => 0,
            EffectLayerMode::Second => 1,
            EffectLayerMode::Third => 2,
            EffectLayerMode::FirstAndSecond => (rng.random(2) - 1) as usize,
            EffectLayerMode::SecondAndThird => rng.random(2) as usize,
        };
        let depth = layer * 10 + (rng.random(9) - 1) as usize;
        let frame = frame_order
            .get(list_pos)
            .copied()
            .ok_or_else(|| anyhow::anyhow!("giant mushroom frame order exhausted"))?;

        if level.cell_geo(world_tile, layer) == GeoType::Air {
            let flip = rng.random(2) == 2;
            let point = tile_center(view_tile)
                + Vec2::new(-10.0 + rng.random(20) as f32, 10.0);
            let rect = LRect::from_point_offset(point, -50, -80, 50, 20);
            let source_rect = LRect {
                l: (frame as i32 - 1) * 100 + 1,
                t: 1,
                r: frame as i32 * 100 + 1,
                b: 101,
            };
            let source = tile_context
                .level_on_render
                .load_member("giantMushroomGraf")
                .ok_or_else(|| anyhow::anyhow!("giantMushroomGraf asset missing"))?;
            if flip {
                frames.paint_layer_quad(
                    depth,
                    source.as_ref(),
                    rect.vert_flip_quad(),
                    source_rect,
                    Some(color),
                );
            } else {
                frames.paint_layer(depth, source.as_ref(), source_rect, rect, Some(color));
            }

            if gradient_layer < 2 {
                let gradient = tile_context
                    .level_on_render
                    .load_member("giantMushroomGrad")
                    .ok_or_else(|| anyhow::anyhow!("giantMushroomGrad asset missing"))?;
                let gradient_point = depth_pnt(point, depth as i32 - 5);
                let gradient_rect =
                    LRect::from_point_offset(gradient_point, -50, -80, 50, 20);
                if flip {
                    frames.paint_effect_color_quad(
                        gradient_layer == 0,
                        depth,
                        gradient.as_ref(),
                        gradient_rect.vert_flip_quad(),
                        source_rect,
                        0.5,
                        1.0,
                    );
                } else {
                    copy_gradient_asset_rect(
                        frames,
                        gradient_layer,
                        depth,
                        gradient.as_ref(),
                        source_rect,
                        gradient_rect,
                        0.5,
                    );
                }
            }
        }

        list_pos += 1;
        if list_pos >= frame_order.len() {
            let mut remaining: Vec<u8> = (1..=7).collect();
            let mut order = Vec::with_capacity(7);
            while !remaining.is_empty() {
                let index = (rng.random(remaining.len() as i32) - 1) as usize;
                order.push(remaining.remove(index));
            }
            frame_order = order;
            list_pos = 0;
        }
        Ok(())
    })
}
