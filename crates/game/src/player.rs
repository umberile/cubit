//! You: a body, two hands, and the eyes you see it all with.

use crate::body::{Body, Stance, Wish, BREAKS, EYE};
use crate::camera::Camera;
use crate::hands::{Doing, Motion, Wounds};
use crate::solid::{Capsule, Solids};
use crate::travel::{Journey, Turn, MOST};
use cubit_render::Hands;
use cubit_world::stops::{ground, stop_near, Stop};
use cubit_world::{Edits, Style};
use glam::DVec3;
use std::sync::Arc;

/// Seconds after breaking until the eyes open, until you can move, and until the hands come down.
const OPENS: f32 = 1.7;
const MOVES: f32 = 2.6;
const LOWERS: f32 = 5.0;

/// Something that happened, for the log.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    /// Landed this hard, in metres per second.
    Broke(f32),
    /// Fell out through the gate, or into the open centre.
    Lost,
    /// Is somewhere else now, with the eyes still shut.
    Carried,
    /// Wakes up there.
    Arrived(Journey),
}

pub struct Player {
    pub body: Body,
    pub solids: Solids,
    pub wounds: Wounds,
    motion: Motion,
    /// Something is in the right hand.
    pub grips: bool,
    doing: Doing,
    /// Seconds since something broke.
    down: Option<f32>,
    /// Waking up somewhere else instead of where you fell.
    pub lost: bool,
    /// Seconds spent waiting for that place to be there.
    waits: Option<f32>,
    pub journey: Option<Journey>,
    /// The last cage you used. Without one it is the gate you wake up at.
    pub home: Option<Stop>,
    /// Whether everything around is loaded, and the true time since the last step, which `dt` cuts short.
    settled: bool,
    passed: f32,
    /// Seconds left of looking at the hands without being asked to.
    shows: f32,
    /// Holding the hands up, until told otherwise.
    pub looking: bool,
    /// How much shorter you are because you lie on the ground, in metres.
    lying: f32,
    /// Steps taken. Hands, lamp and footsteps all keep time with it.
    pub strides: f32,
    /// How fast the last step ended on the ground, if that is where it ended.
    pub landed: Option<f32>,
}

impl Player {
    /// Puts a body where the camera is.
    pub fn at(camera: &Camera, style: Style, edits: Arc<Edits>) -> Player {
        Player {
            body: Body::standing(camera.position - DVec3::Y * EYE),
            solids: Solids::new(style, edits),
            wounds: Wounds::new(),
            motion: Motion::new(Doing::Idle),
            grips: false,
            doing: Doing::Idle,
            down: None,
            lost: false,
            waits: None,
            journey: None,
            home: stop_near(camera.position - DVec3::Y * EYE),
            settled: true,
            passed: 0.0,
            shows: 0.0,
            looking: false,
            lying: 0.0,
            strides: 0.0,
            landed: None,
        }
    }

    pub fn move_to(&mut self, camera: &Camera) {
        self.body = Body::standing(camera.position - DVec3::Y * EYE);
        // Whatever was happening to the body, it is over.
        (self.journey, self.down, self.waits, self.lost) = (None, None, None, false);
    }

