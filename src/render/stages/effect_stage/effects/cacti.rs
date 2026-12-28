use anyhow::Result;

use crate::database::effects_database::PlantColor;
use crate::geometry::{lingo_integer, look_at_point, rotate_to_quad, IVec2, LRect, Vec2};
use crate::level::GeoType;
use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::effect_stage::effect_parameter_enum::EffectParams;
use crate::render::stages::effect_stage::tiles::for_each_effect_tile;

use super::plant_common::{copy_gradient_asset_rect, for_each_standard_plant_point};

pub(in crate::render::stages::effect_stage) fn render_cacti(
    context: &mut EffectContext<'_>,
    _params: EffectParams,
) -> Result<()> {
    for_each_effect_tile(context, |context, world_tile, strength| {
        let plant_color = context.effect.plant_color.unwrap_or(PlantColor::Color2);
        let color = plant_color.rgb();
        let gradient_layer = plant_color.gradient_layer();
        let level_on_render = context.level_on_render;
        let level = context.level_on_render.level;
        let solid_matrix = context.solid_matrix;
        let circle = level_on_render
            .load_member("bigCircle")
            .ok_or_else(|| anyhow::anyhow!("bigCircle asset missing"))?;
        let soft_brush = if gradient_layer < 2 {
            Some(
                level_on_render
                    .load_member("softBrush1")
                    .ok_or_else(|| anyhow::anyhow!("softBrush1 asset missing"))?,
            )
        } else {
            None
        };

        for_each_standard_plant_point(
            context,
            world_tile,
            strength,
            3.0,
            |frames, rng, point, depth| {
                let layer = depth / 10;
                let geo = level.cell_geo(world_tile, layer);
                let mut repeat = 1i32;
                loop {
                    let inner = rng.random(3);
                    if repeat > rng.random(inner) {
                        break;
                    }
                    let sz = 0.5
                        + rng.random(lingo_integer(strength * 0.7)) as f32 * 0.01;
                    let mut rotat = -45.0 + rng.random(90) as f32;

                    if !solid_matrix.solid_at(world_tile + IVec2::new(-1, 1), layer)
                        || geo == GeoType::SlopeLeftUp
                    {
                        rotat -= 10.0 + rng.random(30) as f32;
                    }
                    if !solid_matrix.solid_at(world_tile + IVec2::new(1, 1), layer)
                        || geo == GeoType::SlopeRightUp
                    {
                        rotat += 10.0 + rng.random(30) as f32;
                    }

                    let tip = point + (Vec2::from_clockwise_degrees(rotat) * 15.0) * sz;
                    let middle = (point + tip) * 0.5;
                    let mx = middle.x.round() as i32;
                    let my = middle.y.round() as i32;
                    let quad = rotate_to_quad(
                        mx as f32 - 4.0 * sz,
                        my as f32 - 7.0 * sz,
                        mx as f32 + 4.0 * sz,
                        my as f32 + 8.0 * sz,
                        look_at_point(point, tip),
                    );
                    frames.paint_layer_quad(
                        depth,
                        circle.as_ref(),
                        quad,
                        circle.rect(),
                        Some(color),
                    );

                    if let Some(soft_brush) = soft_brush.as_ref() {
                        let tx = tip.x.round() as i32;
                        let ty = tip.y.round() as i32;
                        let rect = LRect {
                            l: (tx as f32 - 9.0 * sz - 3.0).round() as i32,
                            t: (ty as f32 - 6.0 * sz - 3.0).round() as i32,
                            r: (tx as f32 + 9.0 * sz + 3.0).round() as i32,
                            b: (ty as f32 + 13.0 * sz + 3.0).round() as i32,
                        };
                        copy_gradient_asset_rect(
                            frames,
                            gradient_layer,
                            depth,
                            soft_brush.as_ref(),
                            soft_brush.rect(),
                            rect,
                            0.5,
                        );
                    }
                    repeat += 1;
                }
                Ok(())
            },
        )
    })
}
