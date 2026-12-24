use anyhow::{anyhow, Result};

use crate::database::effects_database::{EffectLayerMode, PlantColor};
use crate::geometry::{
    give_dir_for_90_degr_to_line, grid_pos, LRect, Vec2, move_to_point, tile_center,
};
use crate::image_util::ColorRGB;
use crate::level::GeoType;
use crate::render::image::Ink;
use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::effect_stage::effect_parameter_enum::EffectParams;
use crate::render::stages::effect_stage::tiles::for_each_effect_tile;

pub(in crate::render::stages::effect_stage) fn render_grape_roots(
    context: &mut EffectContext<'_>,
    _params: EffectParams,
) -> Result<()> {
    let plant_color = context.effect.plant_color.unwrap_or(PlantColor::Color2);
    let color = plant_color.rgb();
    let gradient_layer = plant_color.gradient_layer();
    let layer_mode = context.effect.layer.unwrap_or(EffectLayerMode::All);
    let require_in_bounds = context.effect.require_in_bounds.unwrap_or(false);

    for_each_effect_tile(context, |tile_context, world_tile, strength| {
        let view_tile = tile_context.view_tile(world_tile);
        let origin = tile_context.view_tile_origin;
        let level = tile_context.level_on_render.level;
        let level_on_render = tile_context.level_on_render;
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
                let mut grape: Vec<Vec2> = Vec::new();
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
                        let pxl = level_on_render
                            .load_asset("pxl")
                            .ok_or_else(|| anyhow!("pxl asset missing"))?;
                        frames.paint_layer_quad_copy(
                            d as usize,
                            pxl.as_ref(),
                            qd,
                            pxl.rect(),
                            Ink::Copy,
                            Some(ColorRGB::RED),
                        );
                    }

                    let lst_world = grid_pos(lstpos) + origin;
                    if solid_matrix.solid_at(lst_world, (lr - 1) as usize) {
                        break;
                    }
                    if require_in_bounds && !level.within_sky_bounds(lst_world) {
                        break 'body;
                    }
                    if rng.random(10) == 1 {
                        grape.push(pnt);
                    }
                }

                if require_in_bounds && !quads.is_empty() {
                    let pxl = level_on_render
                        .load_asset("pxl")
                        .ok_or_else(|| anyhow!("pxl asset missing"))?;
                    for qdd in quads {
                        frames.paint_layer_quad_copy(
                            d as usize,
                            pxl.as_ref(),
                            qdd,
                            pxl.rect(),
                            Ink::Copy,
                            Some(ColorRGB::RED),
                        );
                    }
                }

                // The C# code fetches grapegraf unconditionally after the root loop.
                let grapegraf = level_on_render
                    .load_asset("grapegraf")
                    .ok_or_else(|| anyhow!("grapegraf asset missing"))?;
                let grapegrad = if gradient_layer < 2 {
                    Some(
                        level_on_render
                            .load_asset("grapegrad")
                            .ok_or_else(|| anyhow!("grapegrad asset missing"))?,
                    )
                } else {
                    None
                };

                let grape_count = grape.len();
                for (index, &point) in grape.iter().enumerate() {
                    let i = index as i32 + 1;
                    let rand = rng.random(4);
                    let mut pt = point;
                    if rng.random(2) == 1 {
                        pt -= Vec2::new((6 - rand) as f32, 0.0);
                    } else {
                        pt -= Vec2::new((-6 + rand) as f32, 0.0);
                    }
                    let qd = LRect::from_point_offset(pt, -6, -6, 6, 6);
                    let source = LRect {
                        l: 12 * (rand - 1),
                        t: 0,
                        r: 12 * rand - 1,
                        b: 11,
                    };
                    frames.paint_layer(
                        d as usize,
                        grapegraf.as_ref(),
                        source,
                        qd,
                        Some(color),
                    );
                    if let Some(grapegrad) = &grapegrad {
                        let blend = if i > grape_count as i32 - 3 {
                            0.1
                        } else {
                            1.0 - i as f32 / grape_count as f32
                        };
                        frames.paint_effect_color_quad(
                            gradient_layer == 0,
                            d as usize,
                            grapegrad.as_ref(),
                            qd.quad(),
                            source,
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
