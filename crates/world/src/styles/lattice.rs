//! Lattice: a city grown as one crystal. Hexagonal prisms, struts and terraces that meet at 60 and
//! 120 degrees, lit from within. The underlayer is the same crystal, dead.
//!
//! The nave is a space frame. Every bay repeats the same few angles: columns, struts that zigzag
//! between column and wall, and gables of two struts that lean together over the street. The walls
//! are upright crystals packed like a honeycomb, which makes them folded, with light in the folds.
//! In front of them stands one large growth per bay and storey. Both sides of the nave mirror each
//! other, because nothing in a perfect city grows by accident. Below the street it did.

use crate::build::*;
use crate::city::{self, Spot};
use crate::measure::CELL;
use crate::piece::{Piece, Shape};
use crate::rng::Rng;
use crate::stops::stop_in;
use crate::styles::cage::{self, Kit};
use crate::styles::Style;
use glam::{IVec3, Quat, Vec3};
use Material::*;

/// Must match the constants in `crates/render/shaders/lattice/crystal.glsl`.
#[derive(Clone, Copy)]
#[repr(u8)]
enum Material {
    /// Living crystal, cloudy at the root and clear at the tip.
    Quartz = 0,
    /// A vein of light inside other crystal.
    Vein = 1,
    /// The dark, polished crystal that walls are made of.
    Cleavage = 2,
    /// Terraced metal with a skin of colour.
    Bismuth = 3,
    /// Living crystal with a bright core. Used for what should be seen first.
    Lit = 4,
    /// Dead crystal.
    Jasper = 5,
    /// A vein that has nearly gone out.
    Ember = 6,
    Street = 7,
    /// Black needles that grew through the dead crystal.
    Needle = 8,
    /// Wall crystal with the light of the city behind it. Lies at the bottom of every fold.
    Glow = 9,
}

impl From<Material> for u8 {
    fn from(m: Material) -> u8 {
        m as u8
    }
}

// Shapes of this style. Must match crates/render/src/styles/lattice.rs.
/// A hexagonal prism along Y.
const PRISM: Shape = Shape(Shape::OWN);
/// The same with a pointed top.
const SPIRE: Shape = Shape(Shape::OWN + 1);
const OCTA: Shape = Shape(Shape::OWN + 2);
/// A slab whose front, towards Z, has split into large triangles.
const RELIEF: Shape = Shape(Shape::OWN + 3);
/// A square slab with a hexagonal, terraced hollow in its front.
const HOLLOW: Shape = Shape(Shape::OWN + 4);
/// A shelf along X: flat on top, undercut towards the wall behind it.
const LEDGE: Shape = Shape(Shape::OWN + 5);
/// A beam along X: flat on top, pointed underneath.
const KEEL: Shape = Shape(Shape::OWN + 6);
// These are drawn as glass.
const CLEAR_PRISM: Shape = Shape(Shape::OWN + 7);
const CLEAR_SPIRE: Shape = Shape(Shape::OWN + 8);
const CLEAR_OCTA: Shape = Shape(Shape::OWN + 9);
const CLEAR_SLAB: Shape = Shape(Shape::OWN + 10);

/// The six corners of a hexagon, in order.
const AROUND: [[f32; 2]; 6] = [[1.0, 0.0], [0.5, 0.866], [-0.5, 0.866], [-1.0, 0.0], [-0.5, -0.866], [0.5, -0.866]];
/// Rise of a 60 degree slope over a run of one.
const SLOPE: f32 = 1.732_050_8;
/// Half the distance between the walls of the lower nave.
const NAVE_HALF: f32 = 1.5 * CELL;
/// Turns an upright shape to point out of a wall or floor, along local Z.
const OUTWARD: Quat = Quat::from_xyzw(R2, 0.0, 0.0, R2);

pub fn build_cell(spot: &Spot, tier: u8, base: Vec3, out: &mut Vec<Piece>) {
    let cell = spot.local;
    for_walls(spot, tier, base, out, |f, side| {
        if city::is_outside(cell) {
            outer_wall(f, cell, tier);
        } else if cell.y >= 0 {
            upper_wall(f, cell, side, tier);
        } else {
            lower_wall(f, cell, tier);
        }
    });
    for_floors(spot, tier, base, out, |f, ceiling| floor(f, cell, ceiling, stop_in(spot).is_some(), tier));
    if !city::is_outside(cell) {
        nave(&mut free_frame(spot, tier, base, out), cell, tier);
        let kit = Kit { style: Style::Lattice, iron: Needle as u8, timber: Cleavage as u8, stone: Cleavage as u8, chain: None, wheel: None };
        cage::build(spot, tier, base, out, &kit, 0);
    }
}

/// A prism or spire from `a` to `b`. Keep `b` above `a`: turning a shape exactly upside down has no
/// unique answer, and `glam` would reach for trigonometry to pick one.
fn grow(f: &mut Frame, shape: Shape, m: Material, a: Vec3, b: Vec3, radius: f32) {
    let d = b - a;
    let len = d.length();
    f.put_rot(shape, m, ((a + b) / 2.0).into(), [radius, len / 2.0, radius], Quat::from_rotation_arc(Vec3::Y, d / len));
}

/// Covers the back of a cell. Each is turned a different way, which hides that they are all alike.
fn split_face(f: &mut Frame, m: Material, n: f32, depth: f32) {
    const TURNS: [[f32; 2]; 4] = [[0.0, 1.0], [R2, R2], [1.0, 0.0], [R2, -R2]];
    let [z, w] = TURNS[f.rng.below(4) as usize];
    f.put_rot(RELIEF, m, [0.0, 0.0, n], [LAP, LAP, depth], Quat::from_xyzw(0.0, 0.0, z, w));
}

/// Clear crystal around a thread of light.
fn lit_beam(f: &mut Frame, a: Vec3, b: Vec3, radius: f32) {
    grow(f, CLEAR_PRISM, Lit, a, b, radius);
    grow(f, PRISM, Vein, a, b, radius * 0.07);
}

