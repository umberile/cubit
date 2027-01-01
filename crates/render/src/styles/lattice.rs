//! Lattice: not built yet.

use super::{spirv, Look};
use glam::Vec3;

pub fn look() -> Look {
    Look {
        surface: spirv!("lattice_surface.frag"),
        air: spirv!("lattice_air.frag"),
        glass: None,
        sun: Some(Vec3::new(-0.8, 0.6, 0.25)),
        shapes: |_, _| {},
    }
}
