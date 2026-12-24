use anyhow::Result;

use crate::database::effects_database::{EffectLayerMode, PlantColor};
use crate::geometry::{
    Vec2, deg_to_vec_fac2, give_dir_for_90_degr_to_line, grid_pos, move_to_point, tile_center,
};
use crate::image_util::ColorRGB;
use crate::level::GeoType;
use crate::render::image::Ink;
use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::effect_stage::effect_parameter_enum::{
    EffectColorIntensity, EffectFruitDensity, EffectParams,
};
use crate::render::stages::effect_stage::tiles::for_each_effect_tile;

pub(in crate::render::stages::effect_stage) fn render_ivy(
    context: &mut EffectContext<'_>,
    params: EffectParams,
) -> Result<()> {
    let (color_intensity, fruit_density, leaf_density) = match params {
        EffectParams::Ivy {
            color_intensity,
            fruit_density,
            leaf_density,
        } => (color_intensity, fruit_density, leaf_density),
        _ => (EffectColorIntensity::Medium, EffectFruitDensity::None, 2),
    };
    let plant_color = context.effect.plant_color.unwrap_or(PlantColor::Color2);
    let color = plant_color.rgb();
    let gradient_layer = plant_color.gradient_layer();
    let layer_mode = context.effect.layer.unwrap_or(EffectLayerMode::All);
    let require_in_bounds = context.effect.require_in_bounds.unwrap_or(false);
    let fruit_percent = match fruit_density {
        EffectFruitDensity::High => 75,
        EffectFruitDensity::Medium => 50,
        EffectFruitDensity::Low => 25,
        EffectFruitDensity::None => 0,
    };

    for_each_effect_tile(context, |tile_context, world_tile, strength| {
        let view_tile = tile_context.view_tile(world_tile);
        let level = tile_context.level_on_render.level;
        let view_origin = tile_context.view_tile_origin;
        let solid_matrix = tile_context.solid_matrix;
        let pxl = tile_context
            .level_on_render
            .load_asset("pxl")
            .ok_or_else(|| anyhow::anyhow!("pxl asset missing"))?;
        let ivy_leaf = tile_context
            .level_on_render
            .load_asset("IvyLeafGraf")
            .ok_or_else(|| anyhow::anyhow!("IvyLeafGraf asset missing"))?;
        let ivy_med = tile_context
            .level_on_render
            .load_asset("IvyLeafGradMed")
            .ok_or_else(|| anyhow::anyhow!("IvyLeafGradMed asset missing"))?;
        let ivy_low = tile_context
            .level_on_render
            .load_asset("IvyLeafGradLow")
            .ok_or_else(|| anyhow::anyhow!("IvyLeafGradLow asset missing"))?;
        let fruit = tile_context
            .level_on_render
            .load_asset("IvyFruit")
            .ok_or_else(|| anyhow::anyhow!("IvyFruit asset missing"))?;
        let leaf_rect = ivy_leaf.rect();
        let fruit_rect = fruit.rect();
        let frames = &mut *tile_context.frames;
        let rng = &mut *tile_context.rng;

        for _ in 0..3 {
            if (rng.random(100) as f32) >= strength {
                continue;
            }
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
                continue;
            }

            let middle = tile_center(view_tile);
            let left_border = middle.x - 10.0;
            let right_border = middle.x + 10.0;
            let headpos = middle
                + Vec2::new(
                    -11.0 + rng.random(21) as f32,
                    -11.0 + rng.random(21) as f32,
                );
            let mut pnt = headpos;
            let mut ivy_grad = match color_intensity {
                EffectColorIntensity::High => ivy_leaf.clone(),
                EffectColorIntensity::Medium => ivy_med.clone(),
                EffectColorIntensity::Low => ivy_low.clone(),
                EffectColorIntensity::None => pxl.clone(),
                EffectColorIntensity::Random => match rng.random(4) {
                    1 => ivy_leaf.clone(),
                    2 => ivy_med.clone(),
                    3 => ivy_low.clone(),
                    _ => pxl.clone(),
                },
            };
            let _ = rng.random(100);
            let mut deferred: Vec<_> = Vec::new();
            let mut aborted = false;

            while pnt.y + view_origin.y as f32 * 20.0 > -100.0 {
                let ivy_random = rng.random(100);
                let fruit_random = rng.random(100);
                let lastpnt = pnt;
                pnt += deg_to_vec_fac2(-45.0 + rng.random(90) as f32, 1.0, 1.0)
                    * (2.0 + rng.random(6) as f32);
                pnt.x = pnt.x.clamp(left_border, right_border);
                let dir = move_to_point(pnt, lastpnt, 1.0);
                let crossdir = give_dir_for_90_degr_to_line(-dir, dir);
                let qd = [
                    pnt - crossdir,
                    pnt + crossdir,
                    lastpnt + crossdir,
                    lastpnt - crossdir,
                ];
                let two = Vec2::new(2.0, 2.0);
                let one = Vec2::new(1.0, 1.0);
                let test = [
                    pnt - crossdir - two,
                    pnt + crossdir,
                    lastpnt + crossdir - two,
                    lastpnt - crossdir,
                ];
                let fruity_test = [
                    pnt - crossdir - one,
                    pnt + crossdir,
                    lastpnt + crossdir - one,
                    lastpnt - crossdir,
                ];
                let leaf_dest = [
                    test[0] + Vec2::new(leaf_rect.l as f32, leaf_rect.l as f32),
                    test[1] + Vec2::new(leaf_rect.t as f32, leaf_rect.t as f32),
                    test[2] + Vec2::new(leaf_rect.r as f32, leaf_rect.r as f32),
                    test[3] + Vec2::new(leaf_rect.b as f32, leaf_rect.b as f32),
                ];
                let fruit_dest = [
                    fruity_test[0] + Vec2::new(fruit_rect.l as f32, fruit_rect.l as f32),
                    fruity_test[1] + Vec2::new(fruit_rect.t as f32, fruit_rect.t as f32),
                    fruity_test[2] + Vec2::new(fruit_rect.r as f32, fruit_rect.r as f32),
                    fruity_test[3] + Vec2::new(fruit_rect.b as f32, fruit_rect.b as f32),
                ];
                let has_fruit = fruit_random < fruit_percent;
                let has_leaf = ivy_random < leaf_density as i32;

                if require_in_bounds {
                    deferred.push((
                        qd,
                        has_fruit,
                        has_leaf,
                        fruit_dest,
                        leaf_dest,
                        ivy_grad.clone(),
                    ));
                } else {
                    frames.paint_layer_quad_copy(
                        d as usize,
                        pxl.as_ref(),
                        qd,
                        pxl.rect(),
                        Ink::Copy,
                        Some(color),
                    );
                    if has_fruit {
                        frames.paint_layer_quad_copy(
                            d as usize,
                            fruit.as_ref(),
                            fruit_dest,
                            fruit.rect(),
                            Ink::Copy,
                            Some(ColorRGB::new(255, 0, 255)),
                        );
                        frames.paint_gradient_quad(true, d as usize, fruit.as_ref(), fruit_dest, fruit.rect());
                    }
                    if has_leaf {
                        frames.paint_layer_quad_copy(
                            d as usize,
                            ivy_leaf.as_ref(),
                            leaf_dest,
                            ivy_leaf.rect(),
                            Ink::Copy,
                            Some(color),
                        );
                        if color_intensity != EffectColorIntensity::None && gradient_layer < 2 {
                            frames.paint_gradient_quad(
                                gradient_layer == 0,
                                d as usize,
                                ivy_grad.as_ref(),
                                leaf_dest,
                                ivy_grad.rect(),
                            );
                        }
                    }
                }

                if color_intensity == EffectColorIntensity::Random {
                    ivy_grad = match rng.random(4) {
                        1 => ivy_leaf.clone(),
                        2 => ivy_med.clone(),
                        3 => ivy_low.clone(),
                        _ => pxl.clone(),
                    };
                }
                let tile_pos = grid_pos(lastpnt) + view_origin;
                if require_in_bounds && !level.within_sky_bounds(tile_pos) {
                    aborted = true;
                    break;
                }
                if solid_matrix.solid_at(tile_pos, (lr - 1) as usize) {
                    break;
                }
            }

            if require_in_bounds && !aborted {
                for (qd, has_fruit, has_leaf, fruit_dest, leaf_dest, ivy_grad) in deferred {
                    frames.paint_layer_quad_copy(
                        d as usize,
                        pxl.as_ref(),
                        qd,
                        pxl.rect(),
                        Ink::Copy,
                        Some(color),
                    );
                    if has_fruit {
                        frames.paint_layer_quad_copy(
                            d as usize,
                            fruit.as_ref(),
                            fruit_dest,
                            fruit.rect(),
                            Ink::Copy,
                            Some(ColorRGB::new(255, 0, 255)),
                        );
                        frames.paint_gradient_quad(true, d as usize, fruit.as_ref(), fruit_dest, fruit.rect());
                    }
                    if has_leaf {
                        frames.paint_layer_quad_copy(
                            d as usize,
                            ivy_leaf.as_ref(),
                            leaf_dest,
                            ivy_leaf.rect(),
                            Ink::Copy,
                            Some(color),
                        );
                        if color_intensity != EffectColorIntensity::None && gradient_layer < 2 {
                            frames.paint_gradient_quad(
                                gradient_layer == 0,
                                d as usize,
                                ivy_grad.as_ref(),
                                leaf_dest,
                                ivy_grad.rect(),
                            );
                        }
                    }
                }
            }
        }
        Ok(())
    })
}
