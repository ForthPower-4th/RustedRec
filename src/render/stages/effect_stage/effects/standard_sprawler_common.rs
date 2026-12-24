//! Shared 3D sprawler helpers (populated while porting the sprawler family).

use anyhow::{anyhow, Result};

use crate::database::effects_database::{EffectLayerMode, PlantColor};
use crate::geometry::{
    grid_pos, lingo_integer, look_at_point, move_to_point, rotate_to_quad, rotate_to_quad_fix,
    tile_center, IVec2, LRect, Vec2,
};
use crate::image_util::{ColorRGB, ImageRGB};
use crate::level::Effect;
use crate::render::rng::Rng;
use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::effect_stage::effect_parameter_enum::EffectParams;
use crate::render::stages::effect_stage::tiles::for_each_effect_tile;
use crate::render::stages::structs::LayerFrames;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SprawlerKind {
    Sprawlbush,
    FeatherFern,
    FungusTree,
    HeadLamp,
    Sprawlroots,
    FungusRoots,
    CeilingLamp,
}

impl SprawlerKind {
    fn inverse(self) -> bool {
        matches!(
            self,
            Self::Sprawlroots | Self::FungusRoots | Self::CeilingLamp
        )
    }

    fn head_lamp_like(self) -> bool {
        matches!(self, Self::HeadLamp | Self::CeilingLamp)
    }

    fn fungus_like(self) -> bool {
        matches!(self, Self::FungusTree | Self::FungusRoots)
    }

    fn has_branchpoints(self) -> bool {
        matches!(
            self,
            Self::FungusTree | Self::FungusRoots | Self::HeadLamp | Self::CeilingLamp
        )
    }

    fn is_feather(self) -> bool {
        matches!(self, Self::FeatherFern)
    }
}

#[derive(Clone, Copy)]
struct SprawlerConfig {
    branches: i32,
    life_small: i32,
    life_big: i32,
    small_random: i32,
    big_random: i32,
    start_tired: f32,
    /// The C# effect property list stores this, but the sprawler algorithm
    /// initializes its local `avoidwalls` to 2.0 and never reads the config.
    #[allow(dead_code)]
    avoid_walls: f32,
    general_dir: f32,
    random_dir: f32,
    step: f32,
    thickness: Option<f32>,
}

#[derive(Clone, Copy, PartialEq)]
struct BranchPoint {
    pos: Vec2,
    dir: Vec2,
    thickness: f32,
    layer: f32,
    lifeleft: f32,
    tired: f32,
}

/// C# rectangles keep LingoNumber bounds, including decimals. Those bounds only
/// become integers when an image operation casts them, so the intermediate
/// values are kept here and rounded at the draw call.
#[derive(Clone, Copy)]
struct FloatRect {
    l: f32,
    t: f32,
    r: f32,
    b: f32,
}

impl FloatRect {
    fn from_point(pos: Vec2) -> Self {
        let x = lingo_integer(pos.x) as f32;
        let y = lingo_integer(pos.y) as f32;
        Self {
            l: x,
            t: y,
            r: x,
            b: y,
        }
    }

    fn around(pos: Vec2, l: f32, t: f32, r: f32, b: f32) -> Self {
        Self::from_point(pos).add(Self { l, t, r, b })
    }

    fn add(self, other: Self) -> Self {
        Self {
            l: self.l + other.l,
            t: self.t + other.t,
            r: self.r + other.r,
            b: self.b + other.b,
        }
    }

    fn add_point(self, point: Vec2) -> Self {
        self.add(Self::from_point(point))
    }

    fn to_lrect(self) -> LRect {
        LRect {
            l: lingo_integer(self.l),
            t: lingo_integer(self.t),
            r: lingo_integer(self.r),
            b: lingo_integer(self.b),
        }
    }

    fn rotated(self, deg: f32) -> [Vec2; 4] {
        rotate_to_quad(self.l, self.t, self.r, self.b, deg)
    }

    fn vert_flip_quad(self) -> [Vec2; 4] {
        [
            Vec2::new(self.r, self.t),
            Vec2::new(self.l, self.t),
            Vec2::new(self.l, self.b),
            Vec2::new(self.r, self.b),
        ]
    }
}

#[derive(Clone, Copy)]
enum Shape {
    Rect(FloatRect),
    Quad([Vec2; 4]),
}

fn restrict_value(val: f32, low: f32, high: f32) -> f32 {
    if val < low {
        low
    } else if val > high {
        high
    } else {
        val
    }
}

fn iv_from_vec(v: Vec2) -> IVec2 {
    IVec2::new(v.x as i32, v.y as i32)
}