/// A spire that leans out of a wall. `lean` is a unit vector with some of local Z in it.
fn grow_out(f: &mut Frame, shape: Shape, m: Material, foot: Vec3, lean: Vec3, len: f32, radius: f32) {
    f.put_rot(shape, m, (foot + lean * len / 2.0).into(), [radius, len / 2.0, radius], Quat::from_rotation_arc(Vec3::Y, lean));
}

// ---------------------------------------------------------------------------------------------
// The upper walls.

/// Where a wall cell sits in the growth that covers it.
struct Plot {
    /// 0, 1, 2 across the bay; 3 is the pier between bays.
    column: i32,
    /// Whether columns are counted along local X (1) or against it (-1).
    way: f32,
    /// 0, 1, 2 up the storey.
    row: i32,
    /// What grows here. The same on both sides of the nave.
    growth: Growth,
}

#[derive(Clone, Copy, PartialEq)]
enum Growth {
    /// A fan of spires.
    Druse,
    /// A terraced hollow with a lamp in it.
    Geode,
    /// A triangular lattice in front of a lit recess.
    Trellis,
    /// Calm upright crystals, cut away in one great V.
    Plain,
}

fn plot(cell: IVec3, side: u64) -> Plot {
    // Side 0 and 1 run along the nave, 2 and 3 across it.
    let (along, bay) = if side < 2 {
        let g = city::inward(cell) - 3;
        (g.rem_euclid(4), g.div_euclid(4))
    } else {
        let z = cell.z.abs();
        if z <= 1 {
            (cell.z + 1, 0)
        } else {
            ((z - 3).rem_euclid(4), (z - 3).div_euclid(4))
        }
    };
    // Storeys start where the nave widens, and the last one in each part may be cut short.
    let (from, to) = match cell.y {
        i32::MIN..0 => (-3, 0),
        0..city::LOWER_VAULT => (0, city::LOWER_VAULT),
        city::LOWER_VAULT..city::UPPER_VAULT => (city::LOWER_VAULT, city::UPPER_VAULT),
        _ => (city::UPPER_VAULT, city::ROOF),
    };
    let storey = (cell.y - from).div_euclid(3);
    let row = (cell.y - from).rem_euclid(3);
    let whole = from + storey * 3 + 3 <= to;
    let growth = if !whole {
        Growth::Plain
    } else if side < 2 {
        // Written out by hand, so that neighbours always differ and every third is a rest.
        const SCORE: [Growth; 12] = {
            use Growth::*;
            [Druse, Trellis, Geode, Druse, Plain, Geode, Druse, Trellis, Plain, Druse, Geode, Trellis]
        };
        SCORE[(bay + storey * 5 + from).rem_euclid(12) as usize]
    } else if cell.z.abs() <= 1 {
        if storey % 2 == 0 { Growth::Druse } else { Growth::Geode }
    } else {
        [Growth::Druse, Growth::Plain][(bay + storey).rem_euclid(2) as usize]
    };
    // Walls that face each other have opposite local axes, and arms of a crossing count outwards.
    let against = (side % 2 == 1) != (side >= 2 && cell.z < -1);
    Plot { column: along, way: if against { -1.0 } else { 1.0 }, row, growth }
}

fn upper_wall(f: &mut Frame, cell: IVec3, side: u64, tier: u8) {
    if city::inward(cell) == 0 {
        // The passage through the gate has its own lining.
        if tier == 0 {
            split_face(f, Cleavage, -40.0, 9.0);
        }
        return;
    }
    if side < 2 {
        // Both walls of the nave draw the same numbers, so one mirrors the other.
        f.rng = Rng::at(IVec3::new(cell.x, cell.y, cell.z.abs()), 100 + tier as u64);
    }
    let Plot { column, way, row, growth } = plot(cell, side);
    let pier = column == 3;
    if tier == 0 && (pier || growth != Growth::Geode) {
        folds(f, way);
    }
    if pier {
        pipes(f, tier, way, |_| f32::MAX);
    } else if growth == Growth::Plain {
        // A great V, its sides as steep as a crystal's, with the light of the wall in it.
        let (left, below) = ((column - 1) as f32 * CELL, row as f32 * CELL + H);
        pipes(f, tier, way, |u| (left + u).abs() * SLOPE + 40.0 - below);
    }
    if row == 0 && cell.y > 0 {
        shelf(f, tier);
    }
    if tier == 2 && cell.y == 0 && pier {
        doors(f);
    }
    if column == 1 && row == 1 {
        match growth {
            Growth::Druse => druse(f, tier),
            Growth::Geode => geode(f, tier),
            Growth::Trellis => trellis(f, tier),
            Growth::Plain => {}
        }
    }
}

/// Upright crystals in a cell of wall. They are packed like a honeycomb: every
/// other one stands further back by half its width, and all corners are 120 degrees.
const FOLDS: usize = 4;
const FOLD: f32 = CELL / FOLDS as f32;
const FOLD_RADIUS: f32 = FOLD / 1.5;
const FOLD_DEPTH: f32 = FOLD_RADIUS * SLOPE / 2.0;

/// The back of a wall: folded crystal, with light in the folds.
fn folds(f: &mut Frame, way: f32) {
    const FRONT: f32 = -52.0;
    for i in 0..FOLDS {
        let u = ((i as f32 + 0.5) * FOLD - H) * way;
        let (m, n) = if i % 2 == 0 { (Cleavage, FRONT) } else { (Glow, FRONT - FOLD_DEPTH) };
        f.put(PRISM, m, [u, 0.0, n], [FOLD_RADIUS, H, FOLD_RADIUS]);
    }
    // Neighbouring cells need not fold alike. This closes what would be left open between them.
    f.block(Cleavage, [0.0, 0.0, FRONT - 50.0], [LAP, LAP, 20.0]);
}

