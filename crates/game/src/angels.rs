//! Those who keep the city in order.
//!
//! A **Measurer** comes to see what is wrong with a place. It looks like one of the statues. It sees what
//! moves, what is lit and what does not belong, and it needs a while to be sure. If it is, it calls a
//! **Mender**: rings within rings around a light, and wings. It wants to help you. It cannot turn while it
//! rushes, and it forgets you when it has not seen you for a while.
//!
//! They keep off walls where they can. Where that would hold them up for long they go through: the stone
//! is theirs.

use crate::places::Builder;
use crate::solid::{Capsule, Solids, Surroundings};
use cubit_world::props::*;
use cubit_world::rng::Rng;
use cubit_world::{Piece, Shape, STADION};
use cubit_render::Glow;
use glam::{DVec3, EulerRot, Quat, Vec3};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// How far a Measurer sees, in metres, and how near a Mender has to come.
const SIGHT: f32 = 70.0;
const TOUCH: f32 = 2.0;
/// Whoever is less conspicuous than this is taken for a part of the city.
const UNNOTICED: f32 = 0.12;
/// Seconds without seeing you until a Mender gives up.
const FORGETS: f32 = 6.0;
/// And how long it tries at most.
const TIRES: f32 = 60.0;
/// Seconds between two looks. They are not free.
const BLINK: f32 = 0.2;

const WALKS: f32 = 4.6;
const FOLLOWS: f32 = 7.6;
const RUSHES: f32 = 22.0;
/// Seconds of gathering itself, of rushing, and of resting.
const GATHERS: f32 = 0.9;
const RUSH: f32 = 1.5;
const RESTS: f32 = 2.6;
/// So long before it rushes it has made up its mind where to. From then on it cannot turn.
const AIMS: f32 = 0.25;
/// How near it has to be for that, and how far, or nobody could step aside.
const NEAR: f32 = 32.0;
const FAR_ENOUGH: f32 = 11.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Measurer,
    Mender,
}

/// Who they are after.
#[derive(Clone, Copy, Debug)]
pub struct Prey {
    pub feet: DVec3,
    /// How much you stand out where you are: 1 for somebody who walks through a clean street.
    pub shows: f32,
    /// Your eyes are shut, or you are out of reach in another way.
    pub away: bool,
    /// You carry fire, and nobody forgets that.
    pub fire: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Doing {
    /// To where something was out of place.
    Comes { to: DVec3 },
    /// Looks around there. Seconds left, where to next, and a pause before that.
    Looks { left: f32, to: DVec3, pause: f32 },
    /// Is sure, and holds out the rod until the other one is there.
    Points { left: f32 },
    Follows { rested: f32 },
    Gathers { left: f32, way: Vec3 },
    Rushes { left: f32, way: Vec3 },
    Rests { left: f32 },
    Leaves,
}

/// What one of them did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Deed {
    /// Took your measure. A Mender has to come.
    Found,
    Gathers,
    /// Has you.
    Touched,
}

pub struct Angel {
    pub kind: Kind,
    /// What it hovers over.
    pub at: DVec3,
    velocity: Vec3,
    /// Where it looks, as an angle: 0 is towards +Z.
    yaw: f32,
    doing: Doing,
    age: f32,
    /// How sure a Measurer is of you, from 0 to 1.
    pub sure: f32,
    /// How far the rod is lowered.
    rod: f32,
    /// Seconds since it last saw you, and until it looks again.
    unseen: f32,
    blink: f32,
    /// Seconds something has held it up.
    held: f32,
    around: Surroundings,
    luck: Rng,
    /// How fast the rings turn, and how far they have.
    spin: [f32; 2],
    pub gone: bool,
}

fn level(v: Vec3) -> Vec3 {
    v.with_y(0.0)
}

/// From one angle towards another, the short way round.
fn turned(from: f32, to: f32, t: f32) -> f32 {
    from + ((to - from + PI).rem_euclid(TAU) - PI) * t
}

impl Angel {
    /// Comes from the light, or from the gate if `outside`.
    pub fn measurer(feet: DVec3, outside: bool, luck: u32) -> Angel {
        let way = if outside { 1.0 } else { -1.0 };
        let mut a = Angel::new(Kind::Measurer, feet + DVec3::new(way * 150.0, 0.0, 0.0), luck);
        a.doing = Doing::Comes { to: feet };
        a
    }

