//! Ossuary: a cathedral that was secreted and not built. The nave is a ribcage lying on its back:
//! the street is its spine, and ribs rise from under the street, pass through the walkways, climb
//! the walls and meet in a second spine overhead. Skin stretched between them lets light through.
//!
//! Most pieces here are very large single shapes, grown in `crates/render/src/styles/ossuary.rs`.
//! Their sizes appear in both files, because a shape only looks right near the proportions it was
//! grown at.

use crate::build::*;
use crate::city;
use crate::measure::CELL;
use crate::piece::{Piece, Shape};
use glam::{IVec3, Quat, Vec3};
use Material::*;

// The shapes this style defines.
const RING: Shape = Shape(4);
const SKIN: Shape = Shape(5);
const PARTED_SKIN: Shape = Shape(6);
const VERTEBRA: Shape = Shape(7);
const LACE: Shape = Shape(8);
const FLOW: Shape = Shape(9);
const TONGUE: Shape = Shape(10);
const LIPS: Shape = Shape(11);
const LONG_BONE: Shape = Shape(12);
const TENDON: Shape = Shape(13);
const PEARL: Shape = Shape(14);
const SHELL: Shape = Shape(15);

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
}

impl From<Material> for u8 {
    fn from(m: Material) -> u8 {
        m as u8
    }
}

/// The box a ring fills, relative to the point of the street it grows from.
const RING_CENTRE: Vec3 = Vec3::new(-34.0, 455.0, 0.0);
const RING_HALF: Vec3 = Vec3::new(62.0, 560.0, 292.0);
/// Length of one vertebra of the street.
const VERTEBRA_STEP: f32 = CELL / 4.0;

pub fn build_cell(cell: IVec3, tier: u8, base: Vec3, out: &mut Vec<Piece>) {
    for_walls(cell, tier, base, out, |f, _| {
        if city::is_outside(cell) {
            outer_wall(f, cell, tier);
        } else if cell.y >= 0 {
            upper_wall(f, cell, tier);
        } else {
            lower_wall(f, tier);
        }
    });
    for_floors(cell, tier, base, out, |f, ceiling| {
        // The nave has no roof: what light there is comes in from above.
        let open_sky = ceiling && cell.y == city::ROOF - 1;
        if tier == 0 && !open_sky {
            let m = if cell.y >= 0 { Bone } else { Jasper };
            f.put(FLOW, m, [0.0, 0.0, -14.0], [LAP, LAP, 24.0]);
        }
    });
    if !city::is_outside(cell) {
        nave(&mut free_frame(cell, tier, base, out), cell, tier);
    }
}

// ---------------------------------------------------------------------------------------------
// Walls

/// The two large holes of a worn wall, as in `lace` in the renderer: middle and half-size.
const SOCKETS: [[f32; 4]; 2] = [[-46.0, 8.0, 31.0, 58.0], [47.0, -14.0, 28.0, 50.0]];

fn upper_wall(f: &mut Frame, cell: IVec3, tier: u8) {
    // Worn through where people could see it, and plain in the side streets and near the roof.
    let worn = cell.y < 9 && cell.z.abs() <= 4;
    match (tier, worn) {
        (0, true) => f.put(LACE, Bone, [0.0, 0.0, -16.0], [LAP + 1.5, LAP + 1.5, 30.0]),
        (0, false) => f.put(FLOW, Bone, [0.0, 0.0, -14.0], [LAP, LAP, 24.0]),
        (1, true) => SOCKETS.into_iter().for_each(|s| socket(f, s)),
        (2, _) if cell.y == 0 => foot(f),
        _ => {}
    }
}

