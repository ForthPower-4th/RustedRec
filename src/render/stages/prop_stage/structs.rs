use crate::database::prop::{PropRenderTime, PropTypeInfo};
use crate::database::prop_database::PropInit;
use crate::image_util::ColorRGB;
use crate::render::do_render::LevelOnRender;
use crate::render::rng::Rng;
use crate::render::stages::structs::LayerFrames;
use crate::geometry::{IVec2, Vec2};

/// The minimal data a generated trash prop contributes to the prop pass.
///
/// The tile pass will eventually fill this queue; the prop pass treats it as
/// already-converted screen-space geometry and never rescales it.
pub(crate) struct GeneratedProp {
    pub init: &'static PropInit,
    pub quad: [Vec2; 4],
    pub depth: i32,
    pub seed: usize,
    pub render_time: PropRenderTime,
}

/// C# `wireBunchSav`: the persisted state for Wire Bunch/Wire Bunch 2.
pub(super) struct WireBunchSav {
    pub last_pos: Vec2,
    pub last_dir: Vec2,
    pub directions: Vec<Vec2>,
}

/// Rope rendering state that C# keeps in globals across prop and segment draws.
///
/// `wire_bunch_sav` is cleared at the end of its Wire Bunch prop, so a
/// PropStage-local value matches C#. `alt_gfx` is global in C# and would
/// persist across prop passes and cameras; this port resets it per PropStage.
/// The only observable difference is the alternating Christmas Wire sprite
/// variant when a later pass/camera follows an odd number of Christmas Wire
/// segments. This is an accepted known deviation.
pub(super) struct RopeState {
    /// C# `altGrafLG`, initially `"1"`, toggled by Christmas Wire.
    pub alt_gfx: u8,
    pub wire_bunch_sav: Option<WireBunchSav>,
}

impl Default for RopeState {
    fn default() -> Self {
        Self {
            alt_gfx: 1,
            wire_bunch_sav: None,
        }
    }
}

/// Per-instance rope drawing data, borrowed from `PropTypeInfo::PropRope`.
pub(super) struct RopeInstance<'a> {
    /// Rope points in tile units, as stored by the level loader.
    pub segments: &'a [Vec2],
    pub thickness: f32,
}

/// Shared mutable resources for one prop draw.
pub(super) struct PropCtx<'a> {
    pub frames: &'a mut LayerFrames,
    pub rng: &'a mut Rng,
    pub camera_tile_pos: IVec2,
    pub rope_state: &'a mut RopeState,
    /// Renderer owner used by prop renderers to retain on-demand assets.
    pub level_on_render: &'a LevelOnRender<'a>,
}

/// A prop whose phase-dependent placement has already been resolved.
///
/// Modules do not need to know whether the item came from `level.props` or
/// the generated trash queue: `quad` is already in screen space, `depth` is
/// already the positive prop depth, and `variation` is zero-based.
pub(super) struct PropDrawItem<'a> {
    pub init: &'a PropInit,
    pub quad: [Vec2; 4],
    pub depth: i32,
    pub variation: i32,
    pub custom_depth: usize,
    pub color: Option<ColorRGB>,
    pub apply_color: bool,
    pub rope: Option<RopeInstance<'a>>,
    pub prop_type: Option<&'a PropTypeInfo>,
}
