//! Where the cages stand. They are the only way from one storey to the next and from side to side,
//! and there is one in every hall, at every height.
//!
//! On a street that is every twelve stadia, where another street crosses, and in the foundations
//! every forty-eight. A gate has one more, just inside, for whoever has only just arrived.

use crate::city::{
    spot, Address, Part, Spot, DEEP, FOUNDATION, GATE_HALL, HALL, HEART, LAST_HALL, REACH, STOREYS, WALL,
};
use crate::measure::{cell_at, HALF_CITY, STADION};
use crate::rng::Rng;
use crate::styles::Style;
use glam::{DVec3, IVec3};

/// From the middle of a cell: between two of the statues at the kerb, and out of everybody's way.
pub const PLACE: [f32; 2] = [46.25, -36.0];
/// Whoever gets out stands this far from the cage, towards the middle of the hall.
pub const AWAY: f64 = 4.0;
/// How close you have to be to use one, from its middle.
pub const REACHES: f64 = 5.0;
/// The top of the steps a cage stands on in the foundations, above the bottom of its cell.
pub const DAIS: f64 = -0.5;
/// The foundations count as levels too, downwards from -1.
pub const DEEPEST: i32 = -(DEEP.len() as i32);
pub const HIGHEST: i32 = STOREYS - 1;

/// A place where a cage stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Stop {
    /// 0 east, 1 north, 2 west, 3 south.
    pub side: i32,
    /// A storey, or a foundation: -1 is jasper and -12 amethyst.
    pub level: i32,
    pub hall: i32,
    /// Stadia inward from the outer wall.
    pub g: i32,
}

/// All the stops of one hall at one level.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Row {
    side: i32,
    level: i32,
    hall: i32,
    /// The regular ones.
    first: i32,
    every: i32,
    count: i32,
    /// Whether there is one more at a gate.
    gate: bool,
}

impl Row {
    /// `None` where the city has no such hall.
    pub fn of(side: i32, level: i32, hall: i32) -> Option<Row> {
        let exists = (0..4).contains(&side) && (DEEPEST..=HIGHEST).contains(&level) && (-LAST_HALL..=LAST_HALL).contains(&hall);
        if !exists {
            return None;
        }
        let gate = level == 0 && hall % GATE_HALL == 0;
        let (first, every) = match level {
            0.. => (if gate { 8 } else { WALL }, 12),
            _ => (WALL, REACH),
        };
        // Halls end where the next side begins, or at the open centre.
        let last = HALF_CITY - 1 - (hall.abs() * HALL + 4).max(HEART);
        Some(Row { side, level, hall, first, every, count: (last - first) / every + 1, gate })
    }

    /// Never 0.
    #[allow(clippy::len_without_is_empty)]
    pub fn len(&self) -> i32 {
        self.count + self.gate as i32
    }

    /// Counted from the outer wall. Past either end is the last one there is.
    pub fn stop(&self, index: i32) -> Stop {
        let i = index.clamp(0, self.len() - 1) - self.gate as i32;
        let g = if i < 0 { 1 } else { self.first + i * self.every };
        Stop { side: self.side, level: self.level, hall: self.hall, g }
    }

    /// The one nearest to so many stadia inward.
    pub fn index(&self, g: i32) -> i32 {
        if self.gate && g < 5 {
            return 0;
        }
        (g - self.first + self.every / 2).div_euclid(self.every).clamp(0, self.count - 1) + self.gate as i32
    }
}

impl Stop {
    /// The hall it stands in. That of a foundation is the one above it.
    pub fn address(self) -> Address {
        Address { side: self.side, hall: self.hall, storey: self.level.max(0) }
    }

    /// The open cell it stands in.
    fn cell(self) -> IVec3 {
        let y = match self.level {
            0.. => 0,
            deep => floor(-1 - deep),
        };
        self.address().base() + IVec3::new(HALF_CITY - 1 - self.g, y, 0)
    }

