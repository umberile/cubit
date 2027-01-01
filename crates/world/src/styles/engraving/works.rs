//! What players can change: the small angels along the street, drawbridges over the drop beside it,
//! and the gatehouses behind them. `crate::edits` says what can be done to each.
//!
//! All of it is made from its own random numbers, so that nothing else moves when one is changed.

use super::*;
use crate::edits::{Change, Kind, PartId};

/// Where a crossing street leaves the street, and where it arrives at the walkway, from the middle of
/// the hall. Both ends of a bridge reach a little under what they meet.
const KERB: f32 = 53.5;
const LANDING: f32 = 244.5;
/// Half the width of a drawbridge. Its posts close what is left of the gap in the balustrade.
const WIDE: f32 = 18.0;
/// Half the way across, and a little more, so that the two halves overlap.
const LEAF: f32 = (LANDING - KERB) / 2.0 + 1.5;
/// Raised: sine and cosine of about 65 degrees. It leaves a gap of more than a hundred metres.
const RAISED: (f32, f32) = (0.9075, 0.42007);
const LEVEL: (f32, f32) = (0.0, 1.0);
/// Height of the posts that hold the chains.
const POST: f32 = 46.0;

/// The part number of a statue along the street: which side, and which of four.
pub fn statue(side: f32, i: i32) -> u8 {
    Kind::Statue.part(i as u8 + if side > 0.0 { 4 } else { 0 })
}

/// Whether a drawbridge carries the crossing street on this side. Never on both, so that there is
/// always a way out of a hall.
pub fn has_drawbridge(spot: &Spot) -> bool {
    if !city::is_crossing(spot.cell) || spot.local.z.abs() != 1 || spot.local.y != -1 {
        return false;
    }
    let at = city::Address::of(spot.cell);
    let side = if at.has_gate() && city::inward(spot.cell) == 8 {
        // The first one behind every gate, to the south.
        1
    } else {
        match Rng::at(spot.cell.with_z(at.base().z), 500).below(4) {
            0 => 1,
            1 => -1,
            _ => 0,
        }
    };
    side == spot.local.z
}

/// `start` is where the pieces of this cell begin.
pub fn build(spot: &Spot, tier: u8, base: Vec3, edits: &Edits, out: &mut Vec<Piece>, start: usize) {
    let cell = spot.local;
    if cell.y != -1 || cell.z.abs() > 2 {
        return;
    }
    let now = |part: u8| edits.get(PartId { cell: spot.cell, part });
    if cell.z == 0 {
        for (side, i) in (0..8).map(|n| (if n < 4 { -1.0 } else { 1.0 }, n % 4)) {
            let part = statue(side, i);
            if tier == 1 && now(part) == Some(Change::Broken) {
                let mut f = frame(spot, part, tier, base, out);
                let angel = (start..f.out.len()).find(|n| f.out[*n].part == part && [ANGEL, tenebrae::VEILED, tenebrae::WEEPING].contains(&f.out[*n].shape));
                if let Some(n) = angel {
                    f.out.remove(n);
                }
                let x = -H + (i as f32 + 0.5) * CELL / 4.0;
                fallen(&mut f, [x, 6.0, side * (STREET_HALF + 4.0)], side);
            }
        }
    } else if has_drawbridge(spot) {
        let part = Kind::Drawbridge.part(0);
        drawbridge(&mut frame(spot, part, tier, base, out), cell.z as f32, now(part), tier);
    } else if cell.z.abs() == 2 && spot.part == Part::Street {
        let part = Kind::Gatehouse.part(0);
        let mut f = frame(spot, part, tier, base, out);
        // It stands past the face of the nave's walls, where the shader would take it for a recess.
        f.mark = 5;
        f.origin.z += (277.5 + 15.0) * cell.z.signum() as f32 - cell.z as f32 * CELL;
        gatehouse(&mut f, now(part), tier);
    }
}

/// Its origin is level with the street.
fn frame<'a>(spot: &Spot, part: u8, tier: u8, base: Vec3, out: &'a mut Vec<Piece>) -> Frame<'a> {
    Frame {
        origin: base + Vec3::new(H, CELL, H),
        rot: Quat::IDENTITY,
        rng: Rng::at(spot.cell, 900 + part as u64 * 4 + tier as u64),
        out,
        mark: 0,
        part,
    }
}

