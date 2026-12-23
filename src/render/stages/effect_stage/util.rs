use crate::render::rng::Rng;

/// Builds a shuffled order by repeatedly selecting from the remaining pool,
/// matching `l[random(l.count)]` in the Lingo effect code.
pub(super) fn shuffle_frames(rng: &mut Rng, pool: &[u8]) -> Vec<u8> {
    let mut remaining = pool.to_vec();
    let mut order = Vec::with_capacity(pool.len());
    while !remaining.is_empty() {
        let index = (rng.random(remaining.len() as i32) - 1) as usize;
        order.push(remaining.remove(index));
    }
    order
}
