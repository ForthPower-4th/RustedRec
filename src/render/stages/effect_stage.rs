use anyhow::{Context, Result};

use crate::level::Level;
use crate::render::do_render::LevelOnRender;
use crate::render::rng::Rng;
use crate::render::solid_matrix::SolidMatrix;
use crate::render::stages::props_render_stage::PropsPostStage;
use crate::render::stages::structs::LayerFrames;
use crate::geometry::IVec2;

mod context;
mod dispatch;
mod effects;
mod state;
mod state_hooks;
mod util;
mod tiles;

use context::{EffectContext, EffectRenderConfig};
use state::EffectInstanceState;
use tiles::for_each_effect_tile;

pub struct EffectsStage {
    pub(in crate::render::stages) layers: LayerFrames,
    pub(in crate::render::stages) camera_tile_pos: IVec2,
    pub(in crate::render::stages) camera_pixel_pos: IVec2,
    pub(in crate::render::stages) camera_index: usize,
    pub(in crate::render::stages) solid_matrix: SolidMatrix,
}

impl EffectsStage {
    pub fn skip_effects(self, _level: &Level) -> PropsPostStage {
        PropsPostStage {
            layers: self.layers,
            camera_tile_pos: self.camera_tile_pos,
            camera_pixel_pos: self.camera_pixel_pos,
            camera_index: self.camera_index,
        }
    }

    pub fn render_effects(
        self,
        level_on_render: &LevelOnRender<'_>,
        _rng: &mut Rng,
    ) -> Result<PropsPostStage> {
        let EffectsStage {
            mut layers,
            camera_tile_pos,
            camera_pixel_pos,
            camera_index,
            solid_matrix,
        } = self;
        render_effect_runtime(&mut layers, level_on_render, &solid_matrix, camera_tile_pos)?;
        Ok(PropsPostStage {
            layers,
            camera_tile_pos,
            camera_pixel_pos,
            camera_index,
        })
    }
}

fn render_effect_runtime(
    frames: &mut LayerFrames,
    level_on_render: &LevelOnRender<'_>,
    solid_matrix: &SolidMatrix,
    view_tile_origin: IVec2,
) -> Result<()> {
    let render_config = EffectRenderConfig::from_level_on_render(level_on_render);

    for effect in &level_on_render.level.effects {
        let handler = dispatch::handler_for(&effect.init.name).ok_or_else(|| {
            anyhow::anyhow!(
                "effect '{}' is not implemented in the current effect runtime",
                effect.init.name
            )
        })?;
        let mut instance_state = EffectInstanceState::for_effect(effect);
        let mut effect_rng = Rng::new();
        effect_rng.set_seed(effect.seed as u32);

        {
            let mut context = EffectContext {
                frames,
                rng: &mut effect_rng,
                level_on_render,
                level: level_on_render.level,
                solid_matrix,
                effect,
                render_config: &render_config,
                view_tile_origin,
                instance_state: &mut instance_state,
            };
            if let Some(begin) = handler.begin {
                begin(&mut context)
                    .with_context(|| format!("effect begin: {}", effect.init.name))?;
            }
        }

        for_each_effect_tile(effect, view_tile_origin, level_on_render.level, |tile| {
            let seed = crate::render::seed::for_tile(
                effect.seed as u32,
                effect.matrix.get_width(),
                tile.world_tile.x,
                tile.world_tile.y,
            );
            let mut tile_rng = effect_rng.scoped(seed);
            let mut context = EffectContext {
                frames,
                rng: &mut tile_rng,
                level_on_render,
                level: level_on_render.level,
                solid_matrix,
                effect,
                render_config: &render_config,
                view_tile_origin,
                instance_state: &mut instance_state,
            };
            (handler.apply)(&mut context, tile)
                .with_context(|| format!("effect apply: {}", effect.init.name))
        })?;

        {
            let mut context = EffectContext {
                frames,
                rng: &mut effect_rng,
                level_on_render,
                level: level_on_render.level,
                solid_matrix,
                effect,
                render_config: &render_config,
                view_tile_origin,
                instance_state: &mut instance_state,
            };
            if let Some(finish) = handler.finish {
                finish(&mut context)
                    .with_context(|| format!("effect finish: {}", effect.init.name))?;
            }
        }
    }
    Ok(())
}