/// What is left of an angel: its feet, a wing, and the rest in pieces. `top` is the top of its plinth.
fn fallen(f: &mut Frame, [x, y, z]: [f32; 3], side: f32) {
    let lean = Quat::from_xyzw(0.10, 0.0, 0.06, 0.993).normalize();
    f.put_rot(Shape::CRYSTAL, Figure, [x, y + 0.9, z], [2.2, 1.7, 1.9], lean);
    f.put_rot(Shape::CRYSTAL, Figure, [x + 1.3, y + 0.5, z - side * 0.5], [1.4, 1.1, 1.3], lean.conjugate());
    // The wing slid down and leans against the plinth, on the side of the street.
    let foot = z - side * 3.6;
    let way = if f.rng.chance(0.5) { 1.0 } else { -1.0 };
    let rot = Quat::from_xyzw(side * 0.19, 0.0, way * 0.42, 0.887).normalize();
    f.put_rot(WING, Feather, [x + way * 1.2, y - 2.2, foot - side * 1.9], [2.6, 5.4, 0.5], rot);
    for _ in 0..9 {
        let r = f.rng.range(0.35, 1.25);
        let (u, n) = (f.rng.range(-6.5, 6.5), f.rng.range(0.8, 7.5));
        let rot = Quat::from_xyzw(f.rng.range(-0.3, 0.3), f.rng.range(-0.8, 0.8), f.rng.range(-0.3, 0.3), 1.0).normalize();
        f.put_rot(Shape::BLOCK, Figure, [x + u, r * 0.45, foot - side * n], [r * 1.4, r * 0.8, r], rot);
    }
}

/// Half of a bridge deck. It turns about its hinge.
struct Leaf {
    hinge: Vec3,
    rot: Quat,
    /// Where it goes along Z.
    way: f32,
}

impl Leaf {
    /// `way` is where it goes along Z, `slope` the sine and cosine of how far it is drawn up.
    fn new(hinge: Vec3, way: f32, (_, cos): (f32, f32)) -> Leaf {
        let tilt = Quat::from_xyzw(-((1.0 - cos) * 0.5).sqrt(), 0.0, 0.0, ((1.0 + cos) * 0.5).sqrt());
        Leaf { hinge, rot: if way > 0.0 { tilt } else { ABOUT * tilt }, way }
    }

    /// A place across it, above it, and along it. Across is the same way for both halves.
    fn at(&self, [x, y, z]: [f32; 3]) -> Vec3 {
        self.hinge + self.rot * Vec3::new(x * self.way, y, z)
    }

    fn block(&self, f: &mut Frame, m: Material, at: [f32; 3], half: [f32; 3]) {
        f.put_rot(Shape::BLOCK, m, self.at(at).into(), half, self.rot);
    }
}

/// Links from one place to another, hanging a little.
fn links(f: &mut Frame, a: Vec3, b: Vec3, sag: f32, parts: u32) {
    let point = |i: u32| {
        let t = i as f32 / parts as f32;
        a + (b - a) * t - Vec3::Y * (sag * 4.0 * t * (1.0 - t))
    };
    for i in 0..parts {
        let (from, to) = (point(i), point(i + 1));
        let d = to - from;
        let rot = Quat::from_rotation_arc(Vec3::Y, d.normalize());
        f.put_rot(CHAIN, Iron, ((from + to) / 2.0).into(), [1.0, d.length() * 0.515, 1.0], rot);
    }
}

