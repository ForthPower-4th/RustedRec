use anyhow::Result;

use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::effect_stage::effect_parameter_enum::EffectParams;

pub(in crate::render::stages::effect_stage) fn render_scales(
    _context: &mut EffectContext<'_>,
    _params: EffectParams,
) -> Result<()> {
    // C# renderEffects has no `scales` case, so loading a level that references
    // the deprecated effect draws nothing instead of failing dispatch.
    Ok(())
}