/// Crystals that stand in front of the folds, rising from the foot of a storey to a point. `height`
/// gives where they end, seen from the middle of the cell, at a place along `way`.
fn pipes(f: &mut Frame, tier: u8, way: f32, height: impl Fn(f32) -> f32) {
    for i in 0..FOLDS {
        let along = (i as f32 + 0.5) * FOLD - H;
        let u = along * way;
        let n = if i % 2 == 0 { -24.0 } else { -24.0 - FOLD_DEPTH / 2.0 };
        let top = height(along);
        if tier == 0 && top > -H {
            if top >= H {
                f.put(PRISM, Cleavage, [u, 0.0, n], [FOLD_RADIUS, H, FOLD_RADIUS]);
            } else {
                f.put(SPIRE, Cleavage, [u, (top - H) / 2.0, n], [FOLD_RADIUS, (top + H) / 2.0, FOLD_RADIUS]);
            }
        }
        // A thread of light runs up the grooves of what never ends.
        if tier == 1 && top >= H && i % 2 == 1 {
            f.put(CLEAR_PRISM, Lit, [u, 0.0, n + FOLD_RADIUS * 0.95], [3.4, H, 3.4]);
        }
    }
}

/// A shelf at the foot of each storey, crusted with small crystals above and below.
fn shelf(f: &mut Frame, tier: u8) {
    let (count, len, n) = match tier {
        0 => {
            f.put(KEEL, Quartz, [0.0, -H - 5.0, -26.0], [LAP, 7.0, 32.0]);
            return;
        }
        1 => (22, [9.0, 34.0], [-6.0, 4.0]),
        _ => (60, [2.0, 8.0], [-2.0, 5.5]),
    };
    for _ in 0..count {
        let len = f.rng.range(len[0], len[1]);
        let down = if f.rng.chance(0.4) { -1.0 } else { 1.0 };
        let foot = Vec3::new(f.rng.range(-H, H), -H - 1.0 + down, f.rng.range(n[0], n[1]));
        let lean = Vec3::new(f.rng.range(-0.5, 0.5), down, f.rng.range(0.0, 0.5)).normalize();
        let m = if f.rng.chance(0.25) { Lit } else { Quartz };
        let thick = len * f.rng.range(0.09, 0.15);
        grow_out(f, SPIRE, m, foot, lean, len, thick);
    }
}

/// Spires fanning out from one root, tallest in the middle. The frame is the middle of the growth.
fn druse(f: &mut Frame, tier: u8) {
    let foot = -H - CELL;
    let (pairs, reach, thick) = match tier {
        0 => (11, 480.0, [15.0, 36.0]),
        1 => (16, 230.0, [4.0, 10.0]),
        _ => return,
    };
    if tier == 0 {
        // The spire on the axis, clear, with a vein of light in it.
        f.put(CLEAR_SPIRE, Lit, [0.0, foot + 236.0, -18.0], [30.0, 244.0, 30.0]);
        f.put(SPIRE, Vein, [0.0, foot + 190.0, -18.0], [1.8, 198.0, 1.8]);
    }
    for i in 0..pairs {
        // Both halves of the fan are the same spire, mirrored.
        let t = (i as f32 + f.rng.range(0.35, 0.9)) / pairs as f32;
        let lean = t * f.rng.range(0.32, 0.5);
        let len = reach * (1.0 - 0.72 * t) * f.rng.range(0.72, 1.0);
        let r = f.rng.range(thick[0], thick[1]) * (1.0 - 0.35 * t);
        let n = 12.0 - r - f.rng.range(0.0, 16.0);
        let (shape, m) = [(CLEAR_SPIRE, Quartz), (SPIRE, Quartz), (CLEAR_SPIRE, Lit), (SPIRE, Lit)][f.rng.below(4) as usize];
        for s in [-1.0, 1.0] {
            let a = Vec3::new(s * t * 190.0, foot - 6.0, n);
            let b = a + Vec3::new(s * lean, 1.0, 0.0).normalize() * len;
            grow(f, shape, m, a, b, r);
        }
    }
}

/// A terraced hollow three cells across, with crystals on its steps and a lamp at its heart.
fn geode(f: &mut Frame, tier: u8) {
    const HALF: f32 = 1.5 * CELL;
    let corner = |i: usize, r: f32, n: f32| {
        const AT: [[f32; 2]; 6] = [[0.866_025_4, 0.5], [0.0, 1.0], [-0.866_025_4, 0.5], [-0.866_025_4, -0.5], [0.0, -1.0], [0.866_025_4, -0.5]];
        let [x, y] = AT[i % 6];
        Vec3::new(x * r, y * r, n)
    };
    match tier {
        0 => {
            f.put(HOLLOW, Bismuth, [0.0, 0.0, -58.0], [HALF + 0.2, HALF + 0.2, 54.0]);
            for i in 0..6 {
                let (a, b) = (corner(i, 262.0, 2.0), corner(i + 1, 262.0, 2.0));
                let (a, b) = if a.y <= b.y { (a, b) } else { (b, a) };
                grow(f, CLEAR_PRISM, Quartz, a, b, 17.0);
                grow(f, PRISM, Lit, a, b, 4.5);
                f.put(OCTA, Quartz, corner(i, 262.0, 4.0).into(), [26.0, 30.0, 26.0]);
            }
            // Teeth around the rim, all pointing at the lamp: a crown, the same on every side.
            const TEETH: [f32; 9] = [46.0, 84.0, 60.0, 104.0, 132.0, 104.0, 60.0, 84.0, 46.0];
            for i in 0..6 {
                let (a, b) = (corner(i, 1.0, 0.0), corner(i + 1, 1.0, 0.0));
                for (j, len) in TEETH.into_iter().enumerate() {
                    let t = (j as f32 + 0.5) / TEETH.len() as f32;
                    let foot = (a + (b - a) * t) * 262.0 - Vec3::Z * 6.0;
                    let lean = (Vec3::new(-foot.x, -foot.y, 0.0) / 262.0 + Vec3::Z * 0.22).normalize();
                    let (shape, m) = if j % 2 == 0 { (CLEAR_SPIRE, Lit) } else { (SPIRE, Quartz) };
                    grow_out(f, shape, m, foot, lean, len, len * 0.09);
                }
            }
            // Where four hollows meet, a fan of spires covers the seam.
            for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                let root = Vec3::new(x * (HALF - 22.0), y * (HALF - 22.0), -14.0);
                f.put(OCTA, Quartz, root.into(), [22.0, 26.0, 22.0]);
                for k in 0..7 {
                    // The lowest corners stand over the walkway: nothing there may point down.
                    let t = if y < 0.0 { k as f32 / 6.0 } else { k as f32 / 3.0 - 1.0 };
                    let lean = Vec3::new(-x * (1.0 - t.abs()), -y * t, 0.35).normalize();
                    let (shape, m, len) = if k % 2 == 1 { (CLEAR_SPIRE, Lit, 120.0) } else { (SPIRE, Quartz, 84.0) };
                    grow_out(f, shape, m, root, lean, len, len * 0.1);
                }
            }
            f.put(CLEAR_OCTA, Lit, [0.0, 0.0, -34.0], [52.0, 78.0, 52.0]);
            f.put(OCTA, Vein, [0.0, 0.0, -34.0], [15.0, 30.0, 15.0]);
        }
        1 => {
            // Crystals stand on the steps in rows, and lean towards the light.
            for i in 0..6 {
                let (a, b) = (corner(i, 1.0, 0.0), corner(i + 1, 1.0, 0.0));
                for step in 0..4 {
                    // The middle of a step: how far out it is, and how deep.
                    let r = HALF * 0.94 * (1.0 - (step as f32 + 0.5) / 8.5);
                    let n = -4.0 - 108.0 * (step as f32 + 1.0) / 7.0;
                    let count = 9 - step;
                    for j in 0..count {
                        let t = (j as f32 + 0.5) / count as f32;
                        let foot = (a + (b - a) * t) * r + Vec3::Z * (n - 2.0);
                        let lean = (Vec3::new(-foot.x, -foot.y, 0.0) / r * 0.5 + Vec3::Z).normalize();
                        let len = if j % 2 == step % 2 { 34.0 } else { 20.0 };
                        grow_out(f, SPIRE, if j % 2 == 0 { Lit } else { Quartz }, foot, lean, len, len * 0.13);
                    }
                }
            }
        }
        _ => {}
    }
}

