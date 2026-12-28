use anyhow::Result;

use crate::database::effects_database::{EffectLayerMode, PlantColor};
use crate::geometry::{
    IVec2, Vec2, deg_to_vec_fac2, flip_quad_h, grid_pos, lerp_f32, look_at_point, move_to_point,
    rotate_to_quad, tile_center,
};
use crate::image_util::LRect;
use crate::level::GeoType;
use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::effect_stage::effect_parameter_enum::EffectParams;
use crate::render::stages::effect_stage::tiles::for_each_effect_tile;

pub(in crate::render::stages::effect_stage) fn render_thunder_growers(
    context: &mut EffectContext<'_>,
    _params: EffectParams,
) -> Result<()> {
    let plant_color = context.effect.plant_color.unwrap_or(PlantColor::Color2);
    let color = plant_color.rgb();
    let gradient_layer = plant_color.gradient_layer();
    let layer_mode = context.effect.layer.unwrap_or(EffectLayerMode::All);
    let require_in_bounds = context.effect.require_in_bounds.unwrap_or(false);

    for_each_effect_tile(context, |tile_context, world_tile, _strength| {
        let view_tile = tile_context.view_tile(world_tile);
        let frames = &mut *tile_context.frames;
        let rng = &mut *tile_context.rng;
        let level = tile_context.level_on_render.level;
        let solid_matrix = tile_context.solid_matrix;
        let effect = tile_context.effect;
        let d = match layer_mode {
            EffectLayerMode::All => rng.random(29),
            EffectLayerMode::First => rng.random(9),
            EffectLayerMode::Second => rng.random(10) - 1 + 10,
            EffectLayerMode::Third => rng.random(10) - 1 + 20,
            EffectLayerMode::FirstAndSecond => rng.random(19),
            EffectLayerMode::SecondAndThird => rng.random(20) - 1 + 10,
        };
        let lr = 1 + i32::from(d > 9) + i32::from(d > 19);

        if level.cell_geo(world_tile, (lr - 1) as usize) == GeoType::Air {
            let middle = tile_center(view_tile);
            let headpos = middle
                + Vec2::new(
                    -11.0 + rng.random(21) as f32,
                    -11.0 + rng.random(21) as f32,
                );
            let mut pnt = headpos;
            let mut lastdir = 119.0 + rng.random(121) as f32;
            let mut blnd = 1.0f32;
            let mut blnd2 = 1.0f32;
            let mut wdth = 0.2f32;
            let mut searchbase = 50.0f32;
            let mut deferred: Vec<([Vec2; 4], LRect, f32)> = Vec::new();
            let source_bush = tile_context
                .level_on_render
                .load_member("thunderBushGraf")
                .ok_or_else(|| anyhow::anyhow!("thunderBushGraf asset missing"))?;
            let gradient_bush = tile_context
                .level_on_render
                .load_member("thunderBushGrad")
                .ok_or_else(|| anyhow::anyhow!("thunderBushGrad asset missing"))?;
            let soft_brush = tile_context
                .level_on_render
                .load_member("softBrush1")
                .ok_or_else(|| anyhow::anyhow!("softBrush1 asset missing"))?;

            while pnt.y < 30000.0 {
                let mut dir = 10.0 + rng.random(300) as f32;
                dir = lerp_f32(lastdir, dir, 0.35);
                let lastpnt = pnt;
                pnt += deg_to_vec_fac2(dir, 1.0, 1.0) * 30.0;

                if searchbase > 0.0 {
                    let mut movedir = Vec2::ZERO;
                    for tst in [
                        IVec2::new(-1, 0),
                        IVec2::new(1, 0),
                        IVec2::new(1, 1),
                        IVec2::new(0, 1),
                        IVec2::new(-1, 1),
                    ] {
                        let tstpnt = grid_pos(lastpnt)
                            + tile_context.view_tile_origin
                            + tst;
                        if level.within_sky_bounds(tstpnt) {
                            movedir += Vec2::new(tst.x as f32, tst.y as f32)
                                * effect
                                    .matrix
                                    .get_value(tstpnt.x as usize, tstpnt.y as usize);
                        }
                    }
                    pnt += (movedir / 100.0) * searchbase;
                    searchbase -= 1.5;
                    pnt = lastpnt + move_to_point(lastpnt, pnt, 30.0);
                }
                lastdir = dir;

                let center = (lastpnt + pnt) / 2.0;
                let mut quad = rotate_to_quad(
                    center.x - 10.0 * wdth,
                    center.y - 25.0,
                    center.x + 10.0 * wdth,
                    center.y + 25.0,
                    look_at_point(lastpnt, pnt),
                );
                if rng.random(2) == 1 {
                    quad = flip_quad_h(quad);
                }
                wdth += (rng.random(1000) as f32 / 1000.0) / 5.0;
                if wdth > 1.0 {
                    wdth = 1.0;
                }
                let frame = rng.random(13);
                let source_rect = LRect {
                    l: (frame - 1) * 20,
                    t: 1,
                    r: frame * 20,
                    b: 51,
                };
                if require_in_bounds {
                    deferred.push((quad, source_rect, blnd));
                } else {
                    frames.paint_layer_quad(d as usize, source_bush.as_ref(), quad, source_rect, Some(color));
                    if gradient_layer < 2 {
                        frames.paint_effect_color_quad(
                            gradient_layer == 0,
                            d as usize,
                            gradient_bush.as_ref(),
                            quad,
                            source_rect,
                            0.5,
                            blnd,
                        );
                    }
                }
                blnd *= 0.85;

                if blnd2 > 0.0 {
                    let center2 = (lastpnt + pnt) / 2.0;
                    let quad2 = rotate_to_quad(
                        center2.x - 12.0,
                        center2.y - 36.0,
                        center2.x + 12.0,
                        center2.y + 36.0,
                        look_at_point(lastpnt, pnt),
                    );
                    if gradient_layer < 2 {
                        let full = LRect {
                            l: 0,
                            t: 0,
                            r: soft_brush.width as i32,
                            b: soft_brush.height as i32,
                        };
                        frames.paint_effect_color_quad(
                            gradient_layer == 0,
                            d as usize,
                            soft_brush.as_ref(),
                            quad2,
                            full,
                            0.5,
                            blnd2,
                        );
                    }
                    blnd2 -= 0.15;
                }

                let tlpos = grid_pos(pnt) + tile_context.view_tile_origin;
                if require_in_bounds && !level.within_sky_bounds(tlpos) {
                    return Ok(());
                }
                if !level.within_level_bounds(tlpos) {
                    break;
                } else if solid_matrix.solid_at(tlpos, (lr - 1) as usize) {
                    break;
                }
            }

            if require_in_bounds {
                for (quad, source_rect, blend) in deferred {
                    frames.paint_layer_quad(
                        d as usize,
                        source_bush.as_ref(),
                        quad,
                        source_rect,
                        Some(color),
                    );
                    if gradient_layer < 2 {
                        frames.paint_effect_color_quad(
                            gradient_layer == 0,
                            d as usize,
                            gradient_bush.as_ref(),
                            quad,
                            source_rect,
                            0.5,
                            blend,
                        );
                    }
                }
            }
        }
        Ok(())
    })
}
