//! The vocabulary of the city. Everything is assembled from a few shapes, placed as instances.

use glam::{Mat3, Quat, Vec3};

/// Which mesh a piece uses. Shapes fill the box from -1 to +1 and are stretched to a piece's
/// half-size. The first four are shared; each style can define its own in the remaining slots,
/// from `Shape::OWN`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Shape(pub u8);

impl Shape {
    /// A box with a real, constant-width bevel.
    pub const BLOCK: Shape = Shape(0);
    /// A cylinder along Y.
    pub const COLUMN: Shape = Shape(1);
    /// The upper half of a ring in the XY plane, springing from y = -1.
    pub const ARCH: Shape = Shape(2);
    /// A hexagonal prism along Y with a pointed top.
    pub const CRYSTAL: Shape = Shape(3);
    /// The first slot a style may fill with a shape of its own.
    pub const OWN: u8 = 4;
    pub const COUNT: usize = 16;
}

/// One placed shape, relative to its chunk's origin.
#[derive(Clone, Copy, Debug)]
pub struct Piece {
    pub pos: Vec3,
    pub half: Vec3,
    pub rot: Quat,
    pub shape: Shape,
    /// Meaning is up to the style's surface shader.
    pub material: u8,
    pub seed: u16,
    /// What a player can change together, or 0 for what is fixed. See `edits.rs`.
    pub part: u8,
}

impl Piece {
    /// Half-extents of the axis-aligned box around the rotated piece.
    pub fn extent(&self) -> Vec3 {
        let m = Mat3::from_quat(self.rot);
        (m.x_axis * self.half.x).abs()
            + (m.y_axis * self.half.y).abs()
            + (m.z_axis * self.half.z).abs()
    }
}
