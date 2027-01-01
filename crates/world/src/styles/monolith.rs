//! Monolith: sheer masses of one matte stone, standing apart so that light can come between them.
//!
//! The walls of the nave are rows of monoliths, some of them kilometres tall. The sun (see
//! `crates/render/src/styles/monolith.rs`) stands high in the south-east. Its rays come in through
//! slots in the outer wall, pass between the monoliths of the south wall, and land on the street
//! and the north wall. So the south is a silhouette, and the north is the screen.
//!
//! Lengths along the nave are in cells inward from the gate; everything else is in metres.

use crate::build::*;
use crate::city;
use crate::measure::CELL;
use crate::piece::{Piece, Shape};
use crate::rng::Rng;
use glam::{IVec3, Quat, Vec3};
use Material::*;

/// Must match the constants in `crates/render/shaders/monolith/surface.frag`.
#[derive(Clone, Copy)]
#[repr(u8)]
enum Material {
    Stone = 0,
    Ember = 1,
}

impl From<Material> for u8 {
    fn from(m: Material) -> u8 {
        m as u8
    }
}

/// A box with no bevel. At this scale an edge is a line, not a surface.
const BOX: Shape = Shape(Shape::OWN);
/// Leans out towards +Z: nothing at the foot, full depth at the top.
const WEDGE: Shape = Shape(Shape::OWN + 1);
/// Smooth, and exactly round when its three half-sizes are equal.
const SPHERE: Shape = Shape(Shape::OWN + 2);

/// How thick the walls are, and so how deep the slots between monoliths.
const THICK: f32 = 110.0;
/// Width of the slots that separate one monolith from the next.
const SLOT: f32 = 9.0;
/// Distance of the nave's lower walls from its middle.
const NAVE: f32 = 1.5 * CELL;

/// Turns something that faces south to face north.
const HALF_TURN: Quat = Quat::from_xyzw(0.0, 1.0, 0.0, 0.0);

const SOUTH: u64 = 0;
const NORTH: u64 = 1;

// ---------------------------------------------------------------------------------------------
// Light

/// Where sunlight crosses the nave: stretches of the lower south wall left open for it.
const SHEETS: [[f32; 2]; 6] = [[1.08, 3.0], [5.2, 5.65], [9.95, 14.4], [16.2, 16.8], [18.6, 19.6], [22.0, 23.0]];
/// Further in, the way ahead is bright: openings of this width repeat with this period.
const FAR_FROM: f32 = 25.0;
const FAR_PERIOD: f32 = 5.0;
const FAR_OPEN: f32 = 2.6;
/// Cells inward that the sun's rays shift for every metre they travel across the nave.
const SHIFT: f32 = 0.35 / 0.55 / CELL;

/// The part of `a..b` that is open to the sun, in cells inward as measured at the lower south wall.
/// Openings are widened by `margin` at either end.
fn sheet(a: f32, b: f32, margin: [f32; 2]) -> Option<[f32; 2]> {
    let far = FAR_FROM + ((a - FAR_FROM) / FAR_PERIOD).floor() * FAR_PERIOD;
    SHEETS
        .into_iter()
        .chain((far >= FAR_FROM).then_some([far, far + FAR_OPEN]))
        .chain((far + FAR_PERIOD >= FAR_FROM).then_some([far + FAR_PERIOD, far + FAR_PERIOD + FAR_OPEN]))
        .map(|[lo, hi]| [(lo - margin[0]).max(a), (hi + margin[1]).min(b)])
        .find(|[lo, hi]| hi > lo)
}

// ---------------------------------------------------------------------------------------------
// The plan of the masses

/// Where one monolith ends and the next begins, in cells from the start of a movement.
const JOINTS: [i32; 9] = [0, 3, 6, 8, 9, 12, 16, 20, 21];
const MOVEMENT: i32 = 24;

/// How far each monolith of the first movement stands out from the wall behind it, for the
/// lower, middle and upper nave. Later movements are shuffled from the same depths.
const NORTH_DEPTH: [[f32; 9]; 3] = [
    [0.0, 40.0, 12.0, 0.0, 60.0, 0.0, 50.0, 0.0, 24.0],
    [60.0, 150.0, 20.0, 0.0, 185.0, 40.0, 240.0, 0.0, 90.0],
    [90.0, 330.0, 200.0, 420.0, 260.0, 380.0, 150.0, 400.0, 300.0],
];
const SOUTH_DEPTH: [[f32; 9]; 3] = [
    [0.0, 30.0, 0.0, 0.0, 20.0, 0.0, 40.0, 0.0, 10.0],
    [0.0, 30.0, 335.0, 0.0, 60.0, 0.0, 150.0, 0.0, 40.0],
    [200.0, 90.0, 380.0, 150.0, 300.0, 120.0, 420.0, 260.0, 340.0],
];

