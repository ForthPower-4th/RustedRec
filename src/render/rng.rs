//! Port of `Drizzle.Lingo.Runtime/LingoRuntime.Random.cs`.
//!
//! Director's LCG plus `RandomDerive`. All arithmetic mirrors the C# types and
//! promotions (including the `uint`/`int` -> `long` promotions), not just the
//! mathematical result, so the produced sequence is bit-identical.

use std::ops::{Deref, DerefMut};

/// Director RNG state. `seed` is advanced by the LCG; `init` is the XOR tap.
#[derive(Clone)]
pub struct Rng {
    seed: u32,
    init: u32,
}

/// Saves the RNG state on entry and restores it on drop.
///
/// This is the Rust counterpart of C#'s
/// `savseed = the_randomSeed; ...; the_randomSeed = savseed` pattern used
/// around per-tile random work.
pub struct SeedScope<'a> {
    rng: &'a mut Rng,
    saved_seed: u32,
    saved_init: u32,
}

impl Deref for SeedScope<'_> {
    type Target = Rng;

    fn deref(&self) -> &Self::Target {
        self.rng
    }
}

impl DerefMut for SeedScope<'_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.rng
    }
}

impl Drop for SeedScope<'_> {
    fn drop(&mut self) {
        self.rng.seed = self.saved_seed;
        self.rng.init = self.saved_init;
    }
}

/// `InitRng`: hardcoded `state.Init` for the Lingo RNG.
const INIT: u32 = 0xA300_0000;

impl Rng {
    /// `InitRng(ref state)` with the initial state.
    pub fn new() -> Self {
        Self {
            seed: 1,
            init: INIT,
        }
    }

    /// `LingoRuntime.RngSeed` setter: `InitRng` first, then overwrite the seed.
    pub fn set_seed(&mut self, s: u32) {
        self.init = INIT;
        self.seed = s;
    }

    /// Temporarily reseed the RNG and restore it when the returned scope is
    /// dropped. `set_seed` mirrors C#'s `the_randomSeed = ...`.
    pub fn scoped(&mut self, seed: u32) -> SeedScope<'_> {
        let saved_seed = self.seed;
        let saved_init = self.init;
        self.set_seed(seed);
        SeedScope {
            rng: self,
            saved_seed,
            saved_init,
        }
    }

    /// `LingoRuntime.Random(int clamp)`.
    pub fn random(&mut self, clamp: i32) -> i32 {
        if self.seed == 0 {
            self.seed = 1;
            self.init = INIT;
        }

        if self.seed & 1 == 0 {
            self.seed >>= 1;
        } else {
            self.seed = (self.seed >> 1) ^ self.init;
        }

        // C#: RandomDerive((uint)(state.Seed * 0x47)); uint * int promotes to long,
        // then the explicit (uint) cast keeps the low 32 bits.
        let mut var1 = random_derive(self.seed.wrapping_mul(0x47));

        if clamp > 0 {
            // C#: (int)((long)(ulong)(var1 & 0x7FFFFFFF) % (long)clamp)
            var1 = (var1 & 0x7FFF_FFFF) % clamp;
        }

        // C# is unchecked here.
        var1.wrapping_add(1)
    }
}

/// `RandomDerive(uint param)`.
fn random_derive(param: u32) -> i32 {
    // (int)((param << 0xd ^ param) - ((int)param >> 0x15))
    // The two operands are uint and int, so C# does the subtraction in long and
    // then truncates the cast back to int. Wrapping u32 subtraction is the same.
    let var1 = ((param << 13) ^ param).wrapping_sub(((param as i32) >> 21) as u32) as i32;

    // var1 * var1 * 0x3d73 + 0xc0ae5, then * var1, all unchecked int arithmetic.
    let int_part = var1
        .wrapping_mul(var1)
        .wrapping_mul(0x3d73)
        .wrapping_add(0x000c_0ae5)
        .wrapping_mul(var1);

    // + 0xd208dd0d is a uint literal, so C# promotes the addition to long.
    // & 0x7fffffff then yields a non-negative long.
    let masked = ((int_part as i64) + 0xd208_dd0d_i64) & 0x7FFF_FFFF;

    // (uint)(masked + var1): explicit long -> uint conversion truncates.
    let var2 = (masked + var1 as i64) as u32;

    // (var2 * 0x2000 ^ var2) - ((int)var2 >> 0x15), again in long because
    // uint * int promotes to long, then (int) truncates.
    let shifted = ((var2 as i64) * 0x2000) ^ (var2 as i64);
    (shifted - (((var2 as i32) >> 21) as i64)) as i32
}

#[cfg(test)]
mod tests {
    use super::Rng;

    // Generated with the exact C# implementation from LingoRuntime.Random.cs.
    const RAW: [i32; 10] = [
        1747680955,
        -617383467,
        -899125758,
        -690279814,
        -1353163009,
        -322582513,
        710469838,
        2064849161,
        1669162975,
        1262785313,
    ];

    const CLAMP_100: [i32; 10] = [55, 81, 90, 34, 39, 35, 38, 61, 75, 13];

    #[test]
    fn matches_csharp_raw_sequence() {
        let mut rng = Rng::new();
        for expected in RAW {
            assert_eq!(rng.random(0), expected);
        }
    }

    #[test]
    fn matches_csharp_clamped_sequence() {
        let mut rng = Rng::new();
        for expected in CLAMP_100 {
            assert_eq!(rng.random(100), expected);
        }
    }

    #[test]
    fn zero_seed_reinitializes_like_csharp() {
        let mut rng = Rng::new();
        rng.set_seed(0);
        for expected in RAW[..5].iter().copied() {
            assert_eq!(rng.random(0), expected);
        }
    }

    #[test]
    fn scoped_reseed_restores_the_previous_stream() {
        let mut rng = Rng::new();
        rng.set_seed(7);
        let mut expected = rng.clone();
        let first = expected.random(100);

        let mut scope = rng.scoped(99);
        let _ = scope.random(100);
        drop(scope);

        assert_eq!(rng.random(100), first);
        assert_eq!(rng.random(100), expected.random(100));
    }

    #[test]
    fn nested_scopes_restore_the_outer_scope() {
        let mut rng = Rng::new();
        rng.set_seed(11);
        let mut outer = rng.scoped(101);
        let outer_seed = outer.seed;

        {
            let mut inner = outer.scoped(202);
            let _ = inner.random(10);
        }

        assert_eq!(outer.seed, outer_seed);
        let _ = outer.random(10);
    }
}
