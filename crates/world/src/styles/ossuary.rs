//! Ossuary: a cathedral that was secreted and not built. The nave is a ribcage lying on its back:
//! the street is its spine, and ribs rise from under the street, pass through the walkways, climb
//! the walls and meet in a second spine overhead. Skin stretched between them lets light through.
//!
//! Between the ribs the walls carry windows of skin, lit from behind, and the gate is the mouth.
//!
//! Most pieces here are very large single shapes, grown in `crates/render/src/styles/ossuary.rs`.
//! Their sizes appear in both files, because a shape only looks right near the proportions it was
//! grown at.

use crate::build::*;
use crate::city::{self, Spot};
use crate::measure::CELL;
use crate::piece::{Piece, Shape};
use crate::styles::cage::{self, Kit};
use crate::styles::Style;
use glam::{IVec3, Quat, Vec3};
use Material::*;

// The shapes this style defines.
const RING: Shape = Shape(4);
const SKIN: Shape = Shape(5);
const PARTED_SKIN: Shape = Shape(6);
const VERTEBRA: Shape = Shape(7);
const SOCKET: Shape = Shape(8);
const FLOW: Shape = Shape(9);
const TONGUE: Shape = Shape(10);
const MOUTH: Shape = Shape(11);
const LONG_BONE: Shape = Shape(12);
const TENDON: Shape = Shape(13);
const PEARL: Shape = Shape(14);
const PLEATS: Shape = Shape(15);
/// This style replaces the straight column with a swelling strand.
const CORD: Shape = Shape::COLUMN;

/// Must match the constants in `crates/render/shaders/ossuary/surface.frag`.
#[derive(Clone, Copy)]
#[repr(u8)]
enum Material {
    /// Old bone with a skin of pearl over it.
    Bone = 0,
    /// Thin enough for light to pass.
    Membrane = 1,
    /// Floors of mother-of-pearl, worn until they mirror.
    Nacre = 2,
    /// Wet red stone: what bone turns into under the street.
    Jasper = 3,
    Tendon = 4,
    /// A pearl with light inside it.
    Lantern = 5,
    /// The outside of the city.
    Husk = 6,
    Pearl = 7,
    /// A rim of bone with a skin stretched across it. Light from behind comes through most of them.
    Window = 8,
    /// The same in jasper.
    Ember = 9,
}

impl From<Material> for u8 {
    fn from(m: Material) -> u8 {
        m as u8
    }
}

/// The box a ring fills, relative to the point of the street it grows from.
const RING_CENTRE: Vec3 = Vec3::new(-34.0, 455.0, 0.0);
const RING_HALF: Vec3 = Vec3::new(62.0, 560.0, 292.0);
/// The box of a wall. The plane of the wall runs just behind its grooves.
const WALL_AT: [f32; 3] = [0.0, 0.0, 10.0];
const WALL_HALF: [f32; 3] = [LAP, LAP, 24.0];
/// Length of one vertebra of the street.
const VERTEBRA_STEP: f32 = CELL / 4.0;

pub fn build_cell(spot: &Spot, tier: u8, base: Vec3, out: &mut Vec<Piece>) {
    let cell = spot.local;
    for_walls(spot, tier, base, out, |f, side| {
        // The mouth of the city bends down over the wall under the gate, on both sides of it.
        let under_gate = [(-1, 3), (1, 2)].contains(&(city::inward(cell), side)) && cell.y == -1 && cell.z.abs() <= 1;
        if under_gate {
            return sill(f, cell, tier);
        }
        if city::is_outside(cell) {
            outer_wall(f, cell, tier);
        } else if cell.y >= 0 {
            upper_wall(f, cell, tier);
        } else {
            lower_wall(f, tier);
        }
    });
    for_floors(spot, tier, base, out, |f, ceiling| {
        // The nave has no roof: what light there is comes in from above.
        let open_sky = ceiling && cell.y == city::ROOF - 1;
        // The floor of the gate is part of its mouth.
        let in_gate = city::inward(cell) == 0;
        if tier == 0 && !open_sky && !in_gate {
            f.put(FLOW, if cell.y >= 0 { Bone } else { Jasper }, WALL_AT, WALL_HALF);
        }
    });
    if !city::is_outside(cell) {
        nave(&mut free_frame(spot, tier, base, out), cell, spot.cell, tier);
        let kit = Kit { style: Style::Ossuary, iron: Tendon as u8, timber: Bone as u8, stone: Bone as u8, chain: None, wheel: None };
        cage::build(spot, tier, base, out, &kit, 0);
    }
}

