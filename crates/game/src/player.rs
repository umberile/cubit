//! You: a body, two hands, and the eyes you see it all with.

use crate::body::{Body, Stance, Wish, BREAKS, EYE};
use crate::camera::Camera;
use crate::hands::{Doing, Motion, Wounds};
use crate::solid::Solids;
use cubit_render::Hands;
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
    /// Fell out through the gate.
    Lost,
}

pub struct Player {
    pub body: Body,
    pub solids: Solids,
    pub wounds: Wounds,
    motion: Motion,
    doing: Doing,
    /// Seconds since something broke.
    down: Option<f32>,
    /// Waking up at the gate instead of where you fell.
    lost: bool,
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
            doing: Doing::Idle,
            down: None,
            lost: false,
            shows: 0.0,
            looking: false,
            lying: 0.0,
            strides: 0.0,
            landed: None,
        }
    }

    pub fn move_to(&mut self, camera: &Camera) {
        self.body = Body::standing(camera.position - DVec3::Y * EYE);
    }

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
        let wish = if self.down.is_some_and(|t| t < MOVES) { Wish::default() } else { *wish };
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
        if let Some(t) = &mut self.down {
            *t += dt;
            if self.lost && *t > 0.6 {
                self.lost = false;
                self.body = Body::standing(Camera::at_view(0).position - DVec3::Y * EYE);
            }
            if *t > OPENS {
                self.shows = self.shows.max((LOWERS - *t).min(0.1));
            }
            if *t > LOWERS {
                self.down = None;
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
        self.motion.follow(self.doing, pace, self.body.climbed, dt);
        event
    }

    pub fn eye(&self) -> DVec3 {
        self.body.eye() - DVec3::Y * self.lying as f64
    }

    /// 1 when the eyes are shut.
    pub fn closed(&self) -> f32 {
        let ease = |x: f32| x.clamp(0.0, 1.0).powi(2) * (3.0 - 2.0 * x.clamp(0.0, 1.0));
        self.down.map_or(0.0, |t| ease(t / 0.12) * (1.0 - ease((t - OPENS) / 1.4)))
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
        let mut p = Player::at(&Camera::looking([1.4, 30.0, 14.0], [0.0, 0.0]), Style::Refined, Arc::default());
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
        let mut p = Player::at(&Camera::looking([-1.0, 0.0, 0.0], [0.0, 0.0]), Style::Refined, Arc::default());
        let mut events = Vec::new();
        for _ in 0..6000 {
            events.extend(p.step(&Wish::default(), 1.0 / 90.0));
        }
        assert_eq!(events, [Event::Lost]);
        assert!(p.eye().distance(Camera::at_view(0).position) < 1.0, "woke up at {}", p.eye());
    }
}