    /// Comes down from above.
    pub fn mender(feet: DVec3, outside: bool, luck: u32) -> Angel {
        let way = if outside { 1.0 } else { -1.0 };
        let mut a = Angel::new(Kind::Mender, feet + DVec3::new(way * 110.0, 95.0, 0.0), luck);
        // It knows where to go, and needs no sight of you until it is there.
        (a.doing, a.unseen) = (Doing::Follows { rested: 0.0 }, -12.0);
        a
    }

    fn new(kind: Kind, at: DVec3, luck: u32) -> Angel {
        let mut luck = Rng::at(glam::IVec3::new(luck as i32, kind as i32, 0), 77);
        // Near the middle of the street, where there is room.
        let z = (at.z / STADION).round() * STADION;
        let at = DVec3::new(at.x, at.y, z + (at.z - z).clamp(-25.0, 25.0) + luck.range(-6.0, 6.0) as f64);
        Angel {
            kind,
            at,
            velocity: Vec3::ZERO,
            yaw: 0.0,
            doing: Doing::Leaves,
            age: 0.0,
            sure: 0.0,
            rod: 0.0,
            unseen: 0.0,
            blink: 0.0,
            held: 0.0,
            around: Surroundings::default(),
            luck,
            spin: [1.0, 0.0],
            gone: false,
        }
    }

    /// Standing still at a place, for pictures.
    pub fn posed(kind: Kind, at: DVec3, towards: DVec3) -> Angel {
        let to = (towards - at).as_vec3();
        let mut a = Angel::new(kind, at, 0);
        (a.at, a.yaw, a.rod, a.spin) = (at, to.x.atan2(to.z), if kind == Kind::Measurer { 0.55 } else { 0.0 }, [1.0, 2.3]);
        a
    }

    pub fn leave(&mut self) {
        (self.doing, self.sure) = (Doing::Leaves, 0.0);
    }

    pub fn is_leaving(&self) -> bool {
        self.doing == Doing::Leaves
    }

    /// Where it looks from, or what shines.
    fn head(&self) -> DVec3 {
        self.at + DVec3::Y * if self.kind == Kind::Measurer { 6.6 } else { 2.3 }
    }

    pub fn distance(&self, feet: DVec3) -> f32 {
        self.at.distance(feet) as f32
    }

    /// Whether it sees you at all.
    fn sees(&self, solids: &Solids, prey: &Prey) -> bool {
        let chest = prey.feet + DVec3::Y * 1.35;
        // What is further away than your own surroundings reach is not known, and then it counts as seen.
        !prey.away && solids.is_clear(chest, self.head())
    }

    pub fn step(&mut self, prey: &Prey, solids: &Solids, dt: f32) -> Option<Deed> {
        self.age += dt;
        self.blink -= dt;
        let to = (prey.feet - self.at).as_vec3();
        let far = to.length();
        if self.blink < 0.0 {
            self.blink += BLINK;
            let notices = self.kind == Kind::Measurer || prey.fire || prey.shows > 0.10 || far < 12.0;
            self.unseen = if notices && far < 260.0 && self.sees(solids, prey) { 0.0 } else { self.unseen + BLINK };
        }
        let deed = match self.kind {
            Kind::Measurer => self.measure(prey, to, far, dt),
            Kind::Mender => self.hunt(prey, to, far, dt),
        };
        self.glide(solids, prey, dt);
        let calls = matches!(self.doing, Doing::Points { .. }) || self.sure > 0.15;
        self.rod += (calls as u32 as f32 - self.rod) * (1.0 - (-dt / 0.5).exp());
        let [fast, angle] = &mut self.spin;
        let wanted = match self.doing {
            Doing::Gathers { .. } => 7.0,
            Doing::Rushes { .. } => 5.0,
            Doing::Rests { .. } => 0.35,
            _ => 1.0,
        };
        *fast += (wanted - *fast) * (1.0 - (-dt / 0.35).exp());
        *angle += *fast * dt;
        deed
    }

