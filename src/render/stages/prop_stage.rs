mod geometry;
mod structs;

mod decal;
mod fez_tree;
mod long;
mod mosaic_plant;
mod prop_tags;
mod rope;
mod soft;
mod standard;

use anyhow::Result;

use crate::database::prop::{Prop, PropRenderTime, PropTypeInfo};
use crate::database::prop_database::PropType;
use crate::render::do_render::LevelOnRender;
use crate::render::rng::Rng;
use crate::render::stages::structs::LayerFrames;
use crate::geometry::IVec2;

pub(crate) use structs::GeneratedProp;

use crate::geometry::quad_center;
use geometry::{seed_for_prop, should_render};
use structs::{PropCtx, PropDrawItem, RopeInstance, RopeState};

/// Shared prop-rendering engine used by both prop phases.
pub(super) struct PropStage<'a> {
    frames: &'a mut LayerFrames,
    level_on_render: &'a LevelOnRender<'a>,
    camera_tile_pos: IVec2,
    rng: &'a mut Rng,
    rope_state: RopeState,
}

impl<'a> PropStage<'a> {
    pub(super) fn new(
        frames: &'a mut LayerFrames,
        level_on_render: &'a LevelOnRender<'a>,
        camera_tile_pos: IVec2,
        rng: &'a mut Rng,
    ) -> Self {
        Self {
            frames,
            level_on_render,
            camera_tile_pos,
            rng,
            // Known deviation: C# keeps altGrafLG across prop passes/cameras;
            // see RopeState. The reset only affects alternating Christmas Wire
            // sprite variants in later passes/cameras.
            rope_state: RopeState::default(),
        }
    }

    /// Pre-effects prop entry point: generated trash props first, then placed
    /// props with `render_time == PreEffects`.
    pub(super) fn pre(mut self, generated: &[GeneratedProp]) -> Result<()> {
        self.render_phase(PropRenderTime::PreEffects, generated)
    }

    /// Post-effects prop entry point: only placed props with
    /// `render_time == PostEffects`.
    pub(super) fn post(mut self) -> Result<()> {
        self.render_phase(PropRenderTime::PostEffects, &[])
    }

    fn render_phase(&mut self, phase: PropRenderTime, generated: &[GeneratedProp]) -> Result<()> {
        let PropStage {
            frames,
            level_on_render,
            camera_tile_pos,
            rng,
            rope_state,
        } = self;
        if phase == PropRenderTime::PreEffects {
            render_trash_queue(
                frames,
                level_on_render,
                *camera_tile_pos,
                rng,
                rope_state,
                generated,
            )?;
        }
        render_placed_props(
            frames,
            level_on_render,
            *camera_tile_pos,
            rng,
            rope_state,
            phase,
        )
    }
}

fn render_trash_queue(
    frames: &mut LayerFrames,
    level_on_render: &LevelOnRender<'_>,
    camera_tile_pos: IVec2,
    rng: &mut Rng,
    rope_state: &mut RopeState,
    generated: &[GeneratedProp],
) -> Result<()> {
    let level = level_on_render.level;
    for generated_prop in generated {
        if generated_prop.render_time != PropRenderTime::PreEffects {
            continue;
        }
        if !should_render(generated_prop.quad) {
            continue;
        }
        let seed = seed_for_prop(
            quad_center(generated_prop.quad),
            generated_prop.seed,
            level.get_width(),
        );
        let item = PropDrawItem {
            init: generated_prop.init,
            quad: generated_prop.quad,
            depth: generated_prop.depth,
            variation: 0,
            custom_depth: 0,
            color: None,
            apply_color: false,
            rope: None,
            prop_type: None,
        };
        render_one(
            frames,
            rng,
            rope_state,
            camera_tile_pos,
            level_on_render,
            &item,
            seed,
        )?;
    }
    Ok(())
}

fn render_placed_props(
    frames: &mut LayerFrames,
    level_on_render: &LevelOnRender<'_>,
    camera_tile_pos: IVec2,
    rng: &mut Rng,
    rope_state: &mut RopeState,
    phase: PropRenderTime,
) -> Result<()> {
    let level = level_on_render.level;
    let mut props: Vec<&Prop> = level
        .props
        .iter()
        .filter(|prop| prop.render_time == phase)
        .collect();
    props.sort_by_key(|prop| prop.render_order);

    for prop in props {
        let world_quad = geometry::prop_world_quad(prop);
        let screen_quad = world_quad.map(|point| point - crate::geometry::tile_origin(camera_tile_pos));
        if !should_render(screen_quad) {
            continue;
        }
        let seed = seed_for_prop(quad_center(world_quad), prop.seed, level.get_width());
        let prop_type = prop.prop_type.as_ref();
        let rope = match prop_type {
            Some(PropTypeInfo::PropRope {
                deferred_load_segments,
                thickness,
                ..
            }) => Some(RopeInstance {
                segments: deferred_load_segments,
                thickness: *thickness,
            }),
            _ => None,
        };
        let item = PropDrawItem {
            init: prop.prop_init,
            quad: screen_quad,
            depth: i32::from(prop.depth_offset),
            variation: prop.variation,
            custom_depth: prop.custom_depth,
            color: prop.custom_color.map(|color| color.color),
            apply_color: prop.apply_color,
            rope,
            prop_type,
        };
        render_one(
            frames,
            rng,
            rope_state,
            camera_tile_pos,
            level_on_render,
            &item,
            seed,
        )?;
    }
    Ok(())
}

fn render_one(
    frames: &mut LayerFrames,
    rng: &mut Rng,
    rope_state: &mut RopeState,
    camera_tile_pos: IVec2,
    level_on_render: &LevelOnRender<'_>,
    item: &PropDrawItem<'_>,
    seed: u32,
) -> Result<()> {
    let mut scope = rng.scoped(seed);
    let mut ctx = PropCtx {
        frames,
        rng: &mut scope,
        camera_tile_pos,
        rope_state,
        level_on_render,
    };
    dispatch(&mut ctx, item)
}

fn dispatch(ctx: &mut PropCtx<'_>, item: &PropDrawItem<'_>) -> Result<()> {
    match &item.init.type_ {
        PropType::Standard { .. } | PropType::VariedStandard { .. } => standard::draw(ctx, item),
        PropType::SimpleDecal | PropType::VariedDecal => decal::draw(ctx, item),
        PropType::Soft { .. } => soft::soft(ctx, item),
        PropType::VariedSoft { .. } => soft::varied_soft(ctx, item),
        PropType::Antimatter { .. } => soft::antimatter(ctx, item),
        PropType::ColoredSoft { .. } => soft::colored_soft(ctx, item),
        PropType::SoftEffect { .. } => soft::soft_effect(ctx, item),
        PropType::Rope { .. } => rope::draw(ctx, item),
        PropType::Long { .. } => long::draw(ctx, item),
        PropType::FezTree => fez_tree::draw(ctx, item),
        PropType::MosaicPlant => mosaic_plant::draw(ctx, item),
    }?;
    prop_tags::draw(ctx, item);
    Ok(())
}
