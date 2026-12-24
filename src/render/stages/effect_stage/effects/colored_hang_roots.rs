use anyhow::{anyhow, Result};

use crate::database::effects_database::{EffectLayerMode, PlantColor};
use crate::geometry::{
    give_dir_for_90_degr_to_line, grid_pos, move_to_point, tile_center, Vec2,
};
use crate::level::GeoType;
use crate::render::image::Ink;
use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::effect_stage::effect_parameter_enum::EffectParams;
use crate::render::stages::effect_stage::tiles::for_each_effect_tile;

pub(in crate::render::stages::effect_stage) fn render_colored_hang_roots(
    context: &mut EffectContext<'_>,
    params: EffectParams,
) -> Result<()> {
    let plant_color = match params {
        EffectParams::EffectColor(color) => color,
        _ => context.effect.plant_color.unwrap_or(PlantColor::Color2),
    };
    if plant_color == PlantColor::Dead {
        return super::hang_roots::render_hang_roots(context, EffectParams::NoCustom);
    }
    let color = plant_color.rgb();
    let gradient_layer = plant_color.gradient_layer();
    let layer_mode = context.effect.layer.unwrap_or(EffectLayerMode::All);
    let require_in_bounds = context.effect.require_in_bounds.unwrap_or(false);
    let pxl = context
        .load_asset("pxl")
        .ok_or_else(|| anyhow!("pxl asset missing"))?;
    let pxl_dr200 = context
        .load_asset("pxlDR200")
        .ok_or_else(|| anyhow!("pxlDR200 asset missing"))?;

    for_each_effect_tile(context, |tile_context, world_tile, strength| {
        let view_tile = tile_context.view_tile(world_tile);
        let origin = tile_context.view_tile_origin;
        let level = tile_context.level_on_render.level;
        let solid_matrix = tile_context.solid_matrix;
        let frames = &mut *tile_context.frames;
        let rng = &mut *tile_context.rng;

        // renderEffects.ls dispatch: three independent random(100) rolls.
        for _ in 0..3 {
            if (rng.random(100) as f32) >= strength {
                continue;
            }
            'body: {
                let d = match layer_mode {
                    EffectLayerMode::All => rng.random(30) - 1,
                    EffectLayerMode::First => rng.random(10) - 1,
                    EffectLayerMode::Second => rng.random(10) - 1 + 10,
                    EffectLayerMode::Third => rng.random(10) - 1 + 20,
                    EffectLayerMode::FirstAndSecond => rng.random(20) - 1,
                    EffectLayerMode::SecondAndThird => rng.random(20) - 1 + 10,
                };
                let lr = 1 + i32::from(d > 9) + i32::from(d > 19);
                if level.cell_geo(world_tile, (lr - 1) as usize) != GeoType::Air {
                    break 'body;
                }

                let mdpnt = tile_center(view_tile);
                let headpos = mdpnt
                    + Vec2::new(
                        -11.0 + rng.random(21) as f32,
                        -11.0 + rng.random(21) as f32,
                    );
                let mut pnt = headpos;
                let lftborder = mdpnt.x - 10.0;
                let rgthborder = mdpnt.x + 10.0;
                let mut quads: Vec<[Vec2; 4]> = Vec::new();

                while pnt.y + origin.y as f32 * 20.0 > -100.0 {
                    let lstpos = pnt;
                    pnt += Vec2::from_clockwise_degrees(-45.0 + rng.random(90) as f32)
                        * (2.0 + rng.random(6) as f32);
                    pnt.x = pnt.x.clamp(lftborder, rgthborder);
                    let dir = move_to_point(pnt, lstpos, 1.0);
                    let crossdir = give_dir_for_90_degr_to_line(-dir, dir);
                    let qd = [
                        pnt - crossdir,
                        pnt + crossdir,
                        lstpos + crossdir,
                        lstpos - crossdir,
                    ];

                    if require_in_bounds {
                        quads.push(qd);
                    } else {
                        frames.paint_layer_quad_copy(
                            d as usize,
                            pxl.as_ref(),
                            qd,
                            pxl.rect(),
                            Ink::Copy,
                            Some(color),
                        );
                        if gradient_layer < 2 {
                            frames.paint_root_effect_color_quad(
                                gradient_layer == 0,
                                d as usize,
                                pxl_dr200.as_ref(),
                                qd,
                                pxl_dr200.rect(),
                                0.0,
                                1.0,
                            );
                        }
                    }

                    if solid_matrix.solid_at(grid_pos(lstpos) + origin, (lr - 1) as usize) {
                        break;
                    }
                    if require_in_bounds
                        && !level.within_sky_bounds(grid_pos(lstpos) + origin)
                    {
                        break 'body;
                    }
                }

                if require_in_bounds {
                    for qdd in quads {
                        frames.paint_layer_quad_copy(
                            d as usize,
                            pxl.as_ref(),
                            qdd,
                            pxl.rect(),
                            Ink::Copy,
                            Some(color),
                        );
                        if gradient_layer < 2 {
                            frames.paint_root_effect_color_quad(
                                gradient_layer == 0,
                                d as usize,
                                pxl_dr200.as_ref(),
                                qdd,
                                pxl_dr200.rect(),
                                0.0,
                                1.0,
                            );
                        }
                    }
                }
            }
        }
        Ok(())
    })
}
