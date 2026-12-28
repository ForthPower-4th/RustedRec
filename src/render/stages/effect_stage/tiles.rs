use anyhow::Result;

use crate::geometry::IVec2;
use crate::level::Effect;
use crate::render::seed::for_tile;
use crate::render::stages::structs::{RENDER_COLS, RENDER_ROWS};

use super::context::EffectContext;

/// Visits the same tiles as C# `renderEffects.newFrame` / `effectOnTile`, and
/// gives every tile its own RNG scope.
///
/// Normal effects scan the 100x60 view; cross-screen effects scan the whole
/// level. Both use row-major order (row first, then column), which matters for
/// stateful effects such as the shared shuffled sprite list.
pub(super) fn for_each_effect_tile(
    context: &mut EffectContext<'_>,
    mut visit: impl FnMut(&mut EffectContext<'_>, IVec2, f32) -> Result<()>,
) -> Result<()> {
    let effect = context.effect;
    let view_tile_origin = context.view_tile_origin;
    let level = context.level_on_render.level;

    if effect.init.cross_screen {
        let size = level.level_size_tiles();
        for row in 0..size.y {
            for column in 0..size.x {
                visit_strength(
                    context,
                    effect,
                    IVec2::new(column as i32, row as i32),
                    &mut visit,
                )?;
            }
        }
    } else {
        for row in 0..RENDER_ROWS as i32 {
            for column in 0..RENDER_COLS as i32 {
                let view_tile = IVec2::new(column, row);
                let world_tile = view_tile + view_tile_origin;
                if !level.within_level_bounds(world_tile) {
                    continue;
                }
                visit_strength(context, effect, world_tile, &mut visit)?;
            }
        }
    }
    Ok(())
}

fn visit_strength(
    context: &mut EffectContext<'_>,
    effect: &Effect,
    world_tile: IVec2,
    visit: &mut impl FnMut(&mut EffectContext<'_>, IVec2, f32) -> Result<()>,
) -> Result<()> {
    let strength = effect
        .matrix
        .get_value(world_tile.x as usize, world_tile.y as usize);
    if strength <= 0.0 {
        return Ok(());
    }

    let tile_seed = for_tile(
        effect.seed as u32,
        effect.matrix.get_width(),
        world_tile.x,
        world_tile.y,
    );
    let mut tile_rng = context.rng.scoped(tile_seed);
    let mut tile_context = EffectContext {
        frames: &mut *context.frames,
        rng: &mut tile_rng,
        level_on_render: context.level_on_render,
        solid_matrix: context.solid_matrix,
        effect: context.effect,
        view_tile_origin: context.view_tile_origin,
    };
    visit(&mut tile_context, world_tile, strength)
}
