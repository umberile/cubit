//! The player's body: it walks, runs, jumps, falls, and climbs whatever it can press itself against.

use crate::solid::{Capsule, Solids};
use cubit_world::city::{self, Part};
use cubit_world::measure::cell_at;
use glam::{DVec3, Vec3};

/// Eye height of an ordinary person, which is what you are.
pub const EYE: f64 = 1.68;
/// A little taller than you are, so that the eyes never come close to a ceiling.
const HEIGHT: f32 = 1.95;
const RADIUS: f32 = 0.3;
const WALK: f32 = 3.2;
const RUN: f32 = 8.5;
const CLIMB: f32 = 2.0;
const JUMP: f32 = 4.9;
const GRAVITY: f32 = 13.0;
/// Air stops you from falling any faster than this.
const TERMINAL: f32 = 55.0;
/// The tallest thing that can be stepped onto without climbing.
const STEP: f32 = 0.5;
/// Steeper ground than this (the cosine of 50 degrees) cannot be stood on.
pub const FLAT: f32 = 0.64;
/// Landing faster than this breaks you. It is a fall of about seven metres.
pub const BREAKS: f32 = 13.5;
/// The body never moves further than this at once, so it cannot pass through anything.
const STRIDE: f32 = 0.12;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stance {
    Ground,
    Air,
    Climbing,
}

/// What the player wants to do.
#[derive(Clone, Copy, Debug, Default)]
pub struct Wish {
    /// Direction to walk in, level, no longer than 1.
    pub walk: Vec3,
    pub run: bool,
    /// Pressed just now.
    pub jump: bool,
    /// Held down.
    pub climb: bool,
    /// How much of a run is missing, because of what you carry or how you are. From 0 to 1.
    pub slow: f32,
}

pub struct Body {
    pub feet: DVec3,
    pub velocity: Vec3,
    pub stance: Stance,
    /// Direction out of the wall being climbed.
    pub wall: Vec3,
    /// Metres walked and climbed.
    pub walked: f32,
    pub climbed: f32,
    /// Seconds left to get over the top of a wall or around an overhang, where there is no hold for a moment.
    edge: f32,
    /// The eye lags behind steps and landings. Metres, usually zero.
    dip: f32,
    /// Seconds since the ground was last underfoot.
    airborne: f32,
}

impl Body {
    pub fn standing(feet: DVec3) -> Body {
        Body {
            feet,
            velocity: Vec3::ZERO,
            stance: Stance::Air,
            wall: Vec3::ZERO,
            walked: 0.0,
            climbed: 0.0,
            edge: 0.0,
            dip: 0.0,
            airborne: 0.0,
        }
    }

    pub fn eye(&self) -> DVec3 {
        self.feet + DVec3::Y * (EYE + self.dip as f64)
    }

    pub fn capsule(&self) -> Capsule {
        Capsule { feet: self.feet, height: HEIGHT, radius: RADIUS }
    }

