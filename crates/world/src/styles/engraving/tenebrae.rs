//! Tenebrae: sheer stone with great round arches cut into it, and one light from above.
//!
//! The street, the bridges, the giants and everything that can be changed are the engraved city's own.
//! What is different is all that stands behind them: where that has ranks of figures, this has a bare
//! face. Every bay is the same sentence, three cells of arch and one of sheer mass, said at three
//! sizes one above the other. So the eye has one thing to read at a time, and somewhere to rest.

use super::*;
use crate::city::{BAY, LOWER_VAULT, ROOF, UPPER_VAULT};
use crate::power;

/// Half an arch: one and a half cells. Cut from a square, it is exactly round.
const SPAN: f32 = 1.5 * CELL;
/// Half the width of what is left standing on both sides of an arch. See `round` in
/// `crates/render/src/styles/engraving.rs`.
const JAMB: f32 = SPAN * 0.13;

// Shapes that only this city has. Must match `crates/render/src/styles/tenebrae.rs`.
/// Like `ANGEL`, in two other poses.
pub(super) const VEILED: Shape = Shape(16);
pub(super) const WEEPING: Shape = Shape(17);
/// A block with a foot and a cap.
const PLINTH: Shape = Shape(18);
/// A band along X. Its back is at -Z, and it reaches out furthest at the top.
const CORNICE: Shape = Shape(19);
/// Turned, along Y.
const BALUSTER: Shape = Shape(20);
/// `Shape::COLUMN` with hollows.
const FLUTED: Shape = Shape(21);
/// What stands under one side of a round arch, with the same edges. The opening is at -X.
const POST: Shape = Shape(22);
/// A handrail along X.
const RAIL: Shape = Shape(23);
/// Two leaves of planks that fill the opening of a `ROUND` of the same size, and the ironwork on them.
const DOOR: Shape = Shape(24);
const HINGES: Shape = Shape(25);
/// A small round thing, one tongue of a fire, and the cap of something that grows. See `props`.
const BEAD: Shape = Shape(26);
const TONGUE: Shape = Shape(27);
const CAP: Shape = Shape(28);

/// Turns a shape over, and keeps its front in front.
const OVER: Quat = Quat::from_xyzw(0.0, 0.0, 1.0, 0.0);

/// How much an arch is larger than its three cells. More than anything else, see `settle`.
const BEYOND: f32 = 0.215;

const SOUTH: u64 = 0;
/// The mark of an arch with a line of gold along its inner edge. Also in `tenebrae/surface.frag`.
const GILDED: u8 = 6;

pub fn build_cell(spot: &Spot, tier: u8, base: Vec3, edits: &Edits, out: &mut Vec<Piece>) {
    let (cell, start) = (spot.local, out.len());
    for_walls(spot, tier, base, out, |f, side| {
        let w = Wall { spot, cell, side };
        if city::is_outside(cell) || spot.part == Part::Heart {
            front(f, cell, side, tier);
        } else if cell.y < 0 {
            lower(f, &w, tier);
        } else if w.is_window() {
            window(f, cell, tier);
        } else if cell.y == 0 {
            podium(f, tier);
        } else if w.in_nave() && side <= 1 {
            high(f, &w, tier);
        } else {
            sheer(f, &w, tier);
        }
    });
    for_floors(spot, tier, base, out, |f, ceiling| {
        // The pavement in the gate is part of the gate.
        if city::inward(cell) != 0 || cell.y != 0 || cell.z.abs() > 1 || ceiling {
            floor(f, spot, ceiling, tier);
        }
    });
    if tier == 0 && city::is_outside(cell) && (city::inward(cell), cell.y, cell.z) == (-18, 5, 0) {
        // One was left outside. It fills the gate for anyone who looks back.
        free_frame(spot, tier, base, out).put(ORB, Vessel, [0.0, 0.0, 40.0], [600.0; 3]);
    }
    if city::is_outside(cell) || spot.part == Part::Heart {
        return;
    }
    nave(&mut free_frame(spot, tier, base, out), spot, tier);
    let works = out.len();
    works::build(spot, tier, base, edits, out, start);
    // The arch of a gatehouse stands out a finger's breadth from the wall above it.
    out[works..].iter_mut().filter(|p| p.shape == POINTED).for_each(|p| {
        p.half.z += 0.03;
        p.pos += p.rot * Vec3::Z * 0.03;
    });
    let kit = Kit {
        style: Style::Tenebrae,
        iron: Iron as u8,
        timber: Timber as u8,
        stone: Ashlar as u8,
        chain: Some(CHAIN),
        wheel: Some(WHEEL),
    };
    cage::build(spot, tier, base, out, &kit, 0);
    settle(&mut out[start..], spot, tier);
}

