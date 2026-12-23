use anyhow::Result;

use crate::level::{Effect, Level};
use crate::render::stages::structs::{RENDER_COLS, RENDER_ROWS};
use crate::geometry::IVec2;

use super::context::EffectTile;

/// Visits the same tiles as C# `renderEffects.newFrame` / `effectOnTile`.
///
/// Normal effects scan the 100x60 view; cross-screen effects scan the whole
/// level. Both use row-major order (row first, then column), which matters for
/// stateful effects such as the shared shuffled sprite list.
pub(super) fn for_each_effect_tile(
    effect: &Effect,
    view_tile_origin: IVec2,
    level: &Level,
    mut visit: impl FnMut(EffectTile) -> Result<()>,
) -> Result<()> {
    if effect.init.cross_screen {
        let size = level.level_size_tiles();
        for row in 0..size.y {
            for column in 0..size.x {
                visit_strength(effect, IVec2::new(column, row), &mut visit)?;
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
                visit_strength(effect, world_tile, &mut visit)?;
            }
        }
    }
    Ok(())
}

fn visit_strength(
    effect: &Effect,
    world_tile: IVec2,
    visit: &mut impl FnMut(EffectTile) -> Result<()>,
) -> Result<()> {
    let strength = effect
        .matrix
        .get_value(world_tile.x as usize, world_tile.y as usize);
    if strength <= 0.0 {
        return Ok(());
    }
    visit(EffectTile {
        world_tile,
        strength,
    })
}
