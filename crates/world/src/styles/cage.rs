//! The cage that takes you from place to place, in every style: a birdcage for one person, on a
//! chain over two pulleys, and the treadwheel that lifts it. Nobody walks in the wheel.
//!
//! Its pieces come last in their cell and have random numbers of their own, so that nothing else in
//! the city knows about them.

use crate::build::*;
use crate::city::Spot;
use crate::piece::{Piece, Shape};
use crate::rng::Rng;
use crate::stops::{stop_in, DAIS, PLACE};
use crate::styles::Style;
use glam::{Quat, Vec3};

/// What it is made of.
pub struct Kit {
    pub style: Style,
    pub iron: u8,
    pub timber: u8,
    pub stone: u8,
    /// Whatever the style has for these. Both can also be made from columns.
    pub chain: Option<Shape>,
    pub wheel: Option<Shape>,
}

/// Corners of an octagon with a side towards +Z, from the left end of that side around the back.
const AROUND: [[f32; 2]; 8] = [
    [-0.3827, 0.9239],
    [-0.9239, 0.3827],
    [-0.9239, -0.3827],
    [-0.3827, -0.9239],
    [0.3827, -0.9239],
    [0.9239, -0.3827],
    [0.9239, 0.3827],
    [0.3827, 0.9239],
];
/// From the middle to a corner.
const WIDE: f32 = 1.6;
/// Heights: the floor, the rail, the head of the door, and where the bars bend inward.
const FLOOR: f32 = 0.3;
const RAIL: f32 = 1.4;
const DOOR: f32 = 2.6;
const EAVES: f32 = 3.5;
const CROWN: f32 = 5.0;

/// Builds the cage, if one stands in this cell.
pub fn build(spot: &Spot, tier: u8, base: Vec3, out: &mut Vec<Piece>, kit: &Kit, mark: u8) {
    if tier != 2 {
        return;
    }
    let Some(stop) = stop_in(spot) else { return };
    let rise = stop.rise(kit.style) as f32;
    let up = if stop.level < 0 { DAIS as f32 + rise } else { rise };
    let mut f = Frame {
        origin: base + Vec3::new(H + PLACE[0], up, H + PLACE[1]),
        rot: Quat::IDENTITY,
        rng: Rng::at(spot.cell, 900),
        out,
        mark,
        part: 0,
    };
    if stop.level < 0 {
        // The ground down here is rough, so it stands on steps.
        let deep = 2.5 + rise;
        for i in 0..5 {
            let (low, wide) = (i as f32 * 0.3, i as f32 * 0.5);
            f.block(kit.stone, [0.0, -(low + deep) / 2.0, -2.6], [4.6 + wide, (deep - low) / 2.0, 7.4 + wide]);
        }
    }
    cage(&mut f, kit);
    gallows(&mut f, kit);
}

fn cage(f: &mut Frame, kit: &Kit) {
    let at = |i: usize, wide: f32, y: f32| Vec3::new(AROUND[i % 8][0] * wide, y, AROUND[i % 8][1] * wide);
    f.put(Shape::COLUMN, kit.iron, [0.0, FLOOR - 0.05, 0.0], [WIDE + 0.04, 0.09, WIDE + 0.04]);
    for i in 0..8 {
        f.bar(kit.iron, at(i, WIDE, FLOOR), at(i, WIDE, EAVES), 0.07);
        // The bars bend inward and meet under the crown.
        f.bar(kit.iron, at(i, WIDE, EAVES), at(i, WIDE * 0.72, EAVES + 0.9), 0.06);
        f.bar(kit.iron, at(i, WIDE * 0.72, EAVES + 0.9), at(i, 0.2, CROWN), 0.06);
        for y in [DOOR, EAVES] {
            f.bar(kit.iron, at(i, WIDE, y), at(i + 1, WIDE, y), 0.055);
        }
        // Between the last corner and the first is the door.
        let way_in = i == 7;
        for t in [1.0 / 3.0, 2.0 / 3.0] {
            let foot = at(i, WIDE, if way_in { DOOR } else { FLOOR }).lerp(at(i + 1, WIDE, if way_in { DOOR } else { FLOOR }), t);
            f.bar(kit.iron, foot, foot.with_y(EAVES), 0.035);
        }
        if !way_in {
            f.bar(kit.iron, at(i, WIDE, RAIL), at(i + 1, WIDE, RAIL), 0.05);
        }
    }
    // The door stands open.
    let hinge = at(7, WIDE, 0.0) + Vec3::new(0.08, 0.0, 0.08);
    let leaf = Vec3::new(0.61, 0.0, 0.92);
    for (t, thick) in [(0.0, 0.05), (0.36, 0.03), (0.72, 0.03), (1.08, 0.05)] {
        let foot = hinge + leaf * t;
        f.bar(kit.iron, foot.with_y(FLOOR + 0.1), foot.with_y(DOOR - 0.1), thick);
    }
    for y in [FLOOR + 0.1, RAIL, DOOR - 0.1] {
        f.bar(kit.iron, hinge.with_y(y), (hinge + leaf * 1.08).with_y(y), 0.045);
    }
    f.put(Shape::COLUMN, kit.iron, [0.0, CROWN, 0.0], [0.34, 0.12, 0.34]);
    f.put(Shape::COLUMN, kit.iron, [0.0, CROWN + 0.3, 0.0], [0.12, 0.3, 0.12]);
}