// ---------------------------------------------------------------------------------------------
// Walls

fn upper_wall(f: &mut Frame, cell: IVec3, tier: u8) {
    if tier == 0 {
        f.put(FLOW, Bone, WALL_AT, WALL_HALF);
    }
    // Plain in the side streets and near the roof, where nobody looks closely, and behind the mouth.
    if cell.y >= 12 || cell.z.abs() > 4 || city::inward(cell) == 0 {
        return;
    }
    match tier {
        // One great window between every two ribs, or a pair: a gallery, as in any cathedral.
        0 => match cell.y.rem_euclid(3) {
            0 => socket(f, Window, [0.0, 10.0], [50.0, 74.0]),
            1 => {
                let up = f.rng.range(-6.0, 6.0);
                socket(f, Window, [-33.0, up], [29.0, 47.0]);
                socket(f, Window, [33.0, -up], [29.0, 47.0]);
            }
            _ => socket(f, Window, [0.0, -12.0], [45.0, 54.0]),
        },
        // Small ones crowd into what is left, mostly near the corners.
        1 => {
            for _ in 0..2 {
                let corner = [f.rng.range(46.0, 64.0), f.rng.range(62.0, 88.0)];
                let sign = [if f.rng.chance(0.5) { 1.0 } else { -1.0 }, if f.rng.chance(0.5) { 1.0 } else { -1.0 }];
                let mut r = f.rng.range(9.0, 15.0);
                let mut at = [corner[0] * sign[0], corner[1] * sign[1]];
                for _ in 0..3 {
                    let low = cell.y == 0 && at[1] < -60.0;
                    if !low {
                        socket(f, Window, at, [r, r * 1.2]);
                    }
                    r *= f.rng.range(0.5, 0.8);
                    at = beside(f, at, r * 2.8);
                }
            }
        }
        2 if cell.y == 0 => foot(f),
        _ => {}
    }
}

/// A place this far away in some direction, for the next of a cluster.
fn beside(f: &mut Frame, [x, y]: [f32; 2], far: f32) -> [f32; 2] {
    let (across, up) = (f.rng.range(-1.0, 1.0), f.rng.range(-1.0, 0.6));
    let length = (across * across + up * up).sqrt().max(0.05);
    // Not so far to the side that a rib would hide half of it.
    [(x + across / length * far).clamp(-68.0, 68.0), y + up / length * far]
}

/// The wall just under the gate starts lower, or it would grow through the lip of the mouth.
fn sill(f: &mut Frame, cell: IVec3, tier: u8) {
    if tier == 0 {
        let (m, out) = if city::is_outside(cell) { (Husk, -10.0) } else { (Jasper, 10.0) };
        f.put(FLOW, m, [0.0, -40.0, out], WALL_HALF);
    }
}

/// A cup standing out of a wall. `half` is the size of its rim; the flare around it is wider.
fn socket(f: &mut Frame, m: Material, [x, y]: [f32; 2], [rx, ry]: [f32; 2]) {
    socket_on(f, m, [x, y, 0.0], [rx, ry]);
}

/// The same on a surface that stands out from the wall.
fn socket_on(f: &mut Frame, m: Material, [x, y, lift]: [f32; 3], [rx, ry]: [f32; 2]) {
    let size = f.rng.range(0.9, 1.1);
    let tilt = f.rng.range(-0.06, 0.06);
    let deep = (rx * 0.6).min(19.0);
    // Its foot is buried, and its skin stands clear of the bundles of the wall behind it.
    let out = lift + (deep - 2.0).max(13.0 + deep * 0.3);
    let half = [rx * size * 1.5, ry * size * 1.5, deep];
    let lean = Quat::from_xyzw(0.0, 0.0, tilt, (1.0 - tilt * tilt).sqrt());
    f.put_rot(SOCKET, m, [x, y, out], half, lean);
}