/// Walls and floors reach a little into the next cell, so that there is never a crack between them. Where
/// they do, two faces would lie in the same place, and the one you see would change with every step. So no
/// two that meet are quite the same size: each cell has a number that none of its neighbours has, and each
/// piece in it a smaller one of its own. All of it together is less than what they overlap by.
fn settle(pieces: &mut [Piece], spot: &Spot, tier: u8) {
    const STEP: f32 = 0.0245;
    const KINDS: [Material; 5] = [Ashlar, Rock, Jasper, Light, Ember];
    let cell = spot.cell;
    let number = (cell.x + 2 * cell.y + 4 * cell.z).rem_euclid(8) as f32;
    // The smaller things only if they are long enough to overlap.
    let (least, mut count) = if tier == 0 { (H - 0.01, 0) } else { (H + 0.1, 4) };
    let mut last = None;
    for p in pieces {
        if p.part != 0 || p.half.max_element() < least || p.half.max_element() > H + 1.0 || p.shape == POST || !KINDS.iter().any(|k| *k as u8 == p.material & 15) {
            continue;
        }
        // Columns in a row do not meet each other.
        if tier == 0 && last.replace(p.shape).is_some_and(|l| l != p.shape || l != Shape::COLUMN) {
            count += 1;
        }
        let own = if tier == 0 { count % 5 } else { 4 } as f32;
        let less = STEP * number + STEP / 5.0 * own;
        // Nothing from below comes up through a street.
        let under = (spot.local.y == -1 && p.half.y > H - 0.01).then(|| -0.006 - STEP / 5.0 * ((count + 3 * number as i32) % 17) as f32);
        // A moulding has faces at every height, so it moves as a whole.
        let whole = p.shape == CORNICE;
        let up = p.rot * Vec3::Y;
        let paved = p.half.x > H - 0.01 && p.half.z.max(p.half.y) > H - 0.01 && p.half.min_element() == 5.0;
        let walk = spot.local.y == -1 && p.material & 15 == Ashlar as u8 && p.half.y == 3.0;
        for (i, half) in p.half.as_mut().iter_mut().enumerate() {
            let upright = [(p.rot * Vec3::X).y, up.y, (p.rot * Vec3::Z).y][i].abs() > 0.9;
            if *half > H - 0.05 {
                *half = LAP - less;
            } else if !whole && *half > 0.5 {
                // Where you walk it is level, and a floor lies a little lower than what was laid on it.
                *half -= match upright {
                    true if paved => 0.03 + 0.006 * number,
                    true if walk => 0.0,
                    true if spot.local.y == -1 => 0.10 + 0.005 * number + 0.02 * own,
                    _ => 0.005 * number + 0.02 * own,
                };
            }
        }
        if whole {
            p.pos -= p.rot * Vec3::new(0.0, less, less);
        }
        if let Some(under) = under {
            let over = (p.half.y - H - under) / 2.0;
            (p.half.y, p.pos.y) = (p.half.y - over, p.pos.y - over);
        }
    }
}

/// The threshold under an opening. It lies a little lower than the walk in front of it.
fn sill(f: &mut Frame) {
    let deep = (RECESS + 10.0) / 2.0;
    f.block(Rock, [0.0, -H - 3.2, -deep], [LAP, 3.0, deep]);
}

/// A full cell of wall that stands out by `n`.
fn slab(f: &mut Frame, n: f32) {
    f.block(Ashlar, [0.0, 0.0, (n - RECESS) / 2.0], [LAP, LAP, (n + RECESS) / 2.0]);
}

