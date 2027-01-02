//! What lies about in the city for whoever needs it: camps of somebody who was here before you, the
//! fire, and whatever can be found where the city fails.
//!
//! None of it belongs to the city. It is laid on top of it, and the same for everybody.

use crate::hands::held;
use cubit_render::HandPose;
use cubit_world::city::{self, spot, Address, Part};
use cubit_world::measure::cell_origin;
use cubit_world::props::*;
use cubit_world::rng::Rng;
use cubit_world::{Piece, Shape, STADION};
use glam::{DVec3, EulerRot, IVec3, Mat3, Quat, Vec3};
use std::f32::consts::{FRAC_PI_2, TAU};

/// The hall everything begins in.
pub const FIRST: Address = Address { side: 0, hall: 0, storey: 0 };
/// The district in which the one before you left their mark. It is lost when you arrive.
pub const LOST: i32 = 2;
/// A fire cannot be taken closer to a gate than this by cage, in stadia.
pub const CAGES_STOP: i32 = 8;
/// How many strips of linen it takes to carry it.
pub const WRAPS: u32 = 3;

/// A place where somebody has been.
pub struct Camp {
    /// Stadia inward, metres above the street, and across it.
    at: [f64; 3],
    /// Degrees it is turned.
    turn: f32,
    pub title: &'static str,
    /// What they wrote, in paragraphs.
    pub note: &'static [&'static str],
}

pub const CAMPS: [Camp; 3] = [
    Camp {
        at: [1.52, 0.0, 7.0],
        turn: 24.0,
        title: "Left by a lamp",
        note: &[
            "If you can read this, you came in the way I did.",
            "There is nothing to eat where it is clean. The stone takes your warmth and gives none back. And if you stay on the white street for long, something comes to see what is wrong with it. What is wrong with it is you.",
            "So go where it is breaking. Things grow there, and you make less of a difference.",
            "Take the cage behind you. Middle hall, street level, 20 stadia inward. It is dark there now. That was me.",
            "I left another lamp.",
        ],
    },
    Camp {
        at: [20.43, 0.0, -38.0],
        turn: -70.0,
        title: "Left in the dark",
        note: &[
            "The grey caps are food. Everything else here is only useful.",
            "The tall one with the rod is a Measurer. It looks for what is out of place. Put out your lamp and stand still, and it may take you for something broken. If it does find you, it calls a Mender, and a Mender is fast. When it stops and gathers itself, step aside.",
            "It will not hurt you. It feeds you, warms you and closes whatever is open, with gold. I have let it, four times. I cannot remember what I used to like to eat.",
            "There is a fire under the street. A real one. Take the cage down to jasper, at 128 stadia, and walk inward over the red stone.",
        ],
    },
    Camp {
        at: [131.29, FLOOR, 6.0],
        turn: 35.0,
        title: "Left by the fire",
        note: &[
            "We lit this from the last thing that burned outside. Nobody has fed it for years, and it has not gone out.",
            "In here they will keep it exactly this size for ever. Out there is nothing at all, and so nothing to stop it from growing. That is why it has to go out through a gate.",
            "Three strips of linen around a stick will hold it. The cages do not like it. They stop 8 stadia from a gate, and from there you run.",
            "They will all come. I got as far as the last statue. Then I was tired, and it was so kind.",
            "My hands do not shake any more. I hope yours do.",
        ],
    },
];

/// The height of the floor of jasper.
const FLOOR: f64 = -7.0 * STADION - 2.03;
/// Where the fire burns.
/// In front of a wall of red stone, which is what you see of it from far away.
const HEARTH: [f64; 3] = [131.28, FLOOR, -3.0];

pub fn hearth() -> DVec3 {
    FIRST.place(HEARTH)
}

impl Camp {
    pub fn place(&self) -> DVec3 {
        FIRST.place(self.at)
    }

    pub fn lamp(&self) -> DVec3 {
        self.place() + (self.rot() * Vec3::new(0.0, 0.95, -0.9)).as_dvec3()
    }

