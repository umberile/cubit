//! Units and dimensions, after Revelation 21: a cube 12,000 stadia on a side.
//!
//! Positions in the world are `f64` metres. At the far corner of the city an `f64` still resolves
//! well under a micrometre; an `f32` would only resolve about 12 cm. `f32` is used only for things
//! measured relative to a nearby origin (a chunk, or the camera).
//!
//! Axes: +X is east, +Y is up, +Z is south. The origin is the centre of the city at street level.

use glam::{DVec3, IVec3};

/// One cubit in metres.
pub const CUBIT: f64 = 0.4625;
/// One stadion is 400 cubits: 185 m. It is the edge of a grid cell.
pub const STADION: f64 = 400.0 * CUBIT;
/// The same length for chunk-local maths.
pub const CELL: f32 = 185.0;

/// Length of the city's edge, in stadia.
pub const CITY_STADIA: i32 = 12_000;
/// Distance from the centre to an outer wall, in stadia.
pub const HALF_CITY: i32 = CITY_STADIA / 2;
/// The twelve foundations fill the bottom 144 stadia, below street level.
pub const FOUNDATION_STADIA: i32 = 144;

/// World position of a cell's minimum corner.
///
/// Cells are centred on Z = 0 so that a hall can have a middle row.
pub fn cell_origin(cell: IVec3) -> DVec3 {
    DVec3::new(
        cell.x as f64 * STADION,
        cell.y as f64 * STADION,
        (cell.z as f64 - 0.5) * STADION,
    )
}

/// The cell containing a world position.
pub fn cell_at(pos: DVec3) -> IVec3 {
    DVec3::new(pos.x / STADION, pos.y / STADION, pos.z / STADION + 0.5)
        .floor()
        .as_ivec3()
}