/// The back of a recess.
fn back(f: &mut Frame) {
    f.block(Ashlar, [0.0, 0.0, -RECESS - 4.0], [LAP, LAP, 6.0]);
}

/// The part of a great arch that belongs to one cell. `at` counts along it, 0 to 2, and `way` says
/// whether that is along the frame's X (1) or against it (-1). `up` is how far this cell is below the
/// top of the arch, from 0. The first cell builds what spans all three.
fn arch(f: &mut Frame, at: i32, way: f32, up: i32, face: f32, deep: f32) {
    if at == 0 && up == 2 {
        let middle = [way * CELL, CELL, face - deep / 2.0];
        f.put(ROUND, Ashlar, middle, [SPAN + BEYOND, SPAN + BEYOND, deep / 2.0 + 0.01]);
    } else if at != 1 && up > 2 {
        let side = way * (at - 1) as f32;
        let rot = if side > 0.0 { Quat::IDENTITY } else { OVER };
        // The highest ends where the arch begins.
        let less = if up == 3 { BEYOND / 2.0 } else { 0.0 };
        f.put_rot(POST, Ashlar, [side * (H - JAMB), -less, face - deep / 2.0], [JAMB + BEYOND, H + 0.008 - less, deep / 2.0 + 0.01], rot);
    }
}

/// Where a cell is in its bay: 0 to 2 for the arch, 3 for the mass beside it. A street that crosses
/// the hall always comes out under the middle of an arch.
fn place(along: i32) -> i32 {
    (along + 1).rem_euclid(BAY)
}

// ---------------------------------------------------------------------------------------------
// The walls of a hall

/// The three sizes: from which cell to which.
fn order(spot: &Spot) -> (i32, i32) {
    let y = spot.local.y;
    let (low, high) = if y < LOWER_VAULT { (1, LOWER_VAULT) } else if y < UPPER_VAULT { (LOWER_VAULT, UPPER_VAULT) } else { (UPPER_VAULT, ROOF) };
    (low, high.min(spot.roof))
}

fn high(f: &mut Frame, w: &Wall, tier: u8) {
    let g = city::inward(w.spot.cell);
    let (low, top) = order(w.spot);
    let (at, y) = (place(g), w.cell.y);
    let way = if w.side == SOUTH { 1.0 } else { -1.0 };
    let bay = IVec3::new((g + 1).div_euclid(BAY), w.spot.cell.y - y + low, w.spot.cell.z.div_euclid(4));
    let mut plan = Rng::at(bay, 40 + w.side);
    let theme = plan.below(6);
    let out = plan.range(0.0, 1.0);
    if at == 3 {
        // The mass between two arches. It hangs, with nothing under it but the walk along the wall.
        let size = if low == 1 { [12.0, 38.0] } else if low == LOWER_VAULT { [30.0, 130.0] } else { [60.0, 260.0] };
        let n = size[0] + (size[1] - size[0]) * out;
        if tier == 0 {
            f.block(Ashlar, [0.0, 0.0, (n - RECESS) / 2.0], [H - 4.0, LAP, (n + RECESS) / 2.0]);
            back(f);
            if y == top - 1 {
                f.put(CORNICE, Ashlar, [0.0, H - 9.0, n + 8.7], [H - 3.7, 9.0, 12.0]);
            }
            if y == low {
                f.put_rot(CORNICE, Ashlar, [0.0, -H + 11.0, n + 1.4], [H - 3.7, 5.0, 6.0], OVER);
            }
        } else if tier == 1 && theme == 0 && y > low {
            slit(f, n);
        }
        return;
    }
    if top - low < 4 {
        return if tier == 0 { slab(f, 0.0) };
    }
    let up = top - 1 - y;
    if tier != 0 {
        if tier == 1 && at == 1 && theme == 1 && up > 1 {
            // Somewhere behind this wall there is still light.
            slit(f, -RECESS + 2.0);
        }
        return;
    }
    arch(f, at, way, up, 0.0, 26.0);
    if up == 0 {
        f.put(CORNICE, Ashlar, [0.0, H - 9.0, 8.7], [LAP, 9.0, 12.0]);
    }
    // A second one inside it. Two edges, and the depth can be read from any distance.
    if at == 0 && up == 2 {
        f.put(ROUND, Ashlar, [way * CELL, CELL - 14.0, -52.0], [SPAN, SPAN - 14.0, 9.0]);
    }
    back(f);
    if y == low {
        sill(f);
        if at == 0 && theme == 2 && low == 1 {
            // One giant alone in the dark.
            let x = way * CELL;
            f.put(PLINTH, Ashlar, [x, -H + 18.0, -40.0], [72.0, 18.0, 36.0]);
            f.put(COLOSSUS, Figure, [x, -H + 236.0, -38.0], [63.5, 200.0, 38.0]);
        }
    }
}