    /// Moves for `dt` seconds. If it landed, returns how fast.
    pub fn step(&mut self, solids: &mut Solids, wish: &Wish, dt: f32) -> Option<f32> {
        if dt <= 0.0 {
            return None;
        }
        let grounded = self.stance == Stance::Ground;
        let pace = if wish.run { RUN * (1.0 - wish.slow) } else { WALK };
        let target = wish.walk * pace;
        // On the ground you go where you want almost at once; in the air you can only lean.
        let grip = 1.0 - (-dt / if grounded { 0.07 } else { 0.9 }).exp();
        let level = Vec3::new(self.velocity.x, 0.0, self.velocity.z);
        let level = if grounded || wish.walk != Vec3::ZERO { level.lerp(target, grip) } else { level };
        self.velocity = level + Vec3::Y * self.velocity.y;

        self.airborne += dt;
        if wish.jump && self.airborne < 0.12 {
            self.velocity.y = JUMP;
            self.stance = Stance::Air;
            self.airborne = 1.0;
        }

        // You cannot catch hold of anything while shooting up, or falling too fast.
        let catches = self.velocity.y < JUMP * 0.6 && self.velocity.y > -BREAKS;
        let holds = wish.climb && (self.stance == Stance::Climbing || catches);
        let climbs = holds && self.stance == Stance::Climbing;
        self.edge -= dt;
        if climbs && self.is_under(solids) {
            // Hanging from an overhang: out from the wall, hand over hand, until it ends.
            self.velocity = self.wall * CLIMB * 0.7 + Vec3::Y * 0.3;
            self.edge = 0.8;
        } else if let Some(out) = if holds { self.wall_ahead(solids, wish.walk) } else { None } {
            self.stance = Stance::Climbing;
            self.wall = out;
            self.edge = self.edge.max(0.25);
            let up = CLIMB * if wish.run { 1.7 } else { 1.0 };
            self.velocity = Vec3::Y * up - out * 0.8 + wish.walk * 0.8;
        } else if climbs && self.edge > 0.0 {
            self.velocity = Vec3::Y * CLIMB + wish.walk;
        } else {
            if self.stance == Stance::Climbing {
                // Over the top, or let go.
                self.stance = Stance::Air;
                self.velocity = wish.walk * WALK + Vec3::Y * self.velocity.y.min(1.2);
            }
            self.velocity.y = (self.velocity.y - GRAVITY * dt).max(-TERMINAL);
        }

        let falling = self.velocity.y;
        let start = self.feet;
        let was = self.stance;
        let mut left = self.velocity * dt;
        let steps = (left.length() / STRIDE).ceil().max(1.0) as u32;
        left /= steps as f32;
        let mut stands = false;
        for _ in 0..steps {
            stands |= self.nudge(solids, &mut left, was == Stance::Ground);
        }
        // Walking down a slope or a stair keeps to the ground instead of hopping off it.
        if !stands && was == Stance::Ground {
            stands = self.settle(solids, STEP);
        }

        if stands && was == Stance::Ground && wish.walk != Vec3::ZERO {
            // Squarely against a wall or in a corner: stand still, rather than shuffle from side to side.
            let gained = (self.feet - start).as_vec3().dot(wish.walk.normalize());
            if gained < 0.05 * level.length() * dt && level.dot(wish.walk) > 0.0 {
                let shuffled = std::mem::replace(&mut self.feet, start);
                if solids.touch(&self.capsule()).is_some_and(|c| c.depth > 0.01) {
                    self.feet = shuffled;
                }
            }
        }

        let moved = (self.feet - start).as_vec3();
        let along = Vec3::new(moved.x, 0.0, moved.z).length();
        if was == Stance::Climbing {
            self.climbed += moved.length();
        } else if stands {
            self.walked += along;
        } else {
            // What stopped the body also stops its speed.
            self.velocity = moved / dt;
            self.velocity.y = if was == Stance::Air && moved.y.abs() > 0.5 * (falling * dt).abs() { falling } else { self.velocity.y };
        }
        // Steps are taken with the legs, not the eyes.
        if was == Stance::Ground && stands {
            self.dip -= (moved.y).clamp(-STEP, STEP);
        }
        let mut landed = None;
        if stands && was != Stance::Climbing {
            if was == Stance::Air {
                landed = Some(-falling);
                self.dip -= (-falling * 0.03).clamp(0.0, 0.45);
            }
            self.stance = Stance::Ground;
            self.velocity.y = 0.0;
            self.airborne = 0.0;
        } else if was == Stance::Ground {
            self.stance = Stance::Air;
        }
        self.dip *= (-dt / 0.09).exp();
        landed
    }

    /// Whether something right overhead is in the way of climbing on.
    fn is_under(&self, solids: &mut Solids) -> bool {
        let mut reach = self.capsule();
        reach.feet.y += 0.1;
        solids.touch_where(&reach, |n| n.y < -0.5).is_some()
    }

    /// The wall within arm's reach that the body faces or leans on.
    fn wall_ahead(&self, solids: &mut Solids, walk: Vec3) -> Option<Vec3> {
        let toward = if walk != Vec3::ZERO {
            walk.normalize()
        } else if self.stance == Stance::Climbing {
            -self.wall
        } else {
            return None;
        };
        // From the shins to above the head, as far as hands reach, leaning forward a little.
        let mut reach = self.capsule();
        reach.feet += DVec3::Y * 0.15 + toward.as_dvec3() * 0.14;
        reach.height += 0.2;
        let out = |n: Vec3| Vec3::new(n.x, 0.0, n.z).normalize_or_zero();
        let c = solids.touch_where(&reach, |n| n.y.abs() < FLAT && out(n).dot(toward) < -0.3)?;
        Some(out(c.normal))
    }