    fn rot(&self) -> Quat {
        Quat::from_rotation_y(self.turn.to_radians())
    }

    /// A bedroll, a crate with a lamp on it, and a sheet of paper.
    pub fn pieces(&self, from: DVec3, out: &mut Vec<Piece>) {
        let mut b = Builder { at: (self.place() - from).as_vec3(), rot: self.rot(), out };
        b.put(Shape::BLOCK, CLOTH, [-1.1, 0.045, 0.1], [0.42, 0.045, 1.0], Quat::IDENTITY);
        b.put(Shape::BLOCK, CLOTH, [-1.06, 0.12, 0.35], [0.45, 0.03, 0.68], Quat::from_rotation_y(0.09));
        b.put(Shape::COLUMN, CLOTH, [-1.1, 0.20, -0.82], [0.14, 0.40, 0.14], Quat::from_rotation_z(FRAC_PI_2));
        b.chest([0.0, 0.0, -0.9], [0.42, 0.30, 0.32]);
        // What they ate from.
        b.put(Shape::COLUMN, IRON, [0.66, 0.05, -0.42], [0.11, 0.05, 0.11], Quat::IDENTITY);
        b.put(Shape::COLUMN, IRON, [0.66, 0.012, -0.42], [0.15, 0.012, 0.15], Quat::IDENTITY);
        b.lantern([0.16, 0.60, -0.98]);
        b.put(Shape::BLOCK, PAPER, [-0.16, 0.606, -0.84], [0.13, 0.004, 0.18], Quat::from_rotation_y(0.3));
    }
}

/// A fire inside a ring of stones. `time` in seconds.
pub fn fire(from: DVec3, time: f32, out: &mut Vec<Piece>) {
    let mut b = Builder { at: (hearth() - from).as_vec3(), rot: Quat::IDENTITY, out };
    for i in 0..11 {
        let (sin, cos) = (i as f32 / 11.0 * TAU).sin_cos();
        let size = 0.20 + 0.06 * (i as f32 * 2.3).sin();
        b.put(Shape::BLOCK, STONE, [cos * 1.15, size * 0.8, sin * 1.15], [0.26, size, 0.22], Quat::from_euler(EulerRot::YXZ, -(i as f32) / 11.0 * TAU + 0.2, 0.1, 0.06));
    }
    for i in 0..5 {
        let turn = Quat::from_euler(EulerRot::YXZ, i as f32 * 1.26, 0.0, 1.05);
        b.put(Shape::COLUMN, TIMBER, [(i as f32 * 1.26).cos() * 0.35, 0.24, -(i as f32 * 1.26).sin() * 0.35], [0.075, 0.62, 0.075], turn);
    }
    flames(&mut b, Vec3::new(0.0, 0.16, 0.0), 1.15, time);
}

/// Tongues of fire that stand on a place.
fn flames(b: &mut Builder, at: Vec3, size: f32, time: f32) {
    for i in 0..8 {
        let n = i as f32;
        let lick = 0.5 + 0.5 * (time * (5.1 + 0.9 * n) + n * 2.1).sin();
        let tall = size * if i == 0 { 0.78 + 0.22 * lick } else { 0.34 + 0.055 * (n * 1.7).rem_euclid(4.0) + 0.16 * lick };
        let (sin, cos) = (n * 2.4).sin_cos();
        let out = if i == 0 { 0.0 } else { size * (0.15 + 0.05 * n.rem_euclid(3.0)) };
        let turn = Quat::from_euler(EulerRot::YXZ, n * 1.9 + 0.8 * time + 0.5 * (time * 2.3 + n).sin(), 0.10 * (time * 3.1 + n).sin(), 0.08 * (time * 2.7 + n * 1.3).cos());
        let wide = size * if i == 0 { 0.27 } else { 0.17 };
        b.put(TONGUE, FLAME, [at.x + cos * out, at.y + tall, at.z + sin * out], [wide, tall, wide], turn);
    }
}