    /// Changes what everything is made of. The ground can be at another height then, and you come along.
    /// Something can stand where you are that was not there before, or nothing at all. Then you get the
    /// nearest place beside it. False if there is none, and you wake up at the last cage.
    pub fn restyle(&mut self, style: Style) -> bool {
        let had_ground = self.solids.room_near(self.body.feet, 3.0).is_some();
        let rise = ground(style, self.body.feet);
        self.body.feet.y += rise - ground(self.solids.style, self.body.feet);
        self.solids = Solids::new(style, self.solids.edits.clone());
        let feet = self.body.feet;
        // Ground that high is nowhere even, and where it is lower you go down with it.
        let jump = if self.body.stance == Stance::Air { 1.5 } else { 0.0 };
        let down = rise.max(1.5) + jump;
        let here = self.solids.room_near(feet, down);
        let free = self.solids.is_free(&self.body.capsule());
        let goes_on = match self.body.stance {
            Stance::Ground => false,
            // There still has to be something to hold on to.
            Stance::Climbing => {
                let body = self.body.capsule();
                free && !self.solids.is_free(&Capsule { radius: body.radius + 0.25, ..body })
            }
            // A jump ends where it would have, and a fall goes on.
            Stance::Air => free && (!had_ground || here.is_some_and(|h| feet.y - h.y < 3.0)),
        };
        if goes_on {
            return true;
        }
        let around = (1..=4).flat_map(|ring| {
            let (near, far) = (ring as f64 * 2.8, ring as f64 * 4.0);
            [(far, 0.0), (-far, 0.0), (0.0, far), (0.0, -far), (near, near), (near, -near), (-near, near), (-near, -near)]
        });
        let room = here.or_else(|| around.into_iter().find_map(|(x, z)| self.solids.room_near(feet + DVec3::new(x, 0.0, z), down)));
        match room {
            Some(to) => self.body = Body::standing(to),
            // As if you had fallen out of the city, but nothing breaks.
            None if self.journey.is_none() => (self.lost, self.down) = (true, Some(0.0)),
            None => {}
        }
        room.is_some() || self.journey.is_some()
    }

    /// Whether there is nothing that keeps you from using a cage.
    pub fn can_leave(&self) -> bool {
        self.down.is_none() && self.journey.is_none()
    }

    /// Falls asleep in a cage.
    pub fn leave(&mut self, from: Stop, to: Stop) {
        self.home = Some(from);
        self.looking = false;
        self.journey = Some(Journey::new(from, to));
    }

    /// Call before every step: eyes stay shut until the place they open on is there.
    pub fn wait(&mut self, settled: bool, passed: f32) {
        (self.settled, self.passed) = (settled, passed);
    }

    /// The place at the last cage, or at the gate.
    pub fn wakes_at(&self) -> DVec3 {
        let gate = || Camera::at_view(0).position - DVec3::Y * EYE;
        self.home.and_then(|h| h.landing(self.solids.style)).unwrap_or_else(gate)
    }

    /// The eyes shut, and open again at the last cage.
    pub fn carry_home(&mut self) {
        (self.lost, self.down, self.journey) = (true, Some(0.0), None);
        self.looking = false;
    }

    /// Ties up a wound with cloth.
    pub fn bind(&mut self) -> bool {
        let any = self.wounds.bind();
        if any {
            self.shows = 3.0;
        }
        any
    }

    /// Everything that is open is closed with gold.
    pub fn mend(&mut self) -> bool {
        let any = self.wounds.mend();
        if any {
            self.shows = 4.5;
        }
        any
    }

