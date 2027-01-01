//! Tools every style uses to dress the city. The plan (`city.rs`) says where there is space; a
//! style decides what the surfaces around that space are made of.
//!
//! Everything here obeys the rule in `rng.rs`: no trigonometry, so that every machine builds the
//! same city.

use crate::city::{is_open, is_outside, Part, Spot};
use crate::measure::CELL;
use crate::piece::{Piece, Shape};
use crate::rng::Rng;
use glam::{IVec3, Quat, Vec3};

/// Half a cell.
pub const H: f32 = CELL / 2.0;
/// Half-size of slabs that must meet their neighbours without a crack.
pub const LAP: f32 = H + 0.2;
/// 1/sqrt(2), written out so that no trigonometry is involved.
pub const R2: f32 = std::f32::consts::FRAC_1_SQRT_2;

/// Turns a shape that faces along Z to face along the nave instead.
pub const ALONG_NAVE: Quat = Quat::from_xyzw(0.0, R2, 0.0, R2);
/// Lays an upright shape on its side, along local X.
pub const LYING: Quat = Quat::from_xyzw(0.0, 0.0, R2, R2);

/// Half-width of the street, in metres. Its top is at y = 0. Every style keeps this.
pub const STREET_HALF: f32 = 46.0;
/// How far the walkway at the foot of each nave wall reaches out. Every style keeps this.
pub const WALKWAY: f32 = 34.0;
/// Distance of the great columns from the middle of the nave.
pub const COLUMN_Z: f32 = 150.0;

/// Builds pieces in a local frame. On walls: X along the surface, Y up it, Z out of it, with the
/// origin in the middle of the cell's face.
pub struct Frame<'a> {
    pub out: &'a mut Vec<Piece>,
    pub origin: Vec3,
    pub rot: Quat,
    pub rng: Rng,
    /// Goes with the material, in its upper four bits.
    pub mark: u8,
    /// What it is part of. See `Piece::part`.
    pub part: u8,
}

impl Frame<'_> {
    pub fn put(&mut self, shape: Shape, material: impl Into<u8>, at: [f32; 3], half: [f32; 3]) {
        self.put_rot(shape, material, at, half, Quat::IDENTITY);
    }

    pub fn put_rot(&mut self, shape: Shape, material: impl Into<u8>, at: [f32; 3], half: [f32; 3], rot: Quat) {
        self.out.push(Piece {
            pos: self.origin + self.rot * Vec3::from(at),
            half: half.into(),
            rot: self.rot * rot,
            shape,
            material: material.into() | self.mark << 4,
            seed: self.rng.next_u32() as u16,
            part: self.part,
        });
    }

    pub fn block(&mut self, m: impl Into<u8>, at: [f32; 3], half: [f32; 3]) {
        self.put(Shape::BLOCK, m, at, half);
    }

    /// A half ring whose feet stand at height `spring`.
    pub fn arch(&mut self, m: impl Into<u8>, u: f32, spring: f32, n: f32, radius: f32, depth: f32) {
        self.put(Shape::ARCH, m, [u, spring + radius / 2.0, n], [radius, radius / 2.0, depth]);
    }

    /// A round bar between two points.
    pub fn bar(&mut self, m: impl Into<u8>, a: Vec3, b: Vec3, radius: f32) {
        let d = b - a;
        let len = d.length();
        let rot = Quat::from_rotation_arc(Vec3::Y, d / len);
        // A little overlap hides the joints between segments.
        self.put_rot(Shape::COLUMN, m, ((a + b) / 2.0).into(), [radius, len / 2.0 + radius * 0.3, radius], rot);
    }

    /// A slack cable. A parabola is close enough to a catenary and needs no `cosh`.
    pub fn cable(&mut self, m: impl Into<u8> + Copy, a: Vec3, b: Vec3, sag: f32, radius: f32, segments: u32) {
        let point = |i: u32| {
            let t = i as f32 / segments as f32;
            a + (b - a) * t - Vec3::Y * (sag * 4.0 * t * (1.0 - t))
        };
        for i in 0..segments {
            self.bar(m, point(i), point(i + 1), radius);
        }
    }
}

/// Calls `dress` once for each side of an open cell that has a solid neighbour. The second
/// argument says which side: 0 south, 1 north, 2 east, 3 west.
pub fn for_walls(spot: &Spot, tier: u8, base: Vec3, out: &mut Vec<Piece>, mut dress: impl FnMut(&mut Frame, u64)) {
    let cell = spot.cell;
    let walls = [
        (IVec3::Z, Quat::from_xyzw(0.0, 1.0, 0.0, 0.0)),
        (IVec3::NEG_Z, Quat::IDENTITY),
        (IVec3::X, Quat::from_xyzw(0.0, -R2, 0.0, R2)),
        (IVec3::NEG_X, Quat::from_xyzw(0.0, R2, 0.0, R2)),
    ];
    for (i, (dir, rot)) in walls.into_iter().enumerate() {
        // The open centre has only the front of the city, which faces it.
        if is_open(cell + dir) || i != 2 && spot.part == Part::Heart {
            continue;
        }
        let mut f = Frame {
            origin: base + Vec3::splat(H) + dir.as_vec3() * H,
            rot,
            rng: Rng::at(cell, 100 + i as u64 * 10 + tier as u64),
            out,
            mark: 0,
            part: 0,
        };
        dress(&mut f, i as u64);
    }
}

/// Calls `dress` for the floor (false) and ceiling (true) of an open cell, where they exist.
/// Local Z points into the open space.
pub fn for_floors(spot: &Spot, tier: u8, base: Vec3, out: &mut Vec<Piece>, mut dress: impl FnMut(&mut Frame, bool)) {
    let cell = spot.cell;
    for (i, (dir, rot)) in [
        (IVec3::NEG_Y, Quat::from_xyzw(-R2, 0.0, 0.0, R2)),
        (IVec3::Y, Quat::from_xyzw(R2, 0.0, 0.0, R2)),
    ]
    .into_iter()
    .enumerate()
    {
        if is_outside(cell) || spot.part == Part::Heart || is_open(cell + dir) {
            continue;
        }
        let mut f = Frame {
            origin: base + Vec3::splat(H) + dir.as_vec3() * H,
            rot,
            rng: Rng::at(cell, 200 + i as u64 * 10 + tier as u64),
            out,
            mark: 0,
            part: 0,
        };
        dress(&mut f, i == 1);
    }
}

/// A frame at the centre of a cell, aligned with the world, for structures that stand free.
pub fn free_frame<'a>(spot: &Spot, tier: u8, base: Vec3, out: &'a mut Vec<Piece>) -> Frame<'a> {
    Frame { origin: base + Vec3::splat(H), rot: Quat::IDENTITY, rng: Rng::at(spot.cell, 300 + tier as u64), out, mark: 0, part: 0 }
}
