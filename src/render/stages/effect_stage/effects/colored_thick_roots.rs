use anyhow::{anyhow, Result};

use crate::database::effects_database::{EffectLayerMode, PlantColor};
use crate::geometry::{
    give_dir_for_90_degr_to_line, grid_pos, lerp_f32, lingo_integer, move_to_point, tile_center,
    Vec2,
};
use crate::level::GeoType;
use crate::render::image::Ink;
use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::effect_stage::effect_parameter_enum::EffectParams;
use crate::render::stages::effect_stage::tiles::for_each_effect_tile;

pub(in crate::render::stages::effect_stage) fn render_colored_thick_roots(
    context: &mut EffectContext<'_>,
    params: EffectParams,
) -> Result<()> {
    let plant_color = match params {
        EffectParams::EffectColor(color) => color,
        _ => context.effect.plant_color.unwrap_or(PlantColor::Color2),
    };
    if plant_color == PlantColor::Dead {
        return super::thick_roots::render_thick_roots(context, EffectParams::NoCustom);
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
        let effect = tile_context.effect;
        let frames = &mut *tile_context.frames;
        let rng = &mut *tile_context.rng;

        // renderEffects.ls dispatch: one random(100) roll.
        if (rng.random(100) as f32) >= strength {
            return Ok(());
        }

        let matrix_width = effect.matrix.get_width() as i32;
        let matrix_height = effect.matrix.get_height() as i32;

        'body: {
            let mut frontwall = 0i32;
            let mut backwall = 29i32;
            let mut d = match layer_mode {
                EffectLayerMode::All => rng.random(30) - 1,
                EffectLayerMode::First => {
                    backwall = 9;
                    rng.random(10) - 1
                }
                EffectLayerMode::Second => {
                    frontwall = 10;
                    backwall = 19;
                    rng.random(10) - 1 + 10
                }
                EffectLayerMode::Third => {
                    frontwall = 20;
                    rng.random(10) - 1 + 20
                }
                EffectLayerMode::FirstAndSecond => {
                    backwall = 19;
                    rng.random(20) - 1
                }
                EffectLayerMode::SecondAndThird => {
                    frontwall = 10;
                    rng.random(20) - 1 + 10
                }
            };
            if d > 5 {
                frontwall = 8;
                d = d.clamp(frontwall, 29);
            } else {
                backwall = 5;
            }

            let cell_lr = 1 + i32::from(d > 9) + i32::from(d > 19);
            if level.cell_geo(world_tile, (cell_lr - 1) as usize) != GeoType::Air {
                break 'body;
            }

            let mdpnt = tile_center(view_tile);
            let headpos = mdpnt
                + Vec2::new(
                    -11.0 + rng.random(21) as f32,
                    -11.0 + rng.random(21) as f32,
                );
            let mut pnt = headpos;
            let mut health = 6i32;
            let mut points: Vec<(Vec2, i32, i32)> = vec![(pnt, d, health)];
            let mut dir = 0.0f32;
            let mut floatdpth = d as f32;
            let thickness = (strength / 100.0)
                * (rng.random(10000) as f32 / 10000.0).powf(0.3);

            while pnt.y + origin.y as f32 * 20.0 > -100.0 {
                floatdpth += lerp_f32(-0.3, 0.3, rng.random(1000) as f32 / 1000.0);
                floatdpth = floatdpth.clamp(frontwall as f32, backwall as f32);
                d = lingo_integer(floatdpth).clamp(frontwall, backwall);

                let lstpos = pnt;
                dir = lerp_f32(dir, -45.0 + rng.random(90) as f32, 0.5);
                pnt += Vec2::from_clockwise_degrees(dir) * (2.0 + rng.random(6) as f32);
                let lstgridpos = grid_pos(lstpos) + origin;
                let gridpos = grid_pos(pnt) + origin;

                let mut tlt = 0.0f32;
                for q in -1..=1 {
                    if q == 0 {
                        continue;
                    }
                    let gx = gridpos.x + q;
                    let gy = gridpos.y;
                    let lx = lstgridpos.x + q;
                    let ly = lstgridpos.y;
                    if gx >= 0
                        && gx < matrix_width - 1
                        && gy > 0
                        && gy < matrix_height
                        && lx >= 0
                        && lx < matrix_width - 1
                        && ly > 0
                        && ly < matrix_height
                    {
                        tlt += effect.matrix.get_value(lx as usize, (ly - 1) as usize) * q as f32;
                    }
                }
                pnt.x += (tlt / 100.0) * 2.0;

                let gridpos = grid_pos(pnt) + origin;
                if lstgridpos.x != gridpos.x
                    && gridpos.x >= 0
                    && gridpos.x < matrix_width - 1
                    && gridpos.y >= 0
                    && gridpos.y < matrix_height - 1
                    && lstgridpos.x >= 0
                    && lstgridpos.x < matrix_width - 1
                    && lstgridpos.y >= 0
                    && lstgridpos.y < matrix_height - 1
                    && effect.matrix.get_value(gridpos.x as usize, gridpos.y as usize) == 0.0
                    && effect
                        .matrix
                        .get_value(lstgridpos.x as usize, lstgridpos.y as usize)
                        > 0.0
                {
                    let middle = tile_center(grid_pos(lstpos));
                    pnt.x = pnt.x.clamp(middle.x - 9.0, middle.x + 9.0);
                }

                points.push((pnt, d, health));

                let solid_lr = 1 + i32::from(d > 9) + i32::from(d > 19);
                if solid_matrix.solid_at(lstgridpos, (solid_lr - 1) as usize) {
                    health -= 1;
                    if health < 1 {
                        break;
                    }
                } else {
                    health = (health + 1).clamp(0, 6);
                }

                if require_in_bounds && !level.within_sky_bounds(lstgridpos) {
                    break 'body;
                }
            }

            let mut lstpos = points[0].0 + Vec2::new(0.0, 1.0);
            let mut lastrad = 0.0f32;
            let mut lastperp = Vec2::ZERO;
            let count = points.len();

            for qi in 1..=count {
                let f = qi as f32 / count as f32;
                let (pnt, point_d, point_health) = points[qi - 1];
                let dir = move_to_point(pnt, lstpos, 1.0);
                let perp = give_dir_for_90_degr_to_line(-dir, dir);
                let rad = 0.6
                    + f * 8.0
                        * (point_health as f32 / 6.0)
                        * lerp_f32(0.8, 1.2, rng.random(1000) as f32 / 1000.0)
                        * lerp_f32(thickness, 0.5, 0.2);

                for (c0, c2) in [(0i32, 1.0f32), (1, 0.7), (2, 0.3)] {
                    if point_d - c0 >= 0 && (rad * c2 > 0.8 || c0 == 0) {
                        let qd = [
                            pnt - perp * rad * c2,
                            pnt + perp * rad * c2,
                            (lstpos + dir) + lastperp * lastrad * c2,
                            (lstpos + dir) - lastperp * lastrad * c2,
                        ];
                        let depth = (point_d - c0) as usize;
                        frames.paint_layer_quad_copy(
                            depth,
                            pxl.as_ref(),
                            qd,
                            pxl.rect(),
                            Ink::BackgroundTransparent,
                            Some(color),
                        );
                        if gradient_layer < 2 {
                            frames.paint_root_effect_color_quad(
                                gradient_layer == 0,
                                depth,
                                pxl_dr200.as_ref(),
                                qd,
                                pxl_dr200.rect(),
                                0.0,
                                1.0,
                            );
                        }
                    }
                }

                lstpos = pnt;
                lastperp = perp;
                lastrad = rad;
            }
        }
        Ok(())
    })
}
