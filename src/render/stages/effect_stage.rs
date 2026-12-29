use anyhow::{Context, Result};

use crate::geometry::{IVec2, UVec2};
use crate::render::do_render::AssetStore;
use crate::render::rng::Rng;
use crate::render::stages::props_render_stage::PropsPostStage;
use crate::render::stages::structs::LayerFrames;
use crate::render::stages::structs::SolidMatrix;

mod context;
mod dispatch;
mod effect_parameter_enum;
mod effects;
mod tiles;

use context::EffectContext;
use crate::level::Level;

pub struct EffectsStage {
    pub(in crate::render::stages) layers: LayerFrames,
    pub(in crate::render::stages) camera_tile_pos: IVec2,
    pub(in crate::render::stages) camera_pixel_pos: UVec2,
    pub(in crate::render::stages) camera_index: usize,
    pub(in crate::render::stages) solid_matrix: SolidMatrix,
}
impl EffectsStage {
    pub fn render_effect(
        self,
        level: &Level,
        _rng: &mut Rng,
        assets : &AssetStore
    ) -> Result<PropsPostStage> {
        let EffectsStage {
            mut layers,
            camera_tile_pos,
            camera_pixel_pos,
            camera_index,
            solid_matrix,
        } = self;
        let mut blackgoo_mask = None;
        for effect in &level.effects {
            let mut effect_rng = Rng::new();
            effect_rng.set_seed(effect.seed as u32);

            let mut context = EffectContext {
                frames: &mut layers,
                rng: &mut effect_rng,
                level,
                solid_matrix: &solid_matrix,
                effect,
                view_tile_origin: camera_tile_pos,
                assets
            };
            if let Some(blackgoo_mask_image) = dispatch::render_effect(&mut context)
                .with_context(|| format!("effect render: {}", effect.init.name))?{
                blackgoo_mask = Some(blackgoo_mask_image);
            }
        }
        ();
        Ok(PropsPostStage {
            layers,
            camera_tile_pos,
            camera_pixel_pos,
            camera_index,
            blackgoo_mask
        })
    }
}
