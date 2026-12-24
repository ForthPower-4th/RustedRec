use std::f32::consts::PI;

use anyhow::Result;

use crate::database::effects_database::{EffectLayerMode, PlantColor};
use crate::geometry::{lingo_integer, look_at_point, rotate_to_quad_fix, IVec2, LRect, Vec2};
use crate::image_util::ColorRGB;
use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::effect_stage::effect_parameter_enum::{
    EffectColorIntensity, EffectParams,
};
use crate::render::stages::effect_stage::tiles::for_each_effect_tile;

pub(in crate::render::stages::effect_stage) fn render_mosaic_plants(
    context: &mut EffectContext<'_>,
    params: EffectParams,
) -> Result<()> {
    let (color_intensity, has_flowers, detail_color) = match params {
        EffectParams::MosaicPlants {
            color_intensity,
            has_flowers,
            detail_color,
        } => (color_intensity, has_flowers, detail_color),
        _ => (
            EffectColorIntensity::Medium,
            false,
            PlantColor::Color1,
        ),
    };

    let plant_color = context.effect.plant_color.unwrap_or(PlantColor::Color2);
    let color = plant_color.rgb();
    let gradient_layer = plant_color.gradient_layer();
    let detail_tint = detail_color.rgb();
    let detail_gradient_layer = detail_color.gradient_layer();
    let layer_mode = context.effect.layer.unwrap_or(EffectLayerMode::All);
    let size = context.level_on_render.level.level_size_tiles();

    // `initMosaicPlants` runs once before the effect's tiles. Its RNG uses the
    // effect seed, exactly like the C# global `mosaicPlantStarts` setup.
    let starts = {
        let rng = &mut *context.rng;
        let matrix = &context.effect.matrix;
        let mut peaks: Vec<Vec2> = Vec::new();
        let mut counters: Vec<i32> = Vec::new();

        for x in 0..size.x {
            for y in 0..size.y {
                let value = matrix.get_value(x as usize, y as usize);
                if value <= 0.0 {
                    continue;
                }
                let mut test = true;
                if x > 0 && matrix.get_value((x - 1) as usize, y as usize) > value {
                    test = false;
                }
                if x + 1 < size.x && matrix.get_value((x + 1) as usize, y as usize) > value {
                    test = false;
                }
                if y > 0 && matrix.get_value(x as usize, (y - 1) as usize) > value {
                    test = false;
                }
                if y + 1 < size.y && matrix.get_value(x as usize, (y + 1) as usize) > value {
                    test = false;
                }
                if test {
                    peaks.push(Vec2::new(x as f32, y as f32));
                    counters.push(1);
                }
            }
        }

        for _ in 0..3 {
            let mut i = 0usize;
            while i + 1 < peaks.len() {
                let mut active = peaks[i];
                let mut j = i + 1;
                while j < peaks.len() {
                    let current = peaks[j];
                    if active.distance(current) < 5.0 {
                        active = (active * counters[i] as f32 + current * counters[j] as f32)
                            / (counters[i] + counters[j]) as f32;
                        peaks[i] = active;
                        peaks.remove(j);
                        counters[i] += 1;
                        counters.remove(j);
                    } else {
                        j += 1;
                    }
                }
                i += 1;
            }

            for peak in peaks.iter_mut() {
                let dx = rng.random(3) as f32 - 2.0;
                let dy = rng.random(3) as f32 - 2.0;
                *peak = Vec2::new(
                    (peak.x + dx).clamp(0.0, (size.x - 1) as f32),
                    (peak.y + dy).clamp(0.0, (size.y - 1) as f32),
                );
            }
        }

        let mut i = peaks.len();
        while i > 0 {
            let index = i - 1;
            let px = lingo_integer(peaks[index].x) as usize;
            let py = lingo_integer(peaks[index].y) as usize;
            let temp = matrix.get_value(px, py);
            let roll = rng.random(100);
            if (roll as f32 / 100.0).powf(3.0) * 100.0 > temp {
                peaks.remove(index);
                counters.remove(index);
            }
            i -= 1;
        }
        peaks
    };

    let pixel = context
        .load_asset("pxl")
        .ok_or_else(|| anyhow::anyhow!("pxl asset missing"))?;
    let leaf = context
        .load_asset("mosaicLeafGraf")
        .ok_or_else(|| anyhow::anyhow!("mosaicLeafGraf asset missing"))?;

    for_each_effect_tile(context, |tile_context, world_tile, _strength| {
        let frames = &mut *tile_context.frames;
        let rng = &mut *tile_context.rng;
        let solid_matrix = tile_context.solid_matrix;
        let matrix = &tile_context.effect.matrix;

        let maxblnd = match color_intensity {
            EffectColorIntensity::High => 0.8,
            EffectColorIntensity::Medium => 0.5,
            EffectColorIntensity::Low => 0.2,
            EffectColorIntensity::Random => rng.random(3) as f32 * 0.3 - 0.1,
            EffectColorIntensity::None => 0.0,
        };

        // The mosaic effect accepts only the first/second layer options; other
        // values pick a layer from the solid matrix, like the Lingo reference.
        let layer_choice: i32 = match layer_mode {
            EffectLayerMode::First => 1,
            EffectLayerMode::Second => 2,
            _ => {
                if solid_matrix.solid_at(world_tile, 1) {
                    1
                } else {
                    2
                }
            }
        };
        if layer_choice == 1 {
            if solid_matrix.solid_at(world_tile, 0) {
                return Ok(());
            }
        } else if solid_matrix.solid_at(world_tile, 1) {
            return Ok(());
        }

        let mut start_index = None;
        for (index, point) in starts.iter().enumerate() {
            if lingo_integer(point.x) == world_tile.x
                && lingo_integer(point.y) == world_tile.y
            {
                start_index = Some(index);
                break;
            }
        }
        let Some(start_index) = start_index else {
            return Ok(());
        };
        let startpt = starts[start_index];

        // C# checks `solidMtrx[start][lr + 1]`; the 1-based layer index maps to
        // `layer_choice` in Rust's 0-based solid matrix.
        if !solid_matrix.solid_at(
            IVec2::new(lingo_integer(startpt.x), lingo_integer(startpt.y)),
            layer_choice as usize,
        ) {
            return Ok(());
        }

        let mut clspt = Vec2::new(-100000.0, -100000.0);
        for point in &starts {
            if *point != startpt && startpt.distance(*point) < startpt.distance(clspt) {
                clspt = *point;
            }
        }

        let maxiter = rng.random(1500) + 500;
        let ofst = rng.random(360) as f32;
        let mut leaves: Vec<Vec2> = Vec::new();
        for i in 1..=maxiter {
            let ds = (i as f32).sqrt() * 0.3;
            let ang = i as f32 * PI * (3.0 - 5.0f32.sqrt());
            let pt =
                startpt + Vec2::new((ang + ofst).cos() * ds, (ang + ofst).sin() * ds);
            if pt.x < 0.0
                || pt.x > (size.x - 1) as f32
                || pt.y < 0.0
                || pt.y > (size.y - 1) as f32
            {
                continue;
            }
            let px = lingo_integer(pt.x);
            let py = lingo_integer(pt.y);
            let str_strength = matrix.get_value(px as usize, py as usize);
            // Lingo's `and` does not short-circuit, so random(6) is consumed on
            // every sampled point.
            let roll6 = rng.random(6);
            let stop = (str_strength < 1.0 && i > 10 + roll6)
                || solid_matrix.solid_at(
                    IVec2::new(px, py),
                    (layer_choice - 1) as usize,
                );
            if stop {
                break;
            }
            if startpt.distance(pt) > clspt.distance(pt) {
                if rng.random(4) == 1 {
                    break;
                }
                continue;
            }
            leaves.push(pt);
        }

        let oldl = leaves.len() as i32;
        for i in (1..=oldl).rev() {
            if rng.random(oldl) < i - 8 {
                leaves.remove((i - 1) as usize);
            }
        }

        let stem_depth = if layer_choice == 1 { 9 } else { 19 };
        let leaf_depth = stem_depth - 1;
        let flower_depth = stem_depth - 2;
        let graf_size = Vec2::new(3.0, 6.5);
        let origin = Vec2::new(
            tile_context.view_tile_origin.x as f32,
            tile_context.view_tile_origin.y as f32,
        );
        let leaf_count = leaves.len();

        for i in (1..=leaf_count as i32).rev() {
            let leafpt = leaves[(i - 1) as usize];

            let midpoint = (startpt + leafpt) * 0.5;
            let stem_center = (midpoint - origin) * 20.0 + Vec2::new(30.0, 30.0);
            let stem_size = Vec2::new(
                0.5,
                lingo_integer(startpt.distance(leafpt) * 20.0) as f32 * 0.5,
            );
            let stem_quad = rotate_to_quad_fix(
                stem_center.x - stem_size.x,
                stem_center.y - stem_size.y,
                stem_center.x + stem_size.x,
                stem_center.y + stem_size.y,
                look_at_point(leafpt, startpt),
            );
            frames.paint_layer_quad(
                stem_depth,
                pixel.as_ref(),
                stem_quad,
                LRect {
                    l: 0,
                    t: 0,
                    r: 1,
                    b: 1,
                },
                Some(ColorRGB::RED),
            );

            let leaf_center = (leafpt - origin) * 20.0 + Vec2::new(30.0, 30.0);
            let leaf_quad = rotate_to_quad_fix(
                leaf_center.x - graf_size.x,
                leaf_center.y - graf_size.y,
                leaf_center.x + graf_size.x,
                leaf_center.y + graf_size.y,
                look_at_point(leafpt, startpt),
            );
            frames.paint_layer_quad(
                leaf_depth,
                leaf.as_ref(),
                leaf_quad,
                LRect {
                    l: 0,
                    t: 0,
                    r: 6,
                    b: 11,
                },
                Some(color),
            );
            if color_intensity != EffectColorIntensity::None && gradient_layer < 2 {
                let blend =
                    maxblnd * (1.0 - (i as f32 / leaf_count as f32) * 0.5);
                frames.paint_effect_color_quad(
                    gradient_layer == 0,
                    leaf_depth,
                    leaf.as_ref(),
                    leaf_quad,
                    LRect {
                        l: 6,
                        t: 0,
                        r: 12,
                        b: 11,
                    },
                    0.5,
                    blend,
                );
            }
        }

        let flower_count = lingo_integer(leaf_count as f32 / 50.0) + 1;
        for _ in 0..flower_count {
            // Lingo's `and` evaluates random(3) even when Flowers is off.
            let roll = rng.random(3);
            if has_flowers && roll == 1 {
                let Some(last_leaf) = leaves.last().copied() else {
                    continue;
                };
                let ds =
                    rng.random(lingo_integer(startpt.distance(last_leaf))) as f32 * 0.45;
                let ang = rng.random(360) as f32 / PI;
                let center = startpt + Vec2::new(ang.cos() * ds, ang.sin() * ds);
                let center_px = (center - origin) * 20.0 + Vec2::new(30.0, 30.0);
                let mut petal_ang = rng.random(lingo_integer(360.0 / PI)) as f32;
                let amount = rng.random(3) + 3;
                for _ in 0..amount {
                    let petal =
                        center_px + Vec2::new(petal_ang.cos(), petal_ang.sin()) * 6.5;
                    let petal_quad = rotate_to_quad_fix(
                        petal.x - graf_size.x,
                        petal.y - graf_size.y,
                        petal.x + graf_size.x,
                        petal.y + graf_size.y,
                        look_at_point(petal, center_px),
                    );
                    frames.paint_layer_quad(
                        flower_depth,
                        leaf.as_ref(),
                        petal_quad,
                        LRect {
                            l: 0,
                            t: 0,
                            r: 6,
                            b: 11,
                        },
                        Some(detail_tint),
                    );
                    // The C# call computes its blend argument regardless of the
                    // detail gradient layer, so random(10) is always consumed.
                    let blend = (rng.random(10) as f32 + 90.0) / 100.0;
                    if detail_gradient_layer < 2 {
                        frames.paint_effect_color_quad(
                            detail_gradient_layer == 0,
                            flower_depth,
                            leaf.as_ref(),
                            petal_quad,
                            LRect {
                                l: 6,
                                t: 0,
                                r: 12,
                                b: 11,
                            },
                            0.5,
                            blend,
                        );
                    }
                    petal_ang += 2.0 * PI / amount as f32;
                }
            }
        }

        Ok(())
    })
}
