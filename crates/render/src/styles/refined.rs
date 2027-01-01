//! Engraving, made playable. Every tone is still made of ink lines on parchment; what changes is
//! where the lines are and how close together. Paths are open, distance is simple, monuments and
//! shadows keep all their density, and a few sacred things are gold.
//!
//! The shapes, the sun and the shaders are Engraving's own. `REFINED` marks where they part ways.

use super::{engraving, spirv, Look};

pub fn look() -> Look {
    Look {
        surface: spirv!("refined_surface.frag"),
        air: spirv!("refined_air.frag"),
        hand: Some(spirv!("refined_hand.frag")),
        gilded: true,
        ..engraving::look()
    }
}
