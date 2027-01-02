//! Engraving: ranks of winged figures in deep arcades, rusticated masonry and giants who hold up
//! the vault with their wings, over an underlayer of stairs, chains and prison machinery.
//!
//! Everything is built for raking light: what matters is not the surface of a wall but how far
//! things stand out of it, and how dark it gets behind them.

use crate::build::*;
use crate::city::{self, is_open, Part, Spot};
use crate::edits::Edits;
use crate::measure::CELL;
use crate::piece::{Piece, Shape};
use crate::rng::Rng;
use crate::stops::stop_in;
use crate::styles::cage::{self, Kit};
use crate::styles::Style;
use glam::{IVec3, Quat, Vec3};
use Material::*;

pub mod tenebrae;
mod works;

/// Must match the constants in `crates/render/shaders/engraving/surface.frag`.
#[derive(Clone, Copy)]
#[repr(u8)]
enum Material {
    /// Smooth masonry with fine joints.
    Ashlar = 0,
    /// Rusticated masonry: every block bulges.
    Rock = 1,
    Figure = 2,
    Feather = 3,
    Street = 4,
    /// The one thing printed in red.
    Jasper = 5,
    Iron = 6,
    Timber = 7,
    /// Bare paper, or a gold halo in the refined version.
    Light = 8,
    /// Only in Tenebrae: a main that still carries power.
    Ember = 9,
    /// Only in Tenebrae: what the reserve of the city is kept in.
    Vessel = 10,
    /// Only in Tenebrae, and only on what moves. See `props`.
    Flame = 11,
    Cap = 12,
    Cloth = 13,
}

impl From<Material> for u8 {
    fn from(m: Material) -> u8 {
        m as u8
    }
}

// Must match the slots in `crates/render/src/styles/engraving.rs`.
/// A robed giant.
const COLOSSUS: Shape = Shape(4);
/// One raised wing, in the XY plane. The shoulder is at the lower left.
const WING: Shape = Shape(5);
/// A winged figure facing +Z.
const ANGEL: Shape = Shape(6);
/// Six of them in a row along X.
const CHOIR: Shape = Shape(7);
/// Half a wheel of figures; the same outline as `Shape::ARCH`.
const ROSE: Shape = Shape(8);
/// A wall with a pointed opening down to the floor.
const POINTED: Shape = Shape(9);
/// A wall with a round opening.
const ROUND: Shape = Shape(10);
/// Steps rising towards +X.
const STAIR: Shape = Shape(11);
/// A ramp rising towards +X.
const WEDGE: Shape = Shape(12);
const CHAIN: Shape = Shape(13);
const WHEEL: Shape = Shape(14);
const CAGE: Shape = Shape(15);
/// Smooth, and exactly round when its three half-sizes are equal. Only in Tenebrae, which has no wheels
/// of figures.
const ORB: Shape = ROSE;

/// Turns a shape to face the other way.
const ABOUT: Quat = Quat::from_xyzw(0.0, 1.0, 0.0, 0.0);
const UPSIDE_DOWN: Quat = Quat::from_xyzw(1.0, 0.0, 0.0, 0.0);
/// Turns X into Z: shapes that rise along X then rise out of a wall.
const INTO_WALL: Quat = Quat::from_xyzw(0.0, R2, 0.0, R2);

/// Back wall of the deep recesses, behind the face of a wall.
const RECESS: f32 = 78.0;

pub fn build_cell(spot: &Spot, tier: u8, base: Vec3, edits: &Edits, out: &mut Vec<Piece>) {
    let (cell, start) = (spot.local, out.len());
    // Away from the nave the shader cannot know where the walls are, and is told.
    let marked = matches!(spot.part, Part::Court | Part::Chasm | Part::Deep(_));
    for_walls(spot, tier, base, out, |f, side| {
        f.mark = if marked { side as u8 + 1 } else { 0 };
        let wall = Wall { spot, cell, side };
        if city::is_outside(cell) || spot.part == Part::Heart {
            outer_wall(f, cell, tier);
        } else if cell.y >= 0 {
            upper_wall(f, &wall, tier);
        } else {
            lower_wall(f, &wall, tier);
        }
    });
    for_floors(spot, tier, base, out, |f, ceiling| {
        f.mark = if marked { 5 } else { 0 };
        floor(f, spot, ceiling, tier)
    });
    if !city::is_outside(cell) && spot.part != Part::Heart {
        let mut f = free_frame(spot, tier, base, out);
        f.mark = if marked { 5 } else { 0 };
        nave(&mut f, spot, tier);
        works::build(spot, tier, base, edits, out, start);
        let kit = Kit {
            style: Style::Engraving,
            iron: Iron as u8,
            timber: Timber as u8,
            stone: Ashlar as u8,
            chain: Some(CHAIN),
            wheel: Some(WHEEL),
        };
        cage::build(spot, tier, base, out, &kit, if marked { 5 } else { 0 });
    }
}

/// The higher, the fewer figures. Everyone is there at the street, and hardly anyone at the top.
fn peopled(spot: &Spot, salt: u64) -> bool {
    spot.storey == 0 || Rng::at(bay(spot), 70 + salt).below(12) as i32 >= spot.storey / 13
}