/// A tall, thin opening with light in it. `n` is the face of the wall it is in.
fn slit(f: &mut Frame, n: f32) {
    f.block(Light, [0.0, 0.0, n], [1.1, LAP, 0.7]);
    for s in [-1.0, 1.0] {
        f.block(Ashlar, [s * 4.6, 0.0, n + 1.5], [2.6, LAP, 2.6]);
    }
}

/// Walls of the streets that cross, and of the courts: nothing but the joints between the masses.
fn sheer(f: &mut Frame, w: &Wall, tier: u8) {
    if tier != 0 {
        return;
    }
    let c = w.spot.cell;
    let along = if w.side <= 1 { city::inward(c) } else { c.z };
    let mut plan = Rng::at(IVec3::new(along, w.spot.storey, w.side as i32), 41);
    let n = if plan.chance(0.4) { plan.range(3.0, 15.0) } else { 0.0 };
    f.block(Ashlar, [0.0, 0.0, (n - RECESS) / 2.0], [if n > 0.0 { H - 3.0 } else { LAP }, LAP, (n + RECESS) / 2.0]);
    back(f);
    if w.spot.storey.rem_euclid(BAY) == 3 {
        f.put(CORNICE, Ashlar, [0.0, H - 6.0, n + 5.0], [if n > 0.0 { H - 2.7 } else { LAP }, 6.0, 8.0]);
    }
}

/// Street level: one plain round arch to a cell, dark inside.
fn podium(f: &mut Frame, tier: u8) {
    match tier {
        0 => {
            f.put(ROUND, Ashlar, [0.0, 0.0, -14.0], [LAP, LAP, 14.0]);
            back(f);
            for s in [-1.0, 1.0] {
                f.block(Ashlar, [s * (H - 10.0), 0.0, -52.0], [10.4, LAP, 26.0]);
            }
            f.put(CORNICE, Ashlar, [0.0, H - 5.0, 3.0], [LAP, 5.0, 6.0]);
            sill(f);
        }
        1 => {
            f.put_rot(STAIR, Ashlar, [0.0, -H + 6.0, -18.0], [14.0, 6.0, 58.0], INTO_WALL);
        }
        _ => {
            // Doors, a little too tall for anyone who lived here.
            for s in [-1.0, 1.0] {
                door(f, s * 84.5, -H, 0.0);
            }
        }
    }
}

/// A door with its frame, a step in front of it and a hood above. `foot` is the ground, and `n` the face of
/// the wall it is in.
fn door(f: &mut Frame, u: f32, foot: f32, n: f32) {
    const WIDE: f32 = 2.4;
    const TALL: f32 = 4.0;
    // It stands in the step, and not on it.
    let middle = foot + 0.42 + TALL;
    f.block(Ashlar, [u, foot + 0.15, n + 1.2], [3.1, 0.35, 1.9]);
    f.put(ROUND, Ashlar, [u, middle, n + 0.5], [WIDE, TALL, 0.9]);
    f.put(CORNICE, Ashlar, [u, middle + TALL + 0.26, n + 0.75], [WIDE + 0.35, 0.28, 1.05]);
    // The same size, so that it fits. It stands back by the depth of the frame.
    f.put(DOOR, Timber, [u, middle, n + 0.16], [WIDE, TALL, 0.22]);
    f.put(HINGES, Iron, [u, middle, n + 0.16], [WIDE, TALL, 0.34]);
}

