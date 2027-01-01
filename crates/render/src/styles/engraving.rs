//! Engraving: not built yet.

use super::{spirv, Look};
use glam::Vec3;

pub fn look() -> Look {
    Look {
        surface: spirv!("engraving_surface.frag"),
        air: spirv!("engraving_air.frag"),
        glass: None,
        sun: Some(Vec3::new(-0.8, 0.6, 0.25)),
        shapes: |_, _| {},
    }
}