    /// One short move, pushed back out of whatever it ran into. Returns whether it stands on something.
    fn nudge(&mut self, solids: &mut Solids, way: &mut Vec3, may_step: bool) -> bool {
        let before = self.feet;
        self.feet += way.as_dvec3();
        let (stands, blocked, fits) = self.push_out(solids, way);
        if !fits {
            // A wedge, where each side pushes into the other. Stay out of it.
            let squeezed = self.feet;
            self.feet = before;
            if solids.touch(&self.capsule()).is_some_and(|c| c.depth > 0.01) {
                self.feet = squeezed;
            }
        }
        let level = Vec3::new(way.x, 0.0, way.z);
        if blocked && may_step && level != Vec3::ZERO {
            // Try the same move from one step higher.
            let short = self.feet;
            self.feet = before + DVec3::Y * STEP as f64;
            if solids.touch(&self.capsule()).is_none() {
                // Far enough that the edge is underfoot, however slowly you walk.
                self.feet += level.as_dvec3().normalize() * level.length().max(0.1) as f64;
                let clear = solids.touch(&self.capsule()).is_none();
                if clear && self.settle(solids, STEP + 0.02) {
                    return true;
                }
            }
            self.feet = short;
        }
        if blocked {
            // Slide along it from now on.
            let moved = (self.feet - before).as_vec3();
            way.x = moved.x;
            way.z = moved.z;
        }
        stands
    }

    /// Moves out of everything. Returns whether something below holds the body, whether something
    /// steep is in its way, and whether there was room.
    fn push_out(&mut self, solids: &mut Solids, way: &mut Vec3) -> (bool, bool, bool) {
        let (mut stands, mut blocked) = (false, false);
        for _ in 0..8 {
            let Some(c) = solids.touch(&self.capsule()) else { return (stands, blocked, true) };
            if c.normal.y > FLAT {
                stands = true;
                // Straight up, so that standing on a slope does not slide down it.
                self.feet.y += (c.depth / c.normal.y) as f64 + 1e-4;
                way.y = way.y.max(0.0);
            } else {
                blocked = true;
                self.feet += (c.normal * (c.depth + 1e-4)).as_dvec3();
                if c.normal.y < -0.3 {
                    way.y = way.y.min(0.0);
                }
            }
        }
        (stands, blocked, solids.touch(&self.capsule()).is_none_or(|c| c.depth < 0.002))
    }

    /// Lowers the body by up to `most` until it stands on something. If it does not, nothing moves.
    fn settle(&mut self, solids: &mut Solids, most: f32) -> bool {
        let before = self.feet;
        let mut down = 0.0;
        while down < most {
            self.feet.y -= 0.05;
            down += 0.05;
            if let Some(c) = solids.touch(&self.capsule()) {
                if c.normal.y > FLAT {
                    self.feet.y += (c.depth / c.normal.y) as f64 + 1e-4;
                    return true;
                }
                break;
            }
        }
        self.feet = before;
        false
    }

