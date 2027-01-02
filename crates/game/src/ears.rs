//! Listens to what the body does, and has it heard.

use crate::body::Stance;
use crate::log;
use crate::player::{Event, Player};
use cubit_sound::{Cue, Scene, Speaker};
use cubit_world::power::{Near, LENGTH};
use cubit_world::{city::shade, STADION};
use glam::DVec3;

/// Metres between two hand holds.
const REACH: f32 = 0.55;

/// What has already been heard of a body.
#[derive(Default)]
struct Heard {
    steps: f32,
    holds: f32,
    shut: bool,
    /// 0 rested, 1 out of breath.
    effort: f32,
}

#[derive(Default)]
pub struct Ears {
    speaker: Option<Speaker>,
    heard: Heard,
    scene: Scene,
    /// As the player set it.
    pub volume: f32,
    pub muted: bool,
    /// Another window is in front.
    pub away: bool,
}

/// How far the power has gone, at this height. The same as `powerAt` in the shaders, upside down.
fn depth(height: f64) -> f32 {
    let t = ((4.0 - height) / 114.0).clamp(0.0, 1.0) as f32;
    t * t * (3.0 - 2.0 * t)
}

impl Heard {
    /// What is new since the last time.
    fn follow(&mut self, player: &Player, event: Option<Event>, dt: f32) -> Vec<Cue> {
        let mut cues = Vec::new();
        let body = &player.body;
        let pace = body.velocity.with_y(0.0).length();
        if player.strides.floor() > self.steps && body.stance == Stance::Ground {
            cues.push(Cue::Step(pace));
        }
        self.steps = player.strides.floor();
        let holds = (body.climbed / REACH).floor();
        if holds > self.holds {
            cues.push(Cue::Hand);
        }
        self.holds = holds;
        match (event, player.landed) {
            (Some(Event::Broke(_)), _) => cues.push(Cue::Break),
            // Less is only a step down.
            (None, Some(speed)) if speed > 2.0 => cues.push(Cue::Land(speed)),
            _ => {}
        }
        // The eyes begin to open.
        let shut = player.closed() > 0.97;
        if self.shut && !shut {
            cues.push(Cue::Wake);
        }
        self.shut = shut;
        let (works, takes) = match body.stance {
            Stance::Climbing => (0.85, 7.0),
            Stance::Ground if pace > 5.0 => (1.0, 8.0),
            Stance::Ground if pace > 1.0 => (0.22, 9.0),
            // Falling takes your breath away.
            Stance::Air if body.velocity.y < -12.0 => (0.9, 1.0),
            _ => (0.06, 9.0),
        };
        self.effort += (works - self.effort) * (1.0 - (-dt / takes).exp());
        cues
    }
}

impl Ears {
    pub fn open(&mut self) {
        self.speaker = match Speaker::open() {
            Ok(s) => {
                log::line(&format!("sound: {}", s.about));
                Some(s)
            }
            // The game goes on without it.
            Err(e) => {
                log::line(&format!("no sound: {e}"));
                None
            }
        };
    }

    pub fn cue(&self, cue: Cue) {
        if let Some(s) = &self.speaker {
            s.cue(cue);
        }
    }

    /// Once per frame. Without a body only the city is heard.
    pub fn follow(&mut self, eye: DVec3, districts: &Near, body: Option<(&Player, Option<Event>)>, [watched, hunted]: [f32; 2], dt: f32) {
        let here = shade(eye);
        let inward = here.inward as f64 / STADION;
        let number = (inward / LENGTH as f64).floor() as i32 - districts.first;
        let [light, disorder, ..] = districts.all.get(number as usize).copied().unwrap_or([1.0, 0.0, 1.0, 0.0]);
        let mut scene = Scene {
            volume: 0.0,
            inside: (inward * 2.0 + 1.0).clamp(0.0, 1.0) as f32,
            // Where the light has gone it sounds as it does below.
            depth: depth(here.height as f64).max((1.0 - light).powi(2) * 0.9),
            // Purer towards the heart, without ever arriving: the first step is the largest.
            purity: (1.0 - 0.75 * (-inward.max(0.0) / 40.0).exp()) as f32 * (1.0 - 0.9 * disorder),
            body: 0.0,
            effort: 0.0,
            speed: 0.0,
            closed: 0.0,
            watched,
            hunted,
        };
        if let Some((player, event)) = body {
            for cue in self.heard.follow(player, event, dt) {
                self.cue(cue);
            }
            scene.body = 1.0;
            scene.effort = self.heard.effort;
            scene.speed = player.body.velocity.length();
            scene.closed = player.closed();
        }
        self.scene = scene;
        self.set();
    }

    /// Instead of `follow` while the game stands still. You go on breathing, but nothing rushes past.
    pub fn hold(&mut self) {
        self.scene.speed = 0.0;
        self.set();
    }

    fn set(&self) {
        let volume = if self.muted || self.away { 0.0 } else { self.volume };
        if let Some(s) = &self.speaker {
            s.set(Scene { volume, ..self.scene });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::body::Wish;
    use crate::camera::Camera;
    use cubit_world::Style;
    use glam::Vec3;

    fn live(p: &mut Player, heard: &mut Heard, wish: Wish, seconds: f32) -> Vec<Cue> {
        let dt = 1.0 / 90.0;
        (0..(seconds / dt) as usize)
            .flat_map(|_| {
                let event = p.step(&wish, dt);
                heard.follow(p, event, dt)
            })
            .collect()
    }

    #[test]
    fn walking_makes_steps_and_standing_makes_none() {
        let mut p = Player::at(&Camera::at_view(0), Style::PLAYED, Default::default());
        let mut heard = Heard::default();
        live(&mut p, &mut heard, Wish::default(), 1.0);
        assert_eq!(live(&mut p, &mut heard, Wish::default(), 3.0), []);
        let walk = Wish { walk: Vec3::NEG_X, ..Wish::default() };
        let steps = live(&mut p, &mut heard, walk, 5.0).len();
        assert!((8..=16).contains(&steps), "{steps} steps in 5 s");
        let rested = heard.effort;
        let run = live(&mut p, &mut heard, Wish { run: true, ..walk }, 5.0).len();
        assert!(run > steps && run < 25, "{run} running steps in 5 s");
        assert!(heard.effort > rested + 0.2);
    }

    #[test]
    fn a_long_fall_is_heard_as_one_break_and_one_gasp() {
        let mut p = Player::at(&Camera::looking([1.4, 30.0, 14.0], [0.0, 0.0]), Style::PLAYED, Default::default());
        assert_eq!(live(&mut p, &mut Heard::default(), Wish::default(), 10.0), [Cue::Break, Cue::Wake]);
    }
}
