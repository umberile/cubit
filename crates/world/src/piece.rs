//! The vocabulary of the city. Everything is assembled from a few shapes, placed as instances.

use glam::{Mat3, Quat, Vec3};

/// Shapes fill the box from -1 to +1 and are stretched to a piece's half-size.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum Shape {
    /// A box with a real, constant-width bevel.
    Block,
    /// A cylinder along Y.
    Column,
    /// The upper half of a ring in the XY plane, springing from y = -1.
    Arch,
    /// A hexagonal prism along Y with a pointed top.
    Crystal,
}

impl Shape {
    pub const COUNT: usize = 4;
}

/// Must match the constants in `crates/render/shaders/scene.frag`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Material {
    Alabaster = 0,
    Gold = 1,
    /// Light with no lamp behind it.
    Glory = 2,
    Jasper = 3,
    Iron = 4,
    Cable = 5,
    Ember = 6,
    Gem = 7,
    StreetGlass = 8,
    Pearl = 9,
}

/// One placed shape, relative to its chunk's origin.
#[derive(Clone, Copy, Debug)]
pub struct Piece {
    pub pos: Vec3,
    pub half: Vec3,
    pub rot: Quat,
    pub shape: Shape,
    pub material: Material,
    pub seed: u16,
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