/// Struts in equilateral triangles, standing clear of a lit wall.
fn trellis(f: &mut Frame, tier: u8) {
    const SIDE: f32 = CELL;
    const RISE: f32 = CELL * 3.0 / 3.5;
    let foot = -1.5 * CELL;
    let node = |row: i32, i: i32| {
        let shift = if row % 2 == 0 { 0.0 } else { 0.5 };
        Vec3::new((i as f32 + shift - 1.5) * SIDE, foot + row as f32 * RISE, 6.0)
    };
    match tier {
        0 => {
            for row in 0..4 {
                let n = if row % 2 == 0 { 4 } else { 3 };
                for i in 0..n {
                    f.put(OCTA, Lit, node(row, i).into(), [15.0, 19.0, 15.0]);
                    if row == 3 {
                        continue;
                    }
                    // Up and to the left, up and to the right.
                    let left = if row % 2 == 0 { i - 1 } else { i };
                    for j in [left, left + 1] {
                        let inside = if row % 2 == 0 { (0..3).contains(&j) } else { true };
                        if inside {
                            grow(f, CLEAR_PRISM, Quartz, node(row, i), node(row + 1, j), 8.5);
                        }
                    }
                }
                for i in 0..n - 1 {
                    let at = (node(row, i) + node(row, i + 1)) / 2.0;
                    f.put_rot(PRISM, Quartz, at.into(), [7.0, SIDE / 2.0, 7.0], LYING);
                }
            }
            // The recess ends in returns, so that it reads as depth.
            for s in [-1.0, 1.0] {
                f.put(PRISM, Quartz, [s * (1.5 * CELL - 6.0), 0.0, -16.0], [22.0, 1.5 * CELL, 22.0]);
            }
        }
        1 => {
            for row in 0..3 {
                for i in 0..3 {
                    // A slim spire in each upright triangle.
                    let at = (node(row, i) + node(row, i + 1)) / 2.0;
                    if row % 2 == 1 && i == 2 {
                        continue;
                    }
                    let h = f.rng.range(34.0, 60.0);
                    f.put(SPIRE, Lit, [at.x, at.y + h, -14.0], [8.0, h, 8.0]);
                }
            }
        }
        _ => {}
    }
}

/// A six-sided door on either side of a pier, a little too tall for anyone who lived here.
fn doors(f: &mut Frame) {
    for u in [-46.5, 46.5] {
        let n = 2.0;
        f.put(CLEAR_SPIRE, Lit, [u, -H + 3.4, n], [1.9, 3.6, 1.9]);
        f.put(PRISM, Vein, [u, -H + 2.2, n], [0.12, 2.2, 0.12]);
        for s in [-1.0, 1.0] {
            f.put(SPIRE, Quartz, [u + s * 2.9, -H + 2.4, n], [0.9, 2.6, 0.9]);
        }
    }
}

// ---------------------------------------------------------------------------------------------
// The underlayer: the same crystal, clouded and broken.