/// Two halves between posts, drawn up on chains. Whoever built the city crossed here so seldom that
/// they kept it raised.
fn drawbridge(f: &mut Frame, side: f32, now: Option<Change>, tier: u8) {
    // In the frame of the cell beside the street, from the middle of the hall outwards.
    let z = |from_middle: f32| side * (from_middle - CELL);
    for (i, (end, way)) in [(KERB, side), (LANDING, -side)].into_iter().enumerate() {
        let post = z(if i == 0 { KERB + 3.5 } else { LANDING - 4.0 });
        let head = |s: f32| Vec3::new(s * (WIDE + 2.5), POST - 2.0, post);
        gallows(f, post, way, tier);
        let slope = if now.is_none() { RAISED } else { LEVEL };
        // The halves overlap. One lies a little higher, so that they do not fight over the same place.
        let leaf = Leaf::new(Vec3::new(0.0, -0.05 + 0.02 * i as f32, z(end)), way, slope);
        if now == Some(Change::Broken) {
            stub(f, &leaf, tier);
            if tier == 1 {
                // What held it hangs straight down. One of them still has a piece of the deck.
                let holds = if f.rng.chance(0.5) { 1.0 } else { -1.0 };
                for s in [-1.0, 1.0] {
                    let drop = if s == holds { 52.0 } else { f.rng.range(14.0, 30.0) };
                    let (top, end) = (head(s) + Vec3::Z * way * 5.5, head(s) + Vec3::new(0.0, -drop, way * 5.5));
                    f.bar(Timber, head(s) + Vec3::Z * way, top + Vec3::Z * way * 1.5, 0.8);
                    links(f, top, end, 0.0, if s == holds { 5 } else { 3 });
                    if s == holds {
                        torn(f, end, way);
                    }
                }
            }
            continue;
        }
        deck(f, &leaf, tier);
        if tier == 1 {
            for s in [-1.0, 1.0] {
                let hold = leaf.at([s * (WIDE + 1.3), -0.5, LEAF * 0.62]);
                let (sag, parts) = if now.is_none() { (5.0, 3) } else { (2.0, 6) };
                links(f, head(s) + Vec3::Z * way * 1.5, hold, sag, parts);
            }
        }
    }
}

/// Two posts with a beam across, and the wheel that winds the chains.
fn gallows(f: &mut Frame, post: f32, way: f32, tier: u8) {
    let x = WIDE + 2.5;
    match tier {
        0 => {
            for s in [-1.0, 1.0] {
                f.block(Timber, [s * x, POST * 0.5 - 2.0, post], [1.7, POST * 0.5 + 2.0, 1.7]);
                f.block(Rock, [s * x, -9.0, post - way * 1.0], [3.4, 8.9, 3.6]);
            }
            f.block(Timber, [0.0, POST - 1.4, post], [x + 5.0, 1.5, 2.0]);
            f.put(WHEEL, Timber, [0.0, POST + 2.0, post - way * 3.2], [10.5, 10.5, 1.6]);
        }
        1 => {
            f.put_rot(Shape::COLUMN, Timber, [0.0, POST + 2.0, post - way * 1.6], [1.0, 4.4, 1.0], Quat::from_xyzw(R2, 0.0, 0.0, R2));
            for s in [-1.0, 1.0] {
                // Braces under the beam, and the block the axle rests on.
                f.bar(Timber, Vec3::new(s * (x - 0.6), POST - 12.0, post), Vec3::new(s * (x - 11.0), POST - 2.0, post), 0.8);
                f.bar(Timber, Vec3::new(s * x, 1.0, post + way * 7.0), Vec3::new(s * x, 15.0, post + way * 0.8), 0.9);
                f.block(Timber, [s * 2.0, POST + 1.2, post], [0.9, 2.4, 1.7]);
                f.block(Iron, [s * x, POST - 7.0, post], [1.95, 0.5, 1.95]);
                f.block(Iron, [s * x, 5.0, post], [1.95, 0.5, 1.95]);
            }
        }
        _ => {
            for s in [-1.0, 1.0] {
                for y in [5.0, POST - 7.0] {
                    for e in [-1.0, 1.0] {
                        f.put(Shape::COLUMN, Iron, [s * x + e * 0.9, y, post], [0.16, 0.16, 2.1]);
                    }
                }
            }
        }
    }
}

