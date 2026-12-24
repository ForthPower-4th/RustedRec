use anyhow::Result;

use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::effect_stage::effect_parameter_enum::EffectParams;

/// Ceramic Chaos is not an `effectOnTile` handler in the C# reference.
///
/// The `drawCeramicTypeTile` / `drawCeramicATypeTile` / `drawCeramicBTypeTile`
/// paths read the effect matrix, `Ceramic Color` option and selected layer
/// range directly while drawing ceramic material tiles. Those paths live in
/// [`crate::render::stages::layers_stage::ceramic`]; keeping this entry as a
/// no-op prevents the effect runtime from running the material logic twice.
pub(in crate::render::stages::effect_stage) fn render_ceramic_chaos(
    _context: &mut EffectContext<'_>,
    _params: EffectParams,
) -> Result<()> {
    Ok(())
}