/// Two posts with an arm each, and the wheel between them. Large enough to be told from afar for
/// what it is.
fn gallows(f: &mut Frame, kit: &Kit) {
    /// Where the posts stand, and where the chain turns down to the wheel.
    const BACK: f32 = -6.0;
    const TURNS: f32 = -2.9;
    const HIGH: f32 = 13.0;
    const AXLE: f32 = 3.5;
    f.block(kit.stone, [0.0, 0.25, BACK], [2.9, 0.25, 3.2]);
    for s in [-1.0, 1.0] {
        let x = s * 1.7;
        f.block(kit.timber, [x, 7.3, BACK], [0.42, 7.3, 0.46]);
        f.block(kit.timber, [x, HIGH, -3.1], [0.34, 0.44, 4.7]);
        let (from, to) = (Vec3::new(x, 8.0, BACK), Vec3::new(x, HIGH, -1.4));
        let rot = Quat::from_rotation_arc(Vec3::Y, (to - from).normalize());
        f.put_rot(Shape::BLOCK, kit.timber, ((from + to) / 2.0).into(), [0.28, (to - from).length() / 2.0, 0.28], rot);
        // Shoes of iron, and a cap against a rain that never comes.
        f.block(kit.iron, [x, 1.0, BACK], [0.5, 0.5, 0.54]);
        f.block(kit.iron, [x, 14.7, BACK], [0.52, 0.12, 0.56]);
    }
    for (y, z) in [(HIGH, 0.0), (HIGH, TURNS), (AXLE, BACK)] {
        f.bar(kit.iron, Vec3::new(-2.2, y, z), Vec3::new(2.2, y, z), 0.12);
    }
    f.block(kit.timber, [0.0, 10.2, BACK], [1.6, 0.3, 0.32]);
    wheel(f, kit, kit.timber, [0.0, AXLE, BACK], 2.9, 1.0);
    wheel(f, kit, kit.iron, [0.0, HIGH, 0.0], 0.55, 0.18);
    wheel(f, kit, kit.iron, [0.0, HIGH, TURNS], 0.55, 0.18);
    chain(f, kit, Vec3::new(0.0, CROWN + 0.55, 0.0), Vec3::new(0.0, HIGH - 0.4, 0.0));
    chain(f, kit, Vec3::new(0.0, HIGH + 0.55, TURNS), Vec3::new(0.0, HIGH + 0.55, 0.0));
    chain(f, kit, Vec3::new(0.0, AXLE + 0.4, TURNS - 0.15), Vec3::new(0.0, HIGH, TURNS - 0.15));
}

/// On an axle along X.
fn wheel(f: &mut Frame, kit: &Kit, m: u8, at: [f32; 3], radius: f32, deep: f32) {
    match kit.wheel {
        Some(shape) => f.put_rot(shape, m, at, [radius, radius, deep], ALONG_NAVE),
        None => f.put_rot(Shape::COLUMN, m, at, [radius, deep, radius], LYING),
    }
}

/// From `a` to `b`, which must not be right below it.
fn chain(f: &mut Frame, kit: &Kit, a: Vec3, b: Vec3) {
    let Some(shape) = kit.chain else { return f.bar(kit.iron, a, b, 0.07) };
    // Seven links to a piece, and no link longer than an arm.
    let d = b - a;
    let count = (d.length() / 2.2).ceil();
    let rot = Quat::from_rotation_arc(Vec3::Y, d.normalize());
    for i in 0..count as i32 {
        let middle = a + d * ((i as f32 + 0.5) / count);
        f.put_rot(shape, kit.iron, middle.into(), [0.14, d.length() / count / 2.0, 0.14], rot);
    }
}
