use anyhow::{Result, bail};

use crate::database::effects_database::EffectLayerMode;
use crate::image_util::LRect;
use crate::level::GeoType;
use crate::render::image::Ink;
use crate::render::stages::effect_stage::context::{EffectContext, EffectTile};
use crate::render::stages::effect_stage::state::EffectInstanceState;
use crate::render::stages::effect_stage::util::shuffle_frames;
use crate::geometry::tile_center;
use crate::geometry::{IVec2, Vec2};

pub(in crate::render::stages::effect_stage) fn apply_fungi_flowers(
    context: &mut EffectContext<'_>,
    tile: EffectTile,
) -> Result<()> {
    let view_tile = context.view_tile(tile);
    let world_tile = tile.world_tile;
    let level_on_render = context.level_on_render;
    let frames = &mut *context.frames;
    let rng = &mut *context.rng;
    let level = context.level;
    let solid_matrix = context.solid_matrix;
    let effect = context.effect;
    let layer_mode = effect.layer.unwrap_or(EffectLayerMode::First);

    let layer = match layer_mode {
        EffectLayerMode::All => (rng.random(3) - 1) as usize,
        EffectLayerMode::First => 0,
        EffectLayerMode::Second => 1,
        EffectLayerMode::Third => 2,
        EffectLayerMode::FirstAndSecond => (rng.random(2) - 1) as usize,
        EffectLayerMode::SecondAndThird => rng.random(2) as usize,
    };
    let depth = (layer * 10 + (rng.random(9) - 1) as usize) as usize;
    let state = match &mut *context.instance_state {
        EffectInstanceState::ShuffledSprites(state) => state,
        _ => bail!("shuffled sprites state missing"),
    };
    let current_frame = state
        .frame_order
        .get(state.next_index)
        .copied()
        .ok_or_else(|| anyhow::anyhow!("shuffled sprite order exhausted"))?;

    if level.cell_geo(world_tile, layer) == GeoType::Air {
        if solid_matrix.solid_at(world_tile + IVec2::new(0, 1), layer) {
            let mut flip = rng.random(2) == 2;
            let mut closest_edge: i32 = 1000;
            for offset in -5..=5 {
                if !solid_matrix.solid_at(world_tile + IVec2::new(offset, 1), layer)
                    && offset.abs() <= closest_edge.abs()
                {
                    flip = offset > 0;
                    closest_edge = offset;
                    if offset == 0 {
                        flip = rng.random(2) == 2;
                    }
                }
            }
            let point = tile_center(view_tile) + Vec2::new(-10.0 + rng.random(20) as f32, 10.0);
            draw_frame(frames, level_on_render, depth, current_frame, flip, point)?;
        } else if solid_matrix.solid_at(world_tile + IVec2::new(1, 0), layer) {
            let point = tile_center(view_tile) + Vec2::new(10.0, -rng.random(10) as f32);
            draw_frame(frames, level_on_render, depth, 1, false, point)?;
        } else if solid_matrix.solid_at(world_tile + IVec2::new(-1, 0), layer) {
            let point = tile_center(world_tile) + Vec2::new(-10.0, -rng.random(10) as f32);
            draw_frame(frames, level_on_render, depth, 1, true, point)?;
        }
    }

    state.next_index += 1;
    if state.next_index >= state.frame_order.len() {
        state.frame_order = shuffle_frames(rng, &state.frame_pool);
        state.next_index = 0;
    }
    Ok(())
}

fn draw_frame(
    frames: &mut crate::render::stages::structs::LayerFrames,
    level_on_render: &crate::render::do_render::LevelOnRender<'_>,
    depth: usize,
    frame: u8,
    flip: bool,
    point: Vec2,
) -> Result<()> {
    let rect = LRect {
        l: (point.x - 80.0).round() as i32,
        t: (point.y - 80.0).round() as i32,
        r: (point.x + 80.0).round() as i32,
        b: (point.y + 80.0).round() as i32,
    };
    let source_rect = LRect {
        l: (frame as i32 - 1) * 160 + 1,
        t: 0,
        r: frame as i32 * 160 + 1,
        b: 160,
    };
    let source = level_on_render
        .load_asset("fungiFlowersGraf")
        .ok_or_else(|| anyhow::anyhow!("fungiFlowersGraf asset missing"))?;
    if flip {
        frames.paint_layer_quad_copy(
            depth,
            source.as_ref(),
            rect.vert_flip_quad(),
            source_rect,
            Ink::BackgroundTransparent,
            None,
        );
    } else {
        frames.paint_layer_copy(
            depth,
            source.as_ref(),
            source_rect,
            rect,
            Ink::BackgroundTransparent,
            None,
        );
    }
    Ok(())
}