    pub fn step(&mut self, wish: &Wish, dt: f32) -> Option<Event> {
        let mut event = None;
        let walked = self.body.walked;
        let helpless = self.down.is_some_and(|t| t < MOVES) || self.journey.is_some() && self.closed() > 0.5;
        let wish = if helpless { Wish::default() } else { *wish };
        self.landed = self.body.step(&mut self.solids, &wish, dt);
        if let Some(speed) = self.landed.filter(|s| *s > BREAKS) {
            event = Some(Event::Broke(speed));
        } else if self.body.is_lost() && !self.lost {
            self.lost = true;
            event = Some(Event::Lost);
        }
        if event.is_some() {
            self.wounds.open();
            self.down = Some(0.0);
            self.looking = false;
        }
        let wakes_at = self.wakes_at();
        if let Some(t) = &mut self.down {
            *t += dt;
            if self.lost && *t > 0.6 {
                self.lost = false;
                self.waits = Some(0.0);
                self.body = Body::standing(wakes_at);
            } else if let Some(waited) = &mut self.waits {
                *waited += self.passed;
                if self.settled || *waited > MOST {
                    self.waits = None;
                } else {
                    *t = t.min(OPENS);
                }
            }
            if *t > OPENS {
                self.shows = self.shows.max((LOWERS - *t).min(0.1));
            }
            if *t > LOWERS {
                self.down = None;
            }
        }
        if let Some(mut j) = self.journey {
            let turn = j.follow(dt, self.passed.max(dt), self.settled);
            self.journey = (turn != Turn::Over).then_some(j);
            match turn {
                Turn::Move => {
                    self.home = Some(j.to);
                    self.body = Body::standing(self.wakes_at());
                    event = Some(Event::Carried);
                }
                Turn::Wake => event = Some(Event::Arrived(j)),
                Turn::Nothing | Turn::Over => {}
            }
        }
        let lies = if self.down.is_some_and(|t| t < OPENS + 0.3) { 1.15 } else { 0.0 };
        self.lying += (lies - self.lying) * (1.0 - (-dt / if lies > 0.0 { 0.05 } else { 0.45 }).exp());

        self.shows = (self.shows - dt).max(0.0);
        self.wounds.follow(if self.closed() > 0.9 { 0.0 } else { dt });
        let pace = self.body.velocity.with_y(0.0).length();
        self.doing = match self.body.stance {
            Stance::Climbing => Doing::Climbing,
            _ if self.looking || self.shows > 0.0 => Doing::Looking,
            Stance::Air if self.body.velocity.y < -5.0 => Doing::Falling,
            _ if pace > 5.0 => Doing::Running,
            _ => Doing::Idle,
        };
        let pace = if self.body.stance == Stance::Ground { pace } else { 0.0 };
        // A step is longer at a run.
        self.strides += (self.body.walked - walked).max(0.0) / (0.45 + 0.24 * pace);
        self.motion.follow(self.doing, self.grips, pace, self.body.climbed, dt);
        event
    }

    pub fn eye(&self) -> DVec3 {
        self.body.eye() - DVec3::Y * self.lying as f64
    }

    /// 1 when the eyes are shut.
    pub fn closed(&self) -> f32 {
        let ease = |x: f32| x.clamp(0.0, 1.0).powi(2) * (3.0 - 2.0 * x.clamp(0.0, 1.0));
        let down = self.down.map_or(0.0, |t| ease(t / 0.12) * (1.0 - ease((t - OPENS) / 1.4)));
        down.max(self.journey.map_or(0.0, |j| j.closed()))
    }