/// Four cells along and across, one high: what is decided once for a stretch of wall.
fn bay(spot: &Spot) -> IVec3 {
    let c = spot.cell;
    IVec3::new(city::inward(c).div_euclid(city::BAY), c.y, c.z.div_euclid(4))
}

/// Red is only under the street.
fn flesh(spot: &Spot) -> Material {
    if spot.storey == 0 && spot.cell.y >= -12 { Jasper } else { Rock }
}

/// One side of one cell.
struct Wall<'a> {
    spot: &'a Spot,
    /// As seen from its hall.
    cell: IVec3,
    side: u64,
}

impl Wall<'_> {
    /// Whether this wall continues on the storey `dy` above.
    fn continues(&self, dy: i32) -> bool {
        let behind = [IVec3::Z, IVec3::NEG_Z, IVec3::X, IVec3::NEG_X][self.side as usize];
        let c = self.spot.cell + IVec3::Y * dy;
        is_open(c) && !is_open(c + behind)
    }

    /// A number shared by four bays of a storey, so that walls have rhythm instead of noise.
    fn theme(&self, count: u32) -> u32 {
        Rng::at(bay(self.spot), 7 + self.side).below(count)
    }

    /// Part of the open southern side of the high nave.
    fn is_window(&self) -> bool {
        self.cell.y >= city::LOWER_VAULT && self.side == 0 && self.in_nave()
    }

    /// Along the nave rather than in one of the streets that cross it.
    fn in_nave(&self) -> bool {
        self.cell.z.abs() <= city::nave_half_width(self.cell.y)
    }
}

// ---------------------------------------------------------------------------------------------
// The upper city: storeys of deep arcades, filled with ranks.

/// What one storey of the upper wall is, counted from the street.
enum Storey {
    Podium,
    Frieze,
    /// The lower and upper half of an arcade two cells tall.
    Lower,
    Upper,
}

fn storey(y: i32) -> Storey {
    match y {
        0 => Storey::Podium,
        3 => Storey::Frieze,
        1 | 4 => Storey::Lower,
        2 | 5 => Storey::Upper,
        _ if y % 2 == 0 => Storey::Lower,
        _ => Storey::Upper,
    }
}

fn upper_wall(f: &mut Frame, w: &Wall, tier: u8) {
    if w.is_window() {
        return window(f, w, tier);
    }
    buttress(f, w, tier);
    let crowd = peopled(w.spot, w.side);
    if w.spot.part == Part::Street && w.cell.z.abs() > 14 {
        // Deep in the side streets the stalls are empty.
        if tier == 0 {
            f.put(POINTED, Ashlar, [0.0, 0.0, -11.0], [LAP, LAP, 11.0]);
            f.block(Rock, [0.0, 0.0, -RECESS - 4.0], [LAP, LAP, 6.0]);
        }
        return;
    }
    match storey(w.cell.y) {
        Storey::Podium => podium(f, tier),
        Storey::Frieze => frieze(f, tier, crowd),
        Storey::Lower if w.continues(1) => arcade(f, w, tier, crowd),
        Storey::Upper if w.continues(-1) => {}
        _ => frieze(f, tier, crowd),
    }
}

/// The great pier at the edge of every bay, stepping back as it climbs.
fn buttress(f: &mut Frame, w: &Wall, tier: u8) {
    let y = w.cell.y;
    let step = match y {
        0 => 0.0,
        1..=2 => 3.0,
        3..=5 => 6.0,
        _ => 2.0 + (y % 8) as f32,
    };
    let (wide, deep) = (17.0 - step, 15.0 - step);
    match tier {
        0 => {
            f.block(Rock, [-H, 0.0, (deep - RECESS) / 2.0], [wide, LAP, (deep + RECESS) / 2.0]);
            f.block(Ashlar, [0.0, H - 4.0, -8.0], [LAP, 4.0, 17.0 - step * 0.5]);
        }
        1 => {
            // Sloping shoulders where it steps back, and a figure under a canopy.
            f.put_rot(WEDGE, Ashlar, [-H, -H + 12.0, deep + 2.0], [3.0, 12.0, wide - 2.0], INTO_WALL * ABOUT);
            f.put(ANGEL, Figure, [-H, -14.0, deep + 4.0], [10.0, 34.0, 8.0]);
            f.block(Ashlar, [-H, -52.0, deep + 3.0], [9.0, 4.0, 8.0]);
            f.block(Ashlar, [-H, 27.0, deep + 4.0], [10.0, 3.0, 9.0]);
            f.put(Shape::CRYSTAL, Ashlar, [-H, 44.0, deep + 4.0], [7.0, 16.0, 7.0]);
            // Corbels under the cornice.
            for i in 0..11 {
                f.block(Ashlar, [-H + 25.0 + i as f32 * 13.5, H - 12.0, 5.0 - step * 0.5], [2.6, 4.5, 4.0]);
            }
        }
        _ => {
            for i in 0..40 {
                let u = -H + (i as f32 + 0.5) * CELL / 40.0;
                f.block(Ashlar, [u, H + 0.7, 7.5 - step * 0.5], [0.3, 0.7, 0.3]);
            }
            f.block(Ashlar, [0.0, H + 1.55, 7.5 - step * 0.5], [H, 0.18, 0.5]);
        }
    }
}

