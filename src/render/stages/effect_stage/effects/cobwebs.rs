use std::f32::consts::PI;

use anyhow::Result;

use crate::database::effects_database::{EffectLayerMode, PlantColor};
use crate::geometry::{
    lerp_f32, lingo_integer, look_at_point, rotate_to_quad, tile_center, IVec2, LRect, Vec2,
};
use crate::image_util::ColorRGB;
use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::effect_stage::effect_parameter_enum::{
    EffectColorIntensity, EffectParams,
};
use crate::render::stages::effect_stage::tiles::for_each_effect_tile;

pub(in crate::render::stages::effect_stage) fn render_cobwebs(
    context: &mut EffectContext<'_>,
    params: EffectParams,
) -> Result<()> {
    let (effect_color, color_intensity) = match params {
        EffectParams::Cobwebs {
            effect_color,
            color_intensity,
        } => (effect_color, color_intensity),
        _ => (PlantColor::Dead, EffectColorIntensity::Medium),
    };
    let layer_mode = context.effect.layer.unwrap_or(EffectLayerMode::All);
    let pixel = context
        .load_asset("pxl")
        .ok_or_else(|| anyhow::anyhow!("pxl asset missing"))?;

    for_each_effect_tile(context, |tile_context, world_tile, _strength| {
        let frames = &mut *tile_context.frames;
        let rng = &mut *tile_context.rng;
        let solid_matrix = tile_context.solid_matrix;
        let size = tile_context.level_on_render.level.level_size_tiles();
        let camera_px = Vec2::new(
            tile_context.view_tile_origin.x as f32 * 20.0,
            tile_context.view_tile_origin.y as f32 * 20.0,
        );

        let d: i32 = match layer_mode {
            EffectLayerMode::All => rng.random(29),
            EffectLayerMode::First => rng.random(9),
            EffectLayerMode::Second => rng.random(10) - 1 + 10,
            EffectLayerMode::Third => rng.random(10) - 1 + 20,
            EffectLayerMode::FirstAndSecond => rng.random(19),
            EffectLayerMode::SecondAndThird => rng.random(20) - 1 + 10,
        };
        let lr = 1 + i32::from(d > 9) + i32::from(d > 19);
        if solid_matrix.solid_at(world_tile, (lr - 1) as usize) {
            return Ok(());
        }

        let startpt = tile_center(world_tile)
            + Vec2::new(
                (-11 + rng.random(21)) as f32,
                (-11 + rng.random(21)) as f32,
            );
        let mut rot = rng.random(360);
        let mut angs: Vec<(i32, Vec2)> = Vec::new();
        for _ in 0..60 {
            let mut pt = startpt;
            for _ in 0..50 {
                let radians = rot as f32 * PI / 180.0;
                pt += Vec2::new(radians.cos() * 2.0, radians.sin() * 2.0);
                let ipt_x = lingo_integer((pt.x + 10.0) / 20.0) - 1;
                let ipt_y = lingo_integer((pt.y + 10.0) / 20.0) - 1;
                if ipt_x < 0 || ipt_x >= size.x as i32 || ipt_y < 0 || ipt_y >= size.y as i32 {
                    break;
                }
                if solid_matrix.solid_at(IVec2::new(ipt_x, ipt_y), (lr - 1) as usize) {
                    angs.push((rot, pt));
                    break;
                }
            }
            rot = (rot + 6) % 360;
        }
        if angs.len() < 3 {
            return Ok(());
        }

        let mut picked: Vec<(i32, Vec2)> =
            vec![angs[(rng.random(angs.len() as i32) - 1) as usize]];
        let maxpts = rng.random(8.min(angs.len() as i32 - 2)) + 2;
        for i in 2..=maxpts {
            let last_angle = picked.last().map(|item| item.0).unwrap_or(0);
            let initial = angs.len() as i32;
            for j in (1..=initial).rev() {
                let mut dif = (last_angle - angs[(j - 1) as usize].0).abs();
                if dif > 180 {
                    dif = 360 - dif;
                }
                if dif < 15 {
                    angs.remove((j - 1) as usize);
                }
            }
            if angs.is_empty() && i <= 3 {
                return Ok(());
            }
            if angs.is_empty() {
                break;
            }
            picked.push(angs[(rng.random(angs.len() as i32) - 1) as usize]);
        }
        picked.sort_by(|a, b| {
            (a.0, a.1.x, a.1.y)
                .partial_cmp(&(b.0, b.1.x, b.1.y))
                .unwrap_or(std::cmp::Ordering::Equal)
        });

        let (web_color, effect_a) = match effect_color {
            PlantColor::Color1 => (ColorRGB::new(150, 0, 150), true),
            PlantColor::Color2 => (ColorRGB::new(0, 150, 150), true),
            PlantColor::Dead => (ColorRGB::new(255, 0, 0), false),
        };
        let web_intensity = match color_intensity {
            EffectColorIntensity::High => 0.8,
            EffectColorIntensity::Medium => 0.5,
            EffectColorIntensity::Low => 0.2,
            EffectColorIntensity::None => 0.0,
            EffectColorIntensity::Random => 0.5,
        };
        let draw_effect =
            effect_a && color_intensity != EffectColorIntensity::None;

        let mut mn = 9999.0f32;
        for item in &picked {
            let len = startpt.distance(item.1);
            mn = mn.min(len);
            let mid = (startpt + item.1) * 0.5 - camera_px;
            let quad = rotate_to_quad(
                mid.x - 0.5,
                mid.y - len / 2.0,
                mid.x + 0.5,
                mid.y + len / 2.0,
                look_at_point(startpt, item.1),
            );
            frames.paint_layer_quad(
                d as usize,
                pixel.as_ref(),
                quad,
                LRect {
                    l: 0,
                    t: 0,
                    r: 1,
                    b: 1,
                },
                Some(web_color),
            );
            if draw_effect {
                frames.paint_effect_color_quad(
                    effect_a,
                    d as usize,
                    pixel.as_ref(),
                    quad,
                    LRect {
                        l: 0,
                        t: 0,
                        r: 1,
                        b: 1,
                    },
                    0.5,
                    web_intensity,
                );
            }
        }

        let pxlspc = rng.random(4) as f32 + 4.0;
        let outer = (mn / pxlspc).floor() as i32;
        for i in 1..=outer {
            for j in 1..=picked.len() {
                if rng.random(10) == 1 {
                    continue;
                }
                let cur = picked[j - 1];
                let nxt = if j != picked.len() {
                    picked[j]
                } else {
                    picked[0]
                };
                let mut dif = nxt.0 - cur.0;
                if nxt.0 < cur.0 {
                    dif = 360 - cur.0 + nxt.0;
                }
                if dif >= 150 {
                    continue;
                }
                let clrp = (i as f32 + j as f32 / picked.len() as f32) * pxlspc
                    / startpt.distance(cur.1);
                let nlrp = (i as f32 + (j as f32 + 1.0) / picked.len() as f32) * pxlspc
                    / startpt.distance(nxt.1);
                let cur_point = Vec2::new(
                    lerp_f32(startpt.x, cur.1.x, clrp),
                    lerp_f32(startpt.y, cur.1.y, clrp),
                ) - camera_px;
                let nxt_point = Vec2::new(
                    lerp_f32(startpt.x, nxt.1.x, nlrp),
                    lerp_f32(startpt.y, nxt.1.y, nlrp),
                ) - camera_px;
                let ang = look_at_point(cur_point, nxt_point);
                let len = cur_point.distance(nxt_point);
                let mid = (cur_point + nxt_point) * 0.5;
                let quad = rotate_to_quad(
                    mid.x - 0.5,
                    mid.y - len / 2.0,
                    mid.x + 0.5,
                    mid.y + len / 2.0,
                    ang,
                );
                frames.paint_layer_quad(
                    d as usize,
                    pixel.as_ref(),
                    quad,
                    LRect {
                        l: 0,
                        t: 0,
                        r: 1,
                        b: 1,
                    },
                    Some(web_color),
                );
                if draw_effect {
                    frames.paint_effect_color_quad(
                        effect_a,
                        d as usize,
                        pixel.as_ref(),
                        quad,
                        LRect {
                            l: 0,
                            t: 0,
                            r: 1,
                            b: 1,
                        },
                        0.5,
                        web_intensity,
                    );
                }
            }
        }

        Ok(())
    })
}
