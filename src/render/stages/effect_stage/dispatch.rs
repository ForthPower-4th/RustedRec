use anyhow::Result;

use super::context::{EffectContext, EffectTile};
use super::effects::black_goo::{apply_black_goo, begin_black_goo, finish_black_goo};
use super::effects::fungi_flowers::apply_fungi_flowers;
use super::effects::standard::{apply_rust, apply_slime};
use super::effects::standard_plants::{apply_dandelions, apply_rubble, apply_seed_pods};
use super::state_hooks::begin_shuffled_sprites;

pub(super) type BeginEffect = for<'a> fn(&mut EffectContext<'a>) -> Result<()>;
pub(super) type ApplyEffect = for<'a> fn(&mut EffectContext<'a>, EffectTile) -> Result<()>;
pub(super) type FinishEffect = for<'a> fn(&mut EffectContext<'a>) -> Result<()>;

pub(super) struct EffectHandler {
    pub begin: Option<BeginEffect>,
    pub apply: ApplyEffect,
    pub finish: Option<FinishEffect>,
}

static SLIME: EffectHandler = EffectHandler {
    begin: None,
    apply: apply_slime,
    finish: None,
};
static RUST: EffectHandler = EffectHandler {
    begin: None,
    apply: apply_rust,
    finish: None,
};
static BLACK_GOO: EffectHandler = EffectHandler {
    begin: Some(begin_black_goo),
    apply: apply_black_goo,
    finish: Some(finish_black_goo),
};
static RUBBLE: EffectHandler = EffectHandler {
    begin: None,
    apply: apply_rubble,
    finish: None,
};
static SEED_PODS: EffectHandler = EffectHandler {
    begin: None,
    apply: apply_seed_pods,
    finish: None,
};
static DANDELIONS: EffectHandler = EffectHandler {
    begin: None,
    apply: apply_dandelions,
    finish: None,
};
static FUNGI_FLOWERS: EffectHandler = EffectHandler {
    begin: Some(begin_shuffled_sprites),
    apply: apply_fungi_flowers,
    finish: None,
};

pub(super) fn handler_for(name: &str) -> Option<&'static EffectHandler> {
    Some(match name {
        "Slime" => &SLIME,
        "Rust" => &RUST,
        "BlackGoo" => &BLACK_GOO,
        "Rubble" => &RUBBLE,
        "Seed Pods" => &SEED_PODS,
        "Dandelions" => &DANDELIONS,
        "Fungi Flowers" => &FUNGI_FLOWERS,
        _ => return None,
    })
}