    pub fn hands(&self, time: f32) -> Hands {
        self.wounds.on(self.motion.poses(self.strides, time, self.doing))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_fall_breaks_you_once_and_you_get_up_again() {
        let mut p = Player::at(&Camera::looking([1.4, 30.0, 14.0], [0.0, 0.0]), Style::PLAYED, Arc::default());
        let mut events = Vec::new();
        let mut shut = 0.0f32;
        for _ in 0..900 {
            events.extend(p.step(&Wish::default(), 1.0 / 90.0));
            shut = shut.max(p.closed());
        }
        assert!(matches!(events[..], [Event::Broke(_)]), "{events:?}");
        assert_eq!(p.wounds.black(), 2);
        assert!(shut > 0.99 && p.closed() == 0.0);
        assert!((p.eye().y - EYE).abs() < 0.5, "stands at {}", p.eye().y);
    }

    #[test]
    fn falling_out_of_the_gate_ends_back_inside() {
        let mut p = Player::at(&Camera::looking([-1.0, 0.0, 0.0], [0.0, 0.0]), Style::PLAYED, Arc::default());
        let mut events = Vec::new();
        for _ in 0..6000 {
            events.extend(p.step(&Wish::default(), 1.0 / 90.0));
        }
        assert_eq!(events, [Event::Lost]);
        assert!(p.eye().distance(Camera::at_view(0).position) < 1.0, "woke up at {}", p.eye());
    }

    const DT: f32 = 1.0 / 60.0;

    /// Lives on until nothing happens any more, in a city that is there `loads` seconds after every leap.
    fn live(p: &mut Player, wish: Wish, loads: f32) -> Vec<Event> {
        let (mut events, mut since, mut calm, mut last) = (Vec::new(), 99.0, 0.0, p.body.feet);
        while calm < 3.0 {
            p.wait(since > loads, DT);
            let event = p.step(&wish, DT);
            since = if p.body.feet.distance(last) > 5.0 { 0.0 } else { since + DT };
            calm = if event.is_some() || p.journey.is_some() || p.down.is_some() || p.body.stance == Stance::Air { 0.0 } else { calm + DT };
            last = p.body.feet;
            events.extend(event);
        }
        events
    }

    #[test]
    fn a_journey_ends_at_its_cage_with_open_eyes() {
        let from = Stop { side: 0, level: 0, hall: 0, g: 1 };
        for (to, loads) in [
            (Stop { side: 2, level: 40, hall: 12, g: 2000 }, 1.0),
            (Stop { side: 3, level: -4, hall: -7, g: 464 }, 12.0),
            (Stop { side: 0, level: 155, hall: 46, g: 428 }, 1e9),
        ] {
            let mut p = Player::at(&Camera::at_view(0), Style::PLAYED, Arc::default());
            p.leave(from, to);
            let events = live(&mut p, Wish::default(), loads);
            let [Event::Carried, Event::Arrived(j)] = events[..] else { panic!("{events:?}") };
            assert_eq!((j.to, p.home, stop_near(p.body.feet)), (to, Some(to), Some(to)));
            assert_eq!((p.closed(), p.wounds.black(), p.solids.leaks), (0.0, 1, 0));
            assert!(p.body.feet.distance(to.landing(Style::PLAYED).unwrap()) < 0.3, "ended at {}", p.body.feet);
            assert!(j.loaded.is_some() == (loads < 30.0));
        }
    }

    #[test]
    fn another_style_buries_nobody_at_a_cage() {
        let to = Stop { side: 1, level: -2, hall: 3, g: 128 };
        for (old, new) in [(Style::PLAYED, Style::Lattice), (Style::Lattice, Style::PLAYED), (Style::Engraving, Style::Ossuary)] {
            let mut p = Player::at(&Camera::at_view(0), old, Arc::default());
            p.leave(Stop { side: 0, level: 0, hall: 0, g: 1 }, to);
            // Once in the middle of the sleep, and once more after it.
            let mut events = Vec::new();
            while !p.journey.is_some_and(|j| j.is_asleep()) {
                events.extend(p.step(&Wish::default(), DT));
            }
            for style in [new, old] {
                p.restyle(style);
                events.extend(live(&mut p, Wish::default(), 1.0));
                assert!(p.body.feet.distance(to.landing(style).unwrap()) < 0.3, "{old:?} {new:?}: at {}", p.body.feet);
            }
            assert!(matches!(events[..], [Event::Carried, Event::Arrived(_)]), "{events:?}");
        }
    }

    #[test]
    fn whoever_falls_into_the_centre_wakes_at_the_last_cage() {
        let hall = cubit_world::city::Address { side: 1, hall: 0, storey: 5 };
        let mut p = Player::at(&Camera::within(hall, [5879.5, EYE, 5.0], [0.0; 2]), Style::PLAYED, Arc::default());
        let last = Stop { side: 1, level: 5, hall: 2, g: 1448 };
        p.home = Some(last);
        let walk = Wish { walk: glam::Vec3::NEG_X, run: true, ..Wish::default() };
        let mut shut = 0.0;
        for _ in 0..200 * 60 {
            // The place takes five seconds to appear.
            p.wait(shut > 5.0, DT);
            if p.step(&walk, DT) == Some(Event::Lost) {
                shut = DT;
            } else if shut > 0.0 && p.closed() > 0.99 {
                shut += DT;
            } else if shut > 0.0 && p.closed() == 0.0 {
                break;
            }
        }
        assert!(shut > 5.0, "the eyes opened after {shut} s");
        assert!(p.body.feet.distance(last.landing(Style::PLAYED).unwrap()) < 60.0, "woke up at {}", p.body.feet);
        assert_eq!(p.solids.leaks, 0);
    }
}
