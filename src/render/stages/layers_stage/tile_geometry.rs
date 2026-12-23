//! Tile kind specific geometry: rock-type extrusion, sand layers and
//! randomly displaced seams.

use crate::database::tile_database::{Tile, TileType};
use crate::image_util::{ImageRGB, LRect};
use crate::render::rng::Rng;
use crate::render::stages::structs::LayerFrames;

use super::TileFrame;

fn paint_slice(
    frames: &mut LayerFrames,
    depth: usize,
    tile: &Tile,
    image: &ImageRGB,
    source: LRect,
    dest: LRect,
) {
    frames.paint_layer(depth, image, source, dest, None);
    let colored = tile.has_tag("colored");
    let effect_color_a = tile.has_tag("effectColorA");
    let effect_color_b = tile.has_tag("effectColorB");
    if colored {
        frames.any_decals = true;
    }
    if colored && !effect_color_a && !effect_color_b {
        frames.paint_decal(depth, image, source, dest, None);
    }
    if effect_color_a {
        frames.paint_gradient_rect(true, depth, image, source, dest);
    }
    if effect_color_b {
        frames.paint_gradient_rect(false, depth, image, source, dest);
    }
}

fn frame_source(frame: TileFrame, variation: i32) -> LRect {
    let x = (variation - 1).max(0) * frame.width as i32;
    LRect {
        l: x,
        t: 0,
        r: x + frame.width as i32,
        b: frame.height as i32,
    }
}

fn max_depth(tile: &Tile, base: usize) -> usize {
    let mut max = base + 9;
    if tile.requirements2.is_some() {
        max += 10;
    }
    max.min(29)
}

pub(super) fn draw_rock_type(
    frames: &mut LayerFrames,
    tile: &Tile,
    image: &ImageRGB,
    item: super::DrawItem,
    layer: usize,
    frame: TileFrame,
    rng: &mut Rng,
) {
    let base = layer * 10;
    let dest = LRect {
        l: frame.dest_x(item.q),
        t: frame.dest_y(item.c),
        r: frame.dest_x(item.q) + frame.width as i32,
        b: frame.dest_y(item.c) + frame.height as i32,
    };
    let mut variation = rng.random(tile.variation_count.max(1) as i32);
    for depth in base..=max_depth(tile, base) {
        if matches!(depth, 4 | 8 | 12) {
            variation = rng.random(tile.variation_count.max(1) as i32);
        }
        paint_slice(
            frames,
            depth,
            tile,
            image,
            frame_source(frame, variation),
            dest,
        );
    }
}

pub(super) fn draw_sand_type(
    frames: &mut LayerFrames,
    tile: &Tile,
    image: &ImageRGB,
    item: super::DrawItem,
    layer: usize,
    frame: TileFrame,
    rng: &mut Rng,
) {
    let base = layer * 10 + 1;
    let dest = LRect {
        l: frame.dest_x(item.q),
        t: frame.dest_y(item.c),
        r: frame.dest_x(item.q) + frame.width as i32,
        b: frame.dest_y(item.c) + frame.height as i32,
    };
    for depth in base..=max_depth(tile, base) {
        let variation = rng.random(tile.variation_count.max(1) as i32);
        paint_slice(
            frames,
            depth,
            tile,
            image,
            frame_source(frame, variation),
            dest,
        );
    }
}

