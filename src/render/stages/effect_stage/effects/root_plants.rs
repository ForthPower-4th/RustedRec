use anyhow::Result;
use std::f32::consts::PI;

use crate::database::effects_database::{EffectLayerMode, PlantColor};
use crate::geometry::{
    Vec2, give_dir_for_90_degr_to_line, grid_pos, lerp_f32, move_to_point, tile_center,
};
use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::effect_stage::effect_parameter_enum::EffectParams;
use crate::render::stages::effect_stage::tiles::for_each_effect_tile;

pub(in crate::render::stages::effect_stage) fn render_root_plants(
    context: &mut EffectContext<'_>,
    _params: EffectParams,
) -> Result<()> {
    let plant_color = context.effect.plant_color.unwrap_or(PlantColor::Color2);
    let color = plant_color.rgb();
    let gradient_layer = plant_color.gradient_layer();
    let layer_mode = context.effect.layer.unwrap_or(EffectLayerMode::All);
    let require_in_bounds = context.effect.require_in_bounds.unwrap_or(false);
    let pxl = context
        .load_asset("pxl")
        .ok_or_else(|| anyhow::anyhow!("pxl asset missing"))?;
    let pxl_dr = if gradient_layer < 2 {
        Some(
            context
                .load_asset("pxlDR200")
                .ok_or_else(|| anyhow::anyhow!("pxlDR200 asset missing"))?,
        )
    } else {
        None
    };

    for_each_effect_tile(context, |tile_context, world_tile, strength| {
        let view_tile = tile_context.view_tile(world_tile);
        let frames = &mut *tile_context.frames;
        let rng = &mut *tile_context.rng;
        let level = tile_context.level_on_render.level;
        let solid_matrix = tile_context.solid_matrix;
        let effect = tile_context.effect;
        let origin = tile_context.view_tile_origin;

        // renderEffects.ls dispatch: random(100) < strength and random(3) = 1.
        let passes_strength = (rng.random(100) as f32) < strength;
        let passes_coin = rng.random(3) == 1;
        if !(passes_strength && passes_coin) {
            return Ok(());
        }

        let mut d = match layer_mode {
            EffectLayerMode::All => rng.random(30) - 1,
            EffectLayerMode::First => rng.random(9) - 1,
            EffectLayerMode::Second => rng.random(10) - 1 + 10,
            EffectLayerMode::Third => rng.random(10) - 1 + 20,
            EffectLayerMode::FirstAndSecond => rng.random(20) - 1,
            EffectLayerMode::SecondAndThird => rng.random(20) - 1 + 10,
        };
        if d > 5 {
            d = d.clamp(8, 29);
        }
        let lr = 1 + i32::from(d > 9) + i32::from(d > 19);
        if level.cell_geo(world_tile, (lr - 1) as usize) != crate::level::GeoType::Air {
            return Ok(());
        }

        let middle = tile_center(view_tile);
        let mut pnt = middle
            + Vec2::new(
                (-11 + rng.random(21)) as f32,
                (-11 + rng.random(21)) as f32,
            );
        let mut health = 6;
        let mut points: Vec<(Vec2, i32, i32)> = vec![(pnt, d, health)];
        let mut dir = 180.0f32;
        let mut cycle = lerp_f32(6.0, 12.0, rng.random(10000) as f32 / 10000.0);
        let mut cntr = rng.random(50);
        let mut tltfac = 0.0f32;

        while pnt.y + origin.y as f32 * 20.0 > -100.0 {
            cntr += 1;
            let lstpos = pnt;
            dir = lerp_f32(dir, 180.0 - 45.0 + rng.random(90) as f32, 0.1);
            dir += ((cntr as f32 / cycle) * PI * 2.0).sin() * 8.0;
            cycle += 0.1;
            if cycle > 35.0 {
                cycle = 35.0;
            }
            pnt += Vec2::from_clockwise_degrees(dir) * 3.0;
            let lst_world = grid_pos(lstpos) + origin;
            let mut tlt = 0.0f32;
            for dq in [-1, 1] {
                let tx = lst_world.x + dq;
                let ty = lst_world.y + 1;
                if tx >= 0
                    && tx < effect.matrix.get_width() as i32 - 1
                    && ty >= 0
                    && ty < effect.matrix.get_height() as i32 - 1
                {
                    tlt += effect.matrix.get_value(tx as usize, ty as usize) * dq as f32;
                }
            }
            pnt.x += (tlt / 100.0) * lerp_f32(-2.0, 1.0, tltfac.powf(0.85));
            tltfac += 0.002;
            if tltfac > 1.0 {
                tltfac = 1.0;
            }
            points.push((pnt, d, health));
            if solid_matrix.solid_at(lst_world, (lr - 1) as usize) {
                health -= 1;
                if health < 1 {
                    break;
                }
            } else {
                health = (health + 1).clamp(0, 6);
            }
            if require_in_bounds && !level.within_sky_bounds(lst_world) {
                return Ok(());
            }
        }

        let _fuzzlength = 20.0 + rng.random(50) as f32;
        let mut thickness =
            (strength / 100.0) * (rng.random(10000) as f32 / 10000.0).powf(0.3);
        thickness = lerp_f32(
            thickness,
            (points.len() as f32).clamp(20.0, 180.0) / 180.0,
            0.5,
        );
        let mut lstpos = points[0].0 + Vec2::new(0.0, 1.0);
        let mut lastrad = 0.0f32;
        let mut lastperp = Vec2::ZERO;
        let count = points.len() as f32;

        for (index, &(point, point_d, point_health)) in points.iter().enumerate() {
            let f = (index as f32 + 1.0) / count;
            let point_dir = move_to_point(point, lstpos, 1.0);
            let perp = give_dir_for_90_degr_to_line(-point_dir, point_dir);
            let f = (f * PI * 0.5).sin();
            let rad = 1.1
                + f * 7.0
                    * (point_health as f32 / 6.0)
                    * lerp_f32(thickness, 0.5, 0.2);
            for (offset, mult) in [(0, 1.0f32), (1, 0.7), (2, 0.3)] {
                let depth = point_d - offset;
                if depth >= 0 && (rad * mult > 0.8 || offset == 0) {
                    let quad = [
                        point - perp * rad * mult,
                        point + perp * rad * mult,
                        lstpos + point_dir + lastperp * lastrad * mult,
                        lstpos + point_dir - lastperp * lastrad * mult,
                    ];
                    frames.paint_layer_quad(
                        depth as usize,
                        pxl.as_ref(),
                        quad,
                        pxl.rect(),
                        Some(color),
                    );
                    if let Some(pxl_dr) = pxl_dr.as_ref() {
                        frames.paint_gradient_quad(
                            gradient_layer == 0,
                            depth as usize,
                            pxl_dr.as_ref(),
                            quad,
                            pxl_dr.rect(),
                        );
                    }
                }
            }
            lstpos = point;
            lastperp = perp;
            lastrad = rad;
        }
        Ok(())
    })
}
