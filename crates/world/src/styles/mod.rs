//! What the city looks like. The plan is the same in every style; shapes, materials and detail are
//! not. Each style has one file here, and a matching one in `crates/render/src/styles`.

use crate::city;
use crate::edits::Edits;
use crate::piece::Piece;
use glam::{IVec3, Vec3};

mod basilica;
mod cage;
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
    /// The same city as `Engraving`, with its lines placed so that it can be played in for hours.
    Refined,
}

impl Style {
    pub const ALL: [Style; 6] = [
        Style::Basilica,
        Style::Monolith,
        Style::Engraving,
        Style::Lattice,
        Style::Ossuary,
        Style::Refined,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Style::Basilica => "Basilica",
            Style::Monolith => "Monolith",
            Style::Engraving => "Engraving",
            Style::Lattice => "Lattice",
            Style::Ossuary => "Ossuary",
            Style::Refined => "Refined Engraving",
        }
    }

    /// Emits every piece of one tier that belongs to `cell`. `base` is the cell's minimum corner
    /// relative to the chunk's origin. Only the engraved city has parts that can be changed.
    pub fn build_cell(self, cell: IVec3, tier: u8, base: Vec3, edits: &Edits, out: &mut Vec<Piece>) {
        let Some(spot) = city::spot(cell) else { return };
        // Only the engraved city has a front towards the open centre.
        if spot.part == city::Part::Heart && !matches!(self, Style::Engraving | Style::Refined) {
            return;
        }
        match self {
            Style::Basilica => basilica::build_cell(&spot, tier, base, out),
            Style::Monolith => monolith::build_cell(&spot, tier, base, out),
            Style::Engraving | Style::Refined => engraving::build_cell(&spot, tier, base, edits, out),
            Style::Lattice => lattice::build_cell(&spot, tier, base, out),
            Style::Ossuary => ossuary::build_cell(&spot, tier, base, out),
        }
    }
}
