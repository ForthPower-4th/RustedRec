use crate::image_util::LRect;
use crate::render::image::Ink;
use crate::render::stages::prop_stage::model::PropCtx;
use crate::geometry::Vec2;

use super::quad_points;

#[derive(Clone, Copy)]
struct PipeStrip {
    left: i32,
    width: i32,
    height: i32,
    layers: i32,
}

struct PipeSpec {
    image: &'static str,
    width: f32,
    first_depth_offset: i32,
    first: PipeStrip,
    second: PipeStrip,
    middle: bool,
}

#[allow(clippy::too_many_arguments)]
fn draw_pipe(
    ctx: &mut PropCtx<'_>,
    dp: i32,
    pos: Vec2,
    dir: Vec2,
    perp: Vec2,
    last_pos: Vec2,
    last_perp: Vec2,
    camera: Vec2,
    spec: PipeSpec,
) {
    let Some(image) = ctx.level_on_render.load_asset(spec.image) else {
        return;
    };
    let quad = quad_points(
        [
            pos - perp * spec.width,
            pos + perp * spec.width,
            last_pos + last_perp * spec.width,
            last_pos - last_perp * spec.width,
        ],
        camera,
    );
    for a in 0..spec.first.layers {
        let depth = dp + a + spec.first_depth_offset;
        if depth <= 29 {
            let source = LRect {
                l: spec.first.left,
                t: a * spec.first.height,
                r: spec.first.left + spec.first.width,
                b: (a + 1) * spec.first.height,
            };
            ctx.frames.paint_layer_quad_copy(
                depth,
                image.as_ref(),
                quad,
                source,
                Ink::BackgroundTransparent,
                None,
            );
        } else {
            break;
        }
    }
    let quad = quad_points(
        [
            pos - perp * spec.width - dir * 5.0,
            pos + perp * spec.width - dir * 5.0,
            pos + perp * spec.width + dir * 5.0,
            pos - perp * spec.width + dir * 5.0,
        ],
        camera,
    );
    for a in 0..spec.second.layers {
        let depth = dp + a;
        if depth <= 29 {
            let source = LRect {
                l: spec.second.left,
                t: a * spec.second.height,
                r: spec.second.left + spec.second.width,
                b: (a + 1) * spec.second.height,
            };
            ctx.frames.paint_layer_quad_copy(
                depth,
                image.as_ref(),
                quad,
                source,
                Ink::BackgroundTransparent,
                None,
            );
        } else {
            break;
        }
    }
    if spec.middle {
        let midpoint = (pos + last_pos) * 0.5 - camera;
        let quad = [
            midpoint + Vec2::new(-5.0, -5.0),
            midpoint + Vec2::new(5.0, -5.0),
            midpoint + Vec2::new(5.0, 5.0),
            midpoint + Vec2::new(-5.0, 5.0),
        ];
        ctx.frames.paint_layer_quad_copy(
            dp,
            image.as_ref(),
            quad,
            LRect {
                l: 80,
                t: 0,
                r: 90,
                b: 10,
            },
            Ink::BackgroundTransparent,
            None,
        );
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn draw(
    ctx: &mut PropCtx<'_>,
    name: &str,
    dp: i32,
    pos: Vec2,
    dir: Vec2,
    perp: Vec2,
    last_pos: Vec2,
    last_perp: Vec2,
    camera: Vec2,
) -> bool {
    match name {
        "fat hose" => {
            draw_pipe(
                ctx,
                dp,
                pos,
                dir,
                perp,
                last_pos,
                last_perp,
                camera,
                PipeSpec {
                    image: "fatHoseGraf",
                    width: 20.0,
                    first_depth_offset: 1,
                    first: PipeStrip {
                        left: 40,
                        width: 40,
                        height: 40,
                        layers: 5,
                    },
                    second: PipeStrip {
                        left: 0,
                        width: 40,
                        height: 10,
                        layers: 6,
                    },
                    middle: true,
                },
            );
        }
        "big big pipe" => {
            draw_pipe(
                ctx,
                dp,
                pos,
                dir,
                perp,
                last_pos,
                last_perp,
                camera,
                PipeSpec {
                    image: "bigBigPipeGraf",
                    width: 20.0,
                    first_depth_offset: 1,
                    first: PipeStrip {
                        left: 40,
                        width: 40,
                        height: 40,
                        layers: 5,
                    },
                    second: PipeStrip {
                        left: 0,
                        width: 40,
                        height: 10,
                        layers: 6,
                    },
                    middle: true,
                },
            );
        }
        "ring chain" => {
            draw_pipe(
                ctx,
                dp,
                pos,
                dir,
                perp,
                last_pos,
                last_perp,
                camera,
                PipeSpec {
                    image: "ringChainGraf",
                    width: 20.0,
                    first_depth_offset: 0,
                    first: PipeStrip {
                        left: 40,
                        width: 40,
                        height: 40,
                        layers: 5,
                    },
                    second: PipeStrip {
                        left: -19,
                        width: 40,
                        height: 10,
                        layers: 5,
                    },
                    middle: true,
                },
            );
        }
        "small vents" => {
            draw_pipe(
                ctx,
                dp,
                pos,
                dir,
                perp,
                last_pos,
                last_perp,
                camera,
                PipeSpec {
                    image: "smallVentGraf",
                    width: 17.0,
                    first_depth_offset: 1,
                    first: PipeStrip {
                        left: 36,
                        width: 30,
                        height: 48,
                        layers: 5,
                    },
                    second: PipeStrip {
                        left: 0,
                        width: 34,
                        height: 11,
                        layers: 6,
                    },
                    middle: false,
                },
            );
        }
        "reinforced duct" => {
            draw_pipe(
                ctx,
                dp,
                pos,
                dir,
                perp,
                last_pos,
                last_perp,
                camera,
                PipeSpec {
                    image: "reinforcedDuctGraf",
                    width: 53.0,
                    first_depth_offset: 1,
                    first: PipeStrip {
                        left: 106,
                        width: 106,
                        height: 104,
                        layers: 10,
                    },
                    second: PipeStrip {
                        left: 0,
                        width: 106,
                        height: 12,
                        layers: 10,
                    },
                    middle: false,
                },
            );
        }
        _ => return false,
    }
    true
}