    /// Outside or in the open centre, and far below the street, where nothing will ever be under your
    /// feet again.
    pub fn is_lost(&self) -> bool {
        let bottomless = |s: city::Spot| matches!(s.part, Part::Outside | Part::Heart);
        city::shade(self.feet).height < -1500.0 && city::spot(cell_at(self.feet)).is_some_and(bottomless)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camera::Camera;
    use cubit_world::{city::Address, Kind, PartId, Style, STADION};
    use std::sync::Arc;

    const DT: f32 = 1.0 / 60.0;

    fn at(inward: f64, height: f64, across: f64) -> Body {
        Body::standing(Camera::looking([inward, height, across], [0.0, 0.0]).position)
    }

    fn walk(walk: Vec3) -> Wish {
        Wish { walk, ..Wish::default() }
    }

    #[test]
    fn stands_on_the_street_and_walks_along_it_in_every_style() {
        for style in Style::ALL {
            let mut solids = Solids::new(style, Arc::default());
            let mut b = at(1.4, 2.0, 14.0);
            for _ in 0..90 {
                b.step(&mut solids, &Wish::default(), DT);
            }
            assert_eq!(b.stance, Stance::Ground, "{style:?}");
            assert!(b.feet.y.abs() < 0.3, "{style:?} stands at {}", b.feet.y);
            let start = b.feet;
            for _ in 0..600 {
                b.step(&mut solids, &walk(Vec3::NEG_X), DT);
            }
            let went = start.x - b.feet.x;
            assert!(went > 25.0 && went < 34.0, "{style:?} went {went} m in 10 s");
            assert!(b.feet.y.abs() < 0.8, "{style:?} walked to {}", b.feet.y);
        }
    }

    #[test]
    fn a_balustrade_stops_walking_but_not_climbing_and_the_fall_ends() {
        let mut solids = Solids::new(Style::PLAYED, Arc::default());
        // Between two of the statues.
        let mut b = at(2.5, 0.5, 30.0);
        for _ in 0..900 {
            b.step(&mut solids, &walk(Vec3::Z), DT);
        }
        assert!(b.feet.y.abs() < 1.0 && b.feet.z < 60.0, "walked to {}", b.feet);
        let over = Wish { walk: Vec3::Z, climb: true, ..Wish::default() };
        let mut worst = 0.0f32;
        for _ in 0..3600 {
            let wish = if b.feet.z < 56.0 { over } else { Wish::default() };
            worst = worst.max(b.step(&mut solids, &wish, DT).unwrap_or(0.0));
        }
        assert!(worst > BREAKS, "fell at {worst} m/s to {}", b.feet);
        assert_eq!(b.stance, Stance::Ground);
        // The floor itself lies two metres into its cell, under the rubble.
        let floor = city::DEPTH as f64 * STADION - 2.0;
        assert!(b.feet.y > floor - 0.1, "landed at {}, and the floor is at {floor}", b.feet.y);
        assert_eq!(solids.leaks, 0);
    }

    #[test]
    fn climbs_out_of_the_underlayer() {
        let mut solids = Solids::new(Style::PLAYED, Arc::default());
        // At a pier between two arches.
        let mut b = at(4.0, -1290.0, 240.0);
        for _ in 0..60 {
            b.step(&mut solids, &Wish::default(), DT);
        }
        let low = b.feet.y;
        let up = Wish { walk: Vec3::Z, climb: true, run: true, ..Wish::default() };
        let mut most = low;
        for _ in 0..3600 {
            b.step(&mut solids, &up, DT);
            most = most.max(b.feet.y);
        }
        // Every storey ends in a cornice, so this takes getting around overhangs.
        assert_eq!(solids.leaks, 0, "got behind the walls at {}", b.feet);
        assert!(most > low + 150.0, "from {low} to {most}");
    }

    /// Runs, jumps and climbs about at random, at uneven frame rates, and must never end up under the
    /// city or stuck in the middle of something.
    #[test]
    fn never_falls_through_the_city() {
        let mut n = 99u32;
        let mut random = move || {
            n = n.wrapping_mul(1664525).wrapping_add(1013904223);
            (n >> 8) as f32 / (1 << 24) as f32
        };
        let floor = city::DEPTH as f64 * STADION;
        for (style, seed) in [(Style::PLAYED, 0), (Style::PLAYED, 1), (Style::Basilica, 2), (Style::Ossuary, 3)] {
            let mut solids = Solids::new(style, Arc::default());
            let mut b = at(2.0 + seed as f64 * 2.3, 0.5, 0.0);
            let mut wish = Wish::default();
            for i in 0..4000 {
                if i % 50 == 0 {
                    let a = random() * std::f32::consts::TAU;
                    wish.walk = Vec3::new(a.cos(), 0.0, a.sin());
                    wish.run = random() > 0.4;
                    wish.climb = random() > 0.5;
                }
                wish.jump = random() > 0.97;
                b.step(&mut solids, &wish, 0.004 + 0.05 * random() * random());
                let cell = cubit_world::measure::cell_at(b.feet + DVec3::Y);
                if !city::is_outside(cell) {
                    assert!(b.feet.y > floor - 2.0, "{style:?} {seed}: step {i} at {} is below everything", b.feet);
                }
            }
            if style == Style::PLAYED {
                assert_eq!(solids.leaks, 0, "{seed}: got behind the walls");
            }
            let depth = solids.touch(&b.capsule()).map_or(0.0, |c| c.depth);
            assert!(depth < 0.1, "{style:?} {seed}: stuck {depth} m deep");
        }
    }

    /// Runs one way for a while. Where it ended, and how deep below the start it got.
    fn run(hall: Address, place: [f64; 3], way: Vec3, seconds: u32) -> (DVec3, f64) {
        let mut solids = Solids::new(Style::PLAYED, Arc::default());
        let start = hall.place(place);
        let (mut b, mut low) = (Body::standing(start), 0.0f64);
        for _ in 0..seconds * 60 {
            b.step(&mut solids, &Wish { walk: way, run: true, ..Wish::default() }, DT);
            low = low.min(b.feet.y - start.y);
        }
        assert_eq!(solids.leaks, 0, "{hall:?} {place:?}: got behind the walls");
        (b.feet - start, low)
    }

    #[test]
    fn the_rest_of_the_city_can_be_walked() {
        let hall = |side, hall, storey| Address { side, hall, storey };
        for h in [hall(0, 0, 0), hall(1, 3, 40), hall(3, -20, 155)] {
            // Crossings lie 8 cells into every 12. Where a drawbridge is up, there is stone on the other side.
            let bridge = PartId { cell: cell_at(h.place([212.5, -1.0, STADION])), part: Kind::Drawbridge.part(0) };
            let side = if bridge.exists() { -1.0 } else { 1.0 };
            let (moved, low) = run(h, [212.5, 0.1, 0.0], Vec3::Z * side, 90);
            assert!(moved.z.abs() > 450.0 && low > -2.0, "{h:?}: from the street into a side street: {moved} {low}");
            let (moved, low) = run(h, [212.5, 0.1, 60.5 * STADION - 300.0], Vec3::Z, 90);
            assert!(moved.z > 450.0 && low > -2.0, "{h:?}: into the next hall: {moved} {low}");
        }
        let (moved, low) = run(hall(1, 5, 40), [549.0, 0.1, 20.0], Vec3::NEG_X, 120);
        assert!(moved.x < -600.0 && low > -2.0, "across a chasm: {moved} {low}");
        let (moved, low) = run(hall(1, 5, 40), [455.5, 0.1, 400.0], Vec3::NEG_X, 120);
        assert!(moved.x < -600.0 && low > -2.0, "through a court: {moved} {low}");
        let (_, low) = run(hall(0, 0, 0), [1004.5, -1290.0, 0.0], Vec3::ZERO, 60);
        assert!(low < -900.0, "a pit is not open: {low}");
    }

    #[test]
    fn the_centre_has_an_edge_and_no_bottom() {
        let hall = Address { side: 2, hall: 0, storey: 3 };
        let mut solids = Solids::new(Style::PLAYED, Arc::default());
        let mut b = Body::standing(hall.place([5879.0, 0.1, 10.0]));
        for _ in 0..90 * 60 {
            if b.is_lost() {
                return;
            }
            b.step(&mut solids, &Wish { walk: Vec3::NEG_X, run: true, ..Wish::default() }, DT);
        }
        panic!("still somewhere at {}", b.feet);
    }

    /// Walks up to the walls all over the depths and the street, where cracks would let bodies out.
    #[test]
    fn walls_have_no_cracks_at_their_feet() {
        let mut solids = Solids::new(Style::PLAYED, Arc::default());
        for g in 1..14 {
            for (height, start) in [(-1290.0, 0.0), (0.5, 250.0)] {
                if g == 8 && height > 0.0 {
                    // A street leads away from here.
                    continue;
                }
                for (way, part) in [(Vec3::Z, 0.15), (Vec3::NEG_Z, 0.5), (Vec3::Z, 0.8)] {
                    let mut b = at(g as f64 + part, height, start * way.z as f64);
                    let mut stuck = 0;
                    for i in 0.. {
                        if stuck == 60 {
                            break;
                        }
                        assert!(i < 3000, "{g} {part} {height}: never comes to rest at {}", b.feet);
                        let before = b.feet;
                        b.step(&mut solids, &Wish { walk: way, run: true, ..Wish::default() }, DT);
                        stuck = if b.feet.distance(before) < 0.01 { stuck + 1 } else { 0 };
                        assert_eq!(solids.leaks, 0, "{g} {part} {height}: out at {}", b.feet);
                    }
                }
            }
        }
    }

    #[test]
    fn every_cage_can_be_reached_and_left() {
        use cubit_world::{rng::Rng, stops::*};
        let mut solids = Solids::new(Style::PLAYED, Default::default());
        let mut luck = Rng::at(glam::IVec3::ZERO, 30);
        let gate = Stop { side: 2, level: 0, hall: -33, g: 1 };
        for stop in [gate, Stop { level: -1, hall: 46, g: 128, ..gate }].into_iter().chain((0..30).map(|_| Stop::any(&mut luck))) {
            let (foot, land) = (stop_foot(stop).unwrap(), stop.landing(Style::PLAYED).unwrap());
            let mut b = Body::standing(land);
            let mut go = |b: &mut Body, way: Vec3, seconds: u32| {
                for _ in 0..seconds * 60 {
                    assert!(b.step(&mut solids, &walk(way), DT).is_none_or(|hard| hard < 4.0), "{stop:?}: fell to {}", b.feet);
                }
                assert_eq!(solids.leaks, 0, "{stop:?}: out at {}", b.feet);
            };
            go(&mut b, Vec3::ZERO, 1);
            assert!(b.stance == Stance::Ground && (b.feet.y - foot.y).abs() < 0.1, "{stop:?}: stands at {}", b.feet);
            // In through the door, and out again.
            go(&mut b, Vec3::NEG_Z, 3);
            let inside = b.feet - foot;
            assert!(inside.with_y(0.0).length() < 1.4 && inside.y > 0.2, "{stop:?}: {inside} is not in the cage");
            go(&mut b, Vec3::Z, 9);
            assert!(b.feet.z - foot.z > 22.0, "{stop:?}: only got to {}", b.feet - foot);
            // And back up the steps, where there are any.
            go(&mut b, Vec3::NEG_Z, 8);
            assert!(stop_near(b.feet) == Some(stop) && (b.feet.y - foot.y).abs() < 0.5, "{stop:?}: came back to {}", b.feet - foot);
            for way in [Vec3::X, Vec3::NEG_X] {
                let mut b = Body::standing(land);
                go(&mut b, way, 8);
                assert!((b.feet.x - land.x).abs() > 20.0, "{stop:?}: only got to {}", b.feet - land);
            }
        }
    }

    #[test]
    fn cages_stand_on_the_ground_in_every_style() {
        use cubit_world::stops::*;
        let gate = Stop { side: 2, level: 0, hall: -33, g: 1 };
        for style in Style::ALL {
            let mut solids = Solids::new(style, Default::default());
            for stop in [gate, Stop { level: 7, hall: 4, g: 200, ..gate }, Stop { level: -3, hall: 46, g: 128, ..gate }] {
                let mut b = Body::standing(stop.landing(style).unwrap());
                for _ in 0..60 {
                    b.step(&mut solids, &Wish::default(), DT);
                }
                let fell = stop.landing(style).unwrap().y - b.feet.y;
                assert!(b.stance == Stance::Ground && (-0.2..0.25).contains(&fell), "{style:?} {stop:?}: fell {fell} m");
                for _ in 0..180 {
                    b.step(&mut solids, &walk(Vec3::NEG_Z), DT);
                }
                let inside = b.feet - stop_foot(stop).unwrap();
                assert!(inside.with_y(0.0).length() < 1.4, "{style:?} {stop:?}: {inside} is not in the cage");
            }
        }
    }

    #[test]
    #[ignore = "a measurement, not a check"]
    fn cost() {
        let now = std::time::Instant::now();
        let mut solids = Solids::new(Style::PLAYED, Arc::default());
        println!("shapes {:?}", now.elapsed());
        let mut b = at(1.4, 0.5, 14.0);
        let now = std::time::Instant::now();
        b.step(&mut solids, &Wish::default(), DT);
        println!("first step {:?}, {:?} pieces", now.elapsed(), solids.counts());
        let (mut worst, mut sum) = (0.0f64, 0.0);
        for _ in 0..3600 {
            let now = std::time::Instant::now();
            b.step(&mut solids, &Wish { walk: Vec3::NEG_X, run: true, ..Wish::default() }, DT);
            let t = now.elapsed().as_secs_f64() * 1e3;
            (worst, sum) = (worst.max(t), sum + t);
        }
        println!("running: {:.3} ms on average, {worst:.2} ms at worst, {:?} pieces", sum / 3600.0, solids.counts());
    }
}