fn lower_wall(f: &mut Frame, cell: IVec3, tier: u8) {
    match tier {
        0 => {
            cliff(f, cell.y == -1);
            for _ in 0..3 {
                let r = f.rng.range(9.0, 24.0);
                let len = f.rng.range(60.0, 150.0);
                let highest = if cell.y == -1 { -60.0 } else { H };
                let foot = Vec3::new(f.rng.range(-H, H), f.rng.range(-H, highest), f.rng.range(-20.0, 4.0));
                let lean = Vec3::new(f.rng.range(-0.8, 0.8), 1.0, f.rng.range(0.0, 0.34)).normalize();
                // Most have lost their points.
                let shape = [PRISM, PRISM, PRISM, SPIRE, CLEAR_PRISM, CLEAR_SPIRE][f.rng.below(6) as usize];
                grow_below(f, cell, shape, Jasper, foot, foot + lean * len, r);
            }
        }
        1 => {
            for _ in 0..14 {
                let r = f.rng.range(2.0, 7.0);
                let foot = Vec3::new(f.rng.range(-H, H), f.rng.range(-H, H), 2.0);
                let lean = Vec3::new(f.rng.range(-0.9, 0.9), f.rng.range(0.1, 1.0), f.rng.range(0.3, 1.0)).normalize();
                let len = r * f.rng.range(4.0, 9.0);
                grow_below(f, cell, SPIRE, Jasper, foot, foot + lean * len, r);
            }
            // A vein that still has something in it.
            if f.rng.chance(0.5) {
                let at = Vec3::new(f.rng.range(-70.0, 70.0), f.rng.range(-70.0, 70.0), 12.0);
                let lean = Vec3::new(f.rng.range(-0.7, 0.7), 1.0, f.rng.range(0.2, 0.7)).normalize();
                let len = f.rng.range(30.0, 85.0);
                grow_below(f, cell, CLEAR_SPIRE, Jasper, at, at + lean * len, len * 0.13);
                grow_below(f, cell, PRISM, Ember, at, at + lean * len * 0.7, len * 0.018);
            }
            needles(f, cell, 5, 120.0, 0.5);
        }
        _ => {
            for _ in 0..40 {
                let r = f.rng.range(0.2, 1.3);
                let foot = Vec3::new(f.rng.range(-H, H), f.rng.range(-H, H), 5.0);
                let lean = Vec3::new(f.rng.range(-0.9, 0.9), f.rng.range(0.0, 1.0), f.rng.range(0.4, 1.0)).normalize();
                let len = r * f.rng.range(5.0, 12.0);
                grow_below(f, cell, SPIRE, Jasper, foot, foot + lean * (len + 6.0), r);
            }
            needles(f, cell, 14, 30.0, 0.09);
        }
    }
    if cell.y == -1 && tier == 1 {
        // What is left of the struts that carried the walkway.
        for i in 0..4 {
            let x = -H + (i as f32 + 0.5) * CELL / 4.0;
            grow(f, PRISM, Jasper, Vec3::new(x, H - 62.0, 0.0), Vec3::new(x, H - 8.0, 54.0 / SLOPE), 3.0);
        }
    }
}

/// Folds like those of the upper walls, but dead: some crystals broke off, and lie further out. The
/// highest stop a little short, or they would show through the street, and nothing there may stand
/// out further than the walkway.
fn cliff(f: &mut Frame, highest: bool) {
    const FRONT: f32 = -32.0;
    let top = if highest { H - 6.0 } else { H };
    let (middle, half) = ((top - H) / 2.0, (top + H) / 2.0);
    for i in 0..FOLDS {
        let u = (i as f32 + 0.5) * FOLD - H;
        let n = FRONT - (i % 2) as f32 * FOLD_DEPTH;
        f.put(PRISM, Jasper, [u, middle, n], [FOLD_RADIUS, half, FOLD_RADIUS]);
        if !highest && f.rng.chance(0.6) {
            let (low, high) = (f.rng.range(-H, 0.0), f.rng.range(10.0, H));
            let shape = if f.rng.chance(0.3) { SPIRE } else { PRISM };
            let out = n + f.rng.range(8.0, 28.0);
            f.put(shape, Jasper, [u, (low + high) / 2.0, out], [FOLD_RADIUS, (high - low) / 2.0, FOLD_RADIUS]);
        }
    }
    f.block(Jasper, [0.0, middle, FRONT - 54.0], [LAP, half, 20.0]);
    if f.rng.chance(0.3) {
        // A vein in a groove, not quite out.
        let u = (f.rng.below(2) as f32 * 2.0 + 1.5) * FOLD - H;
        let (at, half) = (f.rng.range(-14.0, 14.0), f.rng.range(61.0, 72.0));
        f.put(PRISM, Ember, [u, at, FRONT + 1.0], [0.9, half, 0.9]);
    }
}

/// Like `grow`, but nothing dead comes up through the walkway.
fn grow_below(f: &mut Frame, cell: IVec3, shape: Shape, m: Material, a: Vec3, b: Vec3, radius: f32) {
    if cell.y < -1 || b.y + radius < H - 24.0 {
        grow(f, shape, m, a, b, radius);
    }
}

/// Straight black hairs, as rutile grows through quartz. They stand in for cables.
fn needles(f: &mut Frame, cell: IVec3, count: u32, length: f32, radius: f32) {
    for _ in 0..count {
        let a = Vec3::new(f.rng.range(-H, H), f.rng.range(-H, H), 0.0);
        let lean = Vec3::new(f.rng.range(-1.0, 1.0), f.rng.range(0.1, 1.0), f.rng.range(0.1, 0.9)).normalize();
        let len = length * f.rng.range(0.5, 1.6);
        let r = radius * f.rng.range(0.6, 1.5);
        grow_below(f, cell, PRISM, Needle, a, a + lean * len, r);
    }
}

// ---------------------------------------------------------------------------------------------
// Outside: the wall of jasper, seen by nobody.

fn outer_wall(f: &mut Frame, cell: IVec3, tier: u8) {
    if tier != 0 {
        return;
    }
    // Here the crystals lie with their ends towards you: a honeycomb that runs on for the whole
    // face of the city, each end at its own depth. Rows do not fit a whole number of times into a
    // cell, so every cell takes those whose middle is in it.
    const BACK: f32 = -70.0;
    const ROW: f64 = FOLD_DEPTH as f64 * 2.0;
    let under_gate = cell.y == -1 && cell.z.abs() <= 1;
    if under_gate {
        // The sill. Upright ends would stand in the street.
        f.put_rot(PRISM, Jasper, [0.0, H - 34.0, -38.0], [31.0, LAP, 31.0], LYING);
    }
    for i in 0..FOLDS {
        let u = (i as f32 + 0.5) * FOLD - H;
        let shift = (i % 2) as f64 * 0.5;
        let foot = cell.y as f64 * CELL as f64;
        let first = (foot / ROW - shift).ceil() as i32;
        let last = ((foot + CELL as f64) / ROW - shift).ceil() as i32;
        for row in first..last {
            let y = ((row as f64 + shift) * ROW - foot) as f32 - H;
            if under_gate && y + FOLD_DEPTH > H - 4.0 {
                continue;
            }
            // Terraces many crystals wide, and a little disorder within them.
            let (wide, tall) = (cell.z as f32 + u / CELL, cell.y as f32 + y / CELL);
            // Never so deep that the inner face of the wall would show.
            let hills = 95.0 * terrain(wide / 2.6, tall / 2.6) + 40.0 * terrain(wide * 1.3 + 90.0, tall * 1.3);
            // Level around the gate, where living crystal has pushed through.
            let from_gate = (wide * wide + (tall - 1.0) * (tall - 1.0)).sqrt();
            let end = hills * ((from_gate - 2.0) / 2.5).clamp(0.0, 1.0) + f.rng.range(0.0, 14.0) - 54.0;
            let shape = if f.rng.chance(0.05) { SPIRE } else { PRISM };
            let end = if shape == SPIRE { end + 50.0 } else { end };
            let half = (end - BACK) / 2.0;
            f.put_rot(shape, Jasper, [u, y, end - half], [FOLD_RADIUS, half, FOLD_RADIUS], OUTWARD);
        }
    }
}

