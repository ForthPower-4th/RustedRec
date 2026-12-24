use anyhow::Result;

use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::effect_stage::effect_parameter_enum::EffectParams;

/// Pattern Chaos is not an `effectOnTile` handler in the C# reference.
///
/// Its matrix, layer range, `Noise Smoothness` octave count and seed are read
/// by `LDrawADepthTile` for every `CustomPattern` material tile. The renderer
/// port lives in
/// [`crate::render::stages::layers_stage::custom_material`], so this entry
/// intentionally does nothing.
pub(in crate::render::stages::effect_stage) fn render_pattern_chaos(
    _context: &mut EffectContext<'_>,
    _params: EffectParams,
) -> Result<()> {
    Ok(())
}
