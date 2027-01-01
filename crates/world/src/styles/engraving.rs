//! Engraving: not built yet.

use crate::build::*;
use crate::piece::Piece;
use glam::{IVec3, Vec3};

const STONE: u8 = 0;

pub fn build_cell(cell: IVec3, tier: u8, base: Vec3, out: &mut Vec<Piece>) {
    if tier != 0 {
        return;
    }
    for_walls(cell, tier, base, out, |f, _| f.block(STONE, [0.0, 0.0, -8.0], [LAP, LAP, 8.0]));
    for_floors(cell, tier, base, out, |f, _| f.block(STONE, [0.0, 0.0, -8.0], [LAP, LAP, 8.0]));
}
