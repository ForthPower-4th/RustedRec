use anyhow::Result;

use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::effect_stage::effect_parameter_enum::EffectParams;

/// Pattern Depth is not an `effectOnTile` handler in the C# reference.
///
/// Its matrix and `Layer` / `Mode` options are consumed by
/// `LDrawADepthTile` while rendering a `CustomPattern` material. That port
/// lives in [`crate::render::stages::layers_stage::custom_material`], so this
/// entry intentionally does nothing.
pub(in crate::render::stages::effect_stage) fn render_pattern_depth(
    _context: &mut EffectContext<'_>,
    _params: EffectParams,
) -> Result<()> {
    Ok(())
}