/// Planks over beams. The top of the planks is what you walk on.
fn deck(f: &mut Frame, leaf: &Leaf, tier: u8) {
    const PLANKS: i32 = 24;
    match tier {
        0 => {
            leaf.block(f, Timber, [0.0, -0.75, LEAF * 0.5], [WIDE, 0.6, LEAF * 0.5]);
            for x in [-WIDE + 0.9, -6.0, 6.0, WIDE - 0.9] {
                leaf.block(f, Timber, [x, -2.1, LEAF * 0.5], [0.9, 1.0, LEAF * 0.5 - 1.0]);
            }
        }
        1 => {
            let long = LEAF / PLANKS as f32;
            for i in 0..PLANKS {
                // No two are cut to the same width.
                let out = f.rng.range(-0.5, 0.35);
                leaf.block(f, Timber, [0.0, -0.2, (i as f32 + 0.5) * long], [WIDE + out, 0.2, long * 0.5]);
            }
            for i in 0..9 {
                let n = (i as f32 + 0.5) * LEAF / 9.0;
                leaf.block(f, Timber, [0.0, -2.3, n], [WIDE - 0.2, 0.55, 0.7]);
            }
            // Irons for the chains, outside of where anyone walks.
            for s in [-1.0, 1.0] {
                leaf.block(f, Iron, [s * (WIDE + 0.7), -1.1, LEAF * 0.62], [1.1, 0.9, 1.6]);
            }
        }
        _ => {}
    }
}

/// Three planks that still hang together, by one corner.
fn torn(f: &mut Frame, top: Vec3, way: f32) {
    let rot = Quat::from_xyzw(way * 0.16, 0.25, 0.28, 0.91).normalize();
    for i in 0..3 {
        let (down, off) = (f.rng.range(-1.2, 1.2), (i as f32 - 1.0) * 2.5);
        let middle = top + rot * Vec3::new(off, -6.5 + down, 0.0);
        f.put_rot(Shape::BLOCK, Timber, middle.into(), [1.2, 7.0, 0.5], rot);
    }
    for y in [-3.5, -9.0] {
        f.put_rot(Shape::BLOCK, Timber, (top + rot * Vec3::new(0.0, y, 0.8)).into(), [3.9, 0.6, 0.5], rot);
    }
}

/// A few metres of beams, torn off where they broke.
fn stub(f: &mut Frame, leaf: &Leaf, tier: u8) {
    if tier == 0 {
        leaf.block(f, Timber, [0.0, -0.75, 5.5], [WIDE, 0.6, 5.5]);
        for i in 0..7 {
            let x = (i as f32 - 3.0) * (WIDE - 0.9) / 3.0;
            let long = f.rng.range(6.5, 14.0);
            // Some of them gave way before they broke.
            let droop = f.rng.range(0.0, 0.10);
            let rot = leaf.rot * Quat::from_xyzw(droop, 0.0, f.rng.range(-0.03, 0.03), 1.0).normalize();
            let middle = leaf.at([x, -2.0, 0.0]) + rot * Vec3::new(0.0, 0.0, long);
            f.put_rot(Shape::BLOCK, Timber, middle.into(), [0.9, 1.0, long], rot);
        }
        return;
    }
    if tier != 1 {
        return;
    }
    for i in 0..3 {
        leaf.block(f, Timber, [0.0, -0.2, i as f32 * 3.7 + 1.85], [WIDE, 0.2, 1.85]);
    }
    for _ in 0..16 {
        // Splinters, each as long as it happened to be.
        let (x, wide) = (f.rng.range(-WIDE + 1.5, WIDE - 1.5), f.rng.range(0.3, 1.0));
        let long = f.rng.range(1.5, 6.5);
        let rot = leaf.rot * Quat::from_xyzw(f.rng.range(-0.05, 0.16), f.rng.range(-0.12, 0.12), 0.0, 1.0).normalize();
        let middle = leaf.at([x, -0.5, 9.0]) + rot * Vec3::new(0.0, 0.0, long);
        f.put_rot(WEDGE, Timber, middle.into(), [long, 0.35, wide], rot * INTO_WALL * ABOUT);
    }
}

