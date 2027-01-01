//! A walk around the city that is the same for everybody, so that two computers, or two versions, can
//! be compared. F12 starts it, and its results are in `log.txt`. It goes around twice: first as usual,
//! then leaving out what is behind walls, to see whether that helps.

use crate::camera::{Camera, VIEWS};
use crate::log::{self, Tally};
use cubit_render::Stats;
use glam::DVec3;

/// Seconds of measuring at each place, and the most that is spent waiting for it to load.
const MEASURES: f32 = 7.0;
const WAITS: f32 = 30.0;

pub struct Tour {
    /// Whether this is the second round, and things behind walls have to be left out.
    pub hiding: bool,
    /// The GPU's time for a frame at each place, added up, for both rounds.
    gpu: [f32; 2],
    leg: usize,
    /// Seconds in this leg, and how many of them went by before everything had loaded.
    time: f32,
    loaded: Option<f32>,
    tally: Tally,
    /// Where to go back to.
    pub home: Camera,
    pub was_flying: bool,
}

impl Tour {
    pub fn start(home: Camera, was_flying: bool) -> Tour {
        log::line("TOUR: started. The screen does not hold it back, so these are the true speeds.");
        Tour { hiding: false, gpu: [0.0; 2], leg: 0, time: 0.0, loaded: None, tally: Tally::default(), home, was_flying }
    }

    /// Moves on by one frame, and returns where to look from. `None` when it is over.
    pub fn follow(&mut self, ms: f32, settled: bool, stats: &Stats) -> Option<Camera> {
        // The true time, so that a slow computer is not kept at it for longer.
        self.time += ms / 1e3;
        // A moment more than it takes, because the newest pictures are still on their way.
        if self.loaded.is_none() && ((settled && self.time > 1.0) || self.time > WAITS) {
            self.loaded = Some(self.time);
        } else if self.loaded.is_some() {
            self.tally.add(ms, stats);
        }
        let measured = self.loaded.map_or(0.0, |l| self.time - l);
        if measured > MEASURES {
            let name = VIEWS.get(self.leg).map_or("running", |v| v.0);
            let waited = if self.loaded > Some(WAITS) { ", still loading" } else { "" };
            log::line(&format!("TOUR, {}, {name}{waited}: {}", self.round(), self.tally.describe()));
            self.gpu[self.hiding as usize] += self.tally.gpu() / (VIEWS.len() + 1) as f32;
            (self.leg, self.time, self.loaded, self.tally) = (self.leg + 1, 0.0, None, Tally::default());
            if self.leg > VIEWS.len() && self.hiding {
                let [without, with] = self.gpu;
                log::line(&format!("TOUR: finished. GPU time for a frame, over all places: {without:.2} ms without hiding, {with:.2} ms with it."));
                return None;
            }
            if self.leg > VIEWS.len() {
                log::line("TOUR: the same again with hiding on. What is behind walls is left out.");
                (self.hiding, self.leg) = (true, 0);
            }
            return self.follow(0.0, false, stats);
        }
        let share = measured / MEASURES;
        if self.leg < VIEWS.len() {
            // Once around at every place.
            let mut c = Camera::at_view(self.leg);
            c.yaw += share * std::f32::consts::TAU;
            return Some(c);
        }
        // Then down the nave, fast enough that the city has to be built on the way.
        let mut c = Camera::at_view(0);
        c.yaw = 0.0;
        c.position += DVec3::new(-120.0 * measured as f64, 20.0, 0.0);
        Some(c)
    }

    fn round(&self) -> &'static str {
        if self.hiding { "hiding on" } else { "hiding off" }
    }

    pub fn title(&self) -> String {
        let places = VIEWS.len() + 1;
        let place = self.hiding as usize * places + self.leg + 1;
        format!("cubit | measuring, {place} of {} | Esc stops it", places * 2)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_visits_every_place_and_ends() {
        let mut t = Tour::start(Camera::at_view(0), false);
        let mut seen = std::collections::HashSet::new();
        let mut steps = 0;
        while let Some(c) = t.follow(50.0, true, &Stats::default()) {
            seen.insert((t.hiding, t.leg));
            assert!(c.position.is_finite());
            steps += 1;
            assert!(steps < 10_000);
        }
        assert_eq!(seen.len(), 2 * (VIEWS.len() + 1));
    }
}