/// Pearls settle in the holes of a wall. Some of them shine.
fn socket(f: &mut Frame, [x, y, rx, ry]: [f32; 4]) {
    let lit = f.rng.chance(0.4);
    for i in 0..7 {
        let r = f.rng.range(2.5, 7.0);
        let at = [x + f.rng.range(-0.45, 0.45) * rx, y - ry * 0.78 + f.rng.range(0.0, 7.0), f.rng.range(-8.0, 8.0)];
        f.put(PEARL, if lit && i < 2 { Lantern } else { Pearl }, at, [r, r * 0.94, r]);
    }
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
        0 => f.put(FLOW, Jasper, [0.0, 0.0, -14.0], [LAP, LAP, 24.0]),
        1 => {
            // Eggs, or embers. A few are still warm.
            if f.rng.chance(0.4) {
                let (u, v) = (f.rng.range(-70.0, 70.0), f.rng.range(-70.0, 70.0));
                for i in 0..5 {
                    let r = f.rng.range(1.5, 5.0);
                    let at = [u + f.rng.range(-9.0, 9.0), v + f.rng.range(-9.0, 9.0), f.rng.range(-4.0, 4.0)];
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
    let (column, row) = ((cell.z + 2).div_euclid(BLOCK[0]), cell.y.div_euclid(BLOCK[1]));
    // Around the gate, and under the curved hem of the block above it, the wall is plain.
    if column == 0 && (0..=BLOCK[1]).contains(&cell.y) {
        f.put(FLOW, Husk, [0.0, 0.0, 4.0], [LAP, LAP, 24.0]);
    }
    if (column == 0 && row == 0) || (cell.z + 2).rem_euclid(BLOCK[0]) != 2 || cell.y.rem_euclid(BLOCK[1]) != 0 {
        return;
    }
    let (wide, high) = (BLOCK[0] as f32 * H, BLOCK[1] as f32 * H);
    f.put(SHELL, Husk, [0.0, high - H + 85.0, -10.0], [wide + 2.0, high + 87.0, 90.0]);
    // Bones half a mile long stand where the blocks meet, and leave a wide bay for the gate.
    if column != 0 {
        let outer = if cell.z > 0 { -wide } else { wide };
        f.put(LONG_BONE, Husk, [outer, high - H, 30.0], [120.0, high * 1.12, 110.0]);
    }
}

// ---------------------------------------------------------------------------------------------
// Structures standing free in the nave. The frame's origin is the centre of the cell.

fn nave(f: &mut Frame, cell: IVec3, tier: u8) {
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
    f.put(RING, Bone, root.into(), RING_HALF.into());
    // No skin over crossings, or where light can reach the gate through the gap.
    let bare = city::is_crossing(cell) || (4..6).contains(&city::inward(cell));
    if !bare {
        let skin = if f.rng.chance(0.4) { SKIN } else { PARTED_SKIN };
        f.put(skin, Membrane, (root - Vec3::X * H).into(), (RING_HALF + Vec3::X * H).into());
    }
    for i in 0..3 {
        let x = H - 60.0 - i as f32 * CELL / 3.0;
        f.put(VERTEBRA, Bone, [x, 975.0 - H, 0.0], [34.0, 78.0, 88.0]);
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
    if tier != 0 {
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

/// The one opening in the outer wall: lips of pearl around an absence.
fn gate(f: &mut Frame, tier: u8) {
    if tier != 0 {
        return;
    }
    f.put(LIPS, Pearl, [0.0, 270.0 - H, 0.0], [112.0, 330.0, 330.0]);
    f.put(TONGUE, Nacre, [0.0, -H - 6.0, 0.0], [LAP, 6.0, 300.0]);
    // Outside, the wall folds around it again and again, above the threshold and below it.
    let over = Quat::from_xyzw(1.0, 0.0, 0.0, 0.0);
    for (i, grow) in [1.35, 1.75, 2.2].into_iter().enumerate() {
        let half = [84.0 - i as f32 * 8.0, 330.0 * grow, 330.0 * grow];
        f.put(LIPS, Husk, [H, 270.0 * grow - H, 0.0], half);
        f.put_rot(LIPS, Husk, [H, -270.0 * grow - H, 0.0], half, over);
    }
}

/// A strand between two points, hanging slack by `sag`. Its ends flare to about `radius`.
fn tendon(f: &mut Frame, a: Vec3, b: Vec3, sag: f32, radius: f32) {
    let d = b - a;
    let rot = Quat::from_rotation_arc(Vec3::X, d.normalize());
    let middle = (a + b) / 2.0 + rot * Vec3::NEG_Y * (sag / 2.0);
    f.put_rot(TENDON, Tendon, middle.into(), [d.length() / 2.0, sag / 2.0, radius], rot);
}
