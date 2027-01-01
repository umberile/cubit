//! How each style is drawn: its shaders, its light and its own shapes.

use crate::meshes::{Meshes, ShapeSet};
use cubit_world::{Shape, Style};
use glam::Vec3;

mod basilica;
mod engraving;
mod lattice;
mod monolith;
mod ossuary;
mod refined;
mod tenebrae;

/// Names a compiled shader: `spirv!("monolith_surface.frag")` is `shaders/monolith/surface.frag`.
macro_rules! spirv {
    ($name:literal) => {
        include_bytes!(concat!(env!("OUT_DIR"), "/", $name, ".spv"))
    };
}
pub(crate) use spirv;

pub struct Look {
    /// Shades surfaces. Writes linear HDR colour, and the world normal as 0..1.
    pub surface: &'static [u8],
    /// The last pass: reads colour, depth, occlusion, bloom and normals, and writes the screen.
    pub air: &'static [u8],
    /// Finds the sunlight in the air, before `air` reads it in place of the normals.
    pub shafts: Option<&'static [u8]>,
    /// Draws some shapes after everything else, with the finished opaque picture to look through.
    pub glass: Option<Glass>,
    /// Shades the player's hands. Only the style the game is made in has any.
    pub hand: Option<&'static [u8]>,
    /// What glows is the gold, which is a negative alpha, and not whatever is brightest.
    pub gilded: bool,
    /// Direction towards a distant light that casts shadows. Need not be normalised.
    pub sun: Option<Vec3>,
    /// Fills the style's own shape slots, from `Shape::OWN`.
    pub shapes: fn(&mut Meshes, &mut ShapeSet),
}

pub struct Glass {
    /// Like `surface`, and can also read the opaque colour (set 0, binding 0) and depth (1).
    pub shader: &'static [u8],
    pub shapes: &'static [Shape],
}

pub fn look(style: Style) -> Look {
    match style {
        Style::Basilica => basilica::look(),
        Style::Monolith => monolith::look(),
        Style::Engraving => engraving::look(),
        Style::Lattice => lattice::look(),
        Style::Ossuary => ossuary::look(),
        Style::Refined => refined::look(),
        Style::Tenebrae => tenebrae::look(),
    }
}