/// Smooth random hills, 0 to 1, with one value per unit.
fn terrain(x: f32, y: f32) -> f32 {
    let (x0, y0) = (x.floor(), y.floor());
    let ease = |t: f32| t * t * (3.0 - 2.0 * t);
    let (tx, ty) = (ease(x - x0), ease(y - y0));
    let at = |dx: i32, dy: i32| Rng::at(IVec3::new(0, y0 as i32 + dy, x0 as i32 + dx), 900).unit();
    let low = at(0, 0) + (at(1, 0) - at(0, 0)) * tx;
    let high = at(0, 1) + (at(1, 1) - at(0, 1)) * tx;
    low + (high - low) * ty
}

fn floor(f: &mut Frame, cell: IVec3, ceiling: bool, clear: bool, tier: u8) {
    let m = if cell.y >= 0 { Cleavage } else { Jasper };
    match tier {
        0 => {
            // High enough to cover the ends of the crystals in the walls below; but in the gate, low
            // enough to leave the street on top.
            split_face(f, m, if city::inward(cell) == 0 { -12.0 } else { 9.0 }, 8.0);
            if ceiling || clear || city::inward(cell) == 0 {
                return;
            }
            let m = if cell.y >= 0 { Quartz } else { Jasper };
            for _ in 0..5 {
                let r = f.rng.range(6.0, 18.0);
                let len = r * f.rng.range(4.0, 9.0);
                let at = [f.rng.range(-70.0, 70.0), f.rng.range(-70.0, 70.0), len / 2.0 - 4.0];
                f.put_rot(SPIRE, m, at, [r, len / 2.0, r], OUTWARD);
            }
        }
        1 if cell.y < 0 && !clear => {
            for _ in 0..10 {
                let r = f.rng.range(2.0, 7.0);
                let foot = Vec3::new(f.rng.range(-H, H), f.rng.range(-H, H), 2.0);
                let lean = Vec3::new(f.rng.range(-0.8, 0.8), f.rng.range(0.05, 0.8), 1.0).normalize();
                let len = r * f.rng.range(5.0, 10.0);
                grow(f, SPIRE, m, foot, foot + lean * len, r);
            }
        }
        _ => {}
    }
}

// ---------------------------------------------------------------------------------------------
// Structures standing free in the nave. The frame's origin is the centre of the cell.

fn nave(f: &mut Frame, cell: IVec3, tier: u8) {
    if city::inward(cell) == 0 {
        if cell.y == 0 && cell.z == 0 {
            gate(f, tier);
            // The street runs out through it, to the very edge. It is built from the cell below.
            f.origin.y -= CELL;
            street(f, tier);
        }
        return;
    }
    if cell.z == 0 && cell.y == -1 {
        street(f, tier);
    }
    if cell.z.abs() == 1 && cell.y == -1 {
        walkway(f, cell.z as f32, city::is_crossing(cell), tier);
    }
    if cell.z.abs() > 1 && cell.y == -1 && city::is_crossing(cell) && tier == 0 {
        f.put_rot(KEEL, Quartz, [0.0, H - 8.0, 0.0], [LAP, 8.0, 24.0], ALONG_NAVE);
    }
    if city::is_rib(cell) {
        if cell.z.abs() == 1 && cell.y < city::LOWER_VAULT {
            column(f, cell, tier);
        }
        if cell.z == 0 && cell.y == 0 {
            frame_of_the_nave(f, tier);
        }
    }
    if cell.y < -1 && cell.z == 0 {
        fallen(f, cell, tier);
    }
}

/// Clear crystal to walk on. The top surface is at street level.
fn street(f: &mut Frame, tier: u8) {
    let top = H;
    match tier {
        0 => {
            f.put(CLEAR_SLAB, Street, [0.0, top - 1.5, 0.0], [H, 1.5, STREET_HALF]);
            for s in [-1.0, 1.0] {
                let edge = [0.0, top - 1.0, s * (STREET_HALF + 1.6)];
                f.put_rot(CLEAR_PRISM, Lit, edge, [3.0, H, 3.0], LYING);
                f.put_rot(PRISM, Vein, edge, [0.22, H, 0.22], LYING);
            }
            f.put_rot(PRISM, Jasper, [0.0, top - 44.0, 0.0], [5.0, H, 5.0], LYING);
        }
        1 => {
            for i in 0..4 {
                let x = -H + (i as f32 + 0.5) * CELL / 4.0;
                let chord = Vec3::new(x, top - 44.0, 0.0);
                for (dx, dz) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                    grow(f, PRISM, Jasper, chord, Vec3::new(x + dx * CELL / 8.0, top - 3.0, dz * (STREET_HALF - 2.0)), 2.0);
                }
                f.put(OCTA, Jasper, chord.into(), [8.0, 9.0, 8.0]);
                // Markers along the edge, leaning with the light.
                for s in [-1.0, 1.0] {
                    f.put(SPIRE, Lit, [x, top + 5.0, s * (STREET_HALF + 2.0)], [1.3, 6.5, 1.3]);
                }
            }
        }
        _ => {
            for s in [-1.0, 1.0] {
                for i in 0..46 {
                    let x = -H + (i as f32 + 0.5) * CELL / 46.0;
                    let h = f.rng.range(0.5, 1.25);
                    f.put(SPIRE, Quartz, [x, top + h + 0.6, s * (STREET_HALF + 2.2)], [0.16, h, 0.16]);
                }
            }
        }
    }
}

