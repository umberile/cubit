//! The plan: what is solid and what is open, anywhere in the cube.
//!
//! The city is four equal wedges, one behind each side wall, and each is the eastern one turned
//! about the centre. The engine never turns anything. It lays the wedges next to each other along Z,
//! `SIDE` cells apart, so that in all of them inward is west and the light comes from there. `truth`
//! says where a place really is.
//!
//! A wedge is a stack of storeys, and a storey is a row of halls running inward. Hall 0 leads to the
//! centre, and halls -33, 0 and 33 begin at a gate. Streets cross them and join each hall to the
//! next. Under the halls of the lowest storey lie the twelve foundations.
//!
//! Every question is answered from the cell alone, without its surroundings.
//!
//! **Changing anything here moves the world under people's saves.** See `GENERATOR`.

use crate::measure::{cell_at, HALF_CITY, STADION};
use crate::rng::Rng;
use crate::stream::{ChunkId, TIERS};
use glam::{DVec3, IVec3};

/// The nave has a great transverse arch every this many cells.
pub const BAY: i32 = 4;
/// Height of the nave's lower vault, in cells.
pub const LOWER_VAULT: i32 = 6;
/// Height where the nave widens for the second time.
pub const UPPER_VAULT: i32 = 14;
/// The highest open cell of a storey is one below this.
pub const ROOF: i32 = 40;
/// The lowest open cell of the depth under a street.
pub const DEPTH: i32 = -7;
/// The gate is this many cells high.
pub const GATE_HEIGHT: i32 = 3;

/// How far apart the wedges lie, in cells.
pub const SIDE: i32 = 16_384;
/// From the middle of one hall to the middle of the next.
pub const HALL: i32 = 121;
/// Halls are counted from `-LAST_HALL` to `LAST_HALL`.
pub const LAST_HALL: i32 = 46;
/// The outer gates of a side open into halls `-GATE_HALL` and `GATE_HALL`.
pub const GATE_HALL: i32 = 33;
/// From one street to the one above it.
pub const STOREY: i32 = 76;
pub const STOREYS: i32 = 156;
/// The outer wall is this thick. Only the halls of the gates pass through it.
pub const WALL: i32 = 128;
/// A hall changes this often along its length.
pub const REACH: i32 = 48;
/// Half the width of the open centre.
pub const HEART: i32 = 120;
/// How far the open centre goes down. From there you fall for ever.
pub const ABYSS: i32 = -30;
/// Half-width of a court.
pub const COURT: i32 = 6;
/// Where in a reach a court or a chasm lies.
const EVENT: std::ops::Range<i32> = 21..32;
/// Each foundation is this thick.
pub const FOUNDATION: i32 = 12;
/// Height and half-width of the gallery in each of the twelve foundations, from jasper down.
pub const DEEP: [(i32, i32); 12] =
    [(7, 1), (5, 2), (9, 1), (4, 3), (6, 1), (3, 4), (10, 2), (8, 1), (4, 4), (4, 1), (7, 3), (9, 2)];
pub const STONES: [&str; 12] = [
    "jasper", "sapphire", "chalcedony", "emerald", "sardonyx", "carnelian", "chrysolite", "beryl", "topaz",
    "chrysoprase", "jacinth", "amethyst",
];

/// What kind of place an open cell belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Outside,
    Gate,
    Nave,
    /// Crossing the halls.
    Street,
    /// Where a hall widens to both sides, open above.
    Court,
    /// Where the ground falls away on both sides of the street.
    Chasm,
    /// The gallery of a foundation, counted from 0.
    Deep(u8),
    /// From one foundation down to the next.
    Pit,
    /// The open centre of the city.
    Heart,
}

/// What a hall does in one reach of its length.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Rest,
    Court,
    Chasm,
}

/// An open cell, and everything the plan knows about it.
#[derive(Clone, Copy, Debug)]
pub struct Spot {
    /// Its place in the world. Neighbours and randomness come from this one.
    pub cell: IVec3,
    /// The same as seen from its own hall: street at 0, middle of the hall at 0. Shapes come from it.
    pub local: IVec3,
    pub side: i32,
    pub hall: i32,
    pub storey: i32,
    pub part: Part,
    /// The height of this reach of the hall.
    pub roof: i32,
    pub event: Event,
}

