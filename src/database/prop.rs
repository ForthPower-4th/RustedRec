use crate::database::prop_database::{PropColor, PropInit, PropType};
use crate::geometry::{Vec2, quad_center};
use crate::util::{MosaicPlantColorIntensity, PropEffectColor, RopeReleaseMode};
use rand::{RngExt, rng};
use uuid::Uuid;
#[derive(Clone, PartialEq)]
pub enum PropTransform {
    Quad([Vec2; 4]),
    RotatedRect {
        center: Vec2,
        size: Vec2,
        rotation: f64,
        //IDK why Rained realize GetHashCode method for this struct.
        //in Rust float type can't be hashed.
    },
}
#[derive(Clone, PartialEq)]
pub enum PropTypeInfo {
    PropRope {
        deferred_load_segments: Vec<Vec2>,
        release_mode: RopeReleaseMode,
        thickness: f32,
    },
    PropFezTree {
        /// Rained tile coordinates; Drizzle stores world pixels.
        trunk_position: Vec2,
        /// Radians, clockwise; Drizzle stores degrees.
        trunk_angle: f32,
        /// Rained tile coordinates; Drizzle stores world pixels.
        leaf_position: Vec2,
        /// World pixels.
        leaf_size: Vec2,
        /// Radians, counterclockwise; Drizzle stores degrees.
        leaf_angle: f32,
        leaf_density: f32,
        effect_color: PropEffectColor,
    },
    PropMosaicPlant {
        effect_color: PropEffectColor,
        color_intensity: MosaicPlantColorIntensity,
        has_flowers: bool,
        flower_color: PropEffectColor,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum PropRenderTime {
    #[default]
    PreEffects = 0,
    PostEffects = 1,
}

#[derive(Clone)]
pub(crate) struct Prop {
    pub prop_init: &'static PropInit,
    // Commented by Rained developer:
    // this is just used for prop depth sorting
    // if both RenderOrder and DepthOffset is the same on a stack of props
    // it might cause a "z-fighting" coming from the
    // sorted list being re-sorted and stuf...
    // so I can't return 0 in the comparer function
    // i need a number unique to each prop

    //Rained use an increment counter to ensure that each prop's id is distinct
    //Here I just use uuid crate to generate id automatically
    pub id: Uuid,
    pub transform: PropTransform,
    // info about PropRope, PropFezTree and PropMosaic are all integrated into this field
    pub prop_type: Option<PropTypeInfo>,
    pub depth_offset: u8,                         //0..29
    pub custom_color: Option<&'static PropColor>, // None: no custom color (C# CustomColor == 0)
    pub render_order: i32,
    pub render_time: PropRenderTime,
    /// C# `CustomDepth`; defaults to `PropInit.Depth`.
    pub custom_depth: usize,
    pub variation: i32,
    pub seed: usize,
    pub apply_color: bool,
}
impl Prop {
    // the getter QuadPoint, Rect, IsAffine in Rained doesn't implement
    // you can match Prop.transform field to access it.
    pub fn is_long(&self) -> bool {
        matches!(
            self.prop_init.type_,
            PropType::Long { .. } | PropType::Rope { .. }
        )
    }
    pub fn is_movable(&self) -> bool {
        !self.is_long() && matches!(self.transform, PropTransform::RotatedRect { .. })
    }
    pub fn can_vertex_edit(&self) -> bool {
        !matches!(self.prop_init.type_, PropType::FezTree)
    }

    // constructors
    /// C# `private Prop(PropInit init)`: shared by both public constructors.
    fn new(prop_init: &'static PropInit) -> Self {
        let prop_type = match &prop_init.type_ {
            PropType::Rope { .. } => Some(PropTypeInfo::PropRope {
                deferred_load_segments: Vec::new(),
                release_mode: RopeReleaseMode::None,
                thickness: 2f32, // C# `PropRope.Thickness = 2f`
            }),
            PropType::FezTree => Some(PropTypeInfo::PropFezTree {
                trunk_position: Vec2::ZERO,
                trunk_angle: 0.0,
                leaf_position: Vec2::ZERO,
                leaf_size: Vec2::ZERO,
                leaf_angle: 0.0,
                leaf_density: 1.0,
                effect_color: PropEffectColor::Dead,
            }),
            // C# `PropMosaicPlant` defaults.
            PropType::MosaicPlant => Some(PropTypeInfo::PropMosaicPlant {
                effect_color: PropEffectColor::Color2,
                color_intensity: MosaicPlantColorIntensity::Medium,
                has_flowers: false,
                flower_color: PropEffectColor::Color1,
            }),
            _ => None,
        };

        Self {
            prop_init,
            // Rained uses a global incrementing id; a v7 UUID is unique without shared state.
            id: Uuid::now_v7(),
            // C# starts in affine mode with a zero rect; `Quad` is its freeform counterpart.
            transform: PropTransform::RotatedRect {
                center: Vec2::ZERO,
                size: Vec2::ZERO,
                rotation: 0.0,
            },
            prop_type,
            depth_offset: 0,
            custom_color: None,
            render_order: 0,
            render_time: PropRenderTime::PreEffects,
            custom_depth: prop_init.depth,
            variation: 0,
            // C# uses `DateTime.Now.Ticks % 1000`.
            seed: rng().random_range(0..1000),

            apply_color: false,
        }
    }

    /// C# `Prop(PropInit init, Vector2[] points)`: freeform quad.
    pub fn new_with_corners(prop_init: &'static PropInit, corners: [Vec2; 4]) -> Self {
        Self {
            transform: PropTransform::Quad(corners),
            ..Self::new(prop_init)
        }
    }

    /// C# `Prop(PropInit init, Vector2 center, Vector2 size)`: axis-aligned affine rect.
    pub fn new_with_affine_parameter(
        prop_init: &'static PropInit,
        center: Vec2,
        size: Vec2,
    ) -> Self {
        Self {
            transform: PropTransform::RotatedRect {
                center,
                size,
                rotation: 0.0,
            },
            ..Self::new(prop_init)
        }
    }

    /// C# `TryConvertToAffine`: returns `true` if the quad already is, or could be
    /// converted to, an affine (possibly flipped) rectangle.
    pub fn try_convert_to_affine(&mut self) -> bool {
        let PropTransform::Quad(quad) = &self.transform else {
            return true;
        };
        let quad = *quad;

        for i in 0..4 {
            let p_a = quad[i];
            let p_b = quad[(i + 1) % 4];
            let p_c = quad[(i + 2) % 4];
            if p_a == p_b || p_b == p_c || p_a == p_c {
                return false;
            }

            // Right angle at `p_b`: |AB|^2 + |BC|^2 == |AC|^2 (with C#'s 0.5 tolerance).
            let pythag = (p_a - p_b).length_squared() + (p_b - p_c).length_squared();
            let hyp = (p_a - p_c).length_squared();
            if (pythag - hyp).abs() > 0.5 {
                return false;
            }
        }

        let center = quad_center(quad);
        let size_x = quad[0].distance(quad[1]);
        let mut size_y = quad[3].distance(quad[0]);
        let right = quad[1] - quad[0];
        let down = quad[3] - quad[0];
        let cross_z = right.x * down.y - right.y * down.x;
        if cross_z < 0f32 {
            // Negative size keeps the flip information of a mirrored prop.
            size_y = -size_y;
        }

        self.transform = PropTransform::RotatedRect {
            center,
            size: Vec2::new(size_x, size_y),
            rotation: right.y.atan2(right.x) as f64,
        };
        true
    }
}