fn walkway(f: &mut Frame, side: f32, open_behind: bool, tier: u8) {
    // The ledge reaches out along its local Z, which has to point at the middle of the nave.
    let facing = if side > 0.0 { Quat::from_xyzw(0.0, 1.0, 0.0, 0.0) } else { Quat::IDENTITY };
    match tier {
        0 => {
            // It runs on under the wall, whose face is not flat.
            let (reach, under) = (WALKWAY / 2.0, 17.0);
            f.put_rot(LEDGE, Quartz, [0.0, H - 11.0, side * (H - reach + under)], [H, 11.0, reach + under], facing);
            if open_behind {
                // Carry the crossing street over the drop.
                f.put_rot(KEEL, Quartz, [0.0, H - 8.2, -side * 20.0], [H + 6.0, 8.0, 22.0], ALONG_NAVE);
            }
        }
        1 => {
            for i in 0..8 {
                let x = -H + (i as f32 + f.rng.range(0.2, 0.8)) * CELL / 8.0;
                let h = f.rng.range(3.0, 11.0);
                f.put(SPIRE, Quartz, [x, H + h - 1.5, side * (H - 4.0)], [h * 0.16, h, h * 0.16]);
            }
        }
        _ => {
            for i in 0..40 {
                let x = -H + (i as f32 + 0.5) * CELL / 40.0;
                let h = f.rng.range(0.4, 0.9);
                f.put(SPIRE, Quartz, [x, H + h - 0.1, side * (H - WALKWAY + 0.5)], [0.14, h, 0.14]);
            }
        }
    }
}

/// The lamps of the nave: clear prisms around a vein of light, and a crust at street level.
fn column(f: &mut Frame, cell: IVec3, tier: u8) {
    let z = cell.z as f32 * (COLUMN_Z - CELL);
    let living = cell.y >= 0;
    match tier {
        0 if living => {
            // A clear shaft with a thread of light in it, and six more packed around it. Every
            // storey or so one of them ends in a point, and the next begins.
            f.put(CLEAR_PRISM, Lit, [0.0, 0.0, z], [9.0, H, 9.0]);
            f.put(PRISM, Vein, [0.0, 0.0, z], [0.5, H, 0.5]);
            for (i, [dx, dz]) in AROUND.into_iter().enumerate() {
                let (x, dz) = (dx * 14.0, z + dz * 14.0);
                let (shape, m) = [(CLEAR_PRISM, Lit), (PRISM, Quartz)][i % 2];
                if (cell.y + i as i32 * 2) % 5 == 4 {
                    let tip = if i % 2 == 0 { CLEAR_SPIRE } else { SPIRE };
                    f.put(tip, m, [x, -20.0, dz], [6.4, H - 20.0, 6.4]);
                    f.put(tip, Lit, [x * 1.35, 30.0, z + (dz - z) * 1.35], [3.2, H, 3.2]);
                } else {
                    f.put(shape, m, [x, 0.0, dz], [6.4, H, 6.4]);
                }
            }
            if cell.y == 0 {
                crust(f, z);
            }
        }
        0 => {
            f.put(CLEAR_PRISM, Jasper, [0.0, 0.0, z], [21.0, H, 21.0]);
            // The same strands as above, burnt out.
            for (x, dz) in [(3.0, 1.0), (-4.0, 5.0), (-1.0, -6.0)] {
                f.put(PRISM, Needle, [x, 0.0, z + dz], [1.4, H, 1.4]);
            }
            for (x, dz) in [(23.0, 0.0), (-11.5, 20.0), (-11.5, -20.0)] {
                let top = if cell.y == -1 { H } else { f.rng.range(0.0, H) };
                f.put(SPIRE, Jasper, [x, (top - H) / 2.0, z + dz], [8.5, (top + H) / 2.0, 8.5]);
            }
        }
        1 if living && cell.y == 0 => {
            for _ in 0..16 {
                let (dx, dz) = (f.rng.range(-1.0, 1.0), f.rng.range(-1.0, 1.0));
                let lean = Vec3::new(dx, f.rng.range(1.1, 2.4), dz).normalize();
                let foot = Vec3::new(dx * 20.0, -H - 10.0, z + dz * 20.0);
                let len = f.rng.range(22.0, 50.0);
                let shape = if f.rng.chance(0.6) { CLEAR_SPIRE } else { SPIRE };
                grow(f, shape, Quartz, foot, foot + lean * len, len * 0.08);
            }
        }
        _ => {}
    }
}

/// Where a living column stands on a dead one: a plinth, and spires leaning away from it.
fn crust(f: &mut Frame, z: f32) {
    f.put(PRISM, Jasper, [0.0, -H - 20.0, z], [35.0, 15.0, 35.0]);
    for (i, [dx, dz]) in AROUND.into_iter().enumerate() {
        let foot = Vec3::new(dx * 20.0, -H - 20.0, z + dz * 20.0);
        let lean = Vec3::new(dx * 0.34, 1.0, dz * 0.34).normalize();
        let (len, r) = if i % 2 == 0 { (84.0, 6.5) } else { (58.0, 5.0) };
        grow(f, CLEAR_SPIRE, Quartz, foot, foot + lean * len, r);
    }
}

