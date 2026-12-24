use anyhow::Result;

use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::effect_stage::effect_parameter_enum::EffectParams;

use super::standard_sprawler_common::{render_sprawler, SprawlerKind};

pub(in crate::render::stages::effect_stage) fn render_fungus_roots(
    context: &mut EffectContext<'_>,
    params: EffectParams,
) -> Result<()> {
    render_sprawler(context, params, SprawlerKind::FungusRoots)
}