    fn measure(&mut self, prey: &Prey, to: Vec3, far: f32, dt: f32) -> Option<Deed> {
        let looks = Vec3::new(self.yaw.sin(), 0.0, self.yaw.cos());
        // It hardly sees what is behind it.
        let facing = 0.35 + 0.65 * (level(to).normalize_or_zero().dot(looks) * 0.9 + 0.55).clamp(0.0, 1.0);
        let close = (1.0 - far / SIGHT).max(0.0).powf(1.5);
        let seen = if self.unseen != 0.0 { 0.0 } else { prey.shows * close * facing };
        let searches = !matches!(self.doing, Doing::Leaves | Doing::Points { .. });
        if searches {
            let more = if seen > UNNOTICED { (seen - UNNOTICED) * 0.75 } else { -0.16 };
            self.sure = (self.sure + more * dt).clamp(0.0, 1.0);
            if self.sure >= 1.0 {
                self.doing = Doing::Points { left: 9.0 };
                return Some(Deed::Found);
            }
        }
        let wary = self.sure > 0.12;
        let goal = match &mut self.doing {
            Doing::Comes { to } => {
                let near = (*to - self.at).as_vec3().with_y(0.0).length() < 9.0;
                let goal = *to;
                if near {
                    self.doing = Doing::Looks { left: 34.0, to: goal, pause: 3.0 };
                }
                Some(goal)
            }
            Doing::Looks { left, to, pause } => {
                *left -= dt;
                let arrived = (*to - self.at).as_vec3().with_y(0.0).length() < 2.5;
                if arrived || *pause > 0.0 {
                    *pause -= dt;
                    if *pause <= 0.0 && arrived {
                        // Not quite where you are, but it has a nose for it.
                        let off = DVec3::new(self.luck.range(-22.0, 22.0) as f64, 0.0, self.luck.range(-16.0, 16.0) as f64);
                        (*to, *pause) = (prey.feet.lerp(self.at, 0.45) + off, 2.6);
                    }
                }
                let (goes, over) = (*to, *left <= 0.0);
                let waits = *pause > 0.0 && arrived;
                if over {
                    self.leave();
                }
                (!waits).then_some(goes)
            }
            Doing::Points { left } => {
                *left -= dt;
                if *left <= 0.0 {
                    self.leave();
                }
                None
            }
            _ => Some(self.at - DVec3::X * 50.0),
        };
        if self.is_leaving() && (far > 130.0 || self.age > 150.0) {
            self.gone = true;
        }
        // Once it has a suspicion it stands still and turns to you.
        let pointing = matches!(self.doing, Doing::Points { .. });
        let way = match goal {
            Some(g) if !wary || self.is_leaving() => level((g - self.at).as_vec3()).normalize_or_zero(),
            _ => Vec3::ZERO,
        };
        let pace = if self.is_leaving() { 6.5 } else { WALKS };
        self.steer(way * pace, 0.9, dt);
        let gaze = if wary || pointing { level(to) } else { self.velocity };
        if gaze.length() > 0.3 {
            self.yaw = turned(self.yaw, gaze.x.atan2(gaze.z), 1.0 - (-dt / if wary { 0.45 } else { 0.8 }).exp());
        } else {
            // It looks around.
            self.yaw += 0.55 * (self.age * 0.7).sin() * dt;
        }
        self.keep_height(prey.feet.y, 2.0, dt);
        None
    }

    fn hunt(&mut self, prey: &Prey, to: Vec3, far: f32, dt: f32) -> Option<Deed> {
        let chest = (prey.feet + DVec3::Y * 1.1 - self.head()).as_vec3();
        if !prey.away && chest.length() < TOUCH && self.doing != Doing::Leaves {
            self.leave();
            return Some(Deed::Touched);
        }
        let forgets = self.unseen > if prey.fire { 2.0 * FORGETS } else { FORGETS };
        if prey.away || forgets || self.age > TIRES {
            self.leave();
        }
        let mut deed = None;
        let (mut wanted, mut quick) = (Vec3::ZERO, 0.45);
        match &mut self.doing {
            Doing::Follows { rested } => {
                *rested += dt;
                // Near you it is a little slower than somebody who runs, and the further away the faster.
                let pace = FOLLOWS + (far - 15.0).clamp(0.0, 60.0) * 0.25 - (1.0 - far / FAR_ENOUGH).clamp(0.0, 0.3) * 8.0;
                wanted = to.normalize_or_zero() * pace;
                if (FAR_ENOUGH..NEAR).contains(&far) && *rested > 1.8 && self.unseen == 0.0 {
                    self.doing = Doing::Gathers { left: GATHERS, way: chest };
                    deed = Some(Deed::Gathers);
                }
            }
            Doing::Gathers { left, way } => {
                *left -= dt;
                quick = 0.2;
                if *left > AIMS {
                    *way = chest;
                }
                if *left <= 0.0 {
                    let way = way.normalize_or(Vec3::NEG_Y);
                    self.doing = Doing::Rushes { left: RUSH, way };
                }
            }
            Doing::Rushes { left, way } => {
                *left -= dt;
                (wanted, quick) = (*way * RUSHES, 0.12);
                if *left <= 0.0 {
                    self.doing = Doing::Rests { left: RESTS };
                }
            }
            Doing::Rests { left } => {
                *left -= dt;
                if *left <= 0.0 {
                    self.doing = Doing::Follows { rested: 0.0 };
                }
            }
            _ => {
                wanted = Vec3::new(-3.0, 15.0, 0.0);
                quick = 1.0;
                self.gone |= far > 120.0;
            }
        }
        self.steer(wanted, quick, dt);
        if level(to).length() > 0.5 {
            self.yaw = turned(self.yaw, to.x.atan2(to.z), 1.0 - (-dt / 0.3).exp());
        }
        deed
    }