/// Where a wall meets the walkway, in lumps that grew one over another: the size of a person.
fn foot(f: &mut Frame) {
    for i in 0..30 {
        let u = -H + (i as f32 + f.rng.unit()) * CELL / 30.0;
        let r = f.rng.range(2.0, 6.5);
        let m = if f.rng.chance(0.25) { Pearl } else { Bone };
        f.put(PEARL, m, [u, -H + r * 0.25, 12.0 - r * 0.4], [r * 1.5, r, r]);
    }
}

fn lower_wall(f: &mut Frame, tier: u8) {
    match tier {
        0 => {
            f.put(FLOW, Jasper, WALL_AT, WALL_HALF);
            // Blind sockets. Behind a few of them something is still warm.
            if f.rng.chance(0.45) {
                let r = f.rng.range(24.0, 46.0);
                let at = [f.rng.range(-35.0, 35.0), f.rng.range(-35.0, 35.0)];
                let high = r * f.rng.range(0.9, 1.4);
                socket(f, Ember, at, [r, high]);
            }
        }
        1 => {
            // Eggs, or embers.
            if f.rng.chance(0.3) {
                let (u, v) = (f.rng.range(-70.0, 70.0), f.rng.range(-70.0, 70.0));
                for i in 0..5 {
                    let r = f.rng.range(1.5, 5.0);
                    let at = [u + f.rng.range(-9.0, 9.0), v + f.rng.range(-9.0, 9.0), f.rng.range(14.0, 20.0)];
                    f.put(PEARL, if i < 3 { Lantern } else { Jasper }, at, [r, r * 1.3, r]);
                }
            }
            for _ in 0..2 {
                let a = Vec3::new(f.rng.range(-H, 0.0), f.rng.range(0.0, H), -24.0);
                let b = Vec3::new(f.rng.range(0.0, H), f.rng.range(0.0, H), -24.0);
                let sag = f.rng.range(25.0, 70.0);
                tendon(f, a, b, sag, 6.0);
            }
        }
        _ => {}
    }
}

/// The outside is laid in blocks this many cells wide and high, with the gate in the middle of one.
const BLOCK: [i32; 2] = [5, 4];

fn outer_wall(f: &mut Frame, cell: IVec3, tier: u8) {
    if tier != 0 {
        return;
    }
    let gate_block = (-2..=2).contains(&cell.z) && (-BLOCK[1]..BLOCK[1]).contains(&cell.y);
    if gate_block {
        // Pleats here would close the gate.
        f.put(FLOW, Husk, [0.0, 0.0, -10.0], WALL_HALF);
        return;
    }
    if (cell.z + 2).rem_euclid(BLOCK[0]) == 2 && cell.y.rem_euclid(BLOCK[1]) == 0 {
        let (wide, high) = (BLOCK[0] as f32 * H, BLOCK[1] as f32 * H);
        f.put(PLEATS, Husk, [0.0, high - H, 20.0], [wide + 1.5 + 26.0, high + 0.2, 45.0]);
    }
    barnacles(f, cell);
}

/// Colonies of old sockets, as on the skin of a whale. They crowd around the folds of the mouth,
/// and thin out away from it.
fn barnacles(f: &mut Frame, cell: IVec3) {
    let (across, up) = (cell.z as f32, cell.y as f32 - 0.8);
    let away = (across * across + up * up).sqrt();
    if !(6.8..40.0).contains(&away) || !f.rng.chance(1.6 / (away - 5.2)) {
        return;
    }
    let mut r = f.rng.range(24.0, 52.0);
    let mut at = [f.rng.range(-50.0, 50.0), f.rng.range(-40.0, 60.0)];
    for _ in 0..5 {
        let high = r * f.rng.range(0.9, 1.2);
        socket_on(f, Husk, [at[0], at[1], 30.0], [r, high]);
        r *= f.rng.range(0.5, 0.85);
        at = beside(f, at, r * 2.6);
    }
}

// ---------------------------------------------------------------------------------------------
// Structures standing free in the nave. The frame's origin is the centre of the cell.