/// The southern side of the high nave has no wall, only arches with nothing behind them. This is where
/// the sun comes in, so nothing here may be deep.
fn window(f: &mut Frame, cell: IVec3, tier: u8) {
    if tier != 0 {
        return;
    }
    let bay = city::inward(cell).rem_euclid(BAY);
    let level = (cell.y - LOWER_VAULT).rem_euclid(8);
    if bay == 3 {
        f.block(Ashlar, [0.0, 0.0, 0.0], [20.0, LAP, 11.0]);
    }
    if bay == 1 && level == 6 {
        f.arch(Ashlar, 0.0, -H, 0.0, 2.0 * CELL, 9.0);
    }
    if level == 0 {
        f.block(Ashlar, [0.0, -H + 9.0, 0.0], [LAP, 9.0, 8.0]);
    }
}

/// Under the street: round arches over blind ones, with a stair across each, and the mains.
fn lower(f: &mut Frame, w: &Wall, tier: u8) {
    if tier == 0 {
        lower_wall(f, w, 0);
        if w.cell.y == -3 && w.side <= 1 {
            f.block(Ember, [0.0, 0.0, 13.4], [LAP, 0.8, 0.8]);
        }
    } else if tier == 1 {
        let rot = if w.cell.y.rem_euclid(2) == 0 { ABOUT } else { Quat::IDENTITY };
        f.put_rot(STAIR, Ashlar, [0.0, -40.0, 9.0], [58.0, 46.0, 7.0], rot);
    }
}

/// Outside, and towards the open centre: blind arches twice as tall as they are wide, one over the
/// other for as far as the city goes. The gate stands in the foot of one of them.
fn front(f: &mut Frame, cell: IVec3, side: u64, tier: u8) {
    if tier != 0 {
        return;
    }
    let (at, row) = (place(cell.z), cell.y.rem_euclid(7));
    if row == 6 || at == 3 {
        let n = if at == 3 { 34.0 } else { 12.0 };
        return f.block(Ashlar, [0.0, 0.0, (n - RECESS) / 2.0], [if at == 3 { H - 4.0 } else { LAP }, LAP, (n + RECESS) / 2.0]);
    }
    // X runs north outside, and south in the centre.
    arch(f, at, if side == 2 { 1.0 } else { -1.0 }, 5 - row, 0.0, 50.0);
    f.block(Ashlar, [0.0, 0.0, -54.0], [LAP, LAP, 6.0]);
}

// ---------------------------------------------------------------------------------------------
// What stands free

fn has_pair(g: i32) -> bool {
    g == 1 || g.rem_euclid(12) == 5
}

/// Whether one of the orbs that pay for the city hangs in this part of a hall.
fn has_orb(spot: &Spot) -> bool {
    let at = city::Address { side: spot.side, hall: spot.hall, storey: spot.storey };
    !matches!(spot.part, Part::Deep(_)) && power::has_orb(at, city::inward(spot.cell))
}

