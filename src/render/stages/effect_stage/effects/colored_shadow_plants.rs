use std::f32::consts::PI;

use anyhow::{anyhow, Result};

use crate::database::effects_database::{EffectLayerMode, PlantColor};
use crate::geometry::{
    give_dir_for_90_degr_to_line, grid_pos, lerp_f32, lingo_integer, move_to_point, tile_center,
    Vec2,
};
use crate::image_util::ColorRGB;
use crate::level::GeoType;
use crate::render::image::Ink;
use crate::render::rng::Rng;
use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::effect_stage::effect_parameter_enum::EffectParams;
use crate::render::stages::effect_stage::tiles::for_each_effect_tile;
use crate::render::stages::structs::LayerFrames;

pub(in crate::render::stages::effect_stage) fn render_colored_shadow_plants(
    context: &mut EffectContext<'_>,
    params: EffectParams,
) -> Result<()> {
    let plant_color = match params {
        EffectParams::EffectColor(color) => color,
        _ => context.effect.plant_color.unwrap_or(PlantColor::Color2),
    };
    if plant_color == PlantColor::Dead {
        return super::shadow_plants::render_shadow_plants(context, EffectParams::NoCustom);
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

    // Inlined `coloredSporeGrower` from LBEffects.ls; the module is limited to
    // one function, so this stays a closure.
    let spore_grower = |frames: &mut LayerFrames,
                        rng: &mut Rng,
                        mut pos: Vec2,
                        length: f32,
                        layer: usize,
                        col: ColorRGB| {
        let mut dir = Vec2::new(0.0, -1.0);
        let steps = length.floor() as i32;
        for _ in 0..steps {
            let px = lingo_integer(pos.x) - 1;
            let py = lingo_integer(pos.y) - 1;
            let othercol = frames.layers[layer].get_or_white(px, py);
            if othercol != col && othercol != ColorRGB::WHITE {
                break;
            }
            frames.layers[layer].set_pixel(px, py, col);
            if gradient_layer < 2 {
                if gradient_layer == 0 {
                    frames.gradient_a[layer].set_pixel(px, py, 50);
                } else {
                    frames.gradient_b[layer].set_pixel(px, py, 50);
                }
            }
            pos += dir;
            let roll = rng.random(2);
            if dir.y == -1.0 && roll == 1 {
                if rng.random(2) == 1 {
                    dir = Vec2::new(-1.0, 0.0);
                } else {
                    dir = Vec2::new(1.0, 0.0);
                }
            } else {
                dir = Vec2::new(0.0, -1.0);
            }
        }
    };

    for_each_effect_tile(context, |tile_context, world_tile, strength| {
        let view_tile = tile_context.view_tile(world_tile);
        let origin = tile_context.view_tile_origin;
        let level = tile_context.level_on_render.level;
        let solid_matrix = tile_context.solid_matrix;
        let effect = tile_context.effect;
        let frames = &mut *tile_context.frames;
        let rng = &mut *tile_context.rng;

        // renderEffects.ls dispatch: random(100) and random(3) are both rolled.
        let passes_strength = (rng.random(100) as f32) < strength;
        let passes_coin = rng.random(3) == 1;
        if !(passes_strength && passes_coin) {
            return Ok(());
        }

        let matrix_width = effect.matrix.get_width() as i32;
        let matrix_height = effect.matrix.get_height() as i32;

        'body: {
            let d = match layer_mode {
                EffectLayerMode::All => rng.random(30) - 1,
                EffectLayerMode::First => rng.random(9) - 1,
                EffectLayerMode::Second => rng.random(10) - 1 + 10,
                EffectLayerMode::Third => rng.random(10) - 1 + 20,
                EffectLayerMode::FirstAndSecond => rng.random(20) - 1,
                EffectLayerMode::SecondAndThird => rng.random(20) - 1 + 10,
            };
            let d = if d > 5 { d.clamp(8, 29) } else { d };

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
            let mut health = 6i32;
            let mut points: Vec<(Vec2, i32, i32)> = vec![(pnt, d, health)];
            let mut dir = 180.0f32;
            let mut cycle = lerp_f32(6.0, 12.0, rng.random(10000) as f32 / 10000.0);
            let mut cntr = rng.random(50) as f32;
            let mut tltfac = 0.0f32;

            while pnt.y + origin.y as f32 * 20.0 > -100.0 {
                cntr += 1.0;
                let lstpos = pnt;
                dir = lerp_f32(dir, 180.0 - 45.0 + rng.random(90) as f32, 0.1);
                dir += ((cntr / cycle) * PI * 2.0).sin() * 8.0;
                cycle += 0.1;
                if cycle > 35.0 {
                    cycle = 35.0;
                }
                pnt += Vec2::from_clockwise_degrees(dir) * 3.0;

                let lstgridpos = grid_pos(lstpos) + origin;

                let mut tlt = 0.0f32;
                for q in -1..=1 {
                    if q == 0 {
                        continue;
                    }
                    let lx = lstgridpos.x + q;
                    let row0 = lstgridpos.y + 1;
                    if lx >= 0
                        && lx < matrix_width - 1
                        && row0 + 1 > 0
                        && row0 + 1 < matrix_height
                    {
                        tlt += effect.matrix.get_value(lx as usize, row0 as usize) * q as f32;
                    }
                }
                pnt.x += (tlt / 100.0) * lerp_f32(-2.0, 1.0, tltfac.powf(0.85));
                tltfac += 0.002;
                if tltfac > 1.0 {
                    tltfac = 1.0;
                }

                points.push((pnt, d, health));

                if solid_matrix.solid_at(lstgridpos, (lr - 1) as usize) {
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

            let fuzzlength = 20 + rng.random(50);
            let mut thickness = (strength / 100.0)
                * (rng.random(10000) as f32 / 10000.0).powf(0.3);
            thickness = lerp_f32(
                thickness,
                (points.len() as f32).clamp(20.0, 180.0) / 180.0,
                0.5,
            );

            let mut lstpos = points[0].0 + Vec2::new(0.0, 1.0);
            let mut lastrad = 0.0f32;
            let mut lastperp = Vec2::ZERO;
            let count = points.len();

            for qi in 1..=count {
                let f0 = qi as f32 / count as f32;
                let (pnt, point_d, point_health) = points[qi - 1];
                let dir = move_to_point(pnt, lstpos, 1.0);
                let perp = give_dir_for_90_degr_to_line(-dir, dir);
                let f = (f0 * PI * 0.5).sin();
                let rad = 1.1
                    + f * 7.0
                        * (point_health as f32 / 6.0)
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

                        if rng.random(30) == 1 {
                            let distance = pnt.distance(lstpos)
                                * rng.random(10000) as f32
                                / 10000.0;
                            let pos = pnt + move_to_point(pnt, lstpos, distance);
                            let length =
                                15.0 + rng.random(50) as f32 * (1.0 - f);
                            spore_grower(
                                &mut *frames,
                                &mut *rng,
                                pos,
                                length,
                                depth,
                                color,
                            );
                        }

                        // Lingo `&` evaluates both operands, so both random
                        // rolls happen even when qi >= fuzzlength.
                        let fuzz_roll = rng.random(fuzzlength);
                        let coin_roll = rng.random(6);
                        let qi_i32 = qi as i32;
                        if qi_i32 < fuzzlength && fuzz_roll > qi_i32 && coin_roll == 1 {
                            let f2 = qi as f32 / fuzzlength as f32;
                            let distance = pnt.distance(lstpos)
                                * rng.random(10000) as f32
                                / 10000.0;
                            let pos = pnt + move_to_point(pnt, lstpos, distance);
                            let length =
                                65.0 + rng.random(50) as f32 * (1.0 - f2);
                            spore_grower(
                                &mut *frames,
                                &mut *rng,
                                pos,
                                length,
                                depth,
                                color,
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
