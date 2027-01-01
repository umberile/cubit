//! Who pays for the light.
//!
//! A district is a stretch of one hall, `LENGTH` cells long. It holds one number, its **disorder**: 0 is
//! perfect, and at 1 the city gives it up for good. Disorder comes from whoever is there, from a lost
//! district next door, and by itself wherever nobody pays. The city pushes it back, and what that costs
//! comes out of an **orb**. Each orb pays for the districts of its hall that are nearer to it than to any
//! other. All orbs together are the reserve of the city, and none is ever filled again.
//!
//! Almost every district is perfect and costs nothing that could be noticed in a lifetime. So only those
//! are kept that are not, or that have a reason to change, and that is exact and not an approximation.
//! `Power` holds them, and a save does too.

use crate::city::{self, Address, Part, HEART, REACH};
use crate::measure::{cell_at, HALF_CITY, STADION};
use crate::rng::Rng;
use glam::{DVec3, IVec3};
use std::collections::BTreeMap;

/// Cells from one end of a district to the other. A reach is a whole number of them.
pub const LENGTH: i32 = 8;
/// How many districts are shown around you: as far as anything can be seen.
pub const NEAR: usize = 24;

/// What an orb can pay for: this many districts, each brought back from the very edge.
pub const PURSE: f64 = 5.0;
/// The most disorder the city takes away from a district in a second.
const REPAIR: f64 = 1.0 / 1200.0;
/// Below this it does not hurry.
const CALM: f64 = 0.25;
/// What comes over in a second from a lost district next door.
const SEEP: f64 = 1.0 / 2400.0;
/// How fast a place falls apart for which nobody pays.
const DECAY: f64 = 1.0 / 600.0;
/// Walking about, in a second. With the city working against it, that is a quarter of an hour.
pub const LIVING: f64 = 1.0 / 900.0 + REPAIR;
/// Seconds until the last light is out once a district is lost.
const GOES_OUT: f64 = 9.0;
/// What a ride in a cage takes from the orb where it began.
pub const RIDE: f64 = 0.05;
/// Seconds between two looks at everything.
const TICK: f64 = 0.1;

/// Which district.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct District {
    pub side: i32,
    pub hall: i32,
    pub storey: i32,
    /// Counted from the outer wall.
    pub number: i32,
}

/// Which orb: the one in this reach of this hall.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Orb {
    pub side: i32,
    pub hall: i32,
    pub storey: i32,
    pub reach: i32,
}

#[derive(Clone, Copy, Debug)]
struct State {
    /// From 0 to 1.
    disorder: f64,
    /// Given up. It never comes back.
    lost: bool,
    /// How far its lights have gone out since, from 0 to 1.
    out: f64,
    /// Who pays for it.
    orb: Option<Orb>,
}

/// Something worth telling.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum News {
    Lost(District),
    Dark(Orb),
}

/// How a district is, in one word.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mood {
    Kept,
    Strained,
    Failing,
    Dark,
}

impl Mood {
    pub fn name(self) -> &'static str {
        match self {
            Mood::Kept => "kept",
            Mood::Strained => "strained",
            Mood::Failing => "failing",
            Mood::Dark => "dark",
        }
    }
}

/// The districts around somebody, for eyes and ears.
#[derive(Clone, Copy, Debug)]
pub struct Near {
    /// The number of the first one. It can be negative, outside the wall.
    pub first: i32,
    /// Light, disorder, what is left in the orb that hangs there, and how hard the city is working on it.
    /// All from 0 to 1.
    pub all: [[f32; 4]; NEAR],
    /// Whether any of them is not as it was made.
    pub worn: bool,
}

const PERFECT: [f32; 4] = [1.0, 0.0, 1.0, 0.0];

impl Default for Near {
    fn default() -> Near {
        Near { first: 0, all: [PERFECT; NEAR], worn: false }
    }
}

/// Whether an orb hangs here, held by nothing. There is one behind every gate, and after that they are
/// few. `g` counts cells inward.
pub fn has_orb(at: Address, g: i32) -> bool {
    if g.rem_euclid(REACH) != 10 {
        return false;
    }
    let key = IVec3::new(HALF_CITY - 1 - g, at.storey * 128 + at.hall, 0);
    g == 10 || Rng::at(key, 61).below(4) == 0
}