    /// Where whoever gets out stands.
    pub fn landing(self, style: Style) -> Option<DVec3> {
        Some(stop_foot(self)? + DVec3::new(0.0, self.rise(style) + 0.05, AWAY))
    }

    /// How much higher everything is because the ground is, in some styles.
    pub fn rise(self, style: Style) -> f64 {
        rise(style, self.level < 0)
    }

    /// Any one of them. The foundations come up more often than their share, or nobody would see them.
    pub fn any(rng: &mut Rng) -> Stop {
        let mut below = |n: i32| rng.below(n as u32) as i32;
        let level = if below(4) == 0 { -1 - below(DEEP.len() as i32) } else { below(STOREYS) };
        let row = Row::of(below(4), level, below(2 * LAST_HALL + 1) - LAST_HALL).expect("all of these exist");
        row.stop(below(row.len()))
    }
}

/// How much higher the ground is than in the engraved city. Most of all in the foundations.
fn rise(style: Style, deep: bool) -> f64 {
    match style {
        // Its street is a back, and falls away to the sides.
        Style::Ossuary if !deep => -0.45,
        _ if !deep => 0.0,
        Style::Monolith => 0.5,
        Style::Lattice => 17.5,
        Style::Ossuary => 13.5,
        _ => 0.0,
    }
}

/// The same wherever somebody's feet are: how much higher they would be than in the engraved city.
pub fn ground(style: Style, feet: DVec3) -> f64 {
    // A little higher, as in `stop_near`, but in the cell above it is no ground any more.
    let Some(s) = spot(cell_at(feet + DVec3::Y * 3.5)) else { return 0.0 };
    match s.part {
        Part::Nave if s.local.y == floor(0) => rise(style, true),
        Part::Deep(n) if s.local.y == floor(n as i32) => rise(style, true),
        _ if s.local.y == 0 => rise(style, false),
        _ => 0.0,
    }
}

/// The lowest open cells of a foundation, counted from 0.
fn floor(n: i32) -> i32 {
    -n * FOUNDATION - DEEP[n as usize].0
}

/// The middle of the cage's floor, or `None` if there is no such stop.
pub fn stop_foot(s: Stop) -> Option<DVec3> {
    let row = Row::of(s.side, s.level, s.hall)?;
    if row.stop(row.index(s.g)) != s {
        return None;
    }
    let corner = s.cell().as_dvec3() * STADION;
    let up = if s.level < 0 { DAIS } else { 0.0 };
    Some(corner + DVec3::new(0.5 * STADION + PLACE[0] as f64, up, PLACE[1] as f64))
}

/// The stop in this cell, if it is one.
pub fn stop_in(s: &Spot) -> Option<Stop> {
    let level = match s.part {
        Part::Nave if s.local.y == 0 => s.storey,
        Part::Nave if s.storey == 0 => -1,
        Part::Deep(n) => -1 - n as i32,
        _ => return None,
    };
    let stop = Stop { side: s.side, level, hall: s.hall, g: HALF_CITY - 1 - s.cell.x };
    (s.local.z == 0 && stop.cell() == s.cell && stop_foot(stop).is_some()).then_some(stop)
}

/// The stop whose cage is within reach of somebody's feet.
pub fn stop_near(at: DVec3) -> Option<Stop> {
    // A little higher, because the ground can lie below the bottom of its cell. Or well above it.
    let stop = stop_in(&spot(cell_at(at + DVec3::Y * 3.5))?)?;
    let way = at - stop_foot(stop)?;
    (way.with_y(0.0).length() < REACHES && (-3.0..20.0).contains(&way.y)).then_some(stop)
}

/// The hall on the next side that ends where this one does. The middle one has no such neighbour.
pub fn corner(side: i32, hall: i32) -> (i32, i32) {
    ((side - hall.signum()).rem_euclid(4), -hall)
}

// Cages keep clear of chasms and pits, and stand where streets cross.
const _: () = assert!(WALL % 12 == 8 && WALL % REACH == 32);
