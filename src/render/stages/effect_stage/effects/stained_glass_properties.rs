use anyhow::Result;

use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::effect_stage::effect_parameter_enum::EffectParams;

/// Stained Glass Properties is not an `effectOnTile` handler in the C#
/// reference.
///
/// The `Stained Glass` material branch in `drawATileMaterial` reads this
/// effect's matrix, `Variation`, `Color 1` and `Color 2` options directly while
/// drawing the glass layers. That port lives in
/// [`crate::render::stages::layers_stage::tile_set::draw_stained_glass`], so
/// this entry intentionally does nothing.
pub(in crate::render::stages::effect_stage) fn render_stained_glass_properties(
    _context: &mut EffectContext<'_>,
    _params: EffectParams,
) -> Result<()> {
    Ok(())
}