fn matrix_has_effect(effect: &Effect, x: i32, y: i32) -> bool {
    let width = effect.matrix.get_width() as i32;
    let height = effect.matrix.get_height() as i32;
    if x < 0 || y < 0 || x >= width || y >= height {
        return false;
    }
    effect.matrix.get_value(x as usize, y as usize) > 0.0
}

fn draw_life(cfg: &SprawlerConfig, big: bool, rng: &mut Rng) -> f32 {
    let (base, random) = if big {
        (cfg.life_big, cfg.big_random)
    } else {
        (cfg.life_small, cfg.small_random)
    };
    (base + rng.random(random)) as f32
}

fn setup_config(kind: SprawlerKind, big: bool, rng: &mut Rng) -> SprawlerConfig {
    let big_i = i32::from(big);
    let big_f = big_i as f32;

    match kind {
        SprawlerKind::Sprawlbush | SprawlerKind::Sprawlroots => {
            let branches = 10 + rng.random(10) + 15 * big_i;
            SprawlerConfig {
                branches,
                life_small: 20,
                life_big: 35,
                small_random: 30,
                big_random: 70,
                start_tired: 0.0,
                avoid_walls: 1.0,
                general_dir: 0.6,
                random_dir: 1.2,
                step: 6.0,
                thickness: None,
            }
        }
        SprawlerKind::FeatherFern => {
            let branches = 3 + rng.random(3) + 3 * big_i;
            SprawlerConfig {
                branches,
                life_small: 130,
                life_big: 200,
                small_random: 50,
                big_random: 100,
                start_tired: -77.0 - 77.0 * big_f,
                avoid_walls: 0.6,
                general_dir: 1.2,
                random_dir: 0.6,
                step: 2.0,
                thickness: None,
            }
        }
        SprawlerKind::FungusTree | SprawlerKind::FungusRoots => {
            let branches = 10 + rng.random(10) + 15 * big_i;
            let thickness = Some((6 + rng.random(3)) as f32 * (1.0 + big_f * 0.4));
            SprawlerConfig {
                branches,
                life_small: 30,
                life_big: 60,
                small_random: 15,
                big_random: 30,
                start_tired: 0.0,
                avoid_walls: 0.8,
                general_dir: 0.8,
                random_dir: 1.0,
                step: 3.0,
                thickness,
            }
        }
        SprawlerKind::HeadLamp | SprawlerKind::CeilingLamp => {
            let thickness = Some((10 + rng.random(3)) as f32 * (1.0 + big_f * 0.4));
            SprawlerConfig {
                branches: 1,
                life_small: 80,
                life_big: 160,
                small_random: 5,
                big_random: 20,
                start_tired: 0.0,
                avoid_walls: 0.8,
                general_dir: 3.0,
                random_dir: 10.0,
                step: 3.0,
                thickness,
            }
        }
    }
}

fn paint_layer_shape(
    frames: &mut LayerFrames,
    depth: i32,
    source: &ImageRGB,
    shape: Shape,
    source_rect: LRect,
    color: Option<ColorRGB>,
) {
    match shape {
        Shape::Rect(rect) => {
            frames.paint_layer(depth, source, source_rect, rect.to_lrect(), color);
        }
        Shape::Quad(quad) => {
            frames.paint_layer_quad(depth, source, quad, source_rect, color);
        }
    }
}

fn paint_effect_shape(
    frames: &mut LayerFrames,
    color_layer: usize,
    depth: i32,
    source: &ImageRGB,
    shape: Shape,
    source_rect: LRect,
    zbleed: f32,
    blend: f32,
) {
    if color_layer >= 2 || blend <= 0.0 {
        return;
    }
    let a = color_layer == 0;
    let depth = depth.clamp(0, 29);
    match shape {
        Shape::Rect(rect) => {
            let quad = rect.to_lrect().quad();
            frames.paint_effect_color_quad(a, depth, source, quad, source_rect, zbleed, blend);
        }
        Shape::Quad(quad) => {
            frames.paint_effect_color_quad(a, depth, source, quad, source_rect, zbleed, blend);
        }
    }
}

fn paint_root_effect_shape(
    frames: &mut LayerFrames,
    color_layer: usize,
    depth: i32,
    source: &ImageRGB,
    shape: Shape,
    source_rect: LRect,
    zbleed: f32,
    blend: f32,
) {
    if color_layer >= 2 || blend <= 0.0 {
        return;
    }
    let a = color_layer == 0;
    let depth = depth.clamp(0, 29);
    match shape {
        Shape::Rect(rect) => {
            let quad = rect.to_lrect().quad();
            frames.paint_root_effect_color_quad(a, depth, source, quad, source_rect, zbleed, blend);
        }
        Shape::Quad(quad) => {
            frames.paint_root_effect_color_quad(a, depth, source, quad, source_rect, zbleed, blend);
        }
    }
}