/// The southern side of the high nave has no wall, only an arcade eight storeys tall with nothing
/// behind it. This is where the sun comes in, so nothing here may be deep.
fn window(f: &mut Frame, w: &Wall, tier: u8) {
    let bay = city::inward(w.cell).rem_euclid(city::BAY);
    let level = (w.cell.y - city::LOWER_VAULT) % 8;
    if tier != 0 {
        return;
    }
    if bay == 3 {
        for (u, r) in [(0.0, 9.0), (-13.0, 5.0), (13.0, 5.0)] {
            f.put(Shape::COLUMN, Ashlar, [u, 0.0, 0.0], [r, LAP, r]);
        }
        f.block(Ashlar, [0.0, H - 4.0, 0.0], [22.0, 4.0, 11.0]);
    }
    if bay == 1 && level == 6 {
        f.arch(Ashlar, 0.0, -H, 0.0, 2.0 * CELL, 7.0);
    }
    if level == 0 {
        f.block(Ashlar, [0.0, -H + 4.0, 0.0], [LAP, 5.0, 8.0]);
        f.put(CHOIR, Figure, [0.0, -H + 31.0, 0.0], [H, 23.0, 6.0]);
    }
}

/// Something to stand on inside an open arch. Without it, a slit at the foot of the wall shows the
/// nothing behind it, and lets people fall out of the city.
fn sill(f: &mut Frame) {
    let deep = (RECESS + 10.0) / 2.0;
    f.block(Rock, [0.0, -H - 3.0, -deep], [LAP, 3.0, deep]);
}

/// Street level: round arches, black inside.
fn podium(f: &mut Frame, tier: u8) {
    match tier {
        0 => {
            f.put(ROUND, Rock, [0.0, 0.0, -14.0], [LAP, LAP, 14.0]);
            f.block(Rock, [0.0, 0.0, -RECESS - 4.0], [LAP, LAP, 6.0]);
            f.put(ROUND, Ashlar, [0.0, -12.0, -52.0], [66.0, H - 12.0, 8.0]);
            sill(f);
        }
        1 => {
            f.put_rot(STAIR, Ashlar, [0.0, -H + 6.0, -18.0], [14.0, 6.0, 58.0], INTO_WALL);
            for s in [-1.0, 1.0] {
                f.block(Ashlar, [s * 61.0, -H + 7.0, -4.0], [4.5, 7.0, 7.0]);
                f.put(ANGEL, Figure, [s * 61.0, -H + 29.0, -4.0], [7.0, 15.5, 5.5]);
            }
        }
        _ => {
            // Doors, a little too tall for anyone who lived here, and blind windows above them.
            for s in [-1.0, 1.0] {
                f.block(Ashlar, [s * 68.0, -H + 0.3, 1.0], [2.6, 0.3, 1.6]);
                f.put(POINTED, Ashlar, [s * 68.0, -H + 4.0, 0.5], [2.4, 4.0, 0.9]);
                f.block(Timber, [s * 68.0, -H + 3.2, 0.1], [1.8, 3.2, 0.3]);
                for i in 1..6 {
                    f.put(POINTED, Ashlar, [s * 68.0, -H + 4.0 + i as f32 * 16.0, 0.4], [1.8, 3.4, 0.8]);
                }
            }
        }
    }
}

/// A band of wall with a row of figures, each in an arch of its own.
fn frieze(f: &mut Frame, tier: u8, crowd: bool) {
    match tier {
        0 => {
            f.block(Ashlar, [0.0, 0.0, -30.0], [LAP, LAP, 8.0]);
            f.block(Rock, [0.0, -H + 24.0, -12.0], [LAP, 24.0, 12.0]);
            f.block(Ashlar, [0.0, H - 20.0, -12.0], [LAP, 16.0, 12.0]);
            for i in 0..4 {
                f.put(POINTED, Ashlar, [-H + (i as f32 + 0.5) * CELL / 4.0, 14.0, -12.0], [CELL / 8.0, 44.0, 11.0]);
            }
            if crowd {
                f.put(CHOIR, Figure, [0.0, -6.0, -13.0], [H, 36.0, 9.0]);
            }
        }
        1 => {
            f.block(Ashlar, [0.0, -H + 48.5, 1.5], [H, 1.6, 4.0]);
            for i in 0..16 {
                f.block(Ashlar, [-H + (i as f32 + 0.5) * CELL / 16.0, -H + 43.0, 1.5], [2.0, 4.0, 3.0]);
            }
        }
        _ => {}
    }
}