/// The monolith a cell of the nave's side walls belongs to: its depth, and whether it begins or
/// ends at this cell.
fn monolith(g: i32, y: i32, side: u64) -> (f32, bool, bool) {
    let (movement, m) = (g.div_euclid(MOVEMENT), g.rem_euclid(MOVEMENT));
    let i = JOINTS.iter().rposition(|&j| j <= m).unwrap_or(0);
    let zone = if y < city::LOWER_VAULT { 0 } else if y < city::UPPER_VAULT { 1 } else { 2 };
    let pick = if movement == 0 { i } else { Rng::at(IVec3::new(movement, zone, i as i32), side).below(9) as usize };
    let table = if side == NORTH { &NORTH_DEPTH } else { &SOUTH_DEPTH };
    // The foot of every wall stays back, which leaves the walkway clear and the mass hanging.
    let depth = if y == 0 { 0.0 } else { table[zone as usize][pick] };
    let next = JOINTS.get(i + 1).copied().unwrap_or(MOVEMENT);
    (depth, m == JOINTS[i], m + 1 == next)
}

pub fn build_cell(cell: IVec3, tier: u8, base: Vec3, out: &mut Vec<Piece>) {
    if tier != 0 {
        return;
    }
    let g = city::inward(cell);
    if g < 0 {
        for_walls(cell, tier, base, out, |f, _| outer_wall(f, cell));
    } else {
        for_walls(cell, tier, base, out, |f, side| inner_wall(f, cell, g, side));
        for_floors(cell, tier, base, out, |f, ceiling| floor(f, cell, g, ceiling));
    }
    if cell.z == 0 {
        free(&mut free_frame(cell, tier, base, out), cell, g);
    }
}

/// A full-height stretch of wall from `a` to `b` along it, standing out by `n`.
fn slab(f: &mut Frame, a: f32, b: f32, n: f32) {
    if b - a > 0.5 {
        f.put(BOX, Stone, [(a + b) / 2.0, 0.0, (n - THICK) / 2.0], [(b - a) / 2.0, LAP, (n + THICK) / 2.0]);
    }
}

/// A wall with one small, deep hole in it, `size` wide and twice as tall, centred on `u`, `v`.
fn pierced(f: &mut Frame, [a, b]: [f32; 2], n: f32, u: f32, v: f32, size: f32) {
    let (w, h) = (size / 2.0, size);
    slab(f, a, u - w, n);
    slab(f, u + w, b, n);
    for (from, to) in [(-LAP, v - h), (v + h, LAP)] {
        f.put(BOX, Stone, [u, (from + to) / 2.0, (n - THICK) / 2.0], [w + 0.1, (to - from) / 2.0, (n + THICK) / 2.0]);
    }
    f.put(BOX, Stone, [u, v, -THICK + 2.0], [w + 1.0, h + 1.0, 2.0]);
}

fn inner_wall(f: &mut Frame, cell: IVec3, g: i32, side: u64) {
    if g == 0 {
        // Above the street the gate's southern cheek is missing, so that the sun reaches the
        // place where you come in.
        if side != SOUTH || cell.y < 1 {
            slab(f, -LAP, LAP, 0.0);
        }
        return;
    }
    if side > NORTH && cell.z >= 2 && cell.y >= 4 {
        // Streets to the south lose their upper walls and lie open to the sun.
        return;
    }
    if side > NORTH || cell.z.abs() > 3 || cell.y < 0 {
        slab(f, -LAP, LAP, 0.0);
        return;
    }
    let (depth, begins, ends) = monolith(g, cell.y, side);
    // X of a south wall runs inward, X of a north wall outward.
    let (low, high) = if side == SOUTH { (begins, ends) } else { (ends, begins) };
    let a = if low { -H + SLOT / 2.0 } else { -LAP };
    let b = if high { H - SLOT / 2.0 } else { LAP };
    if let Some([from, to]) = gap(cell, g, depth).filter(|_| side == SOUTH) {
        slab(f, a, from, depth);
        slab(f, to, b, depth);
    } else if (side, g, cell.y) == (NORTH, 4, 0) {
        // In the light, straight ahead on the right when you come in: something to measure by.
        pierced(f, [a, b], depth, 8.0, -46.0, 7.4);
    } else if f.rng.chance(0.09) {
        let (u, v) = (f.rng.range(-50.0, 50.0), f.rng.range(-60.0, 60.0));
        pierced(f, [a, b], depth, u, v, 7.4);
    } else {
        slab(f, a, b, depth);
    }
}