pub(super) fn draw_seamless(
    frames: &mut LayerFrames,
    tile: &Tile,
    image: &ImageRGB,
    item: super::DrawItem,
    layer: usize,
    frame: TileFrame,
    rng: &mut Rng,
) {
    let base = layer * 10;
    let dest = LRect {
        l: frame.dest_x(item.q),
        t: frame.dest_y(item.c),
        r: frame.dest_x(item.q) + frame.width as i32,
        b: frame.dest_y(item.c) + frame.height as i32,
    };
    let horizontal = tile.type_ == TileType::VoxelStructSeamlessHorizontal;
    let seam = tile.seam.max(1) as i32;
    let mut tile_offset = if horizontal {
        item.q as i32 + 1
    } else {
        item.c as i32 + 1
    };
    if tile.has_tag("seamlessDisplace") {
        tile_offset += rng.random(seam);
    }
    let seam_offset_x = if horizontal {
        (tile_offset / tile.width as i32) % seam
    } else {
        0
    };
    let seam_offset_y = if horizontal {
        0
    } else {
        (tile_offset / tile.height as i32) % seam
    };
    let full_width = if horizontal {
        frame.width as i32 * seam
    } else {
        frame.width as i32
    };
    let full_height = if horizontal {
        frame.height as i32
    } else {
        frame.height as i32 * seam
    };
    let variation = rng.random(tile.variation_count.max(1) as i32);
    let source_x = (variation - 1) * full_width + seam_offset_x * frame.width as i32;
    let source_y = seam_offset_y * frame.height as i32 + 1;
    let base_source = LRect {
        l: source_x,
        t: source_y,
        r: source_x + frame.width as i32,
        b: source_y + frame.height as i32,
    };
    frames.paint_layer(base, image, base_source, dest, None);
    let mut depth = base;
    for (slice, repeat) in tile.repeats().iter().enumerate() {
        let source_y = source_y + slice as i32 * full_height;
        let source = LRect {
            l: source_x,
            t: source_y,
            r: source_x + frame.width as i32,
            b: source_y + frame.height as i32,
        };
        for _ in 0..*repeat {
            if depth >= 30 {
                break;
            }
            paint_slice(frames, depth, tile, image, source, dest);
            depth += 1;
        }
    }
}

pub(super) fn draw_random_displace(
    frames: &mut LayerFrames,
    tile: &Tile,
    image: &ImageRGB,
    item: super::DrawItem,
    layer: usize,
    frame: TileFrame,
    rng: &mut Rng,
) {
    let base = layer * 10;
    let dest = LRect {
        l: frame.dest_x(item.q),
        t: frame.dest_y(item.c),
        r: frame.dest_x(item.q) + frame.width as i32,
        b: frame.dest_y(item.c) + frame.height as i32,
    };
    let vertical = tile.type_ == TileType::VoxelStructRandomDisplaceVertical;
    let seam = if vertical {
        rng.random(frame.height as i32)
    } else {
        rng.random(frame.width as i32)
    };
    let pieces = |slice: usize| -> (LRect, LRect, LRect, LRect) {
        let sy = slice as i32 * frame.height as i32;
        if vertical {
            (
                LRect {
                    l: 0,
                    t: sy,
                    r: frame.width as i32,
                    b: sy + seam,
                },
                LRect {
                    l: 0,
                    t: sy + seam,
                    r: frame.width as i32,
                    b: sy + frame.height as i32,
                },
                LRect {
                    l: dest.l,
                    t: dest.b - seam,
                    r: dest.r,
                    b: dest.b,
                },
                LRect {
                    l: dest.l,
                    t: dest.t,
                    r: dest.r,
                    b: dest.b - seam,
                },
            )
        } else {
            (
                LRect {
                    l: 0,
                    t: sy,
                    r: seam,
                    b: sy + frame.height as i32,
                },
                LRect {
                    l: seam,
                    t: sy,
                    r: frame.width as i32,
                    b: sy + frame.height as i32,
                },
                LRect {
                    l: dest.r - seam,
                    t: dest.t,
                    r: dest.r,
                    b: dest.b,
                },
                LRect {
                    l: dest.l,
                    t: dest.t,
                    r: dest.r - seam,
                    b: dest.b,
                },
            )
        }
    };
    let (src1, src2, dst1, dst2) = pieces(0);
    frames.paint_layer(base, image, src1, dst1, None);
    frames.paint_layer(base, image, src2, dst2, None);
    let mut depth = base;
    for (slice, repeat) in tile.repeats().iter().enumerate() {
        let (src1, src2, dst1, dst2) = pieces(slice);
        for _ in 0..*repeat {
            if depth >= 30 {
                break;
            }
            paint_slice(frames, depth, tile, image, src1, dst1);
            paint_slice(frames, depth, tile, image, src2, dst2);
            depth += 1;
        }
    }
}