/// Everything in one rib that leans at 60 degrees: struts between column and wall, and gables over
/// the street. One line runs unbroken from the foot of the wall, through the column, to the ridge.
fn frame_of_the_nave(f: &mut Frame, tier: u8) {
    if tier != 0 {
        return;
    }
    let at = |y: f32, z: f32| Vec3::new(0.0, y - H, z);
    let rise = (NAVE_HALF - COLUMN_Z) * SLOPE;
    let ridge = COLUMN_Z * SLOPE;
    for s in [-1.0, 1.0] {
        for i in 0..5 {
            let (low, high) = (9.0 + i as f32 * rise, 9.0 + (i + 1) as f32 * rise);
            let (from, to) = if i % 2 == 0 { (NAVE_HALF, COLUMN_Z) } else { (COLUMN_Z, NAVE_HALF) };
            grow(f, CLEAR_PRISM, Quartz, at(low, s * from), at(high, s * to), 9.0);
            grow(f, PRISM, Quartz, at(low, s * from), at(high, s * to), 2.6);
            if i % 2 == 0 {
                f.put(CLEAR_OCTA, Lit, at(high, s * COLUMN_Z).into(), [34.0, 42.0, 34.0]);
            }
        }
        // Gables at the second and the last node, the upper one heavier.
        for (i, r) in [(1, 9.0), (5, 15.0)] {
            let node = 9.0 + i as f32 * rise;
            lit_beam(f, at(node, s * COLUMN_Z), at(node + ridge, 0.0), r);
        }
        // The upper vault has no columns: its gable springs from the walls.
        let wall = 2.5 * CELL;
        let spring = CELL * city::UPPER_VAULT as f32 - 420.0;
        grow(f, PRISM, Lit, at(spring, s * wall), at(spring + wall * SLOPE, 0.0), 26.0);
    }
    for i in [1, 5] {
        f.put(CLEAR_OCTA, Lit, at(9.0 + i as f32 * rise + ridge, 0.0).into(), [30.0, 46.0, 30.0]);
        f.put(OCTA, Vein, at(9.0 + i as f32 * rise + ridge, 0.0).into(), [9.0, 18.0, 9.0]);
    }
}

/// Struts that came down long ago and lie across the depth, wall to wall.
fn fallen(f: &mut Frame, cell: IVec3, tier: u8) {
    if tier != 0 || !f.rng.chance(0.4) {
        return;
    }
    let side = if f.rng.chance(0.5) { 1.0 } else { -1.0 };
    let low = Vec3::new(f.rng.range(-H, H), f.rng.range(-70.0, 0.0), -side * 1.6 * CELL);
    let high = Vec3::new(f.rng.range(-H, H) * 1.6, f.rng.range(60.0, 180.0), side * 1.6 * CELL);
    // Leave the view from the lowest walkway clear of anything heavy.
    let r = f.rng.range(6.0, 15.0) * if cell.y == -2 { 0.5 } else { 1.0 };
    grow(f, CLEAR_PRISM, Jasper, low, high, r);
    grow(f, PRISM, Needle, low, high, r * 0.12);
}

/// One crystal, hollowed into a six-sided way through. It has never closed.
fn gate(f: &mut Frame, tier: u8) {
    if tier != 0 {
        return;
    }
    let half = 1.5 * CELL;
    let height = CELL * city::GATE_HEIGHT as f32;
    for row in 0..5 {
        // Each ring stands a little further in than the last, seen from either side.
        let middle = (row as f32 - 2.0).abs();
        let inset = 30.0 - middle * 13.0;
        let x = (row as f32 - 2.0) * 42.0;
        let m = if row % 2 == 0 { Lit } else { Quartz };
        // The corner of the opening is cut along a line at 60 degrees.
        let knee = height - half / 2.0 * SLOPE;
        for s in [-1.0, 1.0] {
            let jamb = Vec3::new(x, -20.0 - H, s * (half - inset));
            lit_beam(f, jamb, jamb + Vec3::Y * (knee + 20.0), 24.0);
            // Behind the cut, prisms fill the corner; the outermost rings stand free of it.
            let layers = if row % 4 == 0 { 1 } else { 5 };
            for layer in 0..layers {
                let out = layer as f32 * 40.0 - inset;
                let a = Vec3::new(x, knee - H + out * 0.5, s * (half + out * 0.866));
                let b = Vec3::new(x, height - H + out * 0.5, s * (half / 2.0 + out * 0.866));
                if layer == 0 {
                    lit_beam(f, a, b, 24.0);
                } else {
                    grow(f, PRISM, Quartz, a, b, 24.0);
                }
            }
            f.put(OCTA, m, [x, knee - H, s * (half - inset)], [30.0, 36.0, 30.0]);
        }
        let lintel = Vec3::new(x, height - H - inset, -half / 2.0);
        lit_beam(f, lintel, lintel + Vec3::Z * half, 24.0);
    }
    aureole(f);
}

/// The gate seen from outside: an aureole of crystal that broke out through the jasper around the
/// only opening. Six long spires, where the corners of a hexagon are, and a crowd between them.
fn aureole(f: &mut Frame) {
    let corner = |i: usize| Vec3::new(0.0, AROUND[i % 6][1], AROUND[i % 6][0]);
    let middle = Vec3::new(H - 24.0, 1.5 * CELL - H, 0.0);
    // The opening is a square, so its corners reach further than the hexagon around it, and no root
    // may show above the street.
    let clear = |way: Vec3| (1.5 * CELL + 75.0) / way.y.abs().max(way.z.abs());
    for i in 0..6 {
        let (way, next) = (corner(i), corner(i + 1));
        let (foot, lean) = (middle + way * clear(way), (way + Vec3::X * 0.16).normalize());
        grow_out(f, CLEAR_SPIRE, Lit, foot, lean, 900.0, 42.0);
        grow_out(f, PRISM, Vein, foot, lean, 700.0, 3.0);
        for j in 0..16 {
            let t = (j as f32 + f.rng.range(0.1, 0.9)) / 16.0;
            // Shorter towards the middle of each side, which keeps six points in the outline.
            let waist = (2.0 * t - 1.0).abs();
            let side = way + (next - way) * t;
            let foot = middle + side * f.rng.range(318.0, 400.0).max(clear(side));
            let lean = side.normalize() + Vec3::X * f.rng.range(0.1, 0.75);
            let len = (130.0 + 400.0 * waist) * f.rng.range(0.5, 1.15);
            let thick = len * f.rng.range(0.055, 0.1);
            let (shape, m) = [(SPIRE, Lit), (CLEAR_SPIRE, Lit)][j % 2];
            grow_out(f, shape, m, foot, lean.normalize(), len, thick);
        }
    }
}