    fn steer(&mut self, to: Vec3, seconds: f32, dt: f32) {
        self.velocity = self.velocity.lerp(to, 1.0 - (-dt / seconds).exp());
    }

    /// A hand's breadth above whatever you stand on, and never faster than `most`.
    fn keep_height(&mut self, ground: f64, most: f32, dt: f32) {
        let up = (ground + 0.35 - self.at.y) as f32;
        self.velocity.y = (up / 0.8).clamp(-most, most);
        // It has come down already when it is far away.
        if up.abs() > 40.0 {
            self.at.y += up as f64 * (1.0 - (-dt as f64).exp());
        }
    }

    fn glide(&mut self, solids: &Solids, prey: &Prey, dt: f32) {
        let before = self.at;
        self.at += (self.velocity * dt).as_dvec3();
        let (radius, height, over) = if self.kind == Kind::Measurer { (1.5, 7.2, 0.0) } else { (1.3, 3.4, 0.6) };
        // What is far from you is not there to be touched. And nobody is held up by stone for ever.
        if self.distance(prey.feet) > 300.0 || self.held > 1.6 {
            self.held = (self.held - dt * 0.5).max(0.0);
            return;
        }
        for _ in 0..3 {
            let body = Capsule { feet: self.at + DVec3::Y * over, height, radius };
            let Some(c) = solids.touch_other(&mut self.around, &body) else { break };
            self.at += (c.normal * (c.depth + 0.01)).as_dvec3();
            let into = self.velocity.dot(c.normal);
            if into < 0.0 {
                self.velocity -= c.normal * into;
            }
        }
        let meant = self.velocity.length().max(1.0) * dt;
        let got = self.at.distance(before) as f32;
        let stuck = self.velocity.length() < 1.0 && !matches!(self.doing, Doing::Gathers { .. } | Doing::Rests { .. } | Doing::Points { .. } | Doing::Looks { .. });
        self.held = if stuck && self.sure < 0.12 || got < meant * 0.3 && self.velocity.length() > 2.0 { self.held + dt } else { (self.held - dt).max(0.0) };
        if self.held > 1.6 {
            // Through it goes.
            self.held = 4.0;
        }
    }

