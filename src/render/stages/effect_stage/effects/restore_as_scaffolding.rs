use anyhow::Result;

use crate::database::effects_database::EffectLayerMode;
use crate::geometry::{tile_center, IVec2, LRect};
use crate::image_util::ColorRGB;
use crate::level::{GeoType, LevelObject};
use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::effect_stage::effect_parameter_enum::EffectParams;
use crate::render::stages::effect_stage::tiles::for_each_effect_tile;

pub(in crate::render::stages::effect_stage) fn render_restore_as_scaffolding(
    context: &mut EffectContext<'_>,
    _params: EffectParams,
) -> Result<()> {
    let layer_mode = context.effect.layer.unwrap_or(EffectLayerMode::All);

    for_each_effect_tile(context, |tile_context, world_tile, _strength| {
        let view_tile = tile_context.view_tile(world_tile);
        let level = tile_context.level_on_render.level;
        let effect = tile_context.effect;
        let frames = &mut *tile_context.frames;

        let mid_point = tile_center(view_tile);
        let tl_rect = LRect {
            l: mid_point.x as i32 - 10,
            t: mid_point.y as i32 - 10,
            r: mid_point.x as i32 + 10,
            b: mid_point.y as i32 + 10,
        };

        // C# `isTileSolidAndAffected`: in-level, geometry is solid, and the
        // current effect's matrix marks the neighbor as affected.
        let affected = |tile: IVec2, layer: usize| -> bool {
            level.within_level_bounds(tile)
                && level.cell_geo(tile, layer) == GeoType::Solid
                && effect.matrix.get_value(tile.x as usize, tile.y as usize) > 0.0
        };
        // C# `CornerRect`.
        let corner_rect = |crnr: i32, u: i32| -> LRect {
            match crnr {
                1 => LRect {
                    l: tl_rect.l,
                    t: tl_rect.t,
                    r: tl_rect.l + u,
                    b: tl_rect.t + u,
                },
                2 => LRect {
                    l: tl_rect.r - u,
                    t: tl_rect.t,
                    r: tl_rect.r,
                    b: tl_rect.t + u,
                },
                3 => LRect {
                    l: tl_rect.r - u,
                    t: tl_rect.b - u,
                    r: tl_rect.r,
                    b: tl_rect.b,
                },
                4 => LRect {
                    l: tl_rect.l,
                    t: tl_rect.b - u,
                    r: tl_rect.l + u,
                    b: tl_rect.b,
                },
                _ => tl_rect,
            }
        };

        for &layer_index in layer_mode.layer_indices() {
            let layer = layer_index as i32 + 1;
            let base_depth = (layer - 1) * 10;

            // C# `applyRestoreEffect` only draws the scaffolding strips and
            // beams when the tile's geometry layer is solid (`afamvlvledit`
            // returns 1).
            if level.cell_geo(world_tile, layer_index) == GeoType::Solid {
                // left, right, top, bottom seams. C# passes corners [1,4],
                // [2,3], [1,2], [3,4] respectively.
                let sides = [
                    ((-1i32, 0i32), [1i32, 4i32]),
                    ((1, 0), [2, 3]),
                    ((0, -1), [1, 2]),
                    ((0, 1), [3, 4]),
                ];
                for (dir, corners) in sides {
                    let neighbor = world_tile + IVec2::new(dir.0, dir.1);
                    let u = if affected(neighbor, layer_index) { 1 } else { 2 };
                    let strip = match dir {
                        (-1, 0) => LRect {
                            l: tl_rect.l,
                            t: tl_rect.t,
                            r: tl_rect.l + u,
                            b: tl_rect.b,
                        },
                        (1, 0) => LRect {
                            l: tl_rect.r - u,
                            t: tl_rect.t,
                            r: tl_rect.r,
                            b: tl_rect.b,
                        },
                        (0, -1) => LRect {
                            l: tl_rect.l,
                            t: tl_rect.t,
                            r: tl_rect.r,
                            b: tl_rect.t + u,
                        },
                        _ => LRect {
                            l: tl_rect.l,
                            t: tl_rect.b - u,
                            r: tl_rect.r,
                            b: tl_rect.b,
                        },
                    };
                    for depth in base_depth + 4..=base_depth + 6 {
                        frames.layers[depth as usize].fill_lrect(strip, ColorRGB::RED);
                    }

                    // C# `draw3DBeams`. The second block reuses the `crnr`
                    // left over from the first foreach, so it draws only the
                    // last corner of the passed list (and nothing at all when
                    // the first block did not run).
                    let mut last_corner = None;
                    if layer > 1 && affected(world_tile, layer_index - 1) {
                        for corner in corners {
                            last_corner = Some(corner);
                            let rct = corner_rect(corner, u);
                            for depth in base_depth - 5..=base_depth + 5 {
                                frames.layers[depth as usize]
                                    .fill_lrect(rct, ColorRGB::RED);
                            }
                        }
                    }
                    if layer < 3 && affected(world_tile, layer_index + 1) {
                        if let Some(corner) = last_corner {
                            let rct = corner_rect(corner, u);
                            for depth in base_depth + 5..=base_depth + 15 {
                                frames.layers[depth as usize]
                                    .fill_lrect(rct, ColorRGB::RED);
                            }
                        }
                    }
                }
            }

            // C# `redrawPoles`: runs for every selected layer even when the
            // geometry layer is not solid. Horizontal beams (flag 1) draw a
            // vertically inset rect, vertical beams (flag 2) a horizontally
            // inset one.
            if level.within_level_bounds(world_tile) {
                let flags = level.cell_flags(world_tile, layer_index);
                let draw_depth = (base_depth + 4) as usize;
                if flags.contains(LevelObject::HORIZONTAL_BEAM) {
                    let rect = LRect {
                        l: view_tile.x * 20,
                        t: view_tile.y * 20 + 8,
                        r: (view_tile.x + 1) * 20,
                        b: (view_tile.y + 1) * 20 - 8,
                    };
                    frames.layers[draw_depth].fill_lrect(rect, ColorRGB::RED);
                }
                if flags.contains(LevelObject::VERTICAL_BEAM) {
                    let rect = LRect {
                        l: view_tile.x * 20 + 8,
                        t: view_tile.y * 20,
                        r: (view_tile.x + 1) * 20 - 8,
                        b: (view_tile.y + 1) * 20,
                    };
                    frames.layers[draw_depth].fill_lrect(rect, ColorRGB::RED);
                }
            }
        }

        Ok(())
    })
}