impl Spot {
    /// Whether this is the stretch of the hall where a chasm opens.
    pub fn in_chasm(&self) -> bool {
        self.event == Event::Chasm && EVENT.contains(&inward(self.cell).rem_euclid(REACH))
    }
}

/// Cells inward from the outer wall. The wall itself is 0; outside is negative.
pub fn inward(cell: IVec3) -> i32 {
    HALF_CITY - 1 - cell.x
}

pub fn is_outside(cell: IVec3) -> bool {
    inward(cell) < 0
}

/// Whether this bay of the nave carries a transverse arch.
pub fn is_rib(cell: IVec3) -> bool {
    inward(cell).rem_euclid(BAY) == 2
}

/// Whether a street crosses the nave here.
pub fn is_crossing(cell: IVec3) -> bool {
    let g = inward(cell);
    g > 0 && g.rem_euclid(12) == 8
}

/// Half-width of the nave at a height, in cells either side of the middle row.
pub fn nave_half_width(y: i32) -> i32 {
    match y {
        i32::MIN..LOWER_VAULT => 1,
        LOWER_VAULT..UPPER_VAULT => 2,
        _ => 3,
    }
}

/// The hall a cell belongs to, open or not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Address {
    /// 0 east, 1 north, 2 west, 3 south.
    pub side: i32,
    pub hall: i32,
    pub storey: i32,
}

impl Address {
    pub fn of(cell: IVec3) -> Address {
        let side = (cell.z + SIDE / 2).div_euclid(SIDE);
        let z = cell.z - side * SIDE;
        if inward(cell) < WALL {
            let apart = HALL * GATE_HALL;
            let hall = (z + apart / 2).div_euclid(apart).clamp(-1, 1) * GATE_HALL;
            return Address { side, hall, storey: 0 };
        }
        Address { side, hall: (z + HALL / 2).div_euclid(HALL), storey: (cell.y - ABYSS).div_euclid(STOREY).max(0) }
    }

    /// The cell in the middle of the hall's street, at x = 0.
    pub fn base(self) -> IVec3 {
        IVec3::new(0, self.storey * STOREY, self.side * SIDE + self.hall * HALL)
    }

    /// A place in this hall: stadia inward from the wall, metres above its street, metres across.
    pub fn place(self, [inward, height, across]: [f64; 3]) -> DVec3 {
        let base = self.base().as_dvec3() * STADION;
        DVec3::new((HALF_CITY as f64 - inward) * STADION, base.y + height, base.z + across)
    }

    /// Whether a gate opens into this hall.
    pub fn has_gate(self) -> bool {
        self.storey == 0 && self.hall % GATE_HALL == 0
    }
}

/// How high a hall is in the reach that `g` belongs to, and what happens there.
pub fn reach(at: Address, g: i32) -> (i32, Event) {
    let number = g.div_euclid(REACH);
    if at.has_gate() && number < 3 {
        return (ROOF, Event::Rest);
    }
    let mut rng = Rng::at(IVec3::new(at.side * 256 + at.hall, at.storey, number), 1);
    let event = [Event::Rest, Event::Rest, Event::Court, Event::Chasm][rng.below(4) as usize];
    let roof = [ROOF, ROOF, UPPER_VAULT, LOWER_VAULT][rng.below(4) as usize];
    (if at.has_gate() { ROOF } else { roof }, event)
}

/// What is here, or `None` where the city is solid.
pub fn spot(cell: IVec3) -> Option<Spot> {
    let g = inward(cell);
    let at = Address::of(cell);
    let Address { side, hall, storey } = at;
    let local = cell - at.base();
    let (y, a) = (local.y, local.z.abs());
    let mut s = Spot { cell, local, side, hall, storey, part: Part::Outside, roof: ROOF, event: Event::Rest };
    if g < 0 {
        return Some(s);
    }
    if !(0..4).contains(&side) {
        return None;
    }
    if g == 0 {
        // The gate. It never shuts.
        s.part = Part::Gate;
        return (a <= 1 && (0..GATE_HEIGHT).contains(&y)).then_some(s);
    }
    if a > HALL / 2 || hall.abs() > LAST_HALL || storey >= STOREYS {
        return None;
    }
    // A wedge ends where the next begins, and the corners between them stay solid.
    let from_middle = (cell.z - side * SIDE).abs();
    if cell.x < hall.abs() * HALL + 4 || from_middle > cell.x - 2 {
        return None;
    }
    if hall == 0 && cell.x < HEART {
        s.part = Part::Heart;
        return (cell.y >= ABYSS).then_some(s);
    }
    if !(-FOUNDATION * 12..ROOF).contains(&y) {
        return None;
    }
    (s.roof, s.event) = reach(at, g);
    let along = g.rem_euclid(REACH);
    let event = EVENT.contains(&along).then_some(s.event);
    s.part = if a <= nave_half_width(y) && (DEPTH..s.roof).contains(&y) {
        Part::Nave
    } else if is_crossing(cell) && (-3..10).contains(&y) {
        Part::Street
    } else if event == Some(Event::Court) && a <= COURT && (0..20).contains(&y) {
        Part::Court
    } else if event == Some(Event::Chasm) && a <= 3 && (1 - FOUNDATION..LOWER_VAULT).contains(&y) {
        Part::Chasm
    } else if storey == 0 && g >= WALL && y < DEPTH {
        foundation(y, a, along)?
    } else {
        return None;
    };
    Some(s)
}

