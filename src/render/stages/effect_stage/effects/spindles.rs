use anyhow::{anyhow, Result};

use crate::database::effects_database::{EffectLayerMode, PlantColor};
use crate::geometry::{
    bezier, grid_pos, lerp_f32, tile_center, IVec2, Vec2, LRect,
};
use crate::level::GeoType;
use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::effect_stage::effect_parameter_enum::EffectParams;
use crate::render::stages::effect_stage::tiles::for_each_effect_tile;

pub(in crate::render::stages::effect_stage) fn render_spindles(
    context: &mut EffectContext<'_>,
    _params: EffectParams,
) -> Result<()> {
    let plant_color = context.effect.plant_color.unwrap_or(PlantColor::Color2);
    let color = plant_color.rgb();
    let gradient_layer = plant_color.gradient_layer();
    let layer_mode = context.effect.layer.unwrap_or(EffectLayerMode::All);
    let pxl = context
        .load_asset("pxl")
        .ok_or_else(|| anyhow!("pxl asset missing"))?;

    let restrict_i = |value: i32, low: i32, high: i32| {
        if value < low {
            low
        } else if value > high {
            high
        } else {
            value
        }
    };

    for_each_effect_tile(context, |tile_context, world_tile, _strength| {
        let view_tile = tile_context.view_tile(world_tile);
        let origin = tile_context.view_tile_origin;
        let level = tile_context.level_on_render.level;
        let solid_matrix = tile_context.solid_matrix;
        let frames = &mut *tile_context.frames;
        let rng = &mut *tile_context.rng;

        'body: {
            let (lr, dmin, dmax) = match layer_mode {
                EffectLayerMode::All => (rng.random(3) - 1, 6, 29),
                EffectLayerMode::First => (0, 6, 9),
                EffectLayerMode::Second => (1, 10, 19),
                EffectLayerMode::Third => (2, 20, 29),
                EffectLayerMode::FirstAndSecond => (rng.random(2) - 1, 6, 19),
                EffectLayerMode::SecondAndThird => (rng.random(2), 10, 29),
            };
            let mut currentlr = lr * 10 + rng.random(9) - 1;
            if level.cell_geo(world_tile, lr as usize) != GeoType::Air {
                break 'body;
            }

            let dup = solid_matrix.solid_at(world_tile + IVec2::new(0, -1), lr as usize);
            let ddn = solid_matrix.solid_at(world_tile + IVec2::new(0, 1), lr as usize);
            let dlf = solid_matrix.solid_at(world_tile + IVec2::new(-1, 0), lr as usize);
            let drg = solid_matrix.solid_at(world_tile + IVec2::new(1, 0), lr as usize);
            if !(dup || ddn || dlf || drg) {
                break 'body;
            }

            let mdpnt = tile_center(view_tile);
            let mut headpos = mdpnt;
            let mut startbez: [i32; 4] = [0; 4];
            if dup {
                headpos = mdpnt
                    + Vec2::new(rng.random(21) as f32 - 11.0, -10.0);
                startbez = [2, 3, 5, 6];
            }
            if ddn {
                headpos = mdpnt
                    + Vec2::new(rng.random(21) as f32 - 11.0, 10.0);
                startbez = [1, 4, 7, 8];
            }
            if dlf {
                headpos = mdpnt
                    + Vec2::new(-10.0, rng.random(21) as f32 - 11.0);
                startbez = [1, 2, 6, 7];
            }
            if drg {
                headpos = mdpnt
                    + Vec2::new(10.0, rng.random(21) as f32 - 11.0);
                startbez = [3, 4, 5, 8];
            }
            let mut bezdir = startbez[(rng.random(4) - 1) as usize];

            let spindle_dic: [[i32; 3]; 8] = [
                [1, 7, 2],
                [2, 3, 6],
                [3, 5, 4],
                [4, 8, 1],
                [5, 3, 6],
                [6, 2, 7],
                [7, 1, 8],
                [8, 4, 5],
            ];
            let bez_dic: [[Vec2; 4]; 8] = [
                [
                    Vec2::new(0.0, 0.0),
                    Vec2::new(0.0, -5.0),
                    Vec2::new(10.0, -10.0),
                    Vec2::new(5.0, -10.0),
                ],
                [
                    Vec2::new(0.0, 0.0),
                    Vec2::new(5.0, 0.0),
                    Vec2::new(10.0, 10.0),
                    Vec2::new(10.0, 5.0),
                ],
                [
                    Vec2::new(0.0, 0.0),
                    Vec2::new(0.0, 5.0),
                    Vec2::new(-10.0, 10.0),
                    Vec2::new(-5.0, 10.0),
                ],
                [
                    Vec2::new(0.0, 0.0),
                    Vec2::new(-5.0, 0.0),
                    Vec2::new(-10.0, -10.0),
                    Vec2::new(-10.0, -5.0),
                ],
                [
                    Vec2::new(0.0, 0.0),
                    Vec2::new(-5.0, 0.0),
                    Vec2::new(-10.0, 10.0),
                    Vec2::new(-10.0, 5.0),
                ],
                [
                    Vec2::new(0.0, 0.0),
                    Vec2::new(0.0, 5.0),
                    Vec2::new(10.0, 10.0),
                    Vec2::new(5.0, 10.0),
                ],
                [
                    Vec2::new(0.0, 0.0),
                    Vec2::new(5.0, 0.0),
                    Vec2::new(10.0, -10.0),
                    Vec2::new(10.0, -5.0),
                ],
                [
                    Vec2::new(0.0, 0.0),
                    Vec2::new(0.0, -5.0),
                    Vec2::new(-10.0, -10.0),
                    Vec2::new(-5.0, -10.0),
                ],
            ];
            let mut points: Vec<(Vec2, i32, i32)> = Vec::new();
            let mut currentpnt = Vec2::ZERO;
            let mut repeatcount = 0i32;

            for branch in 1..=50 {
                if bezdir > 10 {
                    bezdir -= 10;
                }
                bezdir = spindle_dic[(bezdir - 1) as usize][(rng.random(3) - 1) as usize];
                let mut temppoints: Vec<i32> = Vec::new();
                for collisioncheck in 1..=3 {
                    let dir = spindle_dic[(bezdir - 1) as usize][(collisioncheck - 1) as usize];
                    let temppnt = currentpnt
                        + bez_dic[(dir - 1) as usize][2]
                        + headpos;
                    let cell = grid_pos(temppnt) + origin;
                    if level.cell_geo(cell, lr as usize) == GeoType::Air && branch > 5 {
                        temppoints.push(dir);
                    }
                }
                if temppoints.is_empty() {
                    break;
                }
                bezdir = temppoints[(rng.random(temppoints.len() as i32) - 1) as usize];
                if let Some(last) = points.last() {
                    if last.2 == bezdir {
                        repeatcount += 1;
                        if repeatcount == 2 {
                            bezdir = spindle_dic[(bezdir - 1) as usize]
                                [rng.random(2) as usize];
                            repeatcount = 0;
                        }
                    }
                }
                currentpnt += bez_dic[(bezdir - 1) as usize][2];
                points.push((currentpnt + headpos, currentlr, bezdir));

                if rng.random(8) == 1 {
                    let low: [i32; 9] = [1, 2, 3, 4, 1, 2, 3, 4, 1];
                    let high: [i32; 9] = [5, 6, 7, 8, 5, 6, 7, 8, 5];
                    for i in 1..=4 {
                        if bezdir > 4 {
                            let index = (bezdir + i - 5) as usize;
                            let dir = high[index];
                            currentpnt += bez_dic[(dir - 1) as usize][2];
                            points.push((currentpnt + headpos, currentlr, 10 + dir));
                        } else {
                            let index = (bezdir + i - 1) as usize;
                            let dir = low[index];
                            currentpnt += bez_dic[(dir - 1) as usize][2];
                            points.push((currentpnt + headpos, currentlr, 10 + dir));
                        }
                        if rng.random(2) == 1 {
                            currentlr = restrict_i(currentlr - 1, dmin, dmax);
                        } else {
                            currentlr = restrict_i(currentlr + 1, dmin, dmax);
                        }
                    }
                    if bezdir > 4 {
                        let index = (bezdir - 1) as usize;
                        bezdir = high[index];
                    } else {
                        let index = (bezdir + 3) as usize;
                        bezdir = low[index];
                    }
                }

                let last = *points.last().unwrap();
                for a in 2..=points.len() {
                    let p = points[a - 1];
                    if p.0 == last.0 && p.1 == last.1 {
                        if rng.random(2) == 1 {
                            currentlr = restrict_i(currentlr - 1, dmin, dmax);
                        } else {
                            currentlr = restrict_i(currentlr + 1, dmin, dmax);
                        }
                    }
                }
            }

            let inv = 50.0 * points.len() as f32;
            let mut ini = 0.0f32;
            for a in 2..=points.len() {
                for t in 1..=50 {
                    let timepercent = t as f32 / 50.0;
                    let stored = points[a - 1].2;
                    let bezdir = if stored > 10 { stored - 10 } else { stored };
                    ini += 1.0;
                    let lerpintensity = lerp_f32(0.0, 1.0, ini / inv);
                    let qd = bezier(
                        Vec2::ZERO,
                        bez_dic[(bezdir - 1) as usize][1],
                        bez_dic[(bezdir - 1) as usize][2],
                        bez_dic[(bezdir - 1) as usize][3],
                        timepercent,
                    ) + points[a - 2].0;
                    let qd = LRect::from_point_offset(qd, -1, -1, 1, 1);
                    let depth = points[a - 1].1;
                    frames.paint_layer(
                        depth as usize,
                        pxl.as_ref(),
                        LRect {
                            l: 0,
                            t: 0,
                            r: 1,
                            b: 1,
                        },
                        qd,
                        Some(color),
                    );
                    if gradient_layer < 2 {
                        frames.paint_effect_color_quad(
                            gradient_layer == 0,
                            depth as usize,
                            pxl.as_ref(),
                            qd.quad(),
                            LRect {
                                l: 0,
                                t: 0,
                                r: 1,
                                b: 1,
                            },
                            0.5,
                            lerpintensity,
                        );
                    }
                }
            }
        }
        Ok(())
    })
}
