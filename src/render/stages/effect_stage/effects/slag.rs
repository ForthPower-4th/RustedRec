use anyhow::Result;

use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::effect_stage::effect_parameter_enum::EffectParams;
use crate::render::stages::effect_stage::effects::corruption_no_eye;

pub(in crate::render::stages::effect_stage) fn render_slag(
    context: &mut EffectContext<'_>,
    params: EffectParams,
) -> Result<()> {
    // C# `Slag` dispatches to `applyCorruptionNoEye` (renderEffects.ls line 183).
    corruption_no_eye::render_corruption_no_eye(context, params)
}