fn foundation(y: i32, a: i32, along: i32) -> Option<Part> {
    let number = (-1 - y) / FOUNDATION;
    let (high, wide) = DEEP[number as usize];
    if a <= wide && y + FOUNDATION * number >= -high {
        return Some(Part::Deep(number as u8));
    }
    // The pits take turns, so that nobody falls through more than one foundation at a time.
    let pit = if number % 2 == 0 { 44 } else { 20 };
    (a == 0 && y >= -11 * FOUNDATION && along == pit).then_some(Part::Pit)
}

/// True where there is space to be in.
pub fn is_open(cell: IVec3) -> bool {
    spot(cell).is_some()
}

/// What can be seen together: a storey, counted up from 0, or a foundation, counted down.
fn band(y: i32) -> i32 {
    if y >= -FOUNDATION {
        (y - ABYSS).div_euclid(STOREY)
    } else {
        (y + 1) / FOUNDATION
    }
}

/// Whether anything in a chunk can matter from a cell: be seen, or stand in the light. Storeys are
/// closed to each other, but the light falls from so high that the ones above would block it.
pub fn sees(from: IVec3, id: ChunkId) -> bool {
    if inward(from) < 16 {
        // At a gate, or outside, where the whole wall is in view.
        return true;
    }
    let here = band(from.y);
    let low = id.first_cell().y;
    (low..low + TIERS[id.tier as usize].cells).any(|y| {
        let there = band(y);
        if here > 0 || there > 0 {
            here == there
        } else if from.y > -4 {
            there == 0
        } else {
            (here - there).abs() <= 1
        }
    })
}

/// A place as the light and the patterns see it: from its own hall, and in numbers small enough for
/// `f32`.
#[derive(Clone, Copy, Debug)]
pub struct Shade {
    /// Metres inside the outer wall.
    pub inward: f32,
    /// Metres above the hall's own street.
    pub height: f32,
    /// Metres from the middle of the hall.
    pub across: f32,
    /// The same three, but starting again every few kilometres. For patterns.
    pub phase: [f32; 3],
}

pub fn shade(at: DVec3) -> Shade {
    const AGAIN: f64 = 32.0 * STADION;
    let wrap = |v: f64| v - (v / AGAIN).floor() * AGAIN;
    let base = Address::of(cell_at(at)).base().as_dvec3() * STADION;
    let (inward, height, across) = (HALF_CITY as f64 * STADION - at.x, at.y - base.y, at.z - base.z);
    let phase = [
        if inward < 0.0 { inward } else { wrap(inward) },
        if height > -AGAIN { height } else { wrap(height) },
        across,
    ];
    Shade { inward: inward as f32, height: height as f32, across: across as f32, phase: phase.map(|v| v as f32) }
}

/// Where a place really is, from the centre of the city: +X east, +Z south. Good for distances and
/// for telling people, and for nothing else.
pub fn truth(at: DVec3) -> DVec3 {
    let side = Address::of(cell_at(at)).side;
    let (x, y, z) = (at.x, at.y, at.z - (side * SIDE) as f64 * STADION);
    match side.rem_euclid(4) {
        0 => DVec3::new(x, y, z),
        1 => DVec3::new(z, y, -x),
        2 => DVec3::new(-x, y, -z),
        _ => DVec3::new(-z, y, x),
    }
}
