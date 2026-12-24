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
mod effect_parameter_enum;
mod effects;
mod tiles;

use context::EffectContext;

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
    for effect in &level_on_render.level.effects {
        let mut effect_rng = Rng::new();
        effect_rng.set_seed(effect.seed as u32);

        let mut context = EffectContext {
            frames,
            rng: &mut effect_rng,
            level_on_render,
            solid_matrix,
            effect,
            view_tile_origin,
        };
        dispatch::render_effect(&mut context)
            .with_context(|| format!("effect render: {}", effect.init.name))?;
    }
    Ok(())
}
