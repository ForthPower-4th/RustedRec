mod big_chain;
mod chain_effect;
mod custom;
mod segment;

use anyhow::Result;

use crate::database::prop_database::{PropType, RopeKind};

use crate::geometry::{correct_perp, move_to_point};
use super::structs::{PropCtx, PropDrawItem};

/// Draw one Rope-family prop.
///
/// The stored rope points are 20px world coordinates, matching the values C#
/// passes to `renderRope`. They are only shifted into screen space by the
/// individual segment routines, preserving C#'s coordinate order.
pub(super) fn draw(ctx: &mut PropCtx<'_>, item: &PropDrawItem<'_>) -> Result<()> {
    let PropType::Rope { kind, .. } = &item.init.type_ else {
        return Ok(());
    };
    let Some(rope) = item.rope.as_ref() else {
        return Ok(());
    };
    if rope.segments.len() < 2 {
        return Ok(());
    }

    let segments = rope.segments;
    let mut last_pos = segments[0];
    let mut last_dir = move_to_point(last_pos, segments[1], 1.0);
    let mut last_perp = correct_perp(last_dir);

    match kind {
        RopeKind::Custom(info) => custom::draw(ctx, item.init, info, item, segments),
        RopeKind::Normal
            if item.init.name.eq_ignore_ascii_case("Small Chain")
                || item.init.name.eq_ignore_ascii_case("Fat Chain") =>
        {
            chain_effect::draw(ctx, item.init, item, segments)
        }
        RopeKind::Normal => {
            for (index, &pos) in segments.iter().enumerate() {
                let dir = if index + 1 < segments.len() {
                    move_to_point(pos, segments[index + 1], 1.0)
                } else {
                    last_dir
                };
                let perp = correct_perp(dir);
                segment::draw(
                    ctx,
                    item.init,
                    item,
                    index + 1,
                    segments.len(),
                    pos,
                    dir,
                    perp,
                    last_pos,
                    last_dir,
                    last_perp,
                )?;
                last_pos = pos;
                last_dir = dir;
                last_perp = perp;
            }
            Ok(())
        }
    }
}
