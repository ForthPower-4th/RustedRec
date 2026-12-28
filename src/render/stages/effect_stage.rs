use anyhow::{Context, Result};

use crate::geometry::{IVec2, UVec2};
use crate::render::do_render::{AssetStore, LevelOnRender};
use crate::render::rng::Rng;
use crate::render::stages::finalize_stage::FinalizeStage;
use crate::render::stages::light_stage::finalize_without_light;
use crate::render::stages::props_render_stage::PropsPostStage;
use crate::render::stages::structs::LayerFrames;
use crate::render::stages::structs::SolidMatrix;

mod context;
mod dispatch;
mod effect_parameter_enum;
mod effects;
mod tiles;

use context::EffectContext;

pub struct EffectsStage {
    pub(in crate::render::stages) layers: LayerFrames,
    pub(in crate::render::stages) camera_tile_pos: IVec2,
    pub(in crate::render::stages) camera_pixel_pos: UVec2,
    pub(in crate::render::stages) camera_index: usize,
    pub(in crate::render::stages) solid_matrix: SolidMatrix,
}

impl EffectsStage {
    /// Finish effects, post props, and light selection in one step, returning
    /// the finalizer. The caller decides whether sunlight is skipped.
    pub fn render_to_finalize(
        self,
        level_on_render: &LevelOnRender<'_>,
        rng: &mut Rng,
        assets: &mut AssetStore,
        skip_light: bool,
    ) -> Result<FinalizeStage> {
        let post = self.render_effects(level_on_render, rng)?;
        let light = post.post(level_on_render, rng)?;
        if skip_light {
            Ok(finalize_without_light(
                light,
                level_on_render.level,
                assets,
            ))
        } else {
            Ok(light.render_light(level_on_render.level, assets))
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
        let mut blackgoo_overlay = None;
        for effect in &level_on_render.level.effects {
            let mut effect_rng = Rng::new();
            effect_rng.set_seed(effect.seed as u32);

            let mut context = EffectContext {
                frames: &mut layers,
                rng: &mut effect_rng,
                level_on_render,
                solid_matrix: &solid_matrix,
                effect,
                view_tile_origin: camera_tile_pos,
            };
            if let Some(blackgoo_overlay_image) = dispatch::render_effect(&mut context)
                .with_context(|| format!("effect render: {}", effect.init.name))?{
                blackgoo_overlay = Some(blackgoo_overlay_image);
            }
        }
        ();
        Ok(PropsPostStage {
            layers,
            camera_tile_pos,
            camera_pixel_pos,
            camera_index,
            blackgoo_overlay
        })
    }
}