/// C# `quad - rect` for a quad list and a rect: the rect bounds are subtracted
/// pairwise, and a point minus a number removes it from both coordinates.
fn subtract_rect_from_quad(quad: [Vec2; 4], rect: LRect) -> [Vec2; 4] {
    let offsets = [
        rect.l as f32,
        rect.t as f32,
        rect.r as f32,
        rect.b as f32,
    ];
    let mut result = quad;
    for (point, offset) in result.iter_mut().zip(offsets) {
        *point = Vec2::new(point.x - offset, point.y - offset);
    }
    result
}

/// Rebuild the shared `softbrush2` scratch image: C# fills it white, then
/// blends `softBrush1` over it at `blend_percent`.
fn refresh_softbrush(scratch: &mut ImageRGB, brush: &ImageRGB, blend_percent: f32) {
    scratch.data.fill(ColorRGB::WHITE);
    if scratch.width == 0 || scratch.height == 0 || brush.width == 0 || brush.height == 0 {
        return;
    }
    let blend = blend_percent / 100.0;
    let dw = scratch.width as i32;
    let dh = scratch.height as i32;
    let sw = brush.width as i32;
    let sh = brush.height as i32;
    for y in 0..dh {
        let sy = (((y as f32 + 0.5) * sh as f32 / dh as f32).floor() as i32).clamp(0, sh - 1);
        for x in 0..dw {
            let sx = (((x as f32 + 0.5) * sw as f32 / dw as f32).floor() as i32).clamp(0, sw - 1);
            let source = brush.data[sy as usize * sw as usize + sx as usize];
            let dest = scratch.data[y as usize * dw as usize + x as usize];
            let r = (source.r as f32 * blend + dest.r as f32 * (1.0 - blend)) as i32;
            let g = (source.g as f32 * blend + dest.g as f32 * (1.0 - blend)) as i32;
            let b = (source.b as f32 * blend + dest.b as f32 * (1.0 - blend)) as i32;
            scratch.data[y as usize * dw as usize + x as usize] =
                ColorRGB::new(r as u8, g as u8, b as u8);
        }
    }
}

