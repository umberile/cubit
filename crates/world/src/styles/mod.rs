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

pub use engraving::tenebrae::props;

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
    /// Sheer stone under round arches: what was best in `Monolith` and `Basilica`, around the same
    /// street, bridges and figures as in `Engraving`.
    Tenebrae,
}

impl Style {
    /// The one the game is played in. The others are kept to look at.
    pub const PLAYED: Style = Style::Tenebrae;

    pub const ALL: [Style; 7] = [
        Style::Basilica,
        Style::Monolith,
        Style::Engraving,
        Style::Lattice,
        Style::Ossuary,
        Style::Refined,
        Style::Tenebrae,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Style::Basilica => "Basilica",
            Style::Monolith => "Monolith",
            Style::Engraving => "Engraving",
            Style::Lattice => "Lattice",
            Style::Ossuary => "Ossuary",
            Style::Refined => "Refined Engraving",
            Style::Tenebrae => "Tenebrae",
        }
    }

    /// Whether players can change things here, and whether it has a front towards the open centre.
    pub fn is_whole(self) -> bool {
        matches!(self, Style::Engraving | Style::Refined | Style::Tenebrae)
    }

    /// Emits every piece of one tier that belongs to `cell`. `base` is the cell's minimum corner
    /// relative to the chunk's origin. Not every style has parts that can be changed.
    pub fn build_cell(self, cell: IVec3, tier: u8, base: Vec3, edits: &Edits, out: &mut Vec<Piece>) {
        let Some(spot) = city::spot(cell) else { return };
        if spot.part == city::Part::Heart && !self.is_whole() {
            return;
        }
        match self {
            Style::Basilica => basilica::build_cell(&spot, tier, base, out),
            Style::Monolith => monolith::build_cell(&spot, tier, base, out),
            Style::Engraving | Style::Refined => engraving::build_cell(&spot, tier, base, edits, out),
            Style::Tenebrae => engraving::tenebrae::build_cell(&spot, tier, base, edits, out),
            Style::Lattice => lattice::build_cell(&spot, tier, base, out),
            Style::Ossuary => ossuary::build_cell(&spot, tier, base, out),
        }
    }
}
