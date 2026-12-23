use anyhow::{Result, bail};

use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::effect_stage::state::EffectInstanceState;
use crate::render::stages::effect_stage::util::shuffle_frames;

/// Effect-level initialisation for the shared shuffled sprite list.
///
/// The first batch uses this for `Fungi Flowers`; the remaining shuffled
/// sprite effects will share the same pool and lifecycle.
pub(super) fn begin_shuffled_sprites(context: &mut EffectContext<'_>) -> Result<()> {
    let pool: Vec<u8> = match context.effect.init.name.as_str() {
        "Fungi Flowers" | "Colored Fungi Flowers" => (2..=5).collect(),
        "Lighthouse Flowers" | "Colored Lighthouse Flowers" => (1..=8).collect(),
        "Foliage" => (1..=28).collect(),
        "Assorted Trash" => (1..=48).collect(),
        "High Grass" => (1..=4).collect(),
        "Small Springs" => (1..=7).collect(),
        "High Fern" => (1..=2).collect(),
        "Mistletoe" => (1..=6).collect(),
        "Fern" | "Giant Mushroom" => (1..=7).collect(),
        other => bail!("{other} has no shuffled sprite pool"),
    };
    let order = shuffle_frames(context.rng, &pool);
    match context.instance_state {
        EffectInstanceState::ShuffledSprites(state) => {
            state.frame_pool = pool;
            state.frame_order = order;
            state.next_index = 0;
        }
        _ => bail!("shuffled sprites state missing"),
    }
    Ok(())
}