    /// Everything it is made of, seen from the camera.
    pub fn pieces(&self, from: DVec3, time: f32, out: &mut Vec<Piece>) {
        let at = (self.at - from).as_vec3();
        let lean = {
            let v = level(self.velocity) * 0.012;
            Quat::from_scaled_axis(Vec3::new(v.z, 0.0, -v.x))
        };
        let rot = lean * Quat::from_rotation_y(self.yaw);
        match self.kind {
            Kind::Measurer => {
                let float = Vec3::Y * 0.12 * (time * 0.9).sin();
                let mut b = Builder { at: at + float, rot, out };
                b.put(VEILED, MARBLE, [0.0, 3.75, 0.0], [1.80, 3.75, 1.47], Quat::IDENTITY);
                // A ring of gold behind its head, and a smaller one that turns in it.
                ring(&mut b, Vec3::new(0.0, 6.75, -0.42), 1.25, 0.05, LEAF, Quat::IDENTITY);
                ring(&mut b, Vec3::new(0.0, 6.75, -0.42), 0.98, 0.03, SHINING, Quat::from_rotation_z(time * 0.3) * Quat::from_rotation_y(0.5 * (time * 0.23).sin()));
                // The rod stands beside it, and is lowered at whatever does not fit.
                let hold = Vec3::new(1.35, 3.9, 1.15);
                let tilt = Quat::from_euler(EulerRot::XYZ, self.rod * 1.42, 0.0, 0.0);
                let mut b = Builder { at: at + float + rot * hold, rot: rot * tilt, out };
                b.put(Shape::COLUMN, LEAF, [0.0, 0.4, 0.0], [0.045, 4.2, 0.045], Quat::IDENTITY);
                for i in 0..9 {
                    let wide = if i % 4 == 0 { 0.16 } else { 0.10 };
                    b.put(Shape::BLOCK, LEAF, [0.0, -3.4 + i as f32 * 0.925, 0.0], [wide, 0.018, 0.018], Quat::IDENTITY);
                }
                b.put(BEAD, SHINING, [0.0, 4.66, 0.0], [0.10 + 0.10 * self.sure; 3], Quat::IDENTITY);
            }
            Kind::Mender => {
                let [fast, angle] = self.spin;
                let gathers = ((fast - 1.0) / 6.0).clamp(0.0, 1.0);
                let middle = Vec3::Y * (2.3 + 0.16 * (time * 1.3).sin());
                let mut b = Builder { at: at + middle, rot: Quat::IDENTITY, out };
                b.put(ORB, BLAZING, [0.0; 3], [0.32 + 0.20 * gathers; 3], Quat::IDENTITY);
                let turn = [
                    Quat::from_euler(EulerRot::YXZ, angle * 0.61, 0.35, 0.0),
                    Quat::from_euler(EulerRot::XZY, angle * 0.83 + 1.0, 0.3, 0.0),
                    Quat::from_euler(EulerRot::ZXY, angle * 1.10, angle * 0.47 + FRAC_PI_2, 0.0),
                ];
                for (i, (turn, size)) in turn.into_iter().zip([1.75, 1.35, 0.98]).enumerate() {
                    let size = size * (1.0 - 0.22 * gathers);
                    ring(&mut b, Vec3::ZERO, size, 0.055, if i == 1 { SHINING } else { LEAF }, turn);
                    // And the rims were full of eyes.
                    for k in 0..(10 - 2 * i) {
                        let (sin, cos) = (k as f32 / (10 - 2 * i) as f32 * TAU).sin_cos();
                        let on = turn * (Vec3::new(cos, sin, 0.0) * size * 0.93);
                        // All of them look at you.
                        let gaze = -(at + middle + on).normalize_or(Vec3::NEG_Z);
                        b.put(BEAD, MARBLE, on.into(), [0.085; 3], Quat::IDENTITY);
                        b.put(BEAD, IRON, (on + gaze * 0.052).into(), [0.046; 3], Quat::IDENTITY);
                    }
                }
                // Six wings. Two are up, two are out and two are down.
                let beat = (time * (2.2 + 4.0 * gathers)).sin();
                b.rot = rot;
                for side in [-1.0f32, 1.0] {
                    for (i, up) in [0.35f32, -0.72, -1.95].into_iter().enumerate() {
                        let flap = beat * [0.20, 0.13, 0.08][i] + gathers * 0.25;
                        let long = [2.3, 2.0, 1.6][i];
                        // The shoulder is at the lower left of a wing, and has to stay where it is.
                        let about = if side > 0.0 { Quat::IDENTITY } else { Quat::from_rotation_y(PI) };
                        let swing = Quat::from_euler(EulerRot::YXZ, side * (0.35 + 0.35 * flap), 0.0, side * (up + flap));
                        let half = Vec3::new(long * 0.32, long, 0.13);
                        let shoulder = Vec3::new(side * 0.42, 0.3 - 0.35 * i as f32, -0.55);
                        let middle = shoulder + swing * (about * Vec3::new(half.x * 0.9, half.y * 0.95, 0.0));
                        b.put(WING, FEATHER, middle.into(), half.into(), swing * about);
                    }
                }
            }
        }
    }

    /// The light it brings with it.
    pub fn glow(&self, from: DVec3) -> Glow {
        let at = (self.head() - from).as_vec3();
        match self.kind {
            Kind::Measurer => Glow { at: at + Vec3::Y * 0.3, reach: 26.0, color: Vec3::new(1.0, 0.74, 0.38) * (5.0 + 12.0 * self.sure) },
            Kind::Mender => Glow { at, reach: 85.0, color: Vec3::new(1.0, 0.80, 0.50) * (20.0 + 6.0 * self.spin[0]) },
        }
    }
}