/// An arch two cells tall with ranks of figures rising into the dark behind it.
fn arcade(f: &mut Frame, w: &Wall, tier: u8, crowd: bool) {
    let high = w.cell.y >= city::LOWER_VAULT;
    match tier {
        0 => {
            f.put(POINTED, Ashlar, [0.0, H, -11.0], [LAP, H * 2.0, 11.0]);
            f.block(Rock, [0.0, H, -RECESS - 4.0], [LAP, H * 2.0, 6.0]);
            if crowd && !high && w.theme(5) == 0 {
                // One giant alone in the dark.
                f.block(Rock, [0.0, -H + 15.0, -44.0], [36.0, 15.0, 26.0]);
                f.put(COLOSSUS, Figure, [0.0, 42.0, -46.0], [54.0, 105.0, 27.0]);
                for (s, rot) in [(1.0, Quat::IDENTITY), (-1.0, ABOUT)] {
                    f.put_rot(WING, Feather, [s * 34.0, 92.0, -66.0], [32.0, 128.0, 5.0], rot);
                }
                return;
            }
            let ranks = if !crowd { 0 } else if high { 3 } else { 4 };
            for i in 0..ranks {
                let (v, n) = (-H + 10.0 + i as f32 * 46.0, -28.0 - i as f32 * 44.0 / ranks as f32);
                let front = n + 8.0;
                f.block(
                    Ashlar,
                    [0.0, (v - H) / 2.0, (front - RECESS) / 2.0],
                    [H - 10.0, (v + H) / 2.0, (front + RECESS) / 2.0],
                );
                f.put(CHOIR, Figure, [0.0, v + 30.0, n], [H - 20.0, 30.0, 8.0]);
            }
        }
        1 => {
            // A second, finer order inside the first.
            for s in [-1.0, 1.0] {
                f.put(Shape::COLUMN, Ashlar, [s * 61.0, H - 45.0, -4.0], [3.2, 2.0 * H - 45.0, 3.2]);
                f.block(Ashlar, [s * 61.0, 2.0 * H - 2.0, -4.0], [5.0, 3.0, 5.0]);
            }
        }
        _ => {}
    }
}

/// Floors and ceilings of whatever is not open above or below.
fn floor(f: &mut Frame, spot: &Spot, ceiling: bool, tier: u8) {
    let (cell, flesh) = (spot.local, flesh(spot));
    if tier != 0 {
        return;
    }
    if ceiling && (cell.y == city::ROOF - 1 || spot.part == Part::Court) {
        // There is no roof. The nave ends in light.
        return;
    }
    if !ceiling && cell.y == city::UPPER_VAULT && cell.z == 3 {
        // Nor is there a floor in front of the southern windows, where the sun comes through.
        return;
    }
    if cell.y >= 0 {
        f.block(Ashlar, [0.0, 0.0, -5.0], [LAP, LAP, 5.0]);
    } else {
        f.block(flesh, [0.0, 0.0, -10.0], [LAP, LAP, 8.0]);
        if stop_in(spot).is_some() {
            // Somebody has cleared the ground around the cage.
            return;
        }
        for _ in 0..5 {
            let w = f.rng.range(10.0, 34.0);
            let (u, v) = (f.rng.range(-H + w, H - w), f.rng.range(-H + w, H - w));
            let h = f.rng.range(6.0, 26.0);
            f.block(flesh, [u, v, 0.0], [w, w * 0.7, h]);
        }
    }
}

// ---------------------------------------------------------------------------------------------
// The underlayer: a prison with nobody left in it.

