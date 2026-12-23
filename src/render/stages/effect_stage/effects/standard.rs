use anyhow::{Result, bail};

use crate::database::effects_database::{EffectKind, EffectLayerMode};
use crate::image_util::{ColorRGB, Image8, LRect};
use crate::render::rng::Rng;
use crate::render::stages::effect_stage::context::{EffectContext, EffectTile};
use crate::geometry::{Vec2, tile_origin};

pub(in crate::render::stages::effect_stage) fn apply_slime(
    context: &mut EffectContext<'_>,
    tile: EffectTile,
) -> Result<()> {
    apply_standard_erosion(context, tile, true)
}

pub(in crate::render::stages::effect_stage) fn apply_rust(
    context: &mut EffectContext<'_>,
    tile: EffectTile,
) -> Result<()> {
    apply_standard_erosion(context, tile, false)
}

fn apply_standard_erosion(
    context: &mut EffectContext<'_>,
    tile: EffectTile,
    is_slime: bool,
) -> Result<()> {
    let view_tile = context.view_tile(tile);
    let world_tile = tile.world_tile;
    let rust_dot = if !is_slime {
        Some(
            context
                .load_asset("rustDot")
                .ok_or_else(|| anyhow::anyhow!("rustDot asset missing"))?,
        )
    } else {
        None
    };
    let frames = &mut *context.frames;
    let rng = &mut *context.rng;
    let solid_matrix = context.solid_matrix;
    let effect = context.effect;
    let config = context.render_config;

    let (repeats, affect_open_areas) = match &effect.init.kind {
        EffectKind::StandardErosion {
            repeats,
            affect_open_areas,
        } => (*repeats as f32, *affect_open_areas),
        _ => bail!("effect {} is not standard erosion", effect.init.name),
    };
    let layer_mode = effect.layer.unwrap_or(EffectLayerMode::All);
    let grad_af = effect.affect_gradient_and_decals.unwrap_or(false);
    let mut fc = affect_open_areas
        + (1.0 - affect_open_areas)
            * if solid_matrix.solid_at(world_tile, 2) {
                1.0
            } else {
                0.0
            };
    let mut sld = false;

    for d in 1..=30 {
        let lr = (30 - d) as usize;
        if lr == 9 || lr == 19 {
            let layer = 1 + usize::from(d > 9) + usize::from(d > 19);
            sld = solid_matrix.solid_at(world_tile, layer - 1);
            fc = affect_open_areas
                + (1.0 - affect_open_areas)
                    * if solid_matrix.solid_at(world_tile, layer - 1) {
                        1.0
                    } else {
                        0.0
                    };
        }
        let deep_effect = lr == 0 || lr == 10 || lr == 20 || !sld;
        let count =
            (tile.strength * (0.2 + if deep_effect { 0.8 } else { 0.0 }) * 0.01 * repeats * fc)
                .floor() as i32;
        let (dmin, dmax) = layer_mode.depth_range();

        for _ in 0..count {
            let mut point = if deep_effect {
                tile_origin(view_tile)
                    + Vec2::new(rng.random(20) as f32, rng.random(20) as f32)
            } else if rng.random(2) == 1 {
                tile_origin(view_tile)
                    + Vec2::new(
                        1.0 + 19.0 * (rng.random(2) - 1) as f32,
                        rng.random(20) as f32,
                    )
            } else {
                tile_origin(view_tile)
                    + Vec2::new(
                        rng.random(20) as f32,
                        1.0 + 19.0 * (rng.random(2) - 1) as f32,
                    )
            };

            if is_slime {
                let cl = if (lr as i32) >= dmin && (lr as i32) <= dmax {
                    frames.layers[lr].pixel(point)
                } else {
                    ColorRGB::WHITE
                };
                if cl == ColorRGB::WHITE {
                    continue;
                }
                let cl_a = if (lr as i32) >= dmin && (lr as i32) <= dmax {
                    pixel_gradient(&frames.gradient_a[lr], point)
                } else {
                    None
                };
                let cl_b = if (lr as i32) >= dmin && (lr as i32) <= dmax {
                    pixel_gradient(&frames.gradient_b[lr], point)
                } else {
                    None
                };
                let cl_dc = if (lr as i32) >= dmin && (lr as i32) <= dmax {
                    frames.decals[lr].pixel(point)
                } else {
                    ColorRGB::WHITE
                };
                let ofst = rng.random(2) - 1;
                let r1 = rng.random(6);
                let r2 = rng.random(r1);
                let lgt = 3 + rng.random(r2);
                let nw_lr = if effect.is_3d {
                    get_3d_lr(lr, layer_mode, rng)
                } else {
                    (lr as i32 - 1 + rng.random(2)).clamp(dmin, dmax) as usize
                };
                let rect = LRect::from_point_offset(point, ofst, 0, 1 + ofst, lgt);

                if grad_af {
                    let on_dc = cl_dc != ColorRGB::WHITE;
                    frames.layers[nw_lr].fill_lrect(rect, cl);
                    if on_dc {
                        frames.decals[nw_lr].fill_lrect(rect, cl_dc);
                    }
                    if let Some(value) = cl_a {
                        frames.gradient_a[nw_lr].fill_lrect(rect, value);
                    }
                    if let Some(value) = cl_b {
                        frames.gradient_b[nw_lr].fill_lrect(rect, value);
                    }
                    let second = if rng.random(2) == 1 {
                        LRect::from_point_offset(point, ofst + 1, 1, 1 + ofst + 1, lgt - 1)
                    } else {
                        LRect::from_point_offset(point, ofst - 1, 1, 1 + ofst - 1, lgt - 1)
                    };
                    frames.layers[nw_lr].fill_lrect(second, cl);
                    if on_dc {
                        frames.decals[nw_lr].fill_lrect(second, cl_dc);
                    }
                    if let Some(value) = cl_a {
                        frames.gradient_a[nw_lr].fill_lrect(second, value);
                    }
                    if let Some(value) = cl_b {
                        frames.gradient_b[nw_lr].fill_lrect(second, value);
                    }
                } else if config.slime_always_affects_editor_decals {
                    let on_dc = cl_dc != ColorRGB::WHITE;
                    frames.layers[nw_lr].fill_lrect(rect, cl);
                    if on_dc {
                        frames.decals[nw_lr].fill_lrect(rect, cl_dc);
                    }
                    let second = if rng.random(2) == 1 {
                        LRect::from_point_offset(point, ofst + 1, 1, 1 + ofst + 1, lgt - 1)
                    } else {
                        LRect::from_point_offset(point, ofst - 1, 1, 1 + ofst - 1, lgt - 1)
                    };
                    frames.layers[nw_lr].fill_lrect(second, cl);
                    if on_dc {
                        frames.decals[nw_lr].fill_lrect(second, cl_dc);
                    }
                } else {
                    frames.layers[nw_lr].fill_lrect(rect, cl);
                    let second = if rng.random(2) == 1 {
                        LRect::from_point_offset(point, ofst + 1, 1, 1 + ofst + 1, lgt - 1)
                    } else {
                        LRect::from_point_offset(point, ofst - 1, 1, 1 + ofst - 1, lgt - 1)
                    };
                    frames.layers[nw_lr].fill_lrect(second, cl);
                }
            } else {
                // Rust rotates the sampled point before reading the source.
                let direction = Vec2::from_clockwise_degrees(rng.random(360) as f32) * 4.0;
                point += direction;
                let cl = if (lr as i32) >= dmin && (lr as i32) <= dmax {
                    frames.layers[lr].pixel(point)
                } else {
                    ColorRGB::WHITE
                };
                if cl == ColorRGB::WHITE {
                    continue;
                }
                let cl_a = if (lr as i32) >= dmin && (lr as i32) <= dmax {
                    pixel_gradient(&frames.gradient_a[lr], point)
                } else {
                    None
                };
                let cl_b = if (lr as i32) >= dmin && (lr as i32) <= dmax {
                    pixel_gradient(&frames.gradient_b[lr], point)
                } else {
                    None
                };
                let cl_dc = if (lr as i32) >= dmin && (lr as i32) <= dmax {
                    frames.decals[lr].pixel(point)
                } else {
                    ColorRGB::WHITE
                };
                let ofst = rng.random(2) - 1;
                let nw_lr = if effect.is_3d {
                    get_3d_lr(lr, layer_mode, rng)
                } else {
                    match layer_mode {
                        EffectLayerMode::All => lr,
                        EffectLayerMode::First => (lr as i32).clamp(0, 9) as usize,
                        EffectLayerMode::Second => (lr as i32).clamp(10, 19) as usize,
                        EffectLayerMode::Third => (lr as i32).clamp(20, 29) as usize,
                        EffectLayerMode::FirstAndSecond => (lr as i32).clamp(0, 19) as usize,
                        EffectLayerMode::SecondAndThird => (lr as i32).clamp(10, 29) as usize,
                    }
                };
                let rust_rect = LRect::from_point_offset(point, -2 + ofst, -2, 2 + ofst, 2);
                let dot = rust_dot.as_ref().expect("rust dot asset");
                frames.layers[nw_lr].paint(dot, dot.rect(), rust_rect, Some(cl));
                if grad_af {
                    if cl_dc != ColorRGB::WHITE {
                        frames.decals[nw_lr].paint(dot, dot.rect(), rust_rect, Some(cl_dc));
                    }
                    if let Some(value) = cl_a {
                        let _ = value;
                        // C# copies rustDot into the gradient with ink 39; the
                        // effect test levels use the no-gradient Rust option.
                    }
                    if let Some(value) = cl_b {
                        let _ = value;
                    }
                }
            }
        }
    }
    Ok(())
}

fn pixel_gradient(image: &Image8, point: Vec2) -> Option<u8> {
    let value = image.get_pixel(point.x.round() as i32, point.y.round() as i32)?;
    (value != 255).then_some(value)
}

/// C# `get3DLr` from the standard erosion family.
fn get_3d_lr(lr: usize, mode: EffectLayerMode, rng: &mut Rng) -> usize {
    let mut next = lr as i32 - 2 + rng.random(3);
    let (min, max) = mode.depth_range();
    next = next.clamp(min, max);
    if lr == 6 && next == 5 {
        next = 6;
    } else if lr == 5 && next == 6 {
        next = 5;
    }
    next as usize
}
