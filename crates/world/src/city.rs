//! What is solid and what is open.
//!
//! This version describes one slice of the city: the nave behind an eastern gate, and the
//! unpowered depth beneath it. It will be replaced by the hierarchical plan in docs/DESIGN.md;
//! the rest of the engine only depends on `is_open`.

use crate::measure::HALF_CITY;
use glam::IVec3;

/// The nave has a great transverse arch every this many cells.
pub const BAY: i32 = 4;
/// Height of the nave's lower vault, in cells.
pub const LOWER_VAULT: i32 = 6;
/// Height where the nave widens for the second time.
pub const UPPER_VAULT: i32 = 14;
/// The highest open cell is one below this.
pub const ROOF: i32 = 40;
/// The lowest open cell of the depth under the street.
pub const DEPTH: i32 = -7;
/// The gate is this many cells high.
pub const GATE_HEIGHT: i32 = 3;

/// Cells inward from the eastern wall. The wall itself is 0; outside is negative.
pub fn inward(cell: IVec3) -> i32 {
    HALF_CITY - 1 - cell.x
}

pub fn is_outside(cell: IVec3) -> bool {
    inward(cell) < 0
}

/// Whether this bay of the nave carries a transverse arch.
pub fn is_rib(cell: IVec3) -> bool {
    inward(cell).rem_euclid(BAY) == 2
}

/// Whether a street crosses the nave here.
pub fn is_crossing(cell: IVec3) -> bool {
    let g = inward(cell);
    g > 0 && g.rem_euclid(12) == 8
}

/// Half-width of the nave at a height, in cells either side of the middle row.
pub fn nave_half_width(y: i32) -> i32 {
    match y {
        i32::MIN..LOWER_VAULT => 1,
        LOWER_VAULT..UPPER_VAULT => 2,
        _ => 3,
    }
}

/// True where there is space to be in.
pub fn is_open(cell: IVec3) -> bool {
    let g = inward(cell);
    if g < 0 {
        return true;
    }
    if g == 0 {
        // The gate. It never shuts.
        return cell.z.abs() <= 1 && (0..GATE_HEIGHT).contains(&cell.y);
    }
    if !(DEPTH..ROOF).contains(&cell.y) {
        return false;
    }
    if cell.z.abs() <= nave_half_width(cell.y) {
        return true;
    }
    is_crossing(cell) && cell.z.abs() <= 60 && (-3..10).contains(&cell.y)
}