/// A whole ring out of two halves.
fn ring(b: &mut Builder, at: Vec3, size: f32, deep: f32, material: u8, rot: Quat) {
    for over in [Quat::IDENTITY, Quat::from_rotation_z(PI)] {
        let rot = rot * over;
        b.put(Shape::ARCH, material, (at + rot * Vec3::Y * size * 0.5).into(), [size, size * 0.5, deep], rot);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::body::Body;
    use crate::places::FIRST;
    use cubit_world::Style;

    const DT: f32 = 1.0 / 60.0;

    fn street(at: [f64; 3]) -> (Solids, DVec3) {
        let mut s = Solids::new(Style::PLAYED, Default::default());
        let feet = FIRST.place(at);
        assert!(s.has_room(&Body::standing(feet + DVec3::Y * 0.01).capsule()));
        (s, feet)
    }

    fn prey(feet: DVec3, shows: f32) -> Prey {
        Prey { feet, shows, away: false, fire: false }
    }

    /// Lives for so many seconds, and returns everything it did and when.
    fn live(a: &mut Angel, s: &Solids, seconds: f32, mut who: impl FnMut(f32, &Angel) -> Prey) -> Vec<(f32, Deed)> {
        let mut deeds = Vec::new();
        let mut time = 0.0;
        while time < seconds && !a.gone {
            let prey = who(time, a);
            deeds.extend(a.step(&prey, s, DT).map(|d| (time, d)));
            time += DT;
        }
        deeds
    }

    #[test]
    fn a_measurer_finds_whoever_walks_about_and_not_who_stands_still_in_the_dark() {
        let (s, feet) = street([20.3, 0.0, 10.0]);
        let found = |shows: f32| {
            let mut a = Angel::measurer(feet, false, 3);
            let deeds = live(&mut a, &s, 120.0, |_, _| prey(feet, shows));
            (deeds, a.gone)
        };
        let (walks, _) = found(1.2);
        assert!(matches!(walks[..], [(t, Deed::Found)] if (8.0..45.0).contains(&t)), "{walks:?}");
        // Dark, still and without a lamp: it looks around, and leaves again.
        let (still, gone) = found(0.06);
        assert!(still.is_empty() && gone, "{still:?}");
    }

    #[test]
    fn a_mender_catches_whoever_stands_and_misses_whoever_steps_aside() {
        let (s, feet) = street([30.5, 0.0, 0.0]);
        let mut a = Angel::mender(feet, false, 5);
        let deeds = live(&mut a, &s, 60.0, |_, _| prey(feet, 1.0));
        assert!(deeds.last().is_some_and(|d| d.1 == Deed::Touched), "{deeds:?}");
        assert!(deeds.last().unwrap().0 > 6.0, "there has to be time to see it: {deeds:?}");
        // Runs, and two steps to the side whenever it has made up its mind.
        let mut a = Angel::mender(feet, false, 5);
        let (mut at, mut side) = (feet, 1.0);
        let deeds = live(&mut a, &s, 40.0, |_, a| {
            let aside = matches!(a.doing, Doing::Gathers { left, .. } if left < 0.45) || matches!(a.doing, Doing::Rushes { .. });
            at += if aside { DVec3::Z * 8.5 * side } else { DVec3::X * 8.5 } * DT as f64;
            if !aside {
                side = if at.z > feet.z { -1.0 } else { 1.0 };
            }
            prey(at, 1.0)
        });
        assert!(deeds.iter().filter(|d| d.1 == Deed::Gathers).count() >= 1);
        assert!(deeds.iter().all(|d| d.1 != Deed::Touched), "{deeds:?}");
    }

    #[test]
    fn a_mender_gives_up_when_it_has_lost_you_but_not_if_you_carry_fire() {
        let (s, feet) = street([30.5, 0.0, 0.0]);
        for fire in [false, true] {
            let mut a = Angel::mender(feet, false, 9);
            // In the dark and still, and always 50 metres ahead of it.
            live(&mut a, &s, 45.0, |_, a| Prey { feet: DVec3::new(a.at.x + 50.0, feet.y, a.at.z), shows: 0.05, away: false, fire });
            assert_eq!(a.is_leaving() || a.gone, !fire);
        }
    }

    #[test]
    fn nothing_keeps_them_in_a_wall() {
        let (s, feet) = street([20.3, 0.0, 10.0]);
        // Behind the kerb, with a statue in between.
        let hidden = feet + DVec3::new(-60.0, 0.0, 70.0);
        let mut a = Angel::measurer(feet, false, 1);
        a.doing = Doing::Comes { to: hidden };
        let mut near = f32::MAX;
        live(&mut a, &s, 70.0, |_, a| {
            near = near.min(level((a.at - hidden).as_vec3()).length());
            prey(feet, 0.0)
        });
        assert!(near < 10.0, "came no nearer than {near} m");
    }
}
