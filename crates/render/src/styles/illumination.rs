//! Engraving made restful, like a page of an illuminated manuscript: soft wash for most of what
//! that style hatches, lines kept for the dark, and gold leaf.
//!
//! The shapes and the sun are Engraving's own, and so is most of the surface shader.

use super::{engraving, spirv, Look};

pub fn look() -> Look {
    Look { surface: spirv!("illumination_surface.frag"), air: spirv!("illumination_air.frag"), ..engraving::look() }
}