/// How bright a fire is at this moment, around 1.
pub fn flicker(time: f32) -> f32 {
    1.0 + 0.07 * (time * 9.1).sin() + 0.05 * (time * 14.3 + 1.0).sin() + 0.06 * (time * 3.7 + 2.0).sin()
}

/// A brand in your right hand. Everything is relative to the eyes, `axes` are right, up and back, and
/// `wide` is how much wider than it is the hand is drawn. Returns where it burns.
pub fn brand(hand: &HandPose, axes: Mat3, wide: f32, time: f32, out: &mut Vec<Piece>) -> Vec3 {
    let (hold, along) = held(hand);
    let seen = |p: Vec3| axes * Vec3::new(p.x * wide, p.y * wide, p.z);
    let (hold, up) = (seen(hold), seen(along).normalize());
    let rot = Quat::from_rotation_arc(Vec3::Y, up);
    let mut b = Builder { at: hold, rot, out };
    b.put(Shape::COLUMN, TIMBER, [0.0, 0.03 * wide, 0.0], [0.0105 * wide, 0.16 * wide, 0.0105 * wide], Quat::IDENTITY);
    for (y, tall, lean) in [(0.155, 0.030, 0.10), (0.175, 0.026, -0.12), (0.192, 0.020, 0.06)] {
        b.put(Shape::COLUMN, CLOTH, [0.0, y * wide, 0.0], [0.0155 * wide, tall * wide, 0.0155 * wide], Quat::from_rotation_z(lean));
    }
    let tip = hold + up * 0.18 * wide;
    let mut b = Builder { at: tip, rot: Quat::IDENTITY, out };
    flames(&mut b, Vec3::ZERO, 0.060 * wide, time);
    tip + Vec3::Y * 0.06 * wide
}

/// What can be found.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum What {
    Caps,
    Linen,
    Cell,
}

impl What {
    /// As in "You have no … ".
    pub fn name(self) -> &'static str {
        match self {
            What::Caps => "grey caps",
            What::Linen => "linen",
            What::Cell => "warm cells",
        }
    }

    pub fn one(self) -> &'static str {
        match self {
            What::Caps => "the grey caps",
            What::Linen => "a strip of linen",
            What::Cell => "a cell that is still warm",
        }
    }
}

/// Which find: the one with this number in a cell.
pub type FindId = ([i32; 3], u8);

#[derive(Clone, Copy, Debug)]
pub struct Find {
    pub id: FindId,
    pub what: What,
    /// Somewhere above the ground. What it lies on is looked for when somebody is near.
    pub above: DVec3,
    /// How far the district has to have slipped before it is there.
    pub needs: f32,
    pub turn: f32,
}

const IN_A_STREET: u8 = 10;
const BELOW: u8 = 5;

/// Everything that can ever be found in a cell.
pub fn finds(cell: IVec3) -> Vec<Find> {
    let Some(s) = spot(cell) else { return Vec::new() };
    let below = match s.part {
        Part::Nave if s.local.y == 0 && s.local.z == 0 => false,
        Part::Nave if s.storey == 0 && s.local.y == city::DEPTH && s.local.z == 0 => true,
        Part::Deep(n) if s.local.z == 0 && s.local.y == -(n as i32) * city::FOUNDATION - city::DEEP[n as usize].0 => true,
        _ => return Vec::new(),
    };
    let mut rng = Rng::at(cell, 900);
    let count = if below { BELOW } else { IN_A_STREET };
    (0..count)
        .map(|n| {
            let x = (n as f32 + rng.range(0.1, 0.9)) / count as f32 * STADION as f32;
            // Along the kerbs, where nobody sweeps. Below, anywhere.
            let side = if rng.chance(0.5) { 1.0 } else { -1.0 };
            let z = if below { rng.range(4.0, 78.0) } else { rng.range(24.0, 41.0) } * side;
            let what = [What::Caps, What::Caps, What::Linen, What::Cell][rng.below(4) as usize];
            let needs = if below { 0.0 } else { rng.range(0.3, 0.9) };
            let above = cell_origin(cell) + DVec3::new(x as f64, if below { 28.0 } else { 2.5 }, 0.5 * STADION + z as f64);
            Find { id: (cell.into(), n), what, above, needs, turn: rng.range(0.0, TAU) }
        })
        .collect()
}