fn nave(f: &mut Frame, spot: &Spot, tier: u8) {
    let cell = spot.local;
    let (chasm, g) = (spot.in_chasm(), city::inward(cell));
    if g == 0 {
        if cell.y == 0 && cell.z == 0 {
            gate(f, tier);
        }
        return;
    }
    if cell.y == -1 {
        if cell.z == 0 {
            avenue(f, city::is_crossing(cell), tier);
        } else if cell.z.abs() == 1 && !chasm && tier == 0 {
            walkway(f, cell.z as f32, city::is_crossing(cell), works::has_drawbridge(spot), tier);
        } else if cell.z.abs() > 1 && spot.part == Part::Street && tier == 0 {
            // A street without walls or railings, high over its own dark.
            f.block(Ashlar, [0.0, H - 4.0, 0.0], [22.0, 3.8, LAP]);
        }
    }
    if tier != 0 {
        return;
    }
    if spot.part == Part::Court && cell.y == 0 {
        guard(f, spot);
    }
    if (UPPER_VAULT..UPPER_VAULT + 2).contains(&cell.y) {
        lid(f, g);
    }
    if city::is_rib(cell) {
        if cell.z.abs() == 1 && !has_orb(spot) && (-7..=LOWER_VAULT).contains(&cell.y) && !matches!(spot.part, Part::Deep(_)) {
            column(f, cell);
        }
        if cell.z == 0 {
            rib(f, cell, g);
        }
    }
    if cell.z != 0 {
        return;
    }
    if cell.y == 0 && has_orb(spot) {
        // Right in front of the light, as seen from the gate.
        f.put(ORB, Vessel, [0.1 * CELL, 560.0 - H, 0.0], [232.0; 3]);
    }
    if has_pair(g) {
        if cell.y == 0 && peopled(spot, 9) {
            pair(f, g > BAY);
        }
        if cell.y < 0 {
            pier(f, cell, 0);
        }
    } else if cell.y < -1 && g.rem_euclid(BAY) == 3 && !chasm && !matches!(spot.part, Part::Pit) {
        let mut plan = Rng::at(spot.cell, 400);
        if plan.chance(0.3) {
            crossing(f, plan.range(-50.0, 50.0));
        }
    }
}

/// Like `sentinel`, on a better stone.
fn guard(f: &mut Frame, spot: &Spot) {
    let along = city::inward(spot.cell).rem_euclid(city::REACH);
    if spot.local.z.abs() != city::COURT - 1 || ![22, 30].contains(&along) {
        return;
    }
    let (rot, foot) = (if spot.local.z > 0 { ABOUT } else { Quat::IDENTITY }, -H + 40.0);
    f.put(PLINTH, Rock, [0.0, foot - 20.0, 0.0], [88.0, 20.0, 64.0]);
    if peopled(spot, 11) {
        f.put_rot(COLOSSUS, Figure, [0.0, foot + 259.5, 0.0], [82.5, 260.0, 49.4], rot);
    }
}

/// A bare bridge on one tall arch to each side, deep under the street.
fn crossing(f: &mut Frame, high: f32) {
    f.block(Ashlar, [0.0, high, 0.0], [13.0, 4.0, SPAN + 0.1]);
    for s in [-1.0, 1.0] {
        f.put_rot(ROUND, Ashlar, [0.0, high - 62.0, s * SPAN / 2.0], [SPAN / 2.0, 60.0, 9.0], ALONG_NAVE);
    }
}

/// A mass from wall to wall where the highest vault begins, in every third bay. The sun stands so that its
/// shade falls on the street eight cells nearer to the gate: you arrive in the dark, and walk into the light.
fn lid(f: &mut Frame, g: i32) {
    const FROM: f32 = 8.25;
    const TO: f32 = 10.7;
    let at = g.rem_euclid(12) as f32;
    let (from, to) = (FROM.max(at) - at, TO.min(at + 1.0) - at);
    if to > from {
        // X runs outward.
        f.block(Ashlar, [(0.5 - (from + to) / 2.0) * CELL, 0.0, 0.0], [(to - from) / 2.0 * CELL + 0.1, LAP, LAP]);
    }
}

fn column(f: &mut Frame, cell: IVec3) {
    let z = cell.z as f32 * (COLUMN_Z - CELL);
    if cell.y == LOWER_VAULT {
        // It ends under the arch, whose underside is 166 m up where the capital comes closest to it. What
        // carries the arch stands on the capital, and is no wider than the plain middle of that underside.
        const TOP: f32 = 162.0;
        f.put(FLUTED, Ashlar, [0.0, -H + (TOP - 15.0) / 2.0, z], [14.9, (TOP - 15.0) / 2.0 + 0.2, 14.9]);
        f.put_rot(PLINTH, Ashlar, [0.0, -H + TOP - 8.0, z], [21.0, 8.0, 21.0], OVER);
        f.block(Ashlar, [0.0, -H + TOP + 23.0, z], [8.0, 25.0, 13.0]);
        return;
    }
    f.put(FLUTED, Ashlar, [0.0, 0.0, z], [15.0, LAP, 15.0]);
    if cell.y == -1 {
        f.put(PLINTH, Ashlar, [0.0, H - 2.0, z], [21.0, 9.0, 21.0]);
    }
}

