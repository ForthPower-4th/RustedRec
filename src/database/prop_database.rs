use crate::database::get_data_path;
use crate::database::parse_name_color_pair;
use crate::database::tile_database::Tile;
use crate::image_util::ColorRGB;
use crate::lingo::{LingoNode, parse_lingo};
use crate::geometry::UVec2;
use crate::util::DictExt;
use anyhow::{Context, Result, anyhow, bail};
use bitflags::bitflags;
use log::{info, warn};
use std::collections::HashMap;
use std::fs::File;
use std::io::{BufRead, BufReader};
// taken from startUp::lingo, and re-formatted
// note: add "wire" tag to Wire, Zero-G Wire, Straight Wire, and Straight Zero-G Wire
//       (Except straight wire doesn't exist so disregard that)
// note: add "colorize" to Zero-G tube and Straight Zero-G Tube
//       (Except again straight zero-g tube doesn't exist so disregard that::)

pub const EXTRA_PROPS_INIT: &str = r#"
-["Rope type props", color(0, 255, 0)]
[#nm:"Wire", #tp:"rope", #depth:0, #tags:["wire"], #notes:[], #segmentLength:3, #collisionDepth:0, #segRad:1, #grav:0.5, #friction:0.5, #airFric:0.9, #stiff:0, #previewColor:color(255,0, 0), #previewEvery:4, #edgeDirection:0, #rigid:0, #selfPush:0, #sourcePush:0, #author:"Joar"]
[#nm:"Tube", #tp:"rope", #depth:4, #tags:[], #notes:[], #segmentLength:10, #collisionDepth:2, #segRad:4.5, #grav:0.5, #friction:0.5, #airFric:0.9, #stiff:1, #previewColor:color(0,0, 255), #previewEvery:2, #edgeDirection:5, #rigid:1.6, #selfPush:0, #sourcePush:0, #author:"Joar"]
[#nm:"ThickWire", #tp:"rope", #depth:3, #tags:[], #notes:[], #segmentLength:4, #collisionDepth:1, #segRad:2, #grav:0.5, #friction:0.8, #airFric:0.9, #stiff:1, #previewColor:color(255,255, 0), #previewEvery:2, #edgeDirection:0, #rigid:0.2, #selfPush:0, #sourcePush:0, #author:"Joar"]
[#nm:"RidgedTube", #tp:"rope", #depth:4, #tags:[], #notes:[], #segmentLength:5, #collisionDepth:2, #segRad:5, #grav:0.5, #friction:0.3, #airFric:0.7, #stiff:1, #previewColor:color(255,0,255), #previewEvery:2, #edgeDirection:0, #rigid:0.1, #selfPush:0, #sourcePush:0, #author:"Joar"]
[#nm:"Fuel Hose", #tp:"rope", #depth:5, #tags:[], #notes:[], #segmentLength:16, #collisionDepth:1, #segRad:7, #grav:0.5, #friction:0.8, #airFric:0.9, #stiff:1, #previewColor:color(255,150,0), #previewEvery:1, #edgeDirection:1.4, #rigid:0.2, #selfPush:0, #sourcePush:0, #author:"Joar"]
[#nm:"Broken Fuel Hose", #tp:"rope", #depth:6, #tags:[], #notes:[], #segmentLength:16, #collisionDepth:1, #segRad:7, #grav:0.5, #friction:0.8, #airFric:0.9, #stiff:1, #previewColor:color(255,150,0), #previewEvery:1, #edgeDirection:1.4, #rigid:0.2, #selfPush:0, #sourcePush:0, #author:"Joar"]
[#nm:"Large Chain", #tp:"rope", #depth:9, #tags:[], #notes:[], #segmentLength:28, #collisionDepth:3, #segRad:9.5, #grav:0.9, #friction:0.8, #airFric:0.95, #stiff:1, #previewColor:color(0,255,0), #previewEvery:1, #edgeDirection:0.0, #rigid:0.0, #selfPush:6.5, #sourcePush:0, #author:"Joar"]
[#nm:"Large Chain 2", #tp:"rope", #depth:9, #tags:[], #notes:[], #segmentLength:28, #collisionDepth:3, #segRad:9.5, #grav:0.9, #friction:0.8, #airFric:0.95, #stiff:1, #previewColor:color(20,205,0), #previewEvery:1, #edgeDirection:0.0, #rigid:0.0, #selfPush:6.5, #sourcePush:0, #author:"Joar"]
[#nm:"Bike Chain", #tp:"rope", #depth:9, #tags:[], #notes:[], #segmentLength:38, #collisionDepth:3, #segRad:16.5, #grav:0.9, #friction:0.8, #airFric:0.95, #stiff:1, #previewColor:color(100,100,100), #previewEvery:1, #edgeDirection:0.0, #rigid:0.0, #selfPush:16.5, #sourcePush:0, #author:"Joar"]
[#nm:"Zero-G Tube", #tp:"rope", #depth:4, #tags:["colorize"], #notes:[], #segmentLength:10, #collisionDepth:2, #segRad:4.5, #grav:0, #friction:0.5, #airFric:0.9, #stiff:1, #previewColor:color(0,255, 0), #previewEvery:2, #edgeDirection:0, #rigid:0.6, #selfPush:2, #sourcePush:0.5, #author:"Joar"]
[#nm:"Zero-G Wire", #tp:"rope", #depth:0, #tags:["wire"], #notes:[], #segmentLength:8, #collisionDepth:0, #segRad:1, #grav:0, #friction:0.5, #airFric:0.9, #stiff:1, #previewColor:color(255,0, 0), #previewEvery:2, #edgeDirection:0.3, #rigid:0.5, #selfPush:1.2, #sourcePush:0.5, #author:"Joar"]
[#nm:"Fat Hose", #tp:"rope", #depth:6, #tags:[], #notes:[], #segmentLength:40, #collisionDepth:3, #segRad:20, #grav:0.9, #friction:0.6, #airFric:0.95, #stiff:1, #previewColor:color(0,100,150), #previewEvery:1, #edgeDirection:0.1, #rigid:0.2, #selfPush:10, #sourcePush:0.1, #author:"Joar"]
[#nm:"Wire Bunch", #tp:"rope", #depth:9, #tags:[], #notes:[], #segmentLength:50, #collisionDepth:3, #segRad:20, #grav:0.9, #friction:0.6, #airFric:0.95, #stiff:1, #previewColor:color(255,100,150), #previewEvery:1, #edgeDirection:0.1, #rigid:0.2, #selfPush:10, #sourcePush:0.1, #author:"Joar"]
[#nm:"Wire Bunch 2", #tp:"rope", #depth:9, #tags:[], #notes:[], #segmentLength:50, #collisionDepth:3, #segRad:20, #grav:0.9, #friction:0.6, #airFric:0.95, #stiff:1, #previewColor:color(255,100,150), #previewEvery:1, #edgeDirection:0.1, #rigid:0.2, #selfPush:10, #sourcePush:0.1, #author:"Joar"]

-["Community Rope Props", color(0, 255, 0)]
[#nm:"Big Big Pipe", #tp:"rope", #depth:6, #tags:[], #notes:[], #segmentLength:40, #collisionDepth:3, #segRad:20, #grav:0.9, #friction:0.6, #airFric:0.95, #stiff:1, #previewColor:color(50,150,210), #previewEvery:1, #edgeDirection:0.1, #rigid:0.2, #selfPush:10, #sourcePush:0.1, #author:"LB"]
[#nm:"Ring Chain", #tp:"rope", #depth:6, #tags:[], #notes:[], #segmentLength:40, #collisionDepth:3, #segRad:20, #grav:0.9, #friction:0.6, #airFric:0.95, #stiff:1, #previewColor:color(100,200,0), #previewEvery:1, #edgeDirection:0.1, #rigid:0.2, #selfPush:10, #sourcePush:0.1, #author:"LB"]
[#nm:"Christmas Wire", #tp:"rope", #depth:0, #tags:[], #notes:[], #segmentLength:17, #collisionDepth:0, #segRad:8.5, #grav:0.5, #friction:0.5, #airFric:0.9, #stiff:0, #previewColor:color(200,0, 200), #previewEvery:1, #edgeDirection:0, #rigid:0, #selfPush:0, #sourcePush:0, #author:"LB"]
[#nm:"Ornate Wire", #tp:"rope", #depth:0, #tags:[], #notes:[], #segmentLength:17, #collisionDepth:0, #segRad:8.5, #grav:0.5, #friction:0.5, #airFric:0.9, #stiff:0, #previewColor:color(0,200, 200), #previewEvery:1, #edgeDirection:0, #rigid:0, #selfPush:0, #sourcePush:0, #author:"LB"]

[#nm:"Small Chain", #tp:"rope", #depth:0, #tags:[], #notes:[], #segmentLength:22, #collisionDepth:0, #segRad:3, #grav:0.5, #friction:0.65, #airFric:0.95, #stiff:1, #previewColor:color(255,0,150), #previewEvery:2, #edgeDirection:0, #rigid:0.0, #selfPush:6.5, #sourcePush:0, #author:"Alduris"]
[#nm:"Fat Chain", #tp:"rope", #depth:0, #tags:[], #notes:[], #segmentLength:44, #collisionDepth:0, #segRad:8, #grav:0.5, #friction:0.65, #airFric:0.95, #stiff:1, #previewColor:color(255,0,150), #previewEvery:2, #edgeDirection:0, #rigid:0.0, #selfPush:6.5, #sourcePush:0, #author:"Alduris"]

[#nm:"Big Chain", #tp:"rope", #depth:9, #tags:[], #notes:[], #segmentLength:56, #collisionDepth:3, #segRad:19, #grav:0.9, #friction:0.8, #airFric:0.95, #stiff:1, #previewColor:color(0,255,40), #previewEvery:1, #edgeDirection:0.0, #rigid:0.0, #selfPush:6.5, #sourcePush:0, #author:"Dakras"]
[#nm:"Chunky Chain", #tp:"rope", #depth:9, #tags:[], #notes:[], #segmentLength:28, #collisionDepth:3, #segRad:19, #grav:0.9, #friction:0.8, #airFric:0.95, #stiff:1, #previewColor:color(0,255,40), #previewEvery:1, #edgeDirection:0.0, #rigid:0.0, #selfPush:6.5, #sourcePush:0, #author:"Dakras"]
[#nm:"Big Bike Chain", #tp:"rope", #depth:9, #tags:[], #notes:[], #segmentLength:76, #collisionDepth:3, #segRad:33, #grav:0.9, #friction:0.8, #airFric:0.95, #stiff:1, #previewColor:color(100,150,100), #previewEvery:1, #edgeDirection:0.0, #rigid:0.0, #selfPush:33, #sourcePush:0, #author:"Dakras"]
[#nm:"Huge Bike Chain", #tp:"rope", #depth:9, #tags:[], #notes:[], #segmentLength:152, #collisionDepth:3, #segRad:66, #grav:0.9, #friction:0.8, #airFric:0.95, #stiff:1, #previewColor:color(100,200,100), #previewEvery:1, #edgeDirection:0.0, #rigid:0.0, #selfPush:66, #sourcePush:0, #author:"Dakras"]
[#nm:"Small Vents", #tp:"rope", #depth:6, #tags:[], #notes:[], #segmentLength:48, #collisionDepth: 6, #segRad:28, #grav:0.9, #friction:0.6, #airFric:0.95, #stiff:1, #previewColor:color(30,70,190), #previewEvery:1, #edgeDirection:0.1, #rigid:0.1, #selfPush:12, #sourcePush:0.1, #author:"Dakras"]
[#nm:"Reinforced Duct", #tp:"rope", #depth:9, #tags:[], #notes:[], #segmentLength:104, #collisionDepth:4, #segRad:50, #grav:0.9, #friction:0.6, #airFric:0.95, #stiff:1, #previewColor:color(120,10,190), #previewEvery:1, #edgeDirection:0.1, #rigid:0.2, #selfPush:50, #sourcePush:0.1, #author:"Dakras"]

-["Long props", color(0, 255, 0)]
[#nm:"Cabinet Clamp", #tp:"long", #depth:0, #tags:[], #notes:[], #author:"Joar"]
[#nm:"Drill Suspender", #tp:"long", #depth:5, #tags:[], #notes:[], #author:"Joar"]
[#nm:"Thick Chain", #tp:"long", #depth:0, #tags:[], #notes:[], #author:"Joar"]
[#nm:"Drill", #tp:"long", #depth:10, #tags:[], #notes:[], #author:"Joar"]
[#nm:"Piston", #tp:"long", #depth:4, #tags:[], #notes:[], #author:"Joar"]

-["Community Long Props", color(0, 255, 0)]
[#nm:"Stretched Pipe", #tp:"long", #depth:0, #tags:[], #notes:[], #author:"LB"]
[#nm:"Twisted Thread", #tp:"long", #depth:0, #tags:[], #notes:[], #author:"LB"]
[#nm:"Stretched Wire", #tp:"long", #depth:0, #tags:[], #notes:[], #author:"LB"]
[#nm:"Long Barbed Wire", #tp:"long", #depth:0, #tags:[], #notes:[], #author:"LB"]

[#nm:"Moss Drop", #tp:"long", #depth:3, #tags:[], #notes:["Keep in mind this long will droop in in front of anything solid, if you dont want something to collide with it, render_written_by_llm_and_i_will_rewrite_it it after this prop"], #author:"April"]
[#nm:"Moss Drop A", #tp:"long", #depth:3, #tags:["effectColorA"], #notes:["Keep in mind this long will droop in in front of anything solid, if you dont want something to collide with it, render_written_by_llm_and_i_will_rewrite_it it after this prop"], #author:"April"]
[#nm:"Moss Drop B", #tp:"long", #depth:3, #tags:["effectColorB"], #notes:["Keep in mind this long will droop in in front of anything solid, if you dont want something to collide with it, render_written_by_llm_and_i_will_rewrite_it it after this prop"], #author:"April"]
[#nm:"Moss Hang", #tp:"long", #depth:3, #tags:[], #notes:["For best results you should place this on the back sublayers of whatever layer you're trying to place this on, and allow the moss to kinda 'lerch' forward. The moss starts placing in the middle of the long, and follows gravity."], #author:"April"]
[#nm:"Moss Hang A", #tp:"long", #depth:3, #tags:["effectColorA"], #notes:["For best results you should place this on the back sublayers of whatever layer you're trying to place this on, and allow the moss to kinda 'lerch' forward. The moss starts placing in the middle of the long, and follows gravity."], #author:"April"]
[#nm:"Moss Hang B", #tp:"long", #depth:3, #tags:["effectColorB"], #notes:["For best results you should place this on the back sublayers of whatever layer you're trying to place this on, and allow the moss to kinda 'lerch' forward. The moss starts placing in the middle of the long, and follows gravity."], #author:"April"]

-["Procedural Plants", color(0, 255, 0)]
[#nm:"Fez Tree", #tp:"fezTree", #depth:10, #tags:[], #notes:["Please note that the preview line does not necessarily indicate the path that the trunk will take."], #previewColor:color(255,0, 0), #author:"Cappin"]

-["Community Procedural Plants", color(0, 255, 0)]
[#nm:"Mosaic Plant", #tp:"mosaicPlant", #depth:2, #tags:[], #notes:["Place in front of the furthest sublayer. Leaves appear in the sublayer in front of stems. Flowers appear in the sublayer in front of leaves and are not counted in the preview range."], #previewColor:color(0,113,53), #author:"Alduris"]
"#;
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct SoftInfo {
    /// Exponent used to determine the sublayer of a pixel given its depth in the texture.
    pub contour_exponent: f64,
    /// The minimum pixel shade value needed to be colored as a highlight.
    pub highlight_border: f64,
    /// The maximum pixel shade value needed to be colored as a shadow.
    pub shadow_border: f64,
    pub round: bool,
    pub self_shade: bool,
    pub depth_affect_highlights: f64,
    pub smooth_shading: u32,
    pub colorize: bool,
}

impl SoftInfo {
    fn from_attrs(prop_attr: &mut Vec<(String, LingoNode)>) -> Result<Self> {
        let contour_exponent = match prop_attr.take("contourExp") {
            Some(node) => node.try_into()?,
            None => 1.0,
        };
        let highlight_border = match prop_attr.take("highLightBorder") {
            Some(node) => node.try_into()?,
            None => 0.0,
        };
        let shadow_border = match prop_attr.take("shadowBorder") {
            Some(node) => node.try_into()?,
            None => 0.0,
        };
        let round = match prop_attr.take("round") {
            Some(node) => node.try_into()?,
            None => false,
        };
        let self_shade = match prop_attr.take("selfShade") {
            Some(node) => node.try_into()?,
            None => false,
        };
        let depth_affect_highlights = match prop_attr.take("depthAffectHilites") {
            Some(node) => node.try_into()?,
            None => 0.0,
        };
        let smooth_shading = match prop_attr.take("smoothShading") {
            Some(node) => node.try_into()?,
            None => 0,
        };
        let colorize = match prop_attr.take("colorize") {
            Some(node) => node.try_into()?,
            None => false,
        };
        Ok(Self {
            contour_exponent,
            highlight_border,
            shadow_border,
            round,
            self_shade,
            depth_affect_highlights,
            smooth_shading,
            colorize,
        })
    }
}

/// Mirrors C# `RopePhysicalProperties` (from `RopeModel.cs`).
/// TODO: move this to `rope_model` once that module is ported.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct RopePhysicalProperties {
    pub segment_length: f32,
    pub grav: f32,
    pub stiff: bool,
    pub friction: f32,
    pub air_fric: f32,
    pub seg_rad: f32,
    pub rigid: f32,
    pub edge_direction: f32,
    pub self_push: f32,
    pub source_push: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct RopeInit {
    pub physical_properties: RopePhysicalProperties,
    pub collision_depth: u8,
    pub preview_color: ColorRGB,
    pub preview_interval: usize,
}

impl RopeInit {
    /// C# `prop.segmentLength` used by custom rope segment layout.
    pub(crate) fn segment_length(&self) -> f32 {
        self.physical_properties.segment_length
    }

    /// RopeInit Constructor（`PropDatabase.cs` L472–492）。
    fn from_attrs(prop_attr: &mut Vec<(String, LingoNode)>) -> Result<Self> {
        let preview_color = prop_attr
            .take("previewColor")
            .context("missing `#previewColor`")?
            .try_into()?;

        let collision_depth = prop_attr
            .take("collisionDepth")
            .context("missing `#collisionDepth`")?
            .try_into()?;

        let preview_interval = prop_attr
            .take("previewEvery")
            .context("missing `#previewEvery`")?
            .try_into()?;

        Ok(Self {
            physical_properties: RopePhysicalProperties {
                segment_length: prop_attr
                    .take("segmentLength")
                    .context("missing `#segmentLength`")?
                    .try_into()?,
                grav: prop_attr
                    .take("grav")
                    .context("missing `#grav`")?
                    .try_into()?,
                stiff: i32::try_from(prop_attr.take("stiff").context("missing `#stiff`")?)? == 1,
                friction: prop_attr
                    .take("friction")
                    .context("missing `#friction`")?
                    .try_into()?,
                air_fric: prop_attr
                    .take("airFric")
                    .context("missing `#airFric`")?
                    .try_into()?,
                seg_rad: prop_attr
                    .take("segRad")
                    .context("missing `#segRad`")?
                    .try_into()?,
                rigid: prop_attr
                    .take("rigid")
                    .context("missing `#rigid`")?
                    .try_into()?,
                edge_direction: prop_attr
                    .take("edgeDirection")
                    .context("missing `#edgeDirection`")?
                    .try_into()?,
                self_push: prop_attr
                    .take("selfPush")
                    .context("missing `#selfPush`")?
                    .try_into()?,
                source_push: prop_attr
                    .take("sourcePush")
                    .context("missing `#sourcePush`")?
                    .try_into()?,
            },
            collision_depth,
            preview_color,
            preview_interval,
        })
    }
}

#[derive(Debug)]
pub(crate) enum PropType {
    Standard { colored: bool, rock_type: bool },
    VariedStandard { colored: bool, rock_type: bool },
    Soft { info: SoftInfo },
    ColoredSoft { info: SoftInfo },
    VariedSoft { info: SoftInfo },
    SoftEffect { info: SoftInfo },
    SimpleDecal,
    VariedDecal,
    Antimatter { info: SoftInfo },
    Rope { init: RopeInit, kind: RopeKind },
    Long { kind: LongKind },
    FezTree,
    MosaicPlant,
}

#[derive(Debug)]
pub(crate) enum RopeKind {
    Normal,
    Custom(CustomRopeInfo),
}

#[derive(Debug)]
pub(crate) enum LongKind {
    Normal,
    Custom(CustomLongInfo),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CustomSegmentInfo {
    /// C# `prop.pixelSize`; the custom segment atlas cell dimensions.
    pub pixel_size: PixelSize,
    /// C# `prop.repeatL`; repeat count for each custom segment layer.
    pub repeat_l: Box<[usize]>,
    /// C# `prop.vars`; number of custom segment variations.
    pub variation_count: usize,
    /// C# `prop.random`; whether the variation is chosen randomly per prop.
    pub random_variation: bool,
    /// C# `tags` contains `"colored"`; custom segment decals.
    pub colored: bool,
}

pub(crate) type CustomRopeInfo = CustomSegmentInfo;

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct CustomLongInfo {
    pub segment: CustomSegmentInfo,
    pub segment_length: f32,
}

impl CustomSegmentInfo {
    fn from_attrs(attrs: &mut Vec<(String, LingoNode)>, colored: bool) -> Result<Self> {
        let pixel_size = if let Some(node) = attrs.take("pxlSize") {
            PixelSize::from_uvec2(
                UVec2::try_from(node).context("custom segment `#pxlSize` must be a vector")?,
            )?
        } else if let Some(node) = attrs.take("sz") {
            PixelSize::from_uvec2(
                UVec2::try_from(node)
                    .context("custom segment `#sz` must be a vector")?
                    .checked_mul(20)
                    .context("custom segment `#sz` overflow")?,
            )?
        } else {
            bail!("custom segment requires `#pxlSize` (or `#sz`)");
        };

        let repeat_items: Vec<LingoNode> = attrs
            .take("repeatL")
            .context("custom segment requires `#repeatL`")?
            .try_into()?;
        if repeat_items.is_empty() {
            bail!("custom segment `#repeatL` must contain at least one layer depth");
        }
        let repeat_l: Box<[usize]> = repeat_items
            .into_iter()
            .map(TryInto::try_into)
            .collect::<Result<Vec<usize>>>()?
            .into_boxed_slice();

        let variation_count = match attrs.take("vars") {
            Some(node) => node.try_into()?,
            None => 1,
        };
        let random_variation = match attrs.take("random") {
            Some(node) => node.try_into()?,
            None => false,
        };

        Ok(Self {
            pixel_size,
            repeat_l,
            variation_count,
            random_variation,
            colored,
        })
    }
}

impl PropType {
    fn is_rope(&self) -> bool {
        matches!(self, Self::Rope { .. })
    }

    fn is_long(&self) -> bool {
        matches!(self, Self::Long { .. })
    }

    fn is_procedurally_shaded_type(&self) -> bool {
        matches!(
            self,
            Self::Rope { .. }
                | Self::Long { .. }
                | Self::SimpleDecal
                | Self::VariedDecal
                | Self::Antimatter { .. }
        )
    }

    fn supports_custom_depth(&self) -> bool {
        matches!(
            self,
            Self::VariedDecal
                | Self::VariedSoft { .. }
                | Self::SimpleDecal
                | Self::Soft { .. }
                | Self::SoftEffect { .. }
                | Self::Antimatter { .. }
                | Self::ColoredSoft { .. }
                | Self::FezTree
        )
    }
}

bitflags! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
    pub struct PropFlags: u16 {
        const PROCEDURALLY_SHADED = 1 << 0;
        const RANDOM_VARIATION = 1 << 1;
        const CUSTOM_DEPTH_AVAILABLE = 1 << 2;
        const CUSTOM_COLOR_AVAILABLE = 1 << 3;
        const COLORIZE = 1 << 4;
        const CAN_SET_THICKNESS = 1 << 5;
        const TILE = 1 << 6;
        const RANDOM_FLIP_X = 1 << 7;
        const RANDOM_FLIP_Y = 1 << 8;
        const RANDOM_ROTATION = 1 << 9;
        const EFFECT_COLOR_A = 1 << 10;
        const EFFECT_COLOR_B = 1 << 11;
        const INTERNAL = 1 << 12;
        const NOT_TRASH_PROP = 1 << 13;
        const NOT_MEGA_TRASH_PROP = 1 << 14;
    }
}

/// <summary>
/// How a color should be interpreted in a prop::
/// </summary>
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub(crate) enum PropColorTreatment {
    #[default]
    Unspecified,

    /// <summary>
    /// The color should be interpreted as the pixel being lit, shaded, or normal::
    /// </summary>
    Standard,

    /// <summary>
    /// The color in the prop texture will either be solid or transparent, and the renderer will
    /// procedurally determine the pixel's shade using a bevel algorithm::
    /// </summary>
    Bevel { width: Option<usize> },
}

// data in propColors::txt, used for custom colors
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PropColor {
    pub name: String,
    pub color: ColorRGB,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PixelSize {
    pub width: usize,
    pub height: usize,
}

impl PixelSize {
    fn new(width: usize, height: usize) -> Result<Self> {
        if width == 0 || height == 0 {
            return Err(anyhow!("prop pixel size must be greater than zero"));
        }
        Ok(Self { width, height })
    }
    fn from_uvec2(size: UVec2) -> Result<Self> {
        Self::new(size.x, size.y)
    }
}

pub(crate) struct PropCategory {
    pub name: String,
    pub is_tile_category: bool,
    index: usize,
    pub color: ColorRGB,
    props: Vec<PropInit>,
}

impl PropCategory {
    /// Use [`PropDatabase::add_category`] so `index` matches the position in `categories`.
    fn new(index: usize, name: impl Into<String>, color: ColorRGB, is_tile_category: bool) -> Self {
        Self {
            name: name.into(),
            is_tile_category,
            index,
            color,
            props: Vec::new(),
        }
    }

    pub fn index(&self) -> usize {
        self.index
    }

    pub fn props(&self) -> &[PropInit] {
        &self.props
    }
}

#[derive(Debug)]
pub(crate) struct PropInit {
    pub name: String,
    category_index: usize,
    pub type_: PropType,
    pub prop_flags: PropFlags,
    pub color_treatment: PropColorTreatment,
    pub depth: usize,
    pub layer_depths: Box<[usize]>,
    pub variation_count: usize,
    pub notes: Box<[String]>,
    pub tags: Box<[String]>,
    pub pixel_size: Option<PixelSize>,
}

impl PropInit {
    pub fn layer_count(&self) -> usize {
        self.layer_depths.len()
    }
}

fn is_standard_type(prop: &PropInit) -> bool {
    matches!(prop.type_, PropType::Standard { .. })
}

fn is_colored_standard(prop: &PropInit) -> bool {
    matches!(
        prop.type_,
        PropType::Standard { colored: true, .. } | PropType::VariedStandard { colored: true, .. }
    )
}

fn prop_size_tiles(prop: &PropInit) -> Option<(usize, usize)> {
    let size = prop.pixel_size?;
    Some((size.width / 20, size.height / 20))
}

/// Assemble the properties of `LingoNode::Dict` into `PropInit` segment by segment.
///
/// When building a builder, only the required fields (`#nm` / `#tp` / `#tags` / `#notes`) are processed;
/// the remaining fields are resolved in order in `resolve_type`, `resolve_geometry`, and `resolve_flags`,
/// and finally `build` produces an immutable `PropInit`
struct PropInitBuilder {
    attrs: Vec<(String, LingoNode)>,
    name: String,
    type_name: String,
    tags: Vec<String>,
    notes: Vec<String>,
    type_: Option<PropType>,
    prop_flags: PropFlags,
    color_treatment: PropColorTreatment,
    depth: usize,
    layer_depths: Vec<usize>,
    variation_count: usize,
    pixel_size: Option<PixelSize>,
    random_variation: bool,
}

impl PropInitBuilder {
    fn new(attr: LingoNode) -> Result<Self> {
        let mut attrs: Vec<(String, LingoNode)> = attr.try_into()?;

        let name = attrs.take("nm").context("missing `#nm`")?.try_into()?;
        let type_name: String = attrs.take("tp").context("missing `#tp`")?.try_into()?;
        let type_name = type_name.to_ascii_lowercase();
        let tags = attrs.take("tags").context("missing `#tags`")?.try_into()?;
        let notes = match attrs.take("notes") {
            Some(node) => node.try_into()?,
            None => Vec::new(),
        };

        Ok(Self {
            attrs,
            name,
            type_name,
            tags,
            notes,
            // following properties are built in method 'build'
            type_: None,
            prop_flags: PropFlags::empty(),
            color_treatment: PropColorTreatment::Unspecified,
            depth: 0,
            layer_depths: vec![0],
            variation_count: 1,
            pixel_size: None,
            random_variation: false,
        })
    }

    fn resolve_type(&mut self) -> Result<()> {
        let colored = self
            .tags
            .iter()
            .any(|tag| tag.eq_ignore_ascii_case("colored"));
        let rock_type = self
            .tags
            .iter()
            .any(|tag| tag.eq_ignore_ascii_case("rockType"));
        let type_ = match self.type_name.as_str() {
            "standard" => PropType::Standard { colored, rock_type },
            "variedstandard" => PropType::VariedStandard { colored, rock_type },
            "soft" => PropType::Soft {
                info: SoftInfo::from_attrs(&mut self.attrs)?,
            },
            "coloredsoft" => PropType::ColoredSoft {
                info: SoftInfo::from_attrs(&mut self.attrs)?,
            },
            "variedsoft" => PropType::VariedSoft {
                info: SoftInfo::from_attrs(&mut self.attrs)?,
            },
            "softeffect" => PropType::SoftEffect {
                info: SoftInfo::from_attrs(&mut self.attrs)?,
            },
            "simpledecal" => PropType::SimpleDecal,
            "varieddecal" => PropType::VariedDecal,
            "antimatter" => PropType::Antimatter {
                info: SoftInfo::from_attrs(&mut self.attrs)?,
            },
            "rope" | "customrope" => {
                let init = RopeInit::from_attrs(&mut self.attrs)?;
                let kind = if self.type_name == "customrope" {
                    RopeKind::Custom(CustomRopeInfo::from_attrs(&mut self.attrs, colored)?)
                } else {
                    RopeKind::Normal
                };
                PropType::Rope { init, kind }
            }
            "long" | "customlong" => {
                let kind = if self.type_name == "customlong" {
                    let segment = CustomSegmentInfo::from_attrs(&mut self.attrs, colored)?;
                    let segment_length = self
                        .attrs
                        .take("segmentLength")
                        .context("custom long requires `#segmentLength`")?
                        .try_into()
                        .context("custom long `#segmentLength` must be a number")?;
                    LongKind::Custom(CustomLongInfo {
                        segment,
                        segment_length,
                    })
                } else {
                    LongKind::Normal
                };
                PropType::Long { kind }
            }
            "feztree" => PropType::FezTree,
            "mosaicplant" => PropType::MosaicPlant,
            _ => return Err(anyhow!(format!("invalid prop type `{}`", self.type_name))),
        };
        if let PropType::Soft { info }
        | PropType::ColoredSoft { info }
        | PropType::VariedSoft { info }
        | PropType::SoftEffect { info }
        | PropType::Antimatter { info } = &type_
        {
            if info.self_shade {
                self.prop_flags |= PropFlags::PROCEDURALLY_SHADED;
            }
            if info.colorize {
                self.prop_flags |= PropFlags::COLORIZE;
            }
        }
        self.type_ = Some(type_);
        Ok(())
    }

    fn resolve_geometry(&mut self) -> Result<()> {
        let type_ = self.type_.as_ref().context("prop type was not resolved")?;

        // The depth of / rope / long is taken directly from `#depth`, has only one layer, and is ignored.
        // `#vars` / `#random`。
        if type_.is_rope() || type_.is_long() {
            self.depth = self
                .attrs
                .take("depth")
                .context("missing `#depth`")?
                .try_into()
                .context("#depth property should be an unsigned integer")?;
            self.layer_depths = vec![0];
            self.variation_count = 1;
            self.pixel_size = None;
            self.random_variation = false;
            return Ok(());
        }

        let parsed_size = {
            if let Some(node) = self.attrs.take("pxlSize") {
                Some(UVec2::try_from(node).context("pxlSize should be a non-negative int point")?)
            } else if let Some(node) = self.attrs.take("sz") {
                Some(
                    UVec2::try_from(node)
                        .context("sz should be a non-negative int point")?
                        .checked_mul(20)
                        .context("sz overflow")?,
                )
            } else {
                None
            }
        };
        if let Some(int_vec) = parsed_size {
            self.pixel_size = Some(
                PixelSize::from_uvec2(int_vec).context("pixelSize must be greater than zero")?,
            );
        };

        if let Some(node) = self.attrs.take("repeatL") {
            let items: Vec<LingoNode> = node.try_into()?;
            if items.is_empty() {
                return Err(anyhow!("`#repeatL` must contain at least one layer depth"));
            }

            let mut depths = Vec::with_capacity(items.len());
            let mut accumulated = 0usize;
            for item in items {
                let increment = item.try_into()?;
                depths.push(accumulated);
                accumulated = accumulated
                    .checked_add(increment)
                    .context("`#repeatL` cumulative depth overflowed usize")?;
            }
            self.depth = accumulated;
            self.layer_depths = depths;
        } else if let Some(node) = self.attrs.take("depth") {
            self.depth = node.try_into()?;
            self.layer_depths = vec![0];
        } else {
            self.depth = 0;
            self.layer_depths = vec![0];
        }

        if let Some(node) = self.attrs.take("vars") {
            // C# `AsInt` keeps 0; variation selection is handled on the Prop side.
            self.variation_count = node.try_into()?;
        }

        if let Some(node) = self.attrs.take("random") {
            self.random_variation = node.try_into()?;
        }

        Ok(())
    }

    fn resolve_flags(&mut self) -> Result<()> {
        let type_ = self.type_.as_ref().context("prop type was not resolved")?;

        if let Some(node) = self.attrs.take("colorTreatment") {
            let treatment = String::try_from(node)?;
            match treatment.as_str() {
                "bevel" => {
                    let width = match self.attrs.take("bevel") {
                        Some(node) => Some(node.try_into()?),
                        None => None,
                    };
                    self.color_treatment = PropColorTreatment::Bevel { width };
                    self.prop_flags |= PropFlags::PROCEDURALLY_SHADED;
                }
                "standard" => self.color_treatment = PropColorTreatment::Standard,
                other => warn!("unknown `#colorTreatment` value `{other}`; treated as unspecified"),
            }
        }

        if type_.is_procedurally_shaded_type() {
            self.prop_flags |= PropFlags::PROCEDURALLY_SHADED;
        }

        if self
            .tags
            .iter()
            .any(|tag| tag == "customColor" || tag == "customColorRainBow")
        {
            self.prop_flags |= PropFlags::CUSTOM_COLOR_AVAILABLE;
        }
        if self.random_variation {
            self.prop_flags |= PropFlags::RANDOM_VARIATION;
        }
        if self.tags.iter().any(|tag| tag == "randomFlipX") {
            self.prop_flags |= PropFlags::RANDOM_FLIP_X;
        }
        if self.tags.iter().any(|tag| tag == "randomFlipY") {
            self.prop_flags |= PropFlags::RANDOM_FLIP_Y;
        }
        if self.tags.iter().any(|tag| tag == "randomRotat") {
            self.prop_flags |= PropFlags::RANDOM_ROTATION;
        }
        if self.tags.iter().any(|tag| tag == "wire") {
            self.prop_flags |= PropFlags::CAN_SET_THICKNESS;
        }
        if self.tags.iter().any(|tag| tag == "colorize") {
            self.prop_flags |= PropFlags::COLORIZE;
        }
        if self.tags.iter().any(|tag| tag == "effectColorA") {
            self.prop_flags |= PropFlags::EFFECT_COLOR_A;
        }
        if self.tags.iter().any(|tag| tag == "effectColorB") {
            self.prop_flags |= PropFlags::EFFECT_COLOR_B;
        }
        if self.tags.iter().any(|tag| tag == "INTERNAL") {
            self.prop_flags |= PropFlags::INTERNAL;
        }
        if self.tags.iter().any(|tag| tag == "notTrashProp") {
            self.prop_flags |= PropFlags::NOT_TRASH_PROP;
        }
        if self.tags.iter().any(|tag| tag == "notMegaTrashProp") {
            self.prop_flags |= PropFlags::NOT_MEGA_TRASH_PROP;
        }

        if type_.supports_custom_depth() {
            self.prop_flags |= PropFlags::CUSTOM_DEPTH_AVAILABLE;
        }

        Ok(())
    }

    // the main method in PropInitBuider
    fn build(mut self) -> Result<PropInit> {
        self.resolve_type()?;
        self.resolve_geometry()?;
        self.resolve_flags()?;

        let PropInitBuilder {
            name,
            notes,
            type_,
            prop_flags,
            color_treatment,
            depth,
            layer_depths,
            variation_count,
            pixel_size,
            tags,
            ..
        } = self;

        let type_ = type_.context("prop type was not resolved")?;

        Ok(PropInit {
            name,
            category_index: 0,
            type_,
            prop_flags,
            color_treatment,
            depth,
            layer_depths: layer_depths.into_boxed_slice(),
            variation_count,
            notes: notes.into_boxed_slice(),
            tags: tags.into_boxed_slice(),
            pixel_size,
        })
    }
}

/// Corresponds to the C# `PropInit(PropCategory, Lingo.PropertyList)` constructor
/// (`PropDatabase.cs` lines 129–340).
fn parse_prop_init(attr: LingoNode) -> Result<PropInit> {
    PropInitBuilder::new(attr)?.build()
}
/// Corresponds to the C# `PropInit(PropCategory category, Tile srcTile)`
/// (`PropDatabase.cs` lines 342–366).
fn transform_tile_to_prop(src_tile: &Tile) -> Result<PropInit> {
    if !src_tile.can_be_prop {
        bail!("Attempt to create a prop from a tile marked notProp");
    }

    let varied = src_tile.variation_count > 1;
    let has_tag = |tag: &str| src_tile.tags.iter().any(|value| value == tag);
    let mut prop_flags = PropFlags::TILE;
    if varied {
        prop_flags |= PropFlags::RANDOM_VARIATION;
    }
    if has_tag("randomRotat") {
        prop_flags |= PropFlags::RANDOM_ROTATION;
    }
    if has_tag("randomFlipX") {
        prop_flags |= PropFlags::RANDOM_FLIP_X;
    }
    if has_tag("randomFlipY") {
        prop_flags |= PropFlags::RANDOM_FLIP_Y;
    }
    if has_tag("effectColorA") {
        prop_flags |= PropFlags::EFFECT_COLOR_A;
    }
    if has_tag("effectColorB") {
        prop_flags |= PropFlags::EFFECT_COLOR_B;
    }
    if has_tag("INTERNAL") {
        prop_flags |= PropFlags::INTERNAL;
    }
    if has_tag("notTrashProp") {
        prop_flags |= PropFlags::NOT_TRASH_PROP;
    }
    if has_tag("notMegaTrashProp") {
        prop_flags |= PropFlags::NOT_MEGA_TRASH_PROP;
    }
    let colored = has_tag("colored");
    let rock_type = has_tag("rockType");

    let pixel_size = PixelSize::new(
        (src_tile.width + src_tile.bf_tiles * 2) * 20,
        (src_tile.height + src_tile.bf_tiles * 2) * 20,
    )?;

    Ok(PropInit {
        name: src_tile.name.clone(),
        category_index: 0,
        type_: if varied {
            PropType::VariedStandard { colored, rock_type }
        } else {
            PropType::Standard { colored, rock_type }
        },
        prop_flags,
        color_treatment: PropColorTreatment::Standard,
        depth: src_tile.depth,
        layer_depths: src_tile.layer_depths.clone(),
        variation_count: src_tile.variation_count,
        notes: Vec::new().into_boxed_slice(),
        tags: src_tile.tags.clone(),
        pixel_size: Some(pixel_size),
    })
}
/// this struct is used to index the tiles in the PropDatabase.categories/tile.categories to avoid self reference
#[derive(Clone, Copy)]

struct PropIndex {
    category: usize,
    prop: usize,
}
#[derive(Default)]
pub(crate) struct PropDatabase {
    categories: Vec<PropCategory>,
    tile_categories: Vec<PropIndex>,
    prop_colors: Vec<PropColor>,
    all_props: HashMap<String, PropIndex>,
}
impl PropDatabase {
    pub fn new() -> Self {
        Self {
            categories: Vec::new(),
            tile_categories: Vec::new(),
            prop_colors: Vec::new(),
            all_props: HashMap::new(),
        }
    }

    pub fn categories(&self) -> &[PropCategory] {
        &self.categories
    }

    /// Iterates the tile-as-prop entries in load order, resolving each stored index to
    /// its prop; `PropIndex` itself stays private.
    pub fn tile_categories(&self) -> impl ExactSizeIterator<Item = &PropInit> + '_ {
        self.tile_categories
            .iter()
            .map(|index| &self.categories[index.category].props[index.prop])
    }

    pub fn prop_colors(&self) -> &[PropColor] {
        &self.prop_colors
    }

    /// C# `gTrashPropOptions`: small Standard props used by
    /// `drawLargeTrashTypeTile`.  A prop narrower than 3 tiles is present
    /// twice, matching C#'s duplicate weighting.
    pub fn trash_prop_options(&'static self, not_trash_prop_fix: bool) -> Vec<&'static PropInit> {
        let mut options = Vec::new();
        for category in &self.categories {
            for prop in &category.props {
                if !is_standard_type(prop) {
                    continue;
                }
                let Some((width, height)) = prop_size_tiles(prop) else {
                    continue;
                };
                if width < 5
                    && height < 5
                    && !prop.prop_flags.contains(PropFlags::INTERNAL)
                    && (!not_trash_prop_fix || !prop.prop_flags.contains(PropFlags::NOT_TRASH_PROP))
                {
                    options.push(prop);
                    if width < 3 || height < 3 {
                        options.push(prop);
                    }
                }
            }
        }
        options
    }

    /// C# `gMegaTrash`: larger Standard props eligible for mega-trash
    /// generation.  Colored and effect-color props are intentionally excluded.
    pub fn mega_trash_props(&'static self) -> Vec<&'static PropInit> {
        let mut options = Vec::new();
        for category in &self.categories {
            for prop in &category.props {
                if !is_standard_type(prop) {
                    continue;
                }
                let Some((width, height)) = prop_size_tiles(prop) else {
                    continue;
                };
                if (4..=20).contains(&width)
                    && (4..=20).contains(&height)
                    && !prop.prop_flags.contains(PropFlags::EFFECT_COLOR_A)
                    && !prop.prop_flags.contains(PropFlags::EFFECT_COLOR_B)
                    && !prop.prop_flags.contains(PropFlags::NOT_MEGA_TRASH_PROP)
                    && !is_colored_standard(prop)
                {
                    options.push(prop);
                }
            }
        }
        options
    }

    pub fn try_get_prop_from_name(&self, name: &str) -> Option<&PropInit> {
        let index = self.all_props.get(name)?;
        self.categories.get(index.category)?.props.get(index.prop)
    }

    fn add_category(
        &mut self,
        name: impl Into<String>,
        color: ColorRGB,
        is_tile_category: bool,
    ) -> usize {
        let index = self.categories.len();
        self.categories
            .push(PropCategory::new(index, name, color, is_tile_category));
        index
    }

    fn push_prop(&mut self, category: usize, mut prop: PropInit) {
        prop.category_index = category;
        let is_tile = self.categories[category].is_tile_category;
        let index = PropIndex {
            category,
            prop: self.categories[category].props.len(),
        };
        let name = prop.name.clone();

        self.categories[category].props.push(prop);
        self.all_props.insert(name, index);
        if is_tile {
            self.tile_categories.push(index);
        }
    }

    /// Debug-only invariant checks. Categories are created lazily (see `init_props` and
    /// `init_extra_props`) and tile pages are filled immediately, so an empty category can
    /// never exist and no index can ever shift. This only verifies that assumption.
    fn validate(&self) {
        for (index, category) in self.categories.iter().enumerate() {
            debug_assert_eq!(category.index, index);
            debug_assert!(
                !category.props.is_empty(),
                "category `{}` was created without any prop",
                category.name
            );
            for prop in &category.props {
                debug_assert_eq!(prop.category_index, index);
            }
        }
    }
    fn init_props(mut self) -> Result<PropDatabase> {
        let init_file_path = get_data_path().join("Props").join("Init.txt");
        let reader = BufReader::new(File::open(&init_file_path)?);

        // A `- Header` line only records a pending category; the category itself is
        // materialized when its first prop is pushed ("lazy creation"). This makes an
        // empty category impossible: consecutive headers, a header at EOF, or a group
        // whose props all fail to parse leave nothing behind — the same final state C#
        // reaches by creating the category eagerly and purging it at the end.
        let mut pending_header: Option<(String, ColorRGB)> = None;
        let mut current_category: Option<usize> = None;

        for (idx, line) in reader.lines().enumerate() {
            let line = line?;
            if line.trim().is_empty() {
                continue;
            }
            // read header
            if let Some(header_text) = line.strip_prefix('-') {
                let (name, color) = match parse_lingo(header_text).and_then(parse_name_color_pair) {
                    Ok(header) => header,
                    Err(err) => {
                        warn!(
                            "Malformed category header at line {}: {err} (ignored)",
                            idx + 1
                        );
                        continue;
                    }
                };

                // The previous group never received a prop. C# would have created and
                // then purged it, so report the same warning and drop it here instead.
                if let Some((previous_name, _)) = pending_header.take() {
                    warn!("{} was empty", previous_name);
                }
                pending_header = Some((name, color));
                current_category = None;
            } else {
                match parse_lingo(&line).and_then(parse_prop_init) {
                    Ok(prop_init) => {
                        // Lazy creation: the first prop of a group creates the category,
                        // so a category without props never exists at any point in time.
                        let category = match current_category {
                            Some(category) => category,
                            None => {
                                let (name, color) = pending_header
                                    .take()
                                    .context("prop appears before any category header")?;
                                let category = self.add_category(name, color, false);
                                current_category = Some(category);
                                category
                            }
                        };
                        self.push_prop(category, prop_init);
                    }
                    Err(err) => {
                        warn!("Could not add prop at line {}: {err:#} (ignored)", idx + 1);
                    }
                }
            }
        }

        // A trailing header with no props is dropped as well.
        if let Some((name, _)) = pending_header.take() {
            warn!("{} was empty", name);
        }

        info!("Reading tiles as props...");

        let tiles: Vec<&Tile> = crate::database::TILE_DATABASE
            .categories()
            .iter()
            .flat_map(|category| category.tiles().iter())
            .filter(|tile| tile.can_be_prop)
            .collect();

        for (page_no, page_tiles) in tiles.chunks(21).enumerate() {
            // `chunks` never yields an empty slice, so every page created here receives
            // at least one prop immediately and can never be empty.
            let page = self.add_category(
                format!("Tiles as props {}", page_no + 1),
                ColorRGB::new(255, 0, 0),
                true,
            );
            for tile in page_tiles.iter().copied() {
                self.push_prop(page, transform_tile_to_prop(tile)?);
            }
        }

        Ok(self)
    }

    /// `InitExtraProps` (`PropDatabase.cs` L815-845).
    fn init_extra_props(mut self) -> Result<PropDatabase> {
        info!("Initializing rope-type props...");

        // Same lazy category creation as `init_props`: a group is materialized only when
        // its first prop is pushed, so an empty group can never exist.
        let mut pending_header: Option<(String, ColorRGB)> = None;
        let mut current_group: Option<usize> = None;

        for line in EXTRA_PROPS_INIT.lines() {
            if line.trim().is_empty() {
                continue;
            }
            if let Some(header_text) = line.trim().strip_prefix('-') {
                let (name, color) = parse_name_color_pair(parse_lingo(header_text)?)?;

                // The previous group never received a prop; drop it with the same
                // warning C# would emit when purging the empty category.
                if let Some((previous_name, _)) = pending_header.take() {
                    warn!("{} was empty", previous_name);
                }
                pending_header = Some((name, color));
                current_group = None;
            } else {
                // Lazy creation: the first prop of the group creates the category.
                let group_index = match current_group {
                    Some(group_index) => group_index,
                    None => {
                        let (name, color) = pending_header
                            .take()
                            .context("extra prop appears before any group header")?;
                        let group_index = self.add_category(name, color, false);
                        current_group = Some(group_index);
                        group_index
                    }
                };
                let rope_attr = parse_lingo(line.trim())?;
                let prop_init = parse_prop_init(rope_attr)?;
                self.push_prop(group_index, prop_init);
            }
        }

        // A trailing header with no props is dropped as well.
        if let Some((name, _)) = pending_header.take() {
            warn!("{} was empty", name);
        }

        info!("Done initializing rope and long props");
        Ok(self)
    }

    /// `InitCustomColors`(`PropDatabase.cs` L847–867)
    fn init_custom_colors(mut self) -> Result<PropDatabase> {
        info!("Initializing custom prop colors...");
        let init_path = get_data_path().join("Props").join("propColors.txt");
        let reader = BufReader::new(
            File::open(&init_path)
                .with_context(|| format!("failed to open {}", init_path.display()))?,
        );

        for (idx, line) in reader.lines().enumerate() {
            let line = line?;
            if line.trim().is_empty() {
                continue;
            }
            let prop_color = parse_prop_color(line.trim())
                .with_context(|| format!("malformed `propColors.txt` at line {}", idx + 1))?;
            self.prop_colors.push(prop_color);
        }
        info!("Done initializing custom prop colors");
        Ok(self)
    }
    pub fn init_props_db() -> Result<PropDatabase> {
        let database = Self::new()
            .init_props()?
            .init_extra_props()?
            .init_custom_colors()?;
        database.validate();
        Ok(database)
    }
}

/// One line of `propColors.txt`: `["name", color(r, g, b)]`.
fn parse_prop_color(line: &str) -> Result<PropColor> {
    let (name, color) = parse_name_color_pair(parse_lingo(line)?)?;
    Ok(PropColor { name, color })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> PropInit {
        let node = parse_lingo(text).expect("lingo should parse");
        parse_prop_init(node).expect("prop init should parse")
    }

    #[test]
    fn parses_standard_prop() {
        let prop = parse(
            r#"[#nm:"Test", #tp:"standard", #pxlSize:point(40, 60), #depth:3, #vars:2,
                #random:1, #tags:["customColor", "randomFlipX", "colored", "rockType", "effectColorA", "effectColorB"], #notes:["hello"]]"#,
        );

        assert_eq!(prop.name, "Test");
        let PropType::Standard { colored, rock_type } = prop.type_ else {
            panic!("expected Standard");
        };
        assert!(colored);
        assert!(rock_type);
        assert_eq!(prop.depth, 3);
        assert_eq!(&*prop.layer_depths, &[0]);
        assert_eq!(prop.variation_count, 2);
        assert_eq!(
            prop.pixel_size,
            Some(PixelSize {
                width: 40,
                height: 60
            })
        );
        assert_eq!(&*prop.notes, &["hello".to_owned()]);
        assert!(prop.prop_flags.contains(PropFlags::CUSTOM_COLOR_AVAILABLE));
        assert!(prop.prop_flags.contains(PropFlags::RANDOM_VARIATION));
        assert!(prop.prop_flags.contains(PropFlags::RANDOM_FLIP_X));
        assert!(prop.prop_flags.contains(PropFlags::EFFECT_COLOR_A));
        assert!(prop.prop_flags.contains(PropFlags::EFFECT_COLOR_B));
        assert!(!prop.prop_flags.contains(PropFlags::PROCEDURALLY_SHADED));
    }

    #[test]
    fn parses_sz_and_repeat_layers() {
        let prop =
            parse(r#"[#nm:"Layered", #tp:"standard", #sz:point(2, 3), #repeatL:[2, 3], #tags:[]]"#);

        assert_eq!(prop.depth, 5);
        assert_eq!(&*prop.layer_depths, &[0, 2]);
        assert_eq!(prop.layer_count(), 2);
        assert_eq!(
            prop.pixel_size,
            Some(PixelSize {
                width: 40,
                height: 60
            })
        );
        assert!(!prop.prop_flags.contains(PropFlags::CUSTOM_DEPTH_AVAILABLE));
    }

    #[test]
    fn parses_soft_prop_and_bevel_treatment() {
        let prop = parse(
            r#"[#nm:"Soft", #tp:"variedsoft", #depth:1, #tags:[], #selfShade:1,
                #contourExp:2.5, #highLightBorder:0.7, #shadowBorder:0.3,
                #round:1, #depthAffectHilites:0.2, #smoothShading:4,
                #colorTreatment:"bevel", #bevel:3, #colorize:1, #vars:4]"#,
        );

        assert_eq!(
            prop.color_treatment,
            PropColorTreatment::Bevel { width: Some(3) }
        );
        assert!(prop.prop_flags.contains(PropFlags::PROCEDURALLY_SHADED));
        assert!(prop.prop_flags.contains(PropFlags::COLORIZE));
        assert!(prop.prop_flags.contains(PropFlags::CUSTOM_DEPTH_AVAILABLE));
        assert_eq!(prop.variation_count, 4);

        match prop.type_ {
            PropType::VariedSoft { info } => {
                assert_eq!(info.contour_exponent, 2.5);
                assert_eq!(info.highlight_border, 0.7);
                assert_eq!(info.shadow_border, 0.3);
                assert!(info.round);
                assert!(info.self_shade);
                assert_eq!(info.depth_affect_highlights, 0.2);
                assert_eq!(info.smooth_shading, 4);
                assert!(info.colorize);
            }
            other => panic!("expected VariedSoft, got {other:?}"),
        }
    }

    #[test]
    fn parses_soft_effect_and_colored_soft() {
        let colored = parse(
            r#"[#nm:"Colored", #tp:"coloredSoft", #pxlSize:point(20, 30), #depth:2,
                #tags:[], #selfShade:1, #colorize:1]"#,
        );
        assert!(matches!(colored.type_, PropType::ColoredSoft { .. }));
        assert!(colored.prop_flags.contains(PropFlags::PROCEDURALLY_SHADED));
        assert!(colored.prop_flags.contains(PropFlags::COLORIZE));
        assert!(
            colored
                .prop_flags
                .contains(PropFlags::CUSTOM_DEPTH_AVAILABLE)
        );

        let effect = parse(
            r#"[#nm:"Soft Effect", #tp:"softEffect", #pxlSize:point(20, 30),
                #tags:[], #selfShade:1]"#,
        );
        assert!(matches!(effect.type_, PropType::SoftEffect { .. }));
        assert!(effect.prop_flags.contains(PropFlags::PROCEDURALLY_SHADED));
        assert!(
            effect
                .prop_flags
                .contains(PropFlags::CUSTOM_DEPTH_AVAILABLE)
        );
    }

    #[test]
    fn parses_long_and_custom_long() {
        let normal = parse(r#"[#nm:"Long", #tp:"long", #depth:4, #tags:[]]"#);
        assert!(matches!(
            normal.type_,
            PropType::Long {
                kind: LongKind::Normal
            }
        ));
        assert!(normal.prop_flags.contains(PropFlags::PROCEDURALLY_SHADED));

        let custom = parse(
            r#"[#nm:"Custom Long", #tp:"customLong", #depth:0,
                #pxlSize:point(20, 40), #repeatL:[1, 2], #vars:3, #random:1,
                #segmentLength:10, #tags:["colored"], #notes:[]]"#,
        );
        assert!(custom.tags.iter().any(|tag| tag == "colored"));
        let PropType::Long {
            kind: LongKind::Custom(info),
        } = custom.type_
        else {
            panic!("expected custom Long");
        };
        assert_eq!(info.segment_length, 10.0);
        assert_eq!(info.segment.pixel_size.width, 20);
        assert_eq!(info.segment.pixel_size.height, 40);
        assert_eq!(&*info.segment.repeat_l, &[1, 2]);
        assert_eq!(info.segment.variation_count, 3);
        assert!(info.segment.random_variation);
        assert!(info.segment.colored);
    }

    #[test]
    fn parses_antimatter_with_partial_soft_info() {
        let prop = parse(
            r#"[#nm:"Daemon Eyes", #tp:"antimatter", #depth:10, #contourExp:1.5,
                #tags:[], #notes:[]]"#,
        );

        let PropType::Antimatter { info } = prop.type_ else {
            panic!("expected Antimatter");
        };
        assert_eq!(info.contour_exponent, 1.5);
        assert_eq!(info.highlight_border, 0.0);
        assert_eq!(info.shadow_border, 0.0);
        assert!(!info.round);
        assert!(!info.self_shade);
        assert_eq!(info.depth_affect_highlights, 0.0);
        assert_eq!(info.smooth_shading, 0);
        assert!(!info.colorize);
        assert!(prop.prop_flags.contains(PropFlags::PROCEDURALLY_SHADED));
    }

    #[test]
    fn parses_rope_prop() {
        let prop = parse(
            r#"[#nm:"Wire", #tp:"rope", #depth:0, #tags:["wire"], #notes:[],
                #segmentLength:3, #collisionDepth:0, #segRad:1, #grav:0.5,
                #friction:0.5, #airFric:0.9, #stiff:1, #previewColor:color(255, 0, 0),
                #previewEvery:4, #edgeDirection:0, #rigid:0, #selfPush:0, #sourcePush:0]"#,
        );

        assert_eq!(prop.depth, 0);
        assert_eq!(&*prop.layer_depths, &[0]);
        assert_eq!(prop.variation_count, 1);
        assert!(prop.prop_flags.contains(PropFlags::PROCEDURALLY_SHADED));
        assert!(prop.prop_flags.contains(PropFlags::CAN_SET_THICKNESS));
        assert!(!prop.prop_flags.contains(PropFlags::CUSTOM_DEPTH_AVAILABLE));

        let PropType::Rope { init, kind } = prop.type_ else {
            panic!("expected Rope");
        };
        assert!(matches!(kind, RopeKind::Normal));
        assert_eq!(init.collision_depth, 0);
        assert_eq!(init.preview_interval, 4);
        assert_eq!(init.preview_color, ColorRGB::new(255, 0, 0));
        assert_eq!(init.physical_properties.segment_length, 3.0);
        assert!(init.physical_properties.stiff);
    }

    #[test]
    fn parses_custom_rope_params() {
        let prop = parse(
            r#"[#nm:"My Rope", #tp:"customRope", #depth:4, #tags:["colored"], #notes:[],
                #segmentLength:8, #collisionDepth:1, #segRad:2, #grav:0.5,
                #friction:0.8, #airFric:0.9, #stiff:1, #previewColor:color(0, 0, 255),
                #previewEvery:2, #edgeDirection:0, #rigid:0.2, #selfPush:0, #sourcePush:0,
                #pxlSize:point(20, 60), #repeatL:[1, 2], #vars:3, #random:1]"#,
        );

        assert_eq!(prop.depth, 4);
        assert_eq!(prop.variation_count, 1);

        let PropType::Rope { kind, .. } = prop.type_ else {
            panic!("expected Rope");
        };
        let RopeKind::Custom(custom) = kind else {
            panic!("expected custom Rope");
        };
        assert_eq!(
            custom.pixel_size,
            PixelSize {
                width: 20,
                height: 60
            }
        );
        assert_eq!(&*custom.repeat_l, &[1, 2]);
        assert_eq!(custom.variation_count, 3);
        assert!(custom.random_variation);
        assert!(custom.colored);
    }

    #[test]
    fn zero_variation_count_is_kept() {
        // `Hanging Cloth` in `Init.txt` has `#vars:0`.
        let node =
            parse_lingo(r#"[#nm:"Bad", #tp:"standard", #vars:0, #tags:[]]"#).expect("lingo parses");
        let prop = parse_prop_init(node).expect("`#vars:0` should be tolerated");
        assert_eq!(prop.variation_count, 0);
    }

    #[test]
    fn parses_prop_color_line() {
        let prop_color =
            parse_prop_color(r#"["Dark Red", color(94, 42, 36)]"#).expect("color line parses");
        assert_eq!(prop_color.name, "Dark Red");
        assert_eq!(prop_color.color, ColorRGB::new(94, 42, 36));

        assert!(parse_prop_color(r#"[]"#).is_err());
        assert!(parse_prop_color(r#"["OnlyName"]"#).is_err());
    }

    #[test]
    fn extra_props_init_parses() {
        let mut groups = 0;
        for (idx, line) in EXTRA_PROPS_INIT.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() {
                continue;
            }

            let parsed = parse_lingo(line.strip_prefix('-').unwrap_or(line))
                .unwrap_or_else(|err| panic!("line {}: {err}", idx + 1));

            if line.starts_with('-') {
                parse_name_color_pair(parsed).expect("extra prop header");
                groups += 1;
            } else {
                parse_prop_init(parsed).unwrap_or_else(|err| panic!("line {}: {err:#}", idx + 1));
            }
        }
        assert!(
            groups > 0,
            "EXTRA_PROPS_INIT should contain category headers"
        );
    }

    fn trash_test_db(props: &[&str]) -> &'static PropDatabase {
        let mut db = PropDatabase::new();
        let category = db.add_category("Trash Test", ColorRGB::new(255, 255, 255), false);
        for text in props {
            db.push_prop(category, parse(text));
        }
        Box::leak(Box::new(db))
    }

    #[test]
    fn trash_pool_matches_csharp_selection() {
        let db = trash_test_db(&[
            r#"[#nm:"Small", #tp:"standard", #sz:point(2, 2), #tags:[]]"#,
            r#"[#nm:"Wide", #tp:"standard", #sz:point(4, 4), #tags:[]]"#,
            r#"[#nm:"Varied", #tp:"variedStandard", #sz:point(2, 2), #tags:[]]"#,
            r#"[#nm:"TooWide", #tp:"standard", #sz:point(5, 4), #tags:[]]"#,
            r#"[#nm:"Internal", #tp:"standard", #sz:point(2, 2), #tags:["INTERNAL"]]"#,
            r#"[#nm:"NoTrash", #tp:"standard", #sz:point(2, 2), #tags:["notTrashProp"]]"#,
        ]);
        // Small is duplicated; Wide is once; the rest are rejected.
        assert_eq!(db.trash_prop_options(true).len(), 3);
        // With `notTrashProp fix` disabled, the tagged small prop is also
        // accepted and duplicated.
        assert_eq!(db.trash_prop_options(false).len(), 5);
    }

    #[test]
    fn mega_trash_pool_matches_csharp_selection() {
        let db = trash_test_db(&[
            r#"[#nm:"Big", #tp:"standard", #sz:point(4, 4), #tags:[]]"#,
            r#"[#nm:"BigColored", #tp:"standard", #sz:point(4, 4), #tags:["colored"]]"#,
            r#"[#nm:"BigEffect", #tp:"standard", #sz:point(4, 4), #tags:["effectColorA"]]"#,
            r#"[#nm:"BigNoMega", #tp:"standard", #sz:point(4, 4), #tags:["notMegaTrashProp"]]"#,
            r#"[#nm:"Small", #tp:"standard", #sz:point(2, 2), #tags:[]]"#,
            r#"[#nm:"TooBig", #tp:"standard", #sz:point(21, 4), #tags:[]]"#,
            r#"[#nm:"Varied", #tp:"variedStandard", #sz:point(4, 4), #tags:[]]"#,
        ]);
        assert_eq!(db.mega_trash_props().len(), 1);
    }
}
