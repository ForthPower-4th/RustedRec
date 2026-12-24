use anyhow::{anyhow, Result};

use crate::database::effects_database::{EffectLayerMode, PlantColor};
use crate::geometry::{grid_pos, tile_center, Vec2, LRect};
use crate::level::GeoType;
use crate::render::image::Ink;
use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::effect_stage::effect_parameter_enum::EffectParams;
use crate::render::stages::effect_stage::tiles::for_each_effect_tile;

pub(in crate::render::stages::effect_stage) fn render_growers(
    context: &mut EffectContext<'_>,
    _params: EffectParams,
) -> Result<()> {
    let layer_mode = context.effect.layer.unwrap_or(EffectLayerMode::All);
    let require_in_bounds = context.effect.require_in_bounds.unwrap_or(false);
    let plant_color = context.effect.plant_color.unwrap_or(PlantColor::Color2);
    let color = plant_color.rgb();
    let gradient_layer = plant_color.gradient_layer();
    let flowerhead = context
        .load_asset("flowerhead")
        .ok_or_else(|| anyhow!("flowerhead asset missing"))?;
    let huge_flower_mask = if gradient_layer < 2 {
        Some(
            context
                .load_asset("hugeFlowerMask")
                .ok_or_else(|| anyhow!("hugeFlowerMask asset missing"))?,
        )
    } else {
        None
    };
    let huge_flower_mask_mask = if gradient_layer < 2 {
        Some(
            context
                .load_asset("hugeFlowerMaskMask")
                .ok_or_else(|| anyhow!("hugeFlowerMaskMask asset missing"))?,
        )
    } else {
        None
    };
    let pxl = context
        .load_asset("pxl")
        .ok_or_else(|| anyhow!("pxl asset missing"))?;

    for_each_effect_tile(context, |context, world_tile, strength| {
        let view_tile = context.view_tile(world_tile);
        let origin = context.view_tile_origin;
        let level = context.level_on_render.level;
        let solid_matrix = context.solid_matrix;
        let frames = &mut *context.frames;
        let rng = &mut *context.rng;

        // renderEffects.ls dispatch: random(100) and random(2) are both rolled.
        let passes_strength = (rng.random(100) as f32) < strength;
        let passes_coin = rng.random(2) == 1;
        if !(passes_strength && passes_coin) {
            return Ok(());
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
            return Ok(());
        }

        let mdpnt = tile_center(view_tile);
        let headpos = mdpnt
            + Vec2::new(
                -11.0 + rng.random(21) as f32,
                -11.0 + rng.random(21) as f32,
            );
        let mut pnt = headpos;
        let start_quad = LRect::from_points(
            Vec2::new(pnt.x - 3.0, pnt.y - 3.0),
            Vec2::new(pnt.x + 3.0, mdpnt.y + 3.0),
        );
        let mut queued_stems: Vec<LRect> = Vec::new();

        if !require_in_bounds {
            frames.paint_layer_copy(
                d as usize,
                flowerhead.as_ref(),
                flowerhead.rect(),
                start_quad,
                Ink::BackgroundTransparent,
                Some(color),
            );
        }

        let mut h = pnt.y;
        while h < 30000.0 {
            h += 1.0;
            pnt.x = pnt.x - 2.0 + rng.random(3) as f32;
            let stem = LRect::from_points(
                Vec2::new(pnt.x - 1.0, h),
                Vec2::new(pnt.x + 2.0, h + 2.0),
            );
            if require_in_bounds {
                queued_stems.push(stem);
            } else {
                frames.paint_layer_copy(
                    d as usize,
                    pxl.as_ref(),
                    pxl.rect(),
                    stem,
                    Ink::Copy,
                    Some(color),
                );
            }

            let tlpos = grid_pos(Vec2::new(pnt.x, h)) + origin;
            if require_in_bounds && !level.within_sky_bounds(tlpos) {
                return Ok(());
            }
            if !level.within_level_bounds(tlpos) {
                break;
            } else if solid_matrix.solid_at(tlpos, (lr - 1) as usize) {
                break;
            }
        }

        if require_in_bounds {
            for stem in queued_stems {
                frames.paint_layer_copy(
                    d as usize,
                    pxl.as_ref(),
                    pxl.rect(),
                    stem,
                    Ink::Copy,
                    Some(color),
                );
            }
            frames.paint_layer_copy(
                d as usize,
                flowerhead.as_ref(),
                flowerhead.rect(),
                start_quad,
                Ink::BackgroundTransparent,
                Some(color),
            );
        }

        if gradient_layer < 2 {
            if let (Some(mask), Some(mask_mask)) = (
                huge_flower_mask.as_ref(),
                huge_flower_mask_mask.as_ref(),
            ) {
                let quad = LRect::from_points(
                    Vec2::new(headpos.x - 37.0, headpos.y - 37.0),
                    Vec2::new(headpos.x + 37.0, h + 10.0),
                )
                .quad();
                frames.paint_effect_color_quad(
                    gradient_layer == 0,
                    d as usize,
                    mask_mask.as_ref(),
                    quad,
                    mask.rect(),
                    0.8,
                    1.0,
                );
            }
        }

        Ok(())
    })
}
