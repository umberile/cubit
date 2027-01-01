//! Sheer stone under round arches, in one hard light and a warm one. It took the calm of Monolith and
//! the arches and the glow of Basilica, and keeps the figures, the bridges and the sun of Engraving.

use super::{engraving, monolith, spirv, Look};
use crate::meshes::{Meshes, ShapeSet};

pub fn look() -> Look {
    Look {
        surface: spirv!("tenebrae_surface.frag"),
        air: spirv!("tenebrae_air.frag"),
        hand: Some(spirv!("tenebrae_hand.frag")),
        shapes,
        ..engraving::look()
    }
}

/// Engraving's, but its figures are cut from one block, and there are orbs.
fn shapes(m: &mut Meshes, set: &mut ShapeSet) {
    (engraving::look().shapes)(m, set);
    set.define(m, engraving::ANGEL, engraving::carved_angel);
    set.define_far(m, engraving::ANGEL, |m| engraving::distant_figure(m, glam::Vec3::ZERO, glam::Vec3::ONE));
    set.define(m, engraving::COLOSSUS, |m| engraving::carved_colossus(m, [34, 72, 24]));
    set.define_far(m, engraving::COLOSSUS, |m| engraving::carved_colossus(m, [18, 34, 13]));
    set.define(m, engraving::ORB, |m| monolith::sphere(m, 128, 64));
    set.define_far(m, engraving::ORB, |m| monolith::sphere(m, 64, 32));
}
