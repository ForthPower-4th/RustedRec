use anyhow::Result;

use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::effect_stage::effect_parameter_enum::EffectParams;
use crate::render::stages::effect_stage::effects::restore_as_scaffolding;

pub(in crate::render::stages::effect_stage) fn render_restore_as_pipes(
    context: &mut EffectContext<'_>,
    params: EffectParams,
) -> Result<()> {
    // C# `Restore As Pipes` and `Restore As Scaffolding` share
    // `applyRestoreEffect`, which ignores its `eftc` effect-name argument
    // (JoarEffects.ls line 1763).
    restore_as_scaffolding::render_restore_as_scaffolding(context, params)
}