/// The opening for the sun in a cell of the south wall, in metres from the middle of the cell, when
/// the wall there stands out by `depth`.
fn gap(cell: IVec3, g: i32, depth: f32) -> Option<[f32; 2]> {
    if g < 1 || !(1..=2).contains(&cell.z) || !(1..city::UPPER_VAULT - 1).contains(&cell.y) {
        return None;
    }
    let start = g as f32 + (cell.z - 1) as f32 * CELL * SHIFT;
    // The rays cross the thickness of the wall at a slant, so the opening is wider than the sheet.
    sheet(start, start + 1.0, [THICK * SHIFT, depth * SHIFT]).map(|s| s.map(|at| (at - start - 0.5) * CELL))
}

fn floor(f: &mut Frame, cell: IVec3, g: i32, ceiling: bool) {
    if ceiling && city::is_crossing(cell) && cell.z.abs() > 3 {
        return;
    }
    // The ledge where the nave widens must not stand in the sun's way.
    let open = if !ceiling && cell.y == city::LOWER_VAULT { gap(cell, g, 0.0) } else { None };
    let [from, to] = open.unwrap_or([LAP, LAP]);
    for [a, b] in [[-LAP, from], [to, LAP]] {
        if b - a > 0.5 {
            f.put(BOX, Stone, [-(a + b) / 2.0, 0.0, -20.0], [(b - a) / 2.0, LAP, 20.0]);
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Outside

/// Vertical masses of the outer wall: from and to (cells north, then south, of the gate), lowest
/// cell, and how far they stand out.
const OUTER: [(i32, i32, i32, f32); 7] = [
    (-7, -5, -2, 170.0),
    (-9, -8, -40, 60.0),
    (-14, -10, 3, 330.0),
    (-17, -15, -40, 90.0),
    (-24, -18, -6, 240.0),
    (8, 8, -40, 130.0),
    (12, 15, 2, 100.0),
];

fn outer_wall(f: &mut Frame, cell: IVec3) {
    if (2..4).contains(&cell.z) && (1..5).contains(&cell.y) {
        return window(f, cell);
    }
    let depth = OUTER
        .iter()
        .find(|(from, to, foot, _)| (*from..=*to).contains(&cell.z) && cell.y >= *foot)
        .map_or(0.0, |m| m.3);
    if cell.y >= 7 && cell.z >= 4 {
        // Where the sheets of light come in. X of the outer wall runs north.
        let south = (cell.z as f32 + 0.5) * CELL;
        let at = |z: f32| (z - NAVE) * SHIFT;
        if let Some([a, b]) = sheet(at(south - CELL), at(south), [THICK / CELL, 0.0]) {
            let u = |s: f32| south - H - (s / SHIFT + NAVE);
            slab(f, -LAP, u(b), 0.0);
            slab(f, u(a), LAP, 0.0);
            return;
        }
    }
    if f.rng.chance(0.03) {
        let (u, v) = (f.rng.range(-50.0, 50.0), f.rng.range(-60.0, 60.0));
        return pierced(f, [-LAP, LAP], depth, u, v, 14.8);
    }
    slab(f, -LAP, LAP, depth);
}

/// The one opening beside the gate. It is placed so that the sun falls on the street at the spot
/// where you come in.
fn window(f: &mut Frame, cell: IVec3) {
    const LEFT: f32 = 375.0;
    const SILL: f32 = 480.0;
    // Up to three blocks around it: below the sill, north of it, and south of it.
    let (v, u) = (SILL - (cell.y as f32 + 0.5) * CELL, cell.z as f32 * CELL - LEFT);
    if v > -H {
        let top = v.min(LAP);
        f.put(BOX, Stone, [0.0, (top - LAP) / 2.0, -20.0], [LAP, (top + LAP) / 2.0, 20.0]);
    }
    if u < H {
        f.put(BOX, Stone, [(u + LAP) / 2.0, 0.0, -20.0], [(LAP - u) / 2.0, LAP, 20.0]);
    }
}

// ---------------------------------------------------------------------------------------------
// Everything else

/// Under the street: fins that carry the walls, beams between them, and the last live mains.
fn underlayer(f: &mut Frame, cell: IVec3, g: i32) {
    let x = g as f32;
    let (bottom, top) = (cell.y as f32 * CELL, (cell.y + 1) as f32 * CELL);
    let m = g.rem_euclid(8);
    if m == 6 {
        mass(f, cell, [x, x + 1.0], [bottom, top.min(-20.0)], [-NAVE, -165.0]);
        if cell.y >= -3 {
            // One main leaves the wall here and climbs to the street.
            let foot = if cell.y == -3 { 0.0 } else { -LAP };
            let head = if cell.y == -1 { H - 20.0 } else { LAP };
            f.put(BOX, Ember, [H, (foot + head) / 2.0, -210.0], [0.5, (head - foot) / 2.0, 0.5]);
        }
    }
    if m == 2 {
        mass(f, cell, [x, x + 0.6], [bottom, top.min(-20.0)], [150.0, NAVE]);
    }
    if m == 1 && g > 8 && cell.y <= -2 {
        mass(f, cell, [x, x + 1.0], [bottom, top], [-70.0, 70.0]);
    }
    if m == 1 && g > 8 && cell.y == -2 {
        mass(f, cell, [x - 1.2, x + 1.8], [bottom + 60.0, top - 15.0], [-NAVE, 110.0]);
    }
    if cell.y == -3 {
        for s in [-1.0, 1.0] {
            f.put(BOX, Ember, [0.0, 0.0, s * (NAVE - 0.2)], [LAP, 0.7, 0.7]);
        }
    }
}

/// A box between two corners. X is in cells inward from the gate, Y in metres above the street, Z
/// in metres across the nave.
fn mass(f: &mut Frame, cell: IVec3, x: [f32; 2], y: [f32; 2], z: [f32; 2]) {
    let here = Vec3::new(city::inward(cell) as f32 + 0.5, (cell.y as f32 + 0.5) * CELL, cell.z as f32 * CELL);
    let at = [
        (here.x - (x[0] + x[1]) / 2.0) * CELL,
        (y[0] + y[1]) / 2.0 - here.y,
        (z[0] + z[1]) / 2.0 - here.z,
    ];
    f.put(BOX, Stone, at, [(x[1] - x[0]) / 2.0 * CELL, (y[1] - y[0]) / 2.0, (z[1] - z[0]) / 2.0]);
}

/// Everything that is not a wall or a floor. Called for the middle row of cells only. The landmarks
/// behind this gate are placed by hand.
fn free(f: &mut Frame, cell: IVec3, g: i32) {
    let x = g as f32;
    // The street runs on outside for a kilometre, over nothing.
    if cell.y == -1 && g >= -6 {
        mass(f, cell, [x, x + 1.0], [-14.0, 0.0], [-STREET_HALF, STREET_HALF]);
        if g > 0 {
            mass(f, cell, [x, x + 1.0], [-20.0, 0.0], [-NAVE, WALKWAY - NAVE]);
            mass(f, cell, [x, x + 1.0], [-20.0, 0.0], [NAVE - WALKWAY, NAVE]);
        }
    }
    if g > 0 && cell.y < 0 {
        underlayer(f, cell, g);
    }
    if cell.y != 0 || g <= 0 {
        return;
    }
    match g {
        4 => mass(f, cell, [4.15, 5.6], [285.0, 370.0], [-NAVE, -95.0]),
        5 => mass(f, cell, [5.3, 7.1], [430.0, 540.0], [-NAVE, -112.0]),
        // Leans over the street, and carries on upwards as a monolith of the middle nave.
        6 => {
            let (foot, top) = (CELL, city::LOWER_VAULT as f32 * CELL);
            let at = [-0.5 * CELL, (foot + top) / 2.0 - H, NAVE - 75.0];
            f.put_rot(WEDGE, Stone, at, [CELL - SLOT / 2.0, (top - foot) / 2.0, 75.0], HALF_TURN);
        }
        // The one curve in the city, held by nothing.
        12 => f.put(SPHERE, Stone, [-0.3 * CELL, 660.0 - H, 0.0], [245.0; 3]),
        // A ziggurat standing on its head.
        17 => {
            for i in 0..4 {
                let (i, reach) = (i as f32, 110.0 + 75.0 * i as f32);
                mass(f, cell, [17.0, 20.0], [420.0 + 170.0 * i, 590.0 + 170.0 * i], [NAVE - reach, NAVE]);
            }
        }
        _ => {}
    }
}