/// A wall across the street, open at a pointed arch until somebody fills it. The frame's origin is on
/// the street, under the arch.
fn gatehouse(f: &mut Frame, now: Option<Change>, tier: u8) {
    const HIGH: f32 = 28.0;
    /// Half the width of the piece the arch is cut from, its height, and how deep the wall is.
    const ARCH: [f32; 3] = [9.7, 11.5, 4.5];
    let [wide, tall, deep] = ARCH;
    match tier {
        0 => {
            f.put(POINTED, Ashlar, [0.0, tall - 0.3, deep * 0.5], [wide, tall, deep * 0.5]);
            f.put_rot(POINTED, Ashlar, [0.0, tall - 0.3, -deep * 0.5], [wide, tall, deep * 0.5], ABOUT);
            f.block(Ashlar, [0.0, HIGH - 2.8, 0.0], [wide + 0.2, 3.0, deep]);
            for s in [-1.0, 1.0] {
                f.block(Rock, [s * 17.0, HIGH * 0.5 - 0.5, 0.0], [7.5, HIGH * 0.5, deep + 1.5]);
            }
            f.block(Ashlar, [0.0, HIGH + 0.3, 0.0], [25.6, 0.9, deep + 2.6]);
            // It is wider than the street, and stands on a block let into it.
            f.block(Rock, [0.0, -8.6, 0.0], [25.2, 8.0, deep + 2.2]);
            if now == Some(Change::Sealed) {
                f.block(Rock, [0.0, tall - 0.5, 0.0], [wide - 0.8, tall, 1.5]);
            }
        }
        1 => {
            for s in [-1.0, 1.0] {
                for (n, rot) in [(1.0, Quat::IDENTITY), (-1.0, ABOUT)] {
                    // A watcher on a corbel, to each side of the arch and on both faces.
                    f.block(Ashlar, [s * 17.0, 7.4, n * (deep + 2.8)], [3.4, 0.7, 2.6]);
                    f.put_rot(ANGEL, Figure, [s * 17.0, 15.2, n * (deep + 3.2)], [3.5, 7.2, 2.6], rot);
                    f.block(Ashlar, [s * 17.0, 24.0, n * (deep + 2.6)], [3.6, 0.6, 2.6]);
                }
                for n in [-1.0, 1.0] {
                    f.put(Shape::CRYSTAL, Ashlar, [s * 23.0, HIGH + 5.6, n * deep], [1.7, 5.0, 1.7]);
                }
                f.block(Ashlar, [s * 17.0, 1.0, 0.0], [8.2, 1.3, deep + 2.3]);
            }
            for i in 0..7 {
                f.block(Ashlar, [(i as f32 - 3.0) * 5.6, HIGH + 2.6, 0.0], [1.7, 1.6, deep + 1.4]);
            }
            if now == Some(Change::Sealed) {
                masonry(f, wide, tall * 2.0);
            }
        }
        _ => {}
    }
}

/// Whatever stones there were, one on top of the other and none of them quite straight.
fn masonry(f: &mut Frame, wide: f32, high: f32) {
    let mut y = -0.3;
    while y < high - 1.0 {
        let tall = f.rng.range(0.9, 1.6);
        let mut x = -wide * 0.72 - f.rng.range(0.0, 2.0);
        while x < wide * 0.72 {
            let long = f.rng.range(1.1, 2.4);
            let tilt = Quat::from_xyzw(f.rng.range(-0.03, 0.03), f.rng.range(-0.05, 0.05), f.rng.range(-0.035, 0.035), 1.0).normalize();
            let (deep, out) = (f.rng.range(1.9, 2.9), f.rng.range(-0.3, 0.3));
            f.put_rot(Shape::BLOCK, Rock, [x + long, y + tall, out], [long * 0.99, tall * 0.99, deep], tilt);
            x += long * 2.0;
        }
        y += tall * 2.0;
    }
    // What was left over.
    for _ in 0..7 {
        let (r, s) = (f.rng.range(0.4, 1.1), if f.rng.chance(0.5) { 1.0 } else { -1.0 });
        let rot = Quat::from_xyzw(f.rng.range(-0.2, 0.2), f.rng.range(-0.8, 0.8), f.rng.range(-0.2, 0.2), 1.0).normalize();
        let at = [f.rng.range(-8.0, 8.0), r * 0.5 - 0.3, s * f.rng.range(5.5, 9.0)];
        f.put_rot(Shape::BLOCK, Rock, at, [r * 1.3, r * 0.8, r], rot);
    }
}