/// One that lies at `at`, seen from the camera.
pub fn lying(what: What, at: Vec3, turn: f32, out: &mut Vec<Piece>) {
    let mut b = Builder { at, rot: Quat::from_rotation_y(turn), out };
    match what {
        What::Caps => {
            for (x, z, tall, wide) in [(0.0, 0.0, 0.34, 0.19), (0.24, 0.10, 0.22, 0.13), (-0.16, 0.20, 0.17, 0.11), (0.06, -0.22, 0.13, 0.09)] {
                let lean = Quat::from_euler(EulerRot::XYZ, z * 0.5, 0.0, -x * 0.5);
                b.put(Shape::COLUMN, CLOTH, [x, tall * 0.5, z], [wide * 0.20, tall * 0.5, wide * 0.20], lean);
                b.put(CAP, GROWN, [x * 1.08, tall + wide * 0.2, z * 1.08], [wide, wide * 0.46, wide], lean);
            }
        }
        What::Linen => {
            b.put(Shape::BLOCK, CLOTH, [0.0, 0.035, 0.0], [0.34, 0.035, 0.16], Quat::IDENTITY);
            b.put(Shape::BLOCK, CLOTH, [0.04, 0.095, 0.02], [0.29, 0.028, 0.15], Quat::from_rotation_y(0.12));
            b.put(Shape::COLUMN, CLOTH, [-0.06, 0.18, 0.0], [0.07, 0.17, 0.07], Quat::from_rotation_x(FRAC_PI_2));
        }
        What::Cell => {
            let on_side = Quat::from_rotation_z(FRAC_PI_2);
            b.put(Shape::COLUMN, LANTERN, [0.0, 0.085, 0.0], [0.066, 0.16, 0.066], on_side);
            for x in [-0.15, 0.0, 0.15] {
                b.put(Shape::COLUMN, IRON, [x, 0.085, 0.0], [0.085, if x == 0.0 { 0.015 } else { 0.035 }, 0.085], on_side);
            }
        }
    }
}

/// Puts pieces in a frame of their own.
pub struct Builder<'a> {
    pub at: Vec3,
    pub rot: Quat,
    pub out: &'a mut Vec<Piece>,
}

