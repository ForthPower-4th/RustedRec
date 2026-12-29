use anyhow::Result;

use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::effect_stage::effect_parameter_enum::EffectParams;
use crate::render::stages::structs::BlackGooMask;

/// Super BlackGoo shares the blob generator with BlackGoo, but skips the final
/// per-tile active pass.
pub(in crate::render::stages::effect_stage) fn render_super_black_goo(
    context: &mut EffectContext<'_>,
    _params: EffectParams,
) -> Result<BlackGooMask> {
    super::black_goo::render_goo(context, false)
}
