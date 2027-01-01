//! What the city looks like. The plan is the same in every style; shapes, materials and detail are
//! not. Each style has one file here, and a matching one in `crates/render/src/styles`.

use crate::city::is_open;
use crate::piece::Piece;
use glam::{IVec3, Vec3};

mod basilica;
mod engraving;
mod lattice;
mod monolith;
mod ossuary;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Style {
    Basilica,
    Monolith,
    Engraving,
    Lattice,
    Ossuary,
    /// The same city as `Engraving`, drawn with wash and gold leaf where that has only lines.
    Illumination,
}

impl Style {
    pub const ALL: [Style; 6] = [
        Style::Basilica,
        Style::Monolith,
        Style::Engraving,
        Style::Lattice,
        Style::Ossuary,
        Style::Illumination,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Style::Basilica => "Basilica",
            Style::Monolith => "Monolith",
            Style::Engraving => "Engraving",
            Style::Lattice => "Lattice",
            Style::Ossuary => "Ossuary",
            Style::Illumination => "Illumination",
        }
    }

    /// Emits every piece of one tier that belongs to `cell`. `base` is the cell's minimum corner
    /// relative to the chunk's origin.
    pub fn build_cell(self, cell: IVec3, tier: u8, base: Vec3, out: &mut Vec<Piece>) {
        if !is_open(cell) {
            return;
        }
        match self {
            Style::Basilica => basilica::build_cell(cell, tier, base, out),
            Style::Monolith => monolith::build_cell(cell, tier, base, out),
            Style::Engraving | Style::Illumination => engraving::build_cell(cell, tier, base, out),
            Style::Lattice => lattice::build_cell(cell, tier, base, out),
            Style::Ossuary => ossuary::build_cell(cell, tier, base, out),
        }
    }
}