impl Builder<'_> {
    pub fn put(&mut self, shape: Shape, material: u8, at: [f32; 3], half: [f32; 3], rot: Quat) {
        let seed = (self.out.len() * 7919) as u16;
        let pos = self.at + self.rot * Vec3::from(at);
        self.out.push(Piece { pos, half: half.into(), rot: self.rot * rot, shape, material, seed, part: 0 });
    }

    /// A chest of planks, closed.
    fn chest(&mut self, [x, y, z]: [f32; 3], [wide, tall, deep]: [f32; 3]) {
        let (thick, gap) = (0.014, 0.004);
        let plank = tall / 3.0;
        for i in 0..3 {
            let at = y + plank * (2 * i + 1) as f32 * 0.97;
            for s in [-1.0, 1.0] {
                self.put(Shape::BLOCK, TIMBER, [x, at, z + s * (deep - thick)], [wide - 0.01, plank - gap, thick], Quat::IDENTITY);
                self.put(Shape::BLOCK, TIMBER, [x + s * (wide - thick), at, z], [thick, plank - gap, deep - 2.0 * thick], Quat::IDENTITY);
            }
            let across = deep / 3.0;
            self.put(Shape::BLOCK, TIMBER, [x, y + 2.0 * tall - thick, z + across * (2 * i - 2) as f32], [wide + 0.02, thick, across - gap], Quat::IDENTITY);
        }
        for (sx, sz) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
            self.put(Shape::BLOCK, TIMBER, [x + sx * (wide - 0.03), y + tall * 0.95, z + sz * (deep + 0.008)], [0.035, tall * 0.94, 0.010], Quat::IDENTITY);
        }
        for sx in [-0.5, 0.5] {
            self.put(Shape::BLOCK, IRON, [x + sx * wide, y + tall * 0.95, z + deep + 0.006], [0.018, tall * 0.94, 0.007], Quat::IDENTITY);
        }
    }

    /// Standing on a place.
    fn lantern(&mut self, [x, y, z]: [f32; 3]) {
        self.put(Shape::COLUMN, IRON, [x, y + 0.02, z], [0.095, 0.02, 0.095], Quat::IDENTITY);
        self.put(Shape::COLUMN, LANTERN, [x, y + 0.14, z], [0.062, 0.10, 0.062], Quat::IDENTITY);
        self.put(Shape::COLUMN, IRON, [x, y + 0.26, z], [0.085, 0.022, 0.085], Quat::IDENTITY);
        for (sx, sz) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
            self.put(Shape::COLUMN, IRON, [x + sx * 0.058, y + 0.14, z + sz * 0.058], [0.008, 0.11, 0.008], Quat::IDENTITY);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::body::Body;
    use crate::solid::Solids;
    use cubit_world::stops::{stop_foot, Stop};
    use cubit_world::{Power, Style};

    fn solids() -> Solids {
        Solids::new(Style::PLAYED, Default::default())
    }

    /// Whether a round place is level, free, and not hidden under anything low.
    fn is_level(at: DVec3, around: f64) -> bool {
        let mut s = solids();
        s.has_room(&Body::standing(at + DVec3::Y * 0.02).capsule())
            && (0..8).all(|i| {
                let (sin, cos) = (i as f64 * std::f64::consts::FRAC_PI_4).sin_cos();
                s.floor_under(at + DVec3::new(cos * around, 2.5, sin * around), 6.0).is_some_and(|y| (y - at.y).abs() < 0.03)
            })
    }

    #[test]
    fn camps_and_the_fire_stand_on_level_ground() {
        for c in &CAMPS {
            assert!(is_level(c.place(), 1.6), "{}", c.title);
        }
        assert!(is_level(hearth(), 1.8));
    }

    #[test]
    fn every_note_leads_to_a_cage_that_exists() {
        for (level, g, camp) in [(0, 20, 1), (-1, 128, 2)] {
            let stop = stop_foot(Stop { side: 0, level, hall: 0, g }).expect("a cage");
            let apart = stop.distance(CAMPS[camp].place());
            assert!(apart < if level == 0 { 60.0 } else { 800.0 }, "{apart} m from the cage");
        }
        assert!(stop_foot(Stop { side: 0, level: 0, hall: 0, g: CAGES_STOP }).is_some());
        // The gate that fire is carried to has to be far enough away to run.
        assert!(hearth().distance(CAMPS[2].place()) < 25.0);
        let _ = Power::default();
    }

    #[test]
    fn there_is_something_to_find_where_it_fails_and_it_lies_on_the_ground() {
        let mut s = solids();
        let base = FIRST.base();
        let mut all = [0; 3];
        for g in [16, 18, 19, 20, 22, 129, 130, 131] {
            let cell = base + IVec3::new(5999 - g, if g > 100 { city::DEPTH } else { 0 }, 0);
            let middle = cell_origin(cell) + DVec3::new(92.0, 1.0, 92.0);
            s.has_room(&Body::standing(middle).capsule());
            let found = finds(cell);
            assert!(!found.is_empty(), "nothing at {g}");
            for f in found {
                let floor = s.floor_under(f.above, 40.0).expect("something to lie on");
                all[f.what as usize] += (floor < middle.y + 2.5) as i32;
            }
        }
        // Enough linen for a brand on the way there, and something to eat.
        assert!(all[What::Linen as usize] >= 6 && all[What::Caps as usize] >= 10, "{all:?}");
    }
}