impl Orb {
    fn address(self) -> Address {
        Address { side: self.side, hall: self.hall, storey: self.storey }
    }

    pub fn exists(self) -> bool {
        let Orb { side, hall, storey, reach } = self;
        let g = (reach as i64 * REACH as i64 + 10).clamp(-1, HALF_CITY as i64 * 2) as i32;
        is_hall(side, hall, storey) && has_orb(self.address(), g) && is_hall_open(self.address(), g)
    }

    /// Every district it pays for.
    fn districts(self) -> impl Iterator<Item = District> {
        let Orb { side, hall, storey, reach } = self;
        let at = move |number| District { side, hall, storey, number };
        let middle = (reach * REACH + 10) / LENGTH;
        let mine = move |d: &District| d.exists() && d.orb() == Some(self);
        (middle..).map(at).take_while(mine).chain((0..middle).rev().map(at).take_while(mine))
    }
}

fn is_hall(side: i32, hall: i32, storey: i32) -> bool {
    (0..4).contains(&side) && hall.abs() <= city::LAST_HALL && (0..city::STOREYS).contains(&storey)
}

/// Whether this hall has a street at `g`, other than the one into the open centre.
fn is_hall_open(at: Address, g: i32) -> bool {
    let cell = at.base() + IVec3::X * (HALF_CITY - 1 - g);
    g >= 0 && Address::of(cell) == at && city::spot(cell).is_some_and(|s| matches!(s.part, Part::Nave | Part::Gate))
}

impl District {
    /// The one at a place, and how much of what happens there belongs to it. The foundations and what lies
    /// outside belong to nobody, and so do the streets far from any hall.
    pub fn at(place: DVec3) -> Option<(District, f64)> {
        let cell = cell_at(place);
        let (a, g) = (Address::of(cell), city::inward(cell));
        let y = cell.y - a.base().y;
        if g < 0 || y < city::DEPTH || a.hall == 0 && cell.x < HEART {
            return None;
        }
        let d = District { side: a.side, hall: a.hall, storey: a.storey, number: g / LENGTH };
        let share = share(place.z - a.base().z as f64 * STADION);
        (share > 0.0 && d.exists()).then_some((d, share))
    }

    fn address(self) -> Address {
        Address { side: self.side, hall: self.hall, storey: self.storey }
    }

    pub fn exists(self) -> bool {
        let g = self.number.clamp(-1, HALF_CITY) * LENGTH;
        // At the last one, the hall may end halfway.
        is_hall(self.side, self.hall, self.storey) && [g, g + LENGTH - 1].into_iter().any(|g| is_hall_open(self.address(), g))
    }

    /// The nearest in the same hall. Of two that are equally far, the one closer to the gate.
    fn orb(self) -> Option<Orb> {
        let District { side, hall, storey, number } = self;
        let middle = number * LENGTH + LENGTH / 2;
        let here = middle.div_euclid(REACH);
        let far = HALF_CITY / REACH + 1;
        let mut best: Option<(i32, Orb)> = None;
        for away in 0..=far {
            // Nothing further out can be nearer.
            if best.is_some_and(|(d, _)| d < (away - 1) * REACH) {
                break;
            }
            for reach in [here - away, here + away] {
                let orb = Orb { side, hall, storey, reach };
                let d = (reach * REACH + 10 - middle).abs();
                if best.is_none_or(|(b, o)| (d, reach) < (b, o.reach)) && orb.exists() {
                    best = Some((d, orb));
                }
            }
        }
        best.map(|(_, orb)| orb)
    }

    fn beside(self) -> impl Iterator<Item = District> {
        [-1, 1].into_iter().map(move |n| District { number: self.number + n, ..self }).filter(|d| d.exists())
    }
}