fn nave(f: &mut Frame, cell: IVec3, world: IVec3, tier: u8) {
    if city::inward(cell) == 0 {
        if cell.y == 0 && cell.z == 0 {
            gate(f, tier);
        }
        return;
    }
    if cell.z == 0 && cell.y == 0 {
        vault(f, cell, tier);
        street(f, tier);
    }
    // Far enough apart that most of the light gets past them, down to the vault below.
    if cell.z == 0 && cell.y == city::LOWER_VAULT && tier == 0 && cell.x.rem_euclid(4) == 0 {
        high_ring(f, CELL * 2.5, CELL * 8.0);
    }
    if cell.z == 0 && cell.y == city::UPPER_VAULT && tier == 0 && cell.x.rem_euclid(8) == 2 {
        high_ring(f, CELL * 3.5, CELL * 24.0);
    }
    if tier == 0 && [(2, city::LOWER_VAULT), (3, city::UPPER_VAULT)].contains(&(cell.z.abs(), cell.y)) {
        ledge(f, cell, world);
    }
    if cell.z.abs() == 1 && cell.y == 0 {
        walkway(f, cell.z as f32, tier);
    }
    if cell.z.abs() == 1 && cell.y < 0 {
        leg(f, cell, tier);
        if tier == 1 {
            slack(f, cell);
        }
    }
    if cell.z.abs() == 1 && city::is_crossing(cell) && (-3..10).contains(&cell.y) {
        crossing(f, cell, tier);
    }
}

/// The rings of one cell, the skin between them, and the spine they meet in overhead.
fn vault(f: &mut Frame, cell: IVec3, tier: u8) {
    if tier != 0 {
        return;
    }
    // Rings stand on the boundaries of cells, and the skin hangs between one and the next.
    let root = Vec3::new(H, -H, 0.0) + RING_CENTRE;
    if city::inward(cell) > 1 {
        f.put(RING, Bone, root.into(), RING_HALF.into());
    }
    // No skin over crossings, or near the gate: there the ribs stand alone, and light gets in.
    let bare = city::is_crossing(cell) || city::inward(cell) < 4;
    if !bare {
        let skin = if f.rng.chance(0.4) { SKIN } else { PARTED_SKIN };
        f.put(skin, Membrane, (root - Vec3::X * H).into(), (RING_HALF + Vec3::X * H).into());
    }
    for i in 0..3 {
        let x = H - 60.0 - i as f32 * CELL / 3.0;
        f.put(VERTEBRA, Bone, [x, 975.0 - H, 0.0], [34.0, 78.0, 88.0]);
    }
}

/// The rounded edge of a ledge, where the nave widens.
fn ledge(f: &mut Frame, cell: IVec3, world: IVec3) {
    if !city::is_open(world - IVec3::Y) {
        f.put_rot(CORD, Bone, [0.0, -H + 6.0, -cell.z.signum() as f32 * (H - 6.0)], [26.0, LAP, 26.0], LYING);
    }
}

/// The same rings again, larger and further up, standing on the ledges where the nave widens.
fn high_ring(f: &mut Frame, half_width: f32, height: f32) {
    let scale = Vec3::new(1.6, height / 1000.0, half_width / 277.0);
    let at = Vec3::new(0.0, -H, 0.0) + RING_CENTRE * scale;
    f.put(RING, Bone, at.into(), (RING_HALF * scale).into());
}

/// The back of a spine, worn smooth. Its highest points are at street level.
fn street(f: &mut Frame, tier: u8) {
    if tier == 0 {
        f.put(TONGUE, Nacre, [0.0, -H - 6.0, 0.0], [LAP, 6.0, 54.0]);
    }
    for i in 0..4 {
        let x = -H + i as f32 * VERTEBRA_STEP;
        if tier == 0 {
            f.put(VERTEBRA, Jasper, [x + VERTEBRA_STEP / 2.0, -H - 44.0, 0.0], [25.0, 46.0, 52.0]);
            continue;
        }
        for z in [-STREET_HALF - 4.0, STREET_HALF + 4.0] {
            if tier == 1 {
                // A knuckle at every joint, holding a light.
                f.put(PEARL, Pearl, [x, -H, z], [4.6, 4.2, 4.2]);
                f.put(PEARL, Lantern, [x, -H + 4.8, z], [1.2, 1.2, 1.2]);
            } else {
                for j in 1..8 {
                    let r = f.rng.range(0.5, 1.1);
                    f.put(PEARL, Pearl, [x + j as f32 * VERTEBRA_STEP / 8.0, -H - 0.4, z], [r, r, r]);
                }
            }
        }
    }
}