/// Two storeys of round arches over a blind one, each with a stair across it.
fn lower_wall(f: &mut Frame, w: &Wall, tier: u8) {
    let flesh = flesh(w.spot);
    let tall = w.cell.y.rem_euclid(3) != 0;
    // Stairs zigzag from storey to storey.
    let left = w.cell.y.rem_euclid(2) == 0;
    match tier {
        0 => {
            f.block(flesh, [0.0, 0.0, -RECESS - 4.0], [LAP, LAP, 6.0]);
            f.block(Rock, [-H, 0.0, -32.0], [20.0, LAP, 46.0]);
            if tall {
                f.put(ROUND, Rock, [0.0, 0.0, -14.0], [LAP, LAP, 14.0]);
                f.put(ROUND, flesh, [0.0, -6.0, -54.0], [LAP, H - 6.0, 9.0]);
            } else {
                f.block(Rock, [0.0, 0.0, -14.0], [LAP, LAP, 14.0]);
            }
            f.block(Rock, [0.0, H - 6.0, -4.0], [LAP, 6.0, 16.0]);
            sill(f);
        }
        1 => {
            f.put_rot(STAIR, Ashlar, [0.0, -40.0, 9.0], [58.0, 46.0, 7.0], if left { ABOUT } else { Quat::IDENTITY });
            for _ in 0..3 {
                let (u, n) = (f.rng.range(-70.0, 70.0), f.rng.range(12.0, 40.0));
                f.bar(Timber, Vec3::new(u, H - 14.0, -6.0), Vec3::new(u, H - 14.0, n + 4.0), 1.6);
                let drop = f.rng.range(20.0, 80.0);
                f.put(CHAIN, Iron, [u, H - 14.0 - drop, n], [1.6, drop, 1.6]);
                if f.rng.chance(0.4) {
                    f.put(CAGE, Iron, [u, H - 22.0 - drop * 2.0, n], [5.0, 8.0, 5.0]);
                }
            }
        }
        _ => {
            // A handrail for the stair.
            let way = if left { -1.0 } else { 1.0 };
            let step = |t: f32| Vec3::new(way * (t * 116.0 - 58.0), -86.0 + t * 92.0, 15.4);
            for i in 0..16 {
                let foot = step((i as f32 + 0.5) / 16.0);
                f.bar(Iron, foot, foot + Vec3::Y * 4.4, 0.12);
            }
            f.bar(Iron, step(0.03) + Vec3::Y * 4.4, step(0.97) + Vec3::Y * 4.4, 0.16);
            // Mooring rings, slack ropes, and stones that have come loose.
            for _ in 0..5 {
                let (u, v) = (f.rng.range(-80.0, 80.0), f.rng.range(-60.0, 60.0));
                f.put(CHAIN, Iron, [u, v, 1.2], [0.7, 4.0, 0.7]);
            }
            for _ in 0..4 {
                let a = Vec3::new(f.rng.range(-H, H), f.rng.range(0.0, H), 12.5);
                let b = a + Vec3::new(f.rng.range(-40.0, 40.0), f.rng.range(-20.0, 20.0), 1.0);
                let sag = f.rng.range(4.0, 22.0);
                f.cable(Iron, a, b, sag, 0.16, 8);
            }
            for _ in 0..14 {
                let r = f.rng.range(0.4, 2.2);
                let u = f.rng.range(-70.0, 70.0);
                let n = f.rng.range(2.0, 11.0);
                f.block(Rock, [u, H + r * 0.6, n], [r * 1.5, r, r]);
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Outside: a cliff of figures, lit by nothing but the gate.

/// One bay is two cells wide and three tall, and every bay has a figure standing in it.
fn outer_wall(f: &mut Frame, cell: IVec3, tier: u8) {
    let (column, row) = (cell.z.rem_euclid(2), cell.y.rem_euclid(3));
    if tier == 0 {
        if row == 2 {
            f.block(Rock, [0.0, 0.0, -2.0], [LAP, LAP, 16.0]);
            f.block(Ashlar, [0.0, H - 8.0, -6.0], [LAP, 8.0, 34.0]);
            f.block(Ashlar, [0.0, -H + 6.0, 6.0], [LAP, 6.0, 18.0]);
        } else {
            f.block(Rock, [0.0, 0.0, -44.0], [LAP, LAP, 6.0]);
        }
        if column == 0 {
            // The frame's X runs towards -Z here, so the edge the two cells share is at -H.
            f.block(Rock, [H, 0.0, 4.0], [26.0, LAP, 34.0]);
            if row == 0 {
                f.put(POINTED, Ashlar, [-H, H, -12.0], [2.0 * H, 2.0 * H, 20.0]);
                f.block(Ashlar, [-H, -H + 14.0, -9.0], [90.0, 14.0, 35.0]);
                f.put(ANGEL, Figure, [-H, H + 6.0, -4.0], [100.0, 158.0, 36.0]);
            }
        }
    } else if tier == 1 && row == 2 {
        f.put(CHOIR, Figure, [0.0, -4.0, 20.0], [H - 8.0, 62.0, 7.0]);
    }
}

// ---------------------------------------------------------------------------------------------
// Structures standing free in the nave. The frame's origin is the centre of the cell.

/// Which bays have a pair of giants.
fn has_giants(cell: IVec3) -> bool {
    city::inward(cell).rem_euclid(city::BAY) == 1
}

/// Something is wrong with one pair of giants in every few kilometres.
#[derive(Clone, Copy, PartialEq)]
enum Pair {
    Whole,
    /// Only the one on the north side is left.
    Half,
    /// Nothing but the plinths.
    Gone,
    /// They look inward, like everyone who walks here.
    Turned,
}

impl Pair {
    fn at(spot: &Spot) -> Pair {
        let g = city::inward(spot.cell);
        if g < 144 || g.rem_euclid(city::REACH) != 9 {
            return Pair::Whole;
        }
        match Rng::at(spot.cell, 60).below(9) {
            0 => Pair::Half,
            1 => Pair::Gone,
            2 => Pair::Turned,
            _ => Pair::Whole,
        }
    }
}

fn nave(f: &mut Frame, spot: &Spot, tier: u8) {
    let cell = spot.local;
    let chasm = spot.in_chasm();
    let g = city::inward(cell);
    if g == 0 {
        if cell.y == 0 && cell.z == 0 {
            gate(f, tier);
        }
        return;
    }
    if cell.z == 0 && cell.y == -1 {
        street(f, city::is_crossing(cell), tier);
    }
    if cell.z.abs() > 1 && cell.y == -1 && spot.part == Part::Street && tier == 0 {
        // A street without walls or railings, high over its own dark.
        f.block(Ashlar, [0.0, H - 4.0, 0.0], [22.0, 3.8, LAP]);
    }
    if spot.part == Part::Court && cell.y == 0 && tier == 0 {
        sentinel(f, spot);
    }
    if cell.z.abs() == 1 && cell.y == -1 && !chasm {
        walkway(f, cell.z as f32, city::is_crossing(cell), works::has_drawbridge(spot), tier);
    }
    if has_giants(cell) && cell.z == 0 {
        if cell.y == 0 && peopled(spot, 9) {
            giants(f, tier, g > city::BAY, Pair::at(spot));
        }
        if cell.y < 0 {
            pier(f, cell, tier);
        }
        return;
    }
    if city::is_rib(cell) && cell.z == 0 && cell.y == 9 && tier == 0 {
        heaven(f);
    }
    // One bay in four is left empty, so that there is somewhere to look from.
    if cell.y < 0 && cell.z == 0 && g.rem_euclid(city::BAY) != 0 {
        if cell.y == -1 {
            hangings(f, tier);
            return;
        }
        let mut plan = Rng::at(spot.cell, 400);
        if !chasm && !matches!(spot.part, Part::Pit) && plan.chance(0.34) {
            prison_bridge(f, &mut plan, tier);
        }
    }
}

/// A flat, empty pavement between two rows of figures.
fn street(f: &mut Frame, crossing: bool, tier: u8) {
    let top = H;
    match tier {
        0 => {
            f.block(Street, [0.0, top - 2.0, 0.0], [H, 2.0, STREET_HALF]);
            for s in [-1.0, 1.0] {
                f.block(Ashlar, [0.0, top - 5.7, s * (STREET_HALF + 4.0)], [H, 6.0, 4.0]);
                f.block(Rock, [0.0, top - 20.0, s * (STREET_HALF - 6.0)], [H, 16.0, 5.0]);
            }
        }
        1 => {
            for s in [-1.0, 1.0] {
                for i in 0..4 {
                    let x = -H + (i as f32 + 0.5) * CELL / 4.0;
                    let rot = if s > 0.0 { ABOUT } else { Quat::IDENTITY };
                    // Anyone can break these. See `works.rs`.
                    f.part = works::statue(s, i);
                    f.block(Ashlar, [x, top + 3.0, s * (STREET_HALF + 4.0)], [3.6, 3.0, 3.6]);
                    f.put_rot(ANGEL, Figure, [x, top + 17.0, s * (STREET_HALF + 4.0)], [5.5, 11.5, 4.5], rot);
                    f.part = 0;
                }
            }
            for i in 0..8 {
                let x = -H + (i as f32 + 0.5) * CELL / 8.0;
                f.block(Timber, [x, top - 8.0, 0.0], [1.5, 4.0, STREET_HALF]);
            }
        }
        _ => {
            // A balustrade, with a way through where another street crosses.
            let gap = if crossing { 20.0 } else { 0.0 };
            let long = (H - gap) / 2.0;
            for (s, e) in [(-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)] {
                let (middle, z) = (e * (H + gap) / 2.0, s * (STREET_HALF + 2.0));
                for i in 0..30 {
                    let x = middle - long + (i as f32 + 0.5) * long / 15.0;
                    f.block(Ashlar, [x, top + 1.1, z], [0.2, 0.9, 0.2]);
                }
                f.block(Ashlar, [middle, top + 2.15, z], [long, 0.15, 0.4]);
            }
        }
    }
}

/// The path at the foot of each nave wall.
fn walkway(f: &mut Frame, side: f32, open_behind: bool, drawbridge: bool, tier: u8) {
    let edge = side * (H - WALKWAY);
    let mid = side * (H - WALKWAY / 2.0);
    match tier {
        0 => {
            f.block(Ashlar, [0.0, H - 3.0, mid], [H, 3.0, WALKWAY / 2.0]);
            if open_behind {
                // No kerb where the crossing street arrives.
                for s in [-1.0, 1.0] {
                    f.block(Ashlar, [s * (H + 22.0) / 2.0, H - 2.0, edge], [(H - 22.0) / 2.0, 3.2, 1.4]);
                }
                // Carry the crossing street over the drop, unless a drawbridge does.
                if !drawbridge {
                    f.block(Ashlar, [0.0, H - 4.0, -side * 21.0], [22.0, 3.8, 114.0]);
                }
            } else {
                f.block(Ashlar, [0.0, H - 2.0, edge], [H, 3.2, 1.4]);
            }
        }
        1 => {
            for i in 0..8 {
                let x = -H + (i as f32 + 0.5) * CELL / 8.0;
                let rot = if side > 0.0 { INTO_WALL * ABOUT } else { INTO_WALL };
                f.put_rot(WEDGE, Ashlar, [x, H - 20.0, side * (H - 14.0)], [14.0, 14.0, 2.5], rot * LYING);
            }
        }
        _ => {}
    }
}

/// Two giants stand either side of the street, facing the gate. Their upper wings meet over it and
/// carry the vault, except at the gate itself, where nothing may hide the arch.
fn giants(f: &mut Frame, tier: u8, raised: bool, pair: Pair) {
    let foot = -H + 24.0;
    let (ahead, facing) = if pair == Pair::Turned { (-1.0, ALONG_NAVE * ABOUT) } else { (1.0, ALONG_NAVE) };
    for s in [-1.0, 1.0] {
        let z = s * COLUMN_Z;
        match tier {
            0 => {
                f.block(Rock, [0.0, foot - 12.0, z], [62.0, 12.0, 54.0]);
                f.block(Ashlar, [0.0, foot - 1.0, z], [67.0, 3.0, 59.0]);
                if pair == Pair::Gone || pair == Pair::Half && s > 0.0 {
                    continue;
                }
                f.put_rot(COLOSSUS, Figure, [ahead * 4.0, foot + 284.0, z], [90.0, 284.0, 54.0], facing);
                f.put_rot(Shape::COLUMN, Light, [ahead * -22.0, foot + 522.0, z], [58.0, 2.5, 58.0], LYING);
                if !raised {
                    continue;
                }
                for (side, rot) in [(-1.0, ALONG_NAVE), (1.0, ALONG_NAVE * ABOUT)] {
                    // Where two wings meet, one passes just behind the other.
                    let x = ahead * (-34.0 - 7.0 * s);
                    f.put_rot(WING, Feather, [x, foot + 560.0, z + side * 75.5], [76.0, 240.0, 10.0], rot);
                }
            }
            1 => {
                // Attendants at their feet, and dentils around the plinth.
                f.put_rot(CHOIR, Figure, [61.0, foot + 12.0, z], [50.0, 11.0, 5.0], ALONG_NAVE);
                for i in 0..9 {
                    f.block(Ashlar, [62.0, foot - 12.0, z - 48.0 + i as f32 * 12.0], [3.0, 10.0, 2.0]);
                }
            }
            _ => {}
        }
    }
}

/// Four giants without wings, one in each corner of a court, looking at whoever crosses it.
fn sentinel(f: &mut Frame, spot: &Spot) {
    let along = city::inward(spot.cell).rem_euclid(city::REACH);
    if spot.local.z.abs() != city::COURT - 1 || ![22, 30].contains(&along) {
        return;
    }
    let rot = if spot.local.z > 0 { ABOUT } else { Quat::IDENTITY };
    let foot = -H + 40.0;
    f.block(Rock, [0.0, foot - 20.0, 0.0], [84.0, 20.0, 60.0]);
    f.block(Ashlar, [0.0, foot - 1.0, 0.0], [89.0, 3.0, 65.0]);
    if peopled(spot, 11) {
        f.put_rot(COLOSSUS, Figure, [0.0, foot + 260.0, 0.0], [82.0, 260.0, 49.0], rot);
    }
}

/// What the giants stand on: piers down to the floor of the underlayer, tied by round arches.
fn pier(f: &mut Frame, cell: IVec3, tier: u8) {
    let arched = cell.y.rem_euclid(3) == 2;
    for s in [-1.0, 1.0] {
        let z = s * COLUMN_Z;
        match tier {
            0 => {
                f.block(Rock, [0.0, 0.0, z], [22.0, LAP, 22.0]);
                for (dx, dz) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] {
                    f.put(Shape::COLUMN, Ashlar, [dx * 22.0, 0.0, z + dz * 22.0], [8.0, LAP, 8.0]);
                }
                f.block(Ashlar, [0.0, 46.0, z], [34.0, 5.0, 34.0]);
                f.block(Rock, [0.0, -46.0, z], [32.0, 4.0, 32.0]);
            }
            1 => {
                // A treadwheel on an axle, and what it used to lift.
                let y = f.rng.range(-20.0, 10.0);
                f.put_rot(WHEEL, Timber, [48.0, y, z], [39.0, 39.0, 7.0], ALONG_NAVE);
                f.bar(Iron, Vec3::new(20.0, y, z), Vec3::new(62.0, y, z), 3.0);
                for side in [-1.0, 1.0] {
                    let drop = f.rng.range(60.0, 130.0);
                    f.put(CHAIN, Iron, [48.0, y - drop, z + side * 39.0], [2.2, drop, 2.2]);
                }
            }
            _ => {}
        }
    }
    if arched && tier == 0 {
        f.put_rot(ROUND, Rock, [0.0, -14.0, 0.0], [COLUMN_Z - 20.0, H, 18.0], ALONG_NAVE);
        for s in [-1.0, 1.0] {
            f.put_rot(ROUND, Rock, [0.0, -14.0, s * (COLUMN_Z + 75.0)], [54.0, H, 14.0], ALONG_NAVE);
        }
    }
}

/// Crossings at every depth, no two alike and none of them safe. Every tier must agree about them,
/// so what varies comes from `plan` and not from the frame.
fn prison_bridge(f: &mut Frame, plan: &mut Rng, tier: u8) {
    let high = plan.range(-50.0, 50.0);
    let stone = plan.chance(0.55);
    let lean = plan.range(-60.0, 60.0);
    let span = 1.5 * CELL;
    if stone {
        match tier {
            0 => {
                f.block(Ashlar, [0.0, high, 0.0], [13.0, 4.0, span]);
                for s in [-1.0, 1.0] {
                    f.put_rot(ROUND, Rock, [0.0, high - 62.0, s * span / 2.0], [span / 2.0, 60.0, 9.0], ALONG_NAVE);
                    f.block(Ashlar, [s * 12.0, high + 7.0, 0.0], [1.2, 4.0, span]);
                }
                f.block(Rock, [0.0, -100.0 + high, 0.0], [14.0, 102.0, 16.0]);
            }
            1 => {
                for i in 0..9 {
                    let z = -span + (i as f32 + 0.5) * span / 4.5;
                    f.block(Ashlar, [12.0, high + 9.0, z], [2.4, 9.0, 2.4]);
                }
            }
            _ => {}
        }
        return;
    }
    // A plank bridge in two halves, drawn up on chains.
    for s in [-1.0, 1.0] {
        let (from, to) = (Vec3::new(lean, high, s * span), Vec3::new(lean * 0.4, high + 46.0, s * 34.0));
        match tier {
            0 => {
                for x in [-9.0, 9.0] {
                    let x = Vec3::X * x;
                    f.bar(Timber, from + x, to + x, 2.6);
                }
                let rot = Quat::from_rotation_arc(Vec3::Z, (to - from).normalize());
                f.put_rot(
                    Shape::BLOCK,
                    Timber,
                    ((from + to) / 2.0).into(),
                    [9.0, 1.0, (to - from).length() / 2.0],
                    rot,
                );
                f.block(Rock, [lean, high - 20.0, s * (span - 14.0)], [22.0, 30.0, 18.0]);
            }
            1 => {
                for x in [-9.0, 9.0] {
                    f.cable(Iron, to + Vec3::X * x, Vec3::new(lean + x, high + 150.0, s * (span - 6.0)), 14.0, 0.9, 8);
                }
            }
            _ => {}
        }
    }
}

/// Chains and ropes let down from under the street.
fn hangings(f: &mut Frame, tier: u8) {
    if tier != 1 {
        return;
    }
    for _ in 0..4 {
        let s = if f.rng.chance(0.5) { 1.0 } else { -1.0 };
        let (x, z) = (f.rng.range(-80.0, 80.0), s * f.rng.range(56.0, 120.0));
        let drop = f.rng.range(70.0, 220.0);
        f.bar(Timber, Vec3::new(x, H - 12.0, 0.0), Vec3::new(x, H - 12.0, z + s * 5.0), 2.2);
        f.put(CHAIN, Iron, [x, H - 12.0 - drop, z], [2.4, drop, 2.4]);
        if f.rng.chance(0.6) {
            f.put(CAGE, Iron, [x, H - 26.0 - drop * 2.0, z], [9.0, 15.0, 9.0]);
        }
    }
    for _ in 0..4 {
        let s = if f.rng.chance(0.5) { 1.0 } else { -1.0 };
        let a = Vec3::new(f.rng.range(-H, H), H - 16.0, s * 40.0);
        let b = Vec3::new(f.rng.range(-H, H), f.rng.range(-160.0, 60.0), s * (1.5 * CELL - 4.0));
        let sag = f.rng.range(30.0, 110.0);
        f.cable(Iron, a, b, sag, 0.8, 12);
    }
}

/// A wheel of figures hanging in the light, high above the street.
fn heaven(f: &mut Frame) {
    let r = 340.0;
    let y = 120.0;
    f.put_rot(ROSE, Figure, [0.0, y + r / 2.0, 0.0], [r, r / 2.0, 26.0], ALONG_NAVE);
    f.put_rot(ROSE, Figure, [0.0, y - r / 2.0, 0.0], [r, r / 2.0, 26.0], ALONG_NAVE * UPSIDE_DOWN);
}

/// The gate never shuts. Ranks of figures line its sides, smaller and smaller towards the middle.
fn gate(f: &mut Frame, tier: u8) {
    if tier != 0 {
        return;
    }
    let r = 1.5 * CELL;
    let spring = CELL * city::GATE_HEIGHT as f32 - H - r;
    for (x, shrink, deep) in
        [(-78.0, 1.0, 20.0), (-40.0, 0.93, 24.0), (0.0, 0.87, 24.0), (40.0, 0.93, 24.0), (78.0, 1.0, 20.0)]
    {
        let r = (r + 8.0) * shrink;
        f.put_rot(ROSE, Figure, [x, spring + r / 2.0, 0.0], [r, r / 2.0, deep], ALONG_NAVE);
    }
    // Three more orders stand out from the outer wall.
    for (i, r) in [330.0, 395.0, 465.0].into_iter().enumerate() {
        let x = H + 62.0 - i as f32 * 14.0;
        f.put_rot(ROSE, Figure, [x, spring + r / 2.0, 0.0], [r, r / 2.0, 16.0], ALONG_NAVE);
    }
    // Fill between the round arch and the square opening, following the curve.
    for i in 0..12 {
        let z0 = r * i as f32 / 12.0;
        let bottom = (r * r - z0 * z0).sqrt() * 0.97;
        let half = (r - bottom) / 2.0 + 1.0;
        for s in [-1.0, 1.0] {
            f.block(Ashlar, [0.0, spring + bottom + half, s * (z0 + r / 24.0)], [88.0, half, r / 24.0]);
        }
    }
    for s in [-1.0, 1.0] {
        f.block(Rock, [0.0, (spring - H) / 2.0, s * (r - 18.0)], [90.0, (spring + H) / 2.0, 20.0]);
    }
    f.block(Street, [0.0, -H - 2.0, 0.0], [H, 2.0, r]);
}