/// How much a place this many metres from the middle of a hall belongs to it.
fn share(across: f64) -> f64 {
    let t = ((10_000.0 - across.abs()) / 6_000.0).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl State {
    fn new(d: District) -> State {
        State { disorder: 0.0, lost: false, out: 0.0, orb: d.orb() }
    }

    /// How much of its light still burns. Before it is lost a good half does, and then the rest goes at once.
    fn light(&self) -> f64 {
        let t = ((self.disorder - 0.2) / 0.8).clamp(0.0, 1.0);
        (1.0 - 0.5 * t * t * (3.0 - 2.0 * t)) * (1.0 - self.out)
    }
}

/// Every district that is not as it was made, and every orb that has paid for something.
#[derive(Clone, Debug, Default)]
pub struct Power {
    districts: BTreeMap<District, State>,
    /// What each has spent.
    orbs: BTreeMap<Orb, f64>,
    /// Time that no tick has covered yet.
    rest: f64,
    news: Vec<News>,
}

impl Power {
    /// Time goes by. `living` is the disorder that whoever is at a place makes in a second.
    pub fn pass(&mut self, seconds: f64, living: Option<(DVec3, f64)>) {
        let living = living.and_then(|(at, rate)| District::at(at).map(|(d, share)| (d, rate * share)));
        self.rest += seconds;
        while self.rest >= TICK {
            self.rest -= TICK;
            self.tick(TICK, living);
        }
    }

    /// The same for a long time in which nobody looks.
    pub fn sleep(&mut self, seconds: f64) {
        for _ in 0..(seconds as u32) {
            self.tick(1.0, None);
        }
    }

    fn tick(&mut self, dt: f64, living: Option<(District, f64)>) {
        if let Some((d, _)) = living {
            self.districts.entry(d).or_insert_with(|| State::new(d));
        }
        let mut fell = Vec::new();
        let mut empty = Vec::new();
        let keys: Vec<District> = self.districts.keys().copied().collect();
        for d in keys {
            let is_lost = |n: i32| self.districts.get(&District { number: d.number + n, ..d }).is_some_and(|s| s.lost);
            let lost = is_lost(-1) as i32 + is_lost(1) as i32;
            let mut s = self.districts[&d];
            if s.lost {
                if s.out < 1.0 {
                    s.out = (s.out + dt / GOES_OUT).min(1.0);
                    self.districts.insert(d, s);
                }
                continue;
            }
            let paid = s.orb.is_some_and(|o| !self.is_dark(o));
            let here = living.filter(|l| l.0 == d).map_or(0.0, |l| l.1);
            let comes = here + SEEP * lost as f64 + if paid { 0.0 } else { DECAY };
            s.disorder += comes * dt;
            if s.disorder >= 1.0 {
                (s.disorder, s.lost) = (1.0, true);
                self.districts.insert(d, s);
                fell.push(d);
                continue;
            }
            if let Some(orb) = s.orb.filter(|_| paid) {
                let spent = self.orbs.get(&orb).copied().unwrap_or(0.0);
                let work = (REPAIR * (s.disorder / CALM).min(1.0) * dt).min(s.disorder).min(PURSE - spent);
                s.disorder -= work;
                if work > 0.0 {
                    self.orbs.insert(orb, spent + work);
                }
                if spent + work >= PURSE {
                    empty.push(orb);
                }
            }
            // As good as new, and nothing is about to change that.
            if s.disorder < 1e-4 && comes == 0.0 {
                self.districts.remove(&d);
            } else {
                self.districts.insert(d, s);
            }
        }
        for d in fell {
            self.news.push(News::Lost(d));
            self.touch_beside(d);
        }
        for orb in empty {
            self.go_dark(orb);
        }
    }

    /// From now on there is something to do next to a lost district.
    fn touch_beside(&mut self, d: District) {
        for n in d.beside() {
            self.districts.entry(n).or_insert_with(|| State::new(n));
        }
    }

    fn go_dark(&mut self, orb: Orb) {
        self.orbs.insert(orb, PURSE);
        self.news.push(News::Dark(orb));
        for d in orb.districts() {
            self.districts.entry(d).or_insert_with(|| State::new(d));
        }
    }

    /// All at once: something broke, or was put in order again, if `much` is less than nothing.
    pub fn disturb(&mut self, place: DVec3, much: f64) {
        let Some((d, share)) = District::at(place) else { return };
        let s = self.districts.entry(d).or_insert_with(|| State::new(d));
        if !s.lost {
            s.disorder = (s.disorder + much * share).clamp(0.0, 1.0);
        }
    }

    /// Takes something straight from the orb that pays for this place.
    pub fn charge(&mut self, place: DVec3, much: f64) {
        let Some(orb) = District::at(place).and_then(|(d, _)| d.orb()) else { return };
        if !self.is_dark(orb) {
            let spent = self.orbs.entry(orb).or_default();
            *spent += much;
            if *spent >= PURSE {
                self.go_dark(orb);
            }
        }
    }

    pub fn is_dark(&self, orb: Orb) -> bool {
        self.orbs.get(&orb).is_some_and(|spent| *spent >= PURSE)
    }

    /// What is left in an orb, from 0 to 1.
    pub fn left(&self, orb: Orb) -> f64 {
        1.0 - (self.orbs.get(&orb).copied().unwrap_or(0.0) / PURSE).min(1.0)
    }

    /// How things are at a place, and what is left in the orb that pays for it.
    pub fn mood(&self, place: DVec3) -> Option<(Mood, f64)> {
        let (d, _) = District::at(place)?;
        let mood = match self.districts.get(&d) {
            Some(s) if s.lost => Mood::Dark,
            Some(s) if s.disorder > 0.5 => Mood::Failing,
            Some(s) if s.disorder > 0.1 => Mood::Strained,
            _ => Mood::Kept,
        };
        Some((mood, d.orb().map_or(0.0, |o| self.left(o))))
    }

    /// What there is to tell since the last time.
    pub fn news(&mut self) -> Vec<News> {
        std::mem::take(&mut self.news)
    }

    /// Everything that can be seen from a place.
    pub fn near(&self, place: DVec3) -> Near {
        let cell = cell_at(place);
        let Address { side, hall, storey } = Address::of(cell);
        let first = city::inward(cell).div_euclid(LENGTH) - NEAR as i32 / 2;
        let share = share(place.z - Address { side, hall, storey }.base().z as f64 * STADION) as f32;
        let mut near = Near { first, ..Near::default() };
        if self.is_untouched() || share <= 0.0 {
            return near;
        }
        for (i, to) in near.all.iter_mut().enumerate() {
            let number = first + i as i32;
            let mut now = PERFECT;
            if let Some(s) = self.districts.get(&District { side, hall, storey, number }) {
                let works = !s.lost && s.orb.is_some_and(|o| !self.is_dark(o));
                let work = if works { (s.disorder / CALM).min(1.0) } else { 0.0 };
                now = [s.light() as f32, s.disorder as f32, 1.0, work as f32];
            }
            if number.rem_euclid(REACH / LENGTH) == 1 {
                now[2] = self.left(Orb { side, hall, storey, reach: number.div_euclid(REACH / LENGTH) }) as f32;
            }
            near.worn |= now != PERFECT;
            *to = std::array::from_fn(|k| PERFECT[k] + (now[k] - PERFECT[k]) * share);
        }
        near
    }

    pub fn is_untouched(&self) -> bool {
        self.districts.is_empty() && self.orbs.is_empty()
    }

    /// For a save: every district with its disorder, or `None` if it is lost, and every orb with what it
    /// has spent, or `None` if it is dark.
    #[allow(clippy::type_complexity)]
    pub fn parts(&self) -> (Vec<(District, Option<f64>)>, Vec<(Orb, Option<f64>)>) {
        // What is perfect is only waiting, and is found again by `restore`.
        let worn = self.districts.iter().filter(|(_, s)| s.lost || s.disorder > 0.0);
        let districts = worn.map(|(d, s)| (*d, (!s.lost).then_some(s.disorder))).collect();
        let orbs = self.orbs.iter().map(|(o, spent)| (*o, (*spent < PURSE).then_some(*spent))).collect();
        (districts, orbs)
    }

    /// From a save. False if there is no such district, or it cannot be in such a state.
    pub fn restore(&mut self, d: District, disorder: Option<f64>) -> bool {
        if !d.exists() || disorder.is_some_and(|v| !(0.0..1.0).contains(&v)) {
            return false;
        }
        let lost = disorder.is_none();
        self.districts.insert(d, State { disorder: disorder.unwrap_or(1.0), lost, out: lost as i32 as f64, ..State::new(d) });
        if lost {
            self.touch_beside(d);
        }
        true
    }

    pub fn restore_orb(&mut self, orb: Orb, spent: Option<f64>) -> bool {
        if !orb.exists() || spent.is_some_and(|v| !(0.0..PURSE).contains(&v)) {
            return false;
        }
        match spent {
            Some(v) => {
                self.orbs.insert(orb, v);
            }
            None => {
                self.go_dark(orb);
                // That is old news.
                self.news.pop();
            }
        }
        true
    }
}

const _: () = assert!(REACH % LENGTH == 0);