fn walkway(f: &mut Frame, side: f32, tier: u8) {
    match tier {
        0 => {
            let mid = side * (H - WALKWAY / 2.0);
            f.put(TONGUE, Nacre, [0.0, -H - 6.0, mid], [LAP, 6.0, WALKWAY / 2.0 + 3.0]);
        }
        2 => {
            // Beads along the edge: the only railing.
            for i in 0..46 {
                let x = -H + (i as f32 + 0.5) * CELL / 46.0;
                let r = f.rng.range(0.35, 0.7);
                f.put(PEARL, Pearl, [x, -H + r * 0.6, side * (H - WALKWAY)], [r, r, r]);
            }
        }
        _ => {}
    }
}

/// Long bones standing in the depth, one under every ring.
fn leg(f: &mut Frame, cell: IVec3, tier: u8) {
    if tier != 0 || city::inward(cell) == 1 {
        return;
    }
    let z = cell.z as f32 * (COLUMN_Z - CELL);
    let top = if cell.y == -1 { 28.0 } else { H + 8.0 };
    let half = (top + H + 8.0) / 2.0;
    f.put(LONG_BONE, Jasper, [H, top - half, z], [24.0, half, 24.0]);
}

/// Strands that hold the spine to the walls of the depth. They start from a rib where there is
/// one, and from the legs further down.
fn slack(f: &mut Frame, cell: IVec3) {
    let side = cell.z as f32;
    for x in [-H, H] {
        let (y, z) = if cell.y == -1 { (H - 56.0, f.rng.range(95.0, 150.0)) } else { (f.rng.range(0.0, H), COLUMN_Z) };
        let a = Vec3::new(x, y, side * (z - CELL));
        let b = Vec3::new(f.rng.range(-H, H), f.rng.range(-H, 30.0), side * (H + 26.0));
        let (sag, r) = (f.rng.range(40.0, 110.0), f.rng.range(4.0, 8.0));
        tendon(f, a, b, sag, r);
    }
}

/// Where a side street opens: bones at the corners, and a way across the drop.
fn crossing(f: &mut Frame, cell: IVec3, tier: u8) {
    if tier != 0 {
        return;
    }
    let side = cell.z as f32;
    let m = if cell.y >= 0 { Bone } else { Jasper };
    for x in [-H, H] {
        f.put(LONG_BONE, m, [x, 0.0, side * H], [34.0, H + 10.0, 34.0]);
    }
    if cell.y == 0 {
        let gap = (STREET_HALF + 1.5 * CELL - WALKWAY) / 2.0;
        f.put_rot(TONGUE, Nacre, [0.0, -H - 4.3, side * (gap - CELL)], [102.0, 4.0, 14.0], ALONG_NAVE);
    }
}

/// The one opening in the outer wall: a mouth of pearl around an absence.
fn gate(f: &mut Frame, tier: u8) {
    if tier != 0 {
        return;
    }
    f.put(MOUTH, Pearl, [H - 40.0, 246.0 - H, 0.0], [190.0, 840.0, 840.0]);
    f.put(TONGUE, Nacre, [0.0, -H - 6.0, 0.0], [LAP, 6.0, 205.0]);
    // Outside it is ringed by older ones that have turned to hide.
    for (grow, out) in [(1.34, 42.0), (1.72, 6.0)] {
        f.put(MOUTH, Husk, [H + out, 246.0 - H, 0.0], [80.0, 840.0 * grow, 840.0 * grow]);
    }
}

/// A strand between two points, hanging slack by `sag`. Its ends flare to about `radius`.
fn tendon(f: &mut Frame, a: Vec3, b: Vec3, sag: f32, radius: f32) {
    let d = b - a;
    let rot = Quat::from_rotation_arc(Vec3::X, d.normalize());
    let middle = (a + b) / 2.0 + rot * Vec3::NEG_Y * (sag / 2.0);
    f.put_rot(TENDON, Tendon, middle.into(), [d.length() / 2.0, sag / 2.0, radius], rot);
}