/// Two giants on both sides of the street, who face the gate. Their upper wings meet over it, except at the
/// gate itself, where nothing may hide the arch.
fn pair(f: &mut Frame, raised: bool) {
    let foot = -H + 24.0;
    for s in [-1.0, 1.0] {
        let z = s * COLUMN_Z;
        f.put(PLINTH, Rock, [0.0, foot - 12.0, z], [68.0, 12.0, 60.0]);
        f.put_rot(COLOSSUS, Figure, [4.0, foot + 283.5, z], [90.2, 284.0, 54.0], ALONG_NAVE);
        f.put_rot(Shape::COLUMN, Light, [-16.0, foot + 512.0, z], [56.0, 2.0, 56.0], LYING);
        if !raised {
            continue;
        }
        for (side, rot) in [(-1.0, ALONG_NAVE), (1.0, ALONG_NAVE * ABOUT)] {
            // Where two wings meet, one passes just behind the other.
            let x = -34.0 - 7.0 * s;
            f.put_rot(WING, Feather, [x, foot + 560.0, z + side * 75.5], [76.0, 240.0, 10.0], rot);
        }
    }
}

/// The same pavement as in every other city, between statues of three kinds and a balustrade.
fn avenue(f: &mut Frame, crossing: bool, tier: u8) {
    const EVERY: f32 = CELL / 4.0;
    let (top, line) = (H, STREET_HALF + 2.0);
    let stand = |i: i32| -H + (i as f32 + 0.5) * EVERY;
    match tier {
        0 => street(f, crossing, 0),
        1 => {
            for s in [-1.0, 1.0] {
                for i in 0..4 {
                    let (x, z) = (stand(i), s * (STREET_HALF + 4.0));
                    let rot = if s > 0.0 { ABOUT } else { Quat::IDENTITY };
                    // Hardly anyone here shows their face.
                    let who = match f.rng.below(8) {
                        0..=2 => ANGEL,
                        3..=5 => VEILED,
                        _ => WEEPING,
                    };
                    // Anyone can break these. See `works.rs`.
                    f.part = works::statue(s, i);
                    f.put(PLINTH, Ashlar, [x, top + 3.0, z], [3.9, 3.0, 3.9]);
                    f.put_rot(who, Figure, [x, top + 17.45, z], [5.5, 11.5, 4.5], rot);
                    f.part = 0;
                }
                // A moulding where the street ends over the drop. It is too narrow to catch whoever falls.
                f.put_rot(CORNICE, Ashlar, [0.0, top - 3.0, s * (STREET_HALF + 7.9)], [H, 2.6, 1.4], if s > 0.0 { Quat::IDENTITY } else { ABOUT });
            }
            for i in 0..8 {
                let x = -H + (i as f32 + 0.5) * CELL / 8.0;
                f.block(Timber, [x, top - 8.0, 0.0], [1.5, 4.0, STREET_HALF]);
            }
        }
        _ => {
            // With a way through where another street crosses.
            let gap = if crossing { 20.0 } else { 0.0 };
            let long = (H - gap) / 2.0;
            for (s, e) in [(-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)] {
                let (middle, z) = (e * (H + gap) / 2.0, s * line);
                let count = (long / 0.76) as i32;
                for i in 0..count {
                    let x = middle - long + (i as f32 + 0.5) * long * 2.0 / count as f32;
                    // None inside a plinth or a post.
                    if (0..4).any(|i| (x - stand(i)).abs() < 4.1) || (x.abs() - gap).abs() < 0.8 || H - x.abs() < 0.8 {
                        continue;
                    }
                    f.put(BALUSTER, Ashlar, [x, top + 1.15, z], [0.26, 0.82, 0.26]);
                }
                f.block(Ashlar, [middle, top + 0.17, z], [long, 0.17, 0.40]);
                f.put(RAIL, Ashlar, [middle, top + 2.12, z], [long, 0.18, 0.44]);
                // At a crossing it ends at the plinth of a statue.
                if gap == 0.0 && e > 0.0 {
                    f.put(PLINTH, Ashlar, [0.0, top + 1.3, z], [0.62, 1.3, 0.62]);
                }
                if e > 0.0 {
                    f.put(PLINTH, Ashlar, [H, top + 1.3, z], [0.62, 1.3, 0.62]);
                }
            }
        }
    }
}

