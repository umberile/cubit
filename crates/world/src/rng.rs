//! Integer hashing. The city must be identical on every machine, so generation never touches
//! `sin`, `cos`, `powf` and friends: their results differ between platforms' maths libraries.
//! Only integer operations, `+ - * /` and `sqrt` are allowed.

use glam::IVec3;

/// The city. Changing this number destroys the world.
pub const CITY_SEED: u64 = 0x0144_0012_0000_2116;

fn mix(mut z: u64) -> u64 {
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// A small deterministic generator (SplitMix64).
pub struct Rng(u64);

impl Rng {
    /// A stream that depends only on a place and a purpose.
    pub fn at(cell: IVec3, salt: u64) -> Self {
        let mut h = mix(CITY_SEED ^ salt.wrapping_mul(0x9e37_79b9_7f4a_7c15));
        for v in [cell.x, cell.y, cell.z] {
            h = mix(h ^ (v as u32 as u64).wrapping_mul(0xd6e8_feb8_6659_fd93));
        }
        Rng(h)
    }

    pub fn next_u32(&mut self) -> u32 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        (mix(self.0) >> 32) as u32
    }

    /// Uniform in `0.0..1.0`.
    pub fn unit(&mut self) -> f32 {
        (self.next_u32() >> 8) as f32 * (1.0 / 16_777_216.0)
    }

    pub fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.unit()
    }

    /// Uniform in `0..n`.
    pub fn below(&mut self, n: u32) -> u32 {
        ((self.next_u32() as u64 * n as u64) >> 32) as u32
    }

    pub fn chance(&mut self, p: f32) -> bool {
        self.unit() < p
    }
}
