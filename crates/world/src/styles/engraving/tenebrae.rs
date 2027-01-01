//! Tenebrae: sheer stone with great round arches cut into it, and one light from above.
//!
//! The street, the bridges, the giants and everything that can be changed are the engraved city's own.
//! What is different is all that stands behind them: where that has ranks of figures, this has a bare
//! face. Every bay is the same sentence, three cells of arch and one of sheer mass, said at three
//! sizes one above the other. So the eye has one thing to read at a time, and somewhere to rest.

use super::*;
use crate::city::{BAY, LOWER_VAULT, ROOF, UPPER_VAULT};

/// Half an arch: one and a half cells. Cut from a square, it is exactly round.
const SPAN: f32 = 1.5 * CELL;
/// Half the width of what is left standing on both sides of an arch. See `round` in
/// `crates/render/src/styles/engraving.rs`.
const JAMB: f32 = SPAN * 0.13;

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
    for_floors(spot, tier, base, out, |f, ceiling| floor(f, spot, ceiling, tier));
    if tier == 0 && city::is_outside(cell) && (city::inward(cell), cell.y, cell.z) == (-18, 5, 0) {
        // One was left outside. It fills the gate for anyone who looks back.
        free_frame(spot, tier, base, out).put(ORB, Vessel, [0.0, 0.0, 40.0], [600.0; 3]);
    }
    if city::is_outside(cell) || spot.part == Part::Heart {
        return;
    }
    nave(&mut free_frame(spot, tier, base, out), spot, tier);
    works::build(spot, tier, base, edits, out, start);
    let kit = Kit {
        style: Style::Tenebrae,
        iron: Iron as u8,
        timber: Timber as u8,
        stone: Ashlar as u8,
        chain: Some(CHAIN),
        wheel: Some(WHEEL),
    };
    cage::build(spot, tier, base, out, &kit, 0);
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
        f.put(ROUND, Ashlar, middle, [SPAN + 0.2, SPAN + 0.2, deep / 2.0]);
    } else if at != 1 && up > 2 {
        let side = way * (at - 1) as f32;
        f.block(Ashlar, [side * (H - JAMB), 0.0, face - deep / 2.0], [JAMB + 0.1, LAP, deep / 2.0]);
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
        if at == 1 && theme == 1 && up > 1 {
            // Somewhere behind this wall there is still light.
            slit(f, -RECESS + 2.0);
        }
        return;
    }
    arch(f, at, way, up, 0.0, 26.0);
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
            f.block(Ashlar, [x, -H + 18.0, -40.0], [64.0, 18.0, 30.0]);
            f.put(COLOSSUS, Figure, [x, -H + 236.0, -42.0], [74.0, 200.0, 32.0]);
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
            f.block(Ashlar, [0.0, H - 3.0, 2.0], [LAP, 3.0, 4.0]);
            sill(f);
        }
        1 => {
            f.put_rot(STAIR, Ashlar, [0.0, -H + 6.0, -18.0], [14.0, 6.0, 58.0], INTO_WALL);
        }
        _ => {
            // Doors, a little too tall for anyone who lived here.
            for s in [-1.0, 1.0] {
                f.block(Ashlar, [s * 79.0, -H + 0.3, 1.0], [2.6, 0.3, 1.6]);
                f.put(ROUND, Ashlar, [s * 79.0, -H + 4.0, 0.5], [2.4, 4.0, 0.9]);
                f.block(Timber, [s * 79.0, -H + 3.2, 0.1], [1.9, 3.2, 0.3]);
            }
        }
    }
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
            f.block(Ember, [0.0, 0.0, 13.2], [LAP, 0.8, 0.8]);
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

/// Whether an orb hangs in this part of a hall, held by nothing. They are what the city has left to
/// spend: the line of light around each is its share of the reserve. There is one behind every gate,
/// and after that they are few.
fn has_orb(spot: &Spot) -> bool {
    let g = city::inward(spot.cell);
    let reach = Rng::at(spot.cell.with_z(0).with_y(spot.storey * 128 + spot.hall), 61).below(4);
    g.rem_euclid(city::REACH) == 10 && !matches!(spot.part, Part::Deep(_)) && (reach == 0 || g == 10)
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
            street(f, city::is_crossing(cell), tier);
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
        sentinel(f, spot);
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
            giants(f, 0, g > BAY, Pair::Whole);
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

/// A bare bridge on one tall arch to each side, deep under the street.
fn crossing(f: &mut Frame, high: f32) {
    f.block(Ashlar, [0.0, high, 0.0], [13.0, 4.0, SPAN]);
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
    f.put(Shape::COLUMN, Ashlar, [0.0, 0.0, z], [15.0, LAP, 15.0]);
    if cell.y == LOWER_VAULT || cell.y == -1 {
        f.block(Ashlar, [0.0, H - 4.0, z], [19.0, 4.0, 19.0]);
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