/// Arches across the hall, one behind the other until they are lost in the light.
fn rib(f: &mut Frame, cell: IVec3, g: i32) {
    let (radius, deep) = match cell.y {
        LOWER_VAULT => (SPAN, 20.0),
        UPPER_VAULT => (2.5 * CELL, 30.0),
        _ => return,
    };
    // One in three has a thin line of gold along its inner edge.
    f.mark = if g.rem_euclid(12) == 2 { GILDED } else { 0 };
    f.put_rot(Shape::ARCH, Ashlar, [0.0, -H + radius / 2.0, 0.0], [radius, radius / 2.0, deep], ALONG_NAVE);
    f.mark = 0;
}

/// Plain arches, each inside the one before, and a line of gold around the last.
fn gate(f: &mut Frame, tier: u8) {
    if tier != 0 {
        return;
    }
    let spring = CELL * city::GATE_HEIGHT as f32 - H - SPAN;
    for (x, shrink, deep) in [(-78.0, 1.0, 20.0), (-40.0, 0.93, 24.0), (0.0, 0.87, 24.0), (40.0, 0.93, 24.0), (78.0, 1.0, 20.0)] {
        let r = (SPAN + 8.0) * shrink;
        f.mark = if x == 0.0 { GILDED } else { 0 };
        f.put_rot(Shape::ARCH, Ashlar, [x, spring + r / 2.0, 0.0], [r, r / 2.0, deep], ALONG_NAVE);
    }
    f.mark = 0;
    // Fill between the round arch and the square opening, following the curve.
    for i in 0..12 {
        let z0 = SPAN * i as f32 / 12.0;
        let bottom = (SPAN * SPAN - z0 * z0).sqrt() * 0.97;
        let half = (SPAN - bottom) / 2.0 + 1.0;
        for s in [-1.0, 1.0] {
            f.block(Ashlar, [0.0, spring + bottom + half, s * (z0 + SPAN / 24.0)], [88.0, half, SPAN / 24.0]);
        }
    }
    for s in [-1.0, 1.0] {
        f.block(Ashlar, [0.0, (spring - H) / 2.0, s * (SPAN - 18.0)], [90.0, (spring + H) / 2.0, 20.0]);
    }
    f.block(Street, [0.0, -H - 2.0, 0.0], [H, 2.0, SPAN]);
}

/// What the game itself builds things from that move or can be taken.
pub mod props {
    use super::*;

    pub const VEILED: Shape = super::VEILED;
    pub const ORB: Shape = super::ORB;
    pub const BEAD: Shape = super::BEAD;
    pub const TONGUE: Shape = super::TONGUE;
    pub const CAP: Shape = super::CAP;
    pub const WING: Shape = super::WING;

    pub const STONE: u8 = Rock as u8;
    pub const MARBLE: u8 = Figure as u8;
    pub const FEATHER: u8 = Feather as u8;
    pub const IRON: u8 = Iron as u8;
    pub const TIMBER: u8 = Timber as u8;
    pub const LEAF: u8 = Light as u8;
    /// Shines by itself: a fire, something golden, and a small lamp.
    pub const FLAME: u8 = Flame as u8;
    pub const SHINING: u8 = Flame as u8 | 1 << 4;
    pub const LANTERN: u8 = Flame as u8 | 2 << 4;
    pub const BLAZING: u8 = Flame as u8 | 3 << 4;
    pub const GROWN: u8 = Cap as u8;
    pub const CLOTH: u8 = Cloth as u8;
    pub const PAPER: u8 = Cloth as u8 | 1 << 4;
}