pub(super) fn render_sprawler(
    context: &mut EffectContext<'_>,
    params: EffectParams,
    kind: SprawlerKind,
) -> Result<()> {
    let effect = context.effect;
    let plant_color = effect.plant_color.unwrap_or(PlantColor::Color2);
    let color = plant_color.rgb();
    let gradient_layer = plant_color.gradient_layer();
    let lamp_color = match params {
        EffectParams::LampColor(color) => color,
        _ => PlantColor::Dead,
    };
    let lamp_rgb = lamp_color.rgb();
    let lamp_gradient_layer = lamp_color.gradient_layer();
    let inverse = kind.inverse();
    let head_lamp_like = kind.head_lamp_like();

    let blob = context
        .load_asset("blob")
        .ok_or_else(|| anyhow!("blob asset missing"))?;
    let blob_rect = blob.rect();
    let brush = context
        .load_asset("softBrush1")
        .ok_or_else(|| anyhow!("softBrush1 asset missing"))?;
    let brush_rect = brush.rect();
    let scratch_dims = context
        .load_asset("softBrush2")
        .map(|image| (image.width, image.height))
        .unwrap_or((brush.width, brush.height));
    let mut softbrush2 = ImageRGB::filled(scratch_dims.0, scratch_dims.1, ColorRGB::WHITE);

    let feather_gradient = if kind.is_feather() && gradient_layer < 2 {
        Some(
            context
                .load_asset("featherFernGradient")
                .ok_or_else(|| anyhow!("featherFernGradient asset missing"))?,
        )
    } else {
        None
    };
    let fungus_tops = if kind.fungus_like() {
        Some(
            context
                .load_asset("fungusTreeTops")
                .ok_or_else(|| anyhow!("fungusTreeTops asset missing"))?,
        )
    } else {
        None
    };
    let lamp_r = if head_lamp_like {
        Some(
            context
                .load_asset("HeadLampGrafR")
                .ok_or_else(|| anyhow!("HeadLampGrafR asset missing"))?,
        )
    } else {
        None
    };
    let lamp_l = if head_lamp_like {
        Some(
            context
                .load_asset("HeadLampGrafL")
                .ok_or_else(|| anyhow!("HeadLampGrafL asset missing"))?,
        )
    } else {
        None
    };
    let lamp_fruit = if head_lamp_like {
        Some(
            context
                .load_asset("HeadLampFruitGraf")
                .ok_or_else(|| anyhow!("HeadLampFruitGraf asset missing"))?,
        )
    } else {
        None
    };
    let lamp_gradient = if head_lamp_like && gradient_layer < 2 {
        Some(
            context
                .load_asset("HeadLampGrad")
                .ok_or_else(|| anyhow!("HeadLampGrad asset missing"))?,
        )
    } else {
        None
    };

    // C# `LingoImage.Pxl`: a single black pixel used for fills.
    let pxl = ImageRGB::filled(1, 1, ColorRGB::BLACK);
    let pxl_rect = pxl.rect();

    for_each_effect_tile(context, |context, world_tile, _strength| {
        let view_tile = context.view_tile(world_tile);
        let frames = &mut *context.frames;
        let rng = &mut *context.rng;
        let solid_matrix = context.solid_matrix;
        let effect = context.effect;
        let view_origin = context.view_tile_origin;

        let big = if inverse {
            view_tile.y > 0 && world_tile.y > 0 && matrix_has_effect(effect, world_tile.x, world_tile.y + 1)
        } else {
            view_tile.y > 0 && world_tile.y > 0 && matrix_has_effect(effect, world_tile.x, world_tile.y - 1)
        };

        let layer_mode = effect.layer.unwrap_or(EffectLayerMode::All);
        let (layer, mut min_depth, mut max_depth) = match layer_mode {
            EffectLayerMode::All => (rng.random(3) - 1, 0.0, 29.0),
            EffectLayerMode::First => (0, 0.0, 29.0),
            EffectLayerMode::Second => (1, 6.0, 29.0),
            EffectLayerMode::Third => (2, 6.0, 29.0),
            EffectLayerMode::FirstAndSecond => (rng.random(2) - 1, 0.0, 29.0),
            EffectLayerMode::SecondAndThird => (rng.random(2), 6.0, 29.0),
        };
        let layer = layer as usize;
        let lr = (layer as i32 * 10 + rng.random(9) - 1) as f32;
        if layer == 0 {
            if lr < 5.0 {
                min_depth = 0.0;
                max_depth = 5.0;
            } else {
                min_depth = 6.0;
                max_depth = 29.0;
            }
        }
        let cfg = setup_config(kind, big, rng);
        let big_f = if big { 1.0 } else { 0.0 };

        let starts_on_tile = if inverse {
            !solid_matrix.solid_at(world_tile, layer)
                && solid_matrix.solid_at(world_tile + IVec2::new(0, -1), layer)
        } else {
            !solid_matrix.solid_at(world_tile, layer)
                && solid_matrix.solid_at(world_tile + IVec2::new(0, 1), layer)
        };
        if !starts_on_tile {
            return Ok(());
        }

        let pnt = tile_center(view_tile)
            + Vec2::new(
                -10.0 + rng.random(20) as f32,
                if inverse { -10.0 } else { 10.0 },
            );

        let mut branchpoints: Vec<BranchPoint> = Vec::new();
        if kind.has_branchpoints() {
            let expectedlife = draw_life(&cfg, big, rng);
            branchpoints.push(BranchPoint {
                pos: pnt,
                dir: if inverse {
                    Vec2::new(0.0, 1.0)
                } else {
                    Vec2::new(0.0, -1.0)
                },
                thickness: cfg.thickness.unwrap_or(0.0),
                layer: lr,
                lifeleft: expectedlife,
                tired: cfg.start_tired,
            });
        }

        let mut airroots = 0i32;
        let mut feathercounter = 0.0f32;
        let step_extra = if inverse {
            if kind == SprawlerKind::FungusRoots {
                0.0
            } else {
                1.0
            }
        } else if kind == SprawlerKind::FungusTree {
            0.0
        } else {
            1.0
        };

        for _branch in 1..=cfg.branches {
            let mut pos = pnt;
            let general_deg = if inverse {
                -60.0 + rng.random(120) as f32 + 180.0
            } else {
                -60.0 + rng.random(120) as f32
            };
            let mut generaldir = Vec2::from_clockwise_degrees(general_deg);
            let mut lstaimpnt = generaldir;
            let mut brlr = lr;
            let mut brlrdir = (101 + rng.random(201)) as f32;
            let mut avoidwalls = 2.0f32;
            let mut tiredness = cfg.start_tired;
            let mut expectedlife = draw_life(&cfg, big, rng);
            let mut startlifetime = expectedlife;
            let mut base_thickness = 0.0f32;

            if kind.is_feather() {
                airroots = 25 + 15 * i32::from(big);
            }
            if kind.has_branchpoints() {
                if branchpoints.is_empty() {
                    break;
                }
                let index = (rng.random(branchpoints.len() as i32) - 1) as usize;
                let selected = branchpoints[index];
                let remove_index = branchpoints
                    .iter()
                    .position(|point| *point == selected)
                    .unwrap_or(index);
                let branch = branchpoints.remove(remove_index);
                base_thickness = branch.thickness;
                pos = branch.pos;
                brlr = branch.layer;
                generaldir = branch.dir;
                lstaimpnt = branch.dir;
                tiredness = branch.tired;
                expectedlife = restrict_value(
                    branch.lifeleft - 11.0 + rng.random(21) as f32,
                    5.0,
                    200.0,
                );
                startlifetime = expectedlife;
            }

            let mut step_tmp: i32 = 1;
            while step_tmp as f32 <= expectedlife {
                let mut step = step_tmp as f32;
                let lstpos = pos;

                if kind.is_feather() {
                    tiredness = tiredness + 0.5 + (tiredness * 0.05).abs() - 0.3 * big_f;
                } else if kind.has_branchpoints() {
                    tiredness = -90.0 * (1.0 - (startlifetime - step) / startlifetime);
                }

                let mut aimpnt = generaldir * cfg.general_dir
                    + Vec2::from_clockwise_degrees(rng.random(360) as f32) * cfg.random_dir
                    + Vec2::new(
                        0.0,
                        if inverse {
                            -tiredness * 0.01
                        } else {
                            tiredness * 0.01
                        },
                    );

                let check_layer = lingo_integer(brlr / 10.0 - 0.4999).clamp(0, 2) as usize;
                for dir in [
                    Vec2::new(-1.0, 0.0),
                    Vec2::new(-1.0, -1.0),
                    Vec2::new(0.0, -1.0),
                    Vec2::new(1.0, -1.0),
                    Vec2::new(1.0, 0.0),
                    Vec2::new(1.0, 1.0),
                    Vec2::new(0.0, 1.0),
                    Vec2::new(-1.0, 1.0),
                ] {
                    let cell = grid_pos(lstpos)
                        + iv_from_vec(dir)
                        + view_origin;
                    if solid_matrix.solid_at(cell, check_layer) {
                        aimpnt = aimpnt - dir * avoidwalls;
                        avoidwalls = restrict_value(avoidwalls - 0.06, 0.2, 2.0);
                        step += step_extra;
                    } else {
                        aimpnt = aimpnt + dir * 0.1;
                    }
                }
                avoidwalls = restrict_value(avoidwalls + 0.03, 0.2, 2.0);

                let lstlayer = brlr;
                brlr += brlrdir * 0.01;

                let mut smllst = min_depth;
                let logical_layer = lingo_integer(lstlayer / 10.0 - 0.4999);
                if logical_layer + 1 > 1
                    && solid_matrix.solid_at(
                        grid_pos(pos) + view_origin,
                        (logical_layer - 1).clamp(0, 2) as usize,
                    )
                {
                    let mut wall = (logical_layer * 10) as f32;
                    if wall > 0.0 {
                        wall -= 1.0;
                    }
                    // C# passes `restrict(smllst, wall, 0)` (bounds reversed);
                    // keep the original argument order.
                    smllst = restrict_value(smllst, wall, 0.0);
                }

                let mut bggst = max_depth;
                if logical_layer + 1 < 3
                    && solid_matrix.solid_at(
                        grid_pos(pos) + view_origin,
                        (logical_layer + 1).clamp(0, 2) as usize,
                    )
                {
                    let restricted = restrict_value(lstlayer, 1.0, 29.0);
                    let wall =
                        (lingo_integer(restricted / 10.0 + 0.4999) * 10 - 1) as f32;
                    bggst = restrict_value(bggst, 0.0, wall);
                }

                if brlr < smllst {
                    brlr = smllst;
                    brlrdir = rng.random(41) as f32;
                }
                if brlr > bggst {
                    brlr = bggst;
                    brlrdir = -(rng.random(41) as f32);
                }

                aimpnt = (aimpnt + lstaimpnt + lstaimpnt) / 3.0;
                lstaimpnt = aimpnt;
                pos += move_to_point(Vec2::ZERO, aimpnt, cfg.step);

                let mut pstcolor = false;
                let final_shape;

                match kind {
                    SprawlerKind::Sprawlbush | SprawlerKind::Sprawlroots => {
                        let rect = FloatRect::around(pos, -2.0, -5.0, 2.0, 5.0);
                        final_shape = Shape::Quad(rect.rotated(look_at_point(pos, lstpos)));
                        brlrdir = brlrdir - 11.0 + rng.random(21) as f32;
                        pstcolor = true;
                    }
                    SprawlerKind::FeatherFern => {
                        if airroots > 0 {
                            feathercounter = 20.0;
                            airroots -= 1;
                        }
                        feathercounter = feathercounter
                            + pos.distance(lstpos) * 0.5
                            + (pos.x - lstpos.x).abs()
                            + (lstlayer - brlr).abs();

                        let threshold =
                            8.0 + ((expectedlife - step) / expectedlife) * 12.0;
                        if feathercounter > threshold {
                            feathercounter -= threshold;

                            let frac = (expectedlife - step) / expectedlife;
                            let mut fc = 1.0 - frac;
                            fc = fc * fc;
                            fc = 1.0 - fc;
                            let mut lngth = (fc * std::f32::consts::PI).sin()
                                * ((pos.y - pnt.y).abs() + 120.0)
                                / 3.0;
                            let mut counter = 1;
                            while counter <= airroots {
                                lngth = (lngth * 6.0 + ((pos.y - pnt.y).abs() + 4.0)) / 7.0;
                                counter += 1;
                            }

                            let strand_one = FloatRect::around(pos, 0.0, 0.0, 1.0, lngth);
                            let limit = lingo_integer(lngth) + 1;
                            let first = rng.random(limit);
                            let second = rng.random(first);
                            let third = rng.random(second);
                            let strand_two =
                                FloatRect::around(pos, 1.0, 0.0, 2.0, lngth - third as f32);

                            let depth = lingo_integer(brlr);
                            paint_layer_shape(
                                frames,
                                depth,
                                &pxl,
                                Shape::Rect(strand_one),
                                pxl_rect,
                                Some(color),
                            );
                            paint_layer_shape(
                                frames,
                                depth,
                                &pxl,
                                Shape::Rect(strand_two),
                                pxl_rect,
                                Some(color),
                            );

                            if let Some(gradient) = feather_gradient.as_deref() {
                                let dest =
                                    FloatRect::around(pos, -6.0, 0.0, 6.0, lngth + 2.0);
                                paint_effect_shape(
                                    frames,
                                    gradient_layer,
                                    depth,
                                    gradient,
                                    Shape::Rect(dest),
                                    gradient.rect(),
                                    0.5,
                                    1.0,
                                );
                            }
                            pstcolor = true;
                        }

                        let mut fc = (expectedlife - step) / expectedlife;
                        fc = fc * fc;
                        let ftness =
                            (fc * std::f32::consts::PI).sin() * (4.0 + big_f);
                        let rect = FloatRect::around(pos, -1.0, -3.0, 1.0, 3.0)
                            .add(FloatRect {
                                l: -ftness,
                                t: -ftness,
                                r: ftness,
                                b: ftness,
                            });
                        final_shape = Shape::Quad(rect.rotated(look_at_point(pos, lstpos)));
                        brlrdir = brlrdir - 4.0 + rng.random(7) as f32;
                    }
                    SprawlerKind::FungusTree | SprawlerKind::FungusRoots => {
                        let thickness =
                            ((startlifetime - step) / startlifetime) * base_thickness;
                        branchpoints.push(BranchPoint {
                            pos,
                            dir: move_to_point(Vec2::ZERO, aimpnt, 1.0),
                            thickness,
                            layer: brlr,
                            lifeleft: startlifetime - step,
                            tired: tiredness,
                        });

                        if step == expectedlife {
                            let rnd = rng.random(5);
                            let top_rect = FloatRect::around(pos, -5.0, -19.0, 5.0, 1.0);
                            let top_shape = if rng.random(2) == 1 {
                                Shape::Quad(top_rect.vert_flip_quad())
                            } else {
                                Shape::Rect(top_rect)
                            };
                            let source_rect = LRect {
                                l: (rnd - 1) * 10,
                                t: 1,
                                r: rnd * 10,
                                b: 21,
                            };
                            let depth = lingo_integer(brlr);
                            if let Some(tops) = fungus_tops.as_deref() {
                                paint_layer_shape(
                                    frames,
                                    depth,
                                    tops,
                                    top_shape,
                                    source_rect,
                                    Some(color),
                                );
                            }
                            let dest = FloatRect::around(pos, -7.0, -11.0, 7.0, 3.0);
                            paint_effect_shape(
                                frames,
                                gradient_layer,
                                depth,
                                brush.as_ref(),
                                Shape::Rect(dest),
                                brush_rect,
                                0.5,
                                1.0,
                            );
                        }

                        let rect = FloatRect::around(pos, -1.0, -3.0, 1.0, 3.0)
                            .add(FloatRect {
                                l: -thickness,
                                t: -thickness,
                                r: thickness,
                                b: thickness,
                            });
                        final_shape = Shape::Quad(rect.rotated(look_at_point(pos, lstpos)));
                        brlrdir = brlrdir - 11.0 + rng.random(21) as f32;
                        pstcolor = true;
                    }
                    SprawlerKind::HeadLamp | SprawlerKind::CeilingLamp => {
                        let thickness =
                            ((startlifetime - step) / startlifetime) * base_thickness;
                        branchpoints.push(BranchPoint {
                            pos,
                            dir: move_to_point(Vec2::ZERO, aimpnt, 1.0),
                            thickness,
                            layer: brlr,
                            lifeleft: startlifetime - step,
                            tired: tiredness,
                        });

                        if step <= 7.0 {
                            let mut radius_seed = thickness * 7.0;
                            let mut circle_step = 0;
                            while circle_step <= 3 {
                                radius_seed = radius_seed - radius_seed / 10.0;
                                let stumpradius = radius_seed / 2.0;
                                let rnd = stumpradius;
                                let mut circle_pnt = 0;
                                while circle_pnt as f32 <= rnd {
                                    let randangle = rng.random(180) as f32
                                        * std::f32::consts::PI
                                        / 180.0;
                                    let mut randanglepos = Vec2::new(
                                        randangle.sin() * 100.0,
                                        randangle.cos() * 100.0,
                                    );
                                    randanglepos = randanglepos
                                        * rng.random(lingo_integer(stumpradius)) as f32;
                                    randanglepos = randanglepos / 100.0;

                                    for inside_step in 0..=2 {
                                        let layer_value =
                                            brlr - (inside_step + circle_step) as f32;
                                        if layer_value < 29.0 && layer_value > 0.0 {
                                            let layer_depth = lingo_integer(brlr)
                                                - inside_step
                                                - circle_step;
                                            let dest = FloatRect::from_point(randanglepos)
                                                .add(FloatRect::from_point(pos))
                                                .add(FloatRect {
                                                    l: -8.0,
                                                    t: 0.0,
                                                    r: 9.0,
                                                    b: 17.0,
                                                });
                                            paint_layer_shape(
                                                frames,
                                                layer_depth,
                                                blob.as_ref(),
                                                Shape::Rect(dest),
                                                blob_rect,
                                                Some(color),
                                            );
                                        }
                                    }
                                    circle_pnt += 1;
                                }
                                circle_step += 1;
                            }
                        }

                        if step == expectedlife {
                            let sprite_rnd = rng.random(4);
                            let headsize = FloatRect::around(pos, -79.0, -9.0, 80.0, 10.0);
                            let headlamp_sprite = LRect {
                                l: 160 * (sprite_rnd - 1),
                                t: 0,
                                r: 160 * sprite_rnd,
                                b: 19,
                            };
                            let angle_rnd = rng.random(15) + 7;
                            let overall_rnd = rng.random(80) - 40;
                            let rctl = rotate_to_quad_fix(
                                headsize.l,
                                headsize.t,
                                headsize.r,
                                headsize.b,
                                (angle_rnd + overall_rnd) as f32,
                            );
                            let rctr = rotate_to_quad_fix(
                                headsize.l,
                                headsize.t,
                                headsize.r,
                                headsize.b,
                                (-angle_rnd + overall_rnd + rng.random(5)) as f32,
                            );

                            let fruit_rnd = rng.random(6);
                            let fruit_rect =
                                FloatRect { l: -17.0, t: -10.0, r: 18.0, b: 10.0 };
                            let fruit_angle = (angle_rnd + overall_rnd) as f32 / 2.0;
                            let fruit_rect_r = fruit_rect.add_point(rctr[2]);
                            let fruit_rect_l = fruit_rect.add_point(rctl[3]);
                            let fruit_rctr = rotate_to_quad_fix(
                                fruit_rect_r.l,
                                fruit_rect_r.t,
                                fruit_rect_r.r,
                                fruit_rect_r.b,
                                fruit_angle,
                            );
                            let fruit_rctl = rotate_to_quad_fix(
                                fruit_rect_l.l,
                                fruit_rect_l.t,
                                fruit_rect_l.r,
                                fruit_rect_l.b,
                                fruit_angle,
                            );
                            let mut fruitspriterect = LRect {
                                l: 35 * (fruit_rnd - 1),
                                t: 0,
                                r: 35 * fruit_rnd,
                                b: 20,
                            };

                            if lingo_integer(brlr) - 1 < 0 {
                                brlr += 1.0;
                            }
                            let fruit_depth = lingo_integer(brlr) - 1;
                            if let Some(fruit) = lamp_fruit.as_deref() {
                                paint_layer_shape(
                                    frames,
                                    fruit_depth,
                                    fruit,
                                    Shape::Quad(fruit_rctr),
                                    fruitspriterect,
                                    Some(lamp_rgb),
                                );
                                paint_root_effect_shape(
                                    frames,
                                    lamp_gradient_layer,
                                    lingo_integer(brlr) - 1,
                                    fruit,
                                    Shape::Quad(fruit_rctr),
                                    fruitspriterect,
                                    0.5,
                                    1.0,
                                );
                            }

                            let fruit_rnd = rng.random(6);
                            fruitspriterect = LRect {
                                l: 35 * (fruit_rnd - 1),
                                t: 0,
                                r: 35 * fruit_rnd,
                                b: 20,
                            };
                            if let Some(fruit) = lamp_fruit.as_deref() {
                                let shifted = Shape::Quad(subtract_rect_from_quad(
                                    fruit_rctl,
                                    LRect {
                                        l: 0,
                                        t: 0,
                                        r: 0,
                                        b: 3,
                                    },
                                ));
                                paint_layer_shape(
                                    frames,
                                    fruit_depth,
                                    fruit,
                                    shifted,
                                    fruitspriterect,
                                    Some(lamp_rgb),
                                );
                                paint_root_effect_shape(
                                    frames,
                                    lamp_gradient_layer,
                                    lingo_integer(brlr) - 1,
                                    fruit,
                                    shifted,
                                    fruitspriterect,
                                    0.5,
                                    1.0,
                                );
                            }

                            let main_depth = lingo_integer(brlr);
                            if let Some(lamp) = lamp_r.as_deref() {
                                paint_layer_shape(
                                    frames,
                                    main_depth,
                                    lamp,
                                    Shape::Quad(rctr),
                                    headlamp_sprite,
                                    Some(color),
                                );
                            }
                            if let Some(lamp) = lamp_l.as_deref() {
                                paint_layer_shape(
                                    frames,
                                    main_depth,
                                    lamp,
                                    Shape::Quad(rctl),
                                    headlamp_sprite,
                                    Some(color),
                                );
                            }
                            if let Some(gradient) = lamp_gradient.as_deref() {
                                paint_effect_shape(
                                    frames,
                                    gradient_layer,
                                    main_depth,
                                    gradient,
                                    Shape::Quad(rctr),
                                    gradient.rect(),
                                    0.5,
                                    1.0,
                                );
                                paint_effect_shape(
                                    frames,
                                    gradient_layer,
                                    main_depth,
                                    gradient,
                                    Shape::Quad(rctl),
                                    gradient.rect(),
                                    0.5,
                                    1.0,
                                );
                            }
                        }

                        let rect = FloatRect::around(pos, -1.0, -3.0, 1.0, 3.0)
                            .add(FloatRect {
                                l: -thickness,
                                t: -thickness,
                                r: thickness,
                                b: thickness,
                            });
                        final_shape = Shape::Quad(rect.rotated(look_at_point(pos, lstpos)));
                        brlrdir = brlrdir - 11.0 + rng.random(21) as f32;
                        pstcolor = true;
                    }
                }

                let depth = lingo_integer(brlr);
                paint_layer_shape(frames, depth, blob.as_ref(), final_shape, blob_rect, Some(color));
                let lst_depth = lingo_integer(lstlayer);
                paint_layer_shape(
                    frames,
                    lst_depth,
                    blob.as_ref(),
                    final_shape,
                    blob_rect,
                    Some(color),
                );

                if pstcolor {
                    let time_left = (expectedlife - step) / expectedlife;
                    let t = 1.0 - time_left;
                    let mut blnd =
                        t * 25.0 + rng.random(lingo_integer(t * 75.0)) as f32;
                    if kind == SprawlerKind::FungusTree || kind == SprawlerKind::FungusRoots {
                        blnd = t * 100.0;
                    }
                    if kind == SprawlerKind::HeadLamp {
                        blnd = t * 50.0;
                    }

                    if gradient_layer < 2 {
                        refresh_softbrush(&mut softbrush2, brush.as_ref(), blnd);
                        let quad = FloatRect::around(pos, -17.0, -25.0, 17.0, 25.0)
                            .rotated(look_at_point(pos, lstpos));
                        paint_effect_shape(
                            frames,
                            gradient_layer,
                            lingo_integer(brlr),
                            &softbrush2,
                            Shape::Quad(quad),
                            brush_rect,
                            0.5,
                            1.0,
                        );
                    }
                }

                step_tmp = lingo_integer(step) + 1;
            }
        }

        Ok(())
    })?;

    Ok(())
}
