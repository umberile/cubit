//! What keeps somebody going in here: warmth, food, what is in their pockets, and how much of them is
//! still theirs.

use crate::places::{FindId, What};
use std::collections::BTreeSet;

/// Seconds until somebody who is warm is cold, and until somebody who is full is hungry.
const COOLS: f32 = 840.0;
const STARVES: f32 = 1320.0;
/// Below this it slows you down.
pub const LOW: f32 = 0.25;
/// Seconds on your feet when one of them has run out.
const FAINTS: f32 = 45.0;
/// How many of each fit in your pockets.
pub const ROOM: [u32; 3] = [5, 6, 4];
/// What one of them gives.
const MEAL: f32 = 0.38;
const CELL: f32 = 0.45;
/// Whoever is this much like them is one of them.
pub const ALIKE: u32 = 12;

#[derive(Clone, Debug, PartialEq)]
pub struct Life {
    pub warmth: f32,
    pub food: f32,
    /// How much you have become like them, in twelfths.
    pub likeness: u32,
    /// How often you were mended.
    pub mendings: u32,
    /// Caps, strips of linen and warm cells.
    pub pack: [u32; 3],
    /// What you took is gone.
    pub taken: BTreeSet<FindId>,
    /// One bit for each.
    pub notes: u32,
    /// You carry fire.
    pub ember: bool,
    /// How close they are to sending somebody, from 0 to 1.
    pub attention: f32,
    /// Seconds without warmth or food.
    pub faint: f32,
}

impl Default for Life {
    fn default() -> Life {
        Life { warmth: 0.7, food: 0.55, likeness: 0, mendings: 0, pack: [0; 3], taken: BTreeSet::new(), notes: 0, ember: false, attention: 0.0, faint: 0.0 }
    }
}

/// What somebody is doing, as far as it costs them anything.
#[derive(Clone, Copy, Debug, Default)]
pub struct Doing {
    /// Metres per second.
    pub pace: f32,
    pub climbs: bool,
    /// How much warmth a fire gives in a second.
    pub fire: f32,
}

impl Life {
    /// How much of them is still theirs, from 1 to 0.
    fn own(&self) -> f32 {
        1.0 - self.likeness.min(ALIKE) as f32 / ALIKE as f32
    }

    /// Time goes by. True when somebody cannot stand any longer.
    pub fn pass(&mut self, d: Doing, dt: f32) -> bool {
        // They are never cold.
        let cools = (0.35 + 0.65 * self.own()) * if d.pace > 5.0 { 0.45 } else if d.pace > 0.5 { 0.75 } else { 1.0 };
        let starves = if d.climbs || d.pace > 5.0 { 1.7 } else { 1.0 };
        let fire = d.fire + if self.ember { 1.0 / 120.0 } else { 0.0 };
        self.warmth = (self.warmth + (fire - cools / COOLS) * dt).clamp(0.0, 1.0);
        self.food = (self.food - starves / STARVES * dt).clamp(0.0, 1.0);
        self.faint = if self.warmth <= 0.0 || self.food <= 0.0 { self.faint + dt } else { 0.0 };
        self.faint > FAINTS
    }

    /// How far towards falling over, from 0 to 1.
    pub fn sways(&self) -> f32 {
        (self.faint / FAINTS).min(1.0)
    }

    /// How much of a run is missing.
    pub fn slow(&self) -> f32 {
        let weak = |v: f32| (1.0 - v / LOW).clamp(0.0, 1.0);
        let fire = if self.ember { 0.06 } else { 0.0 };
        (0.018 * self.likeness as f32 + fire + 0.22 * weak(self.warmth).max(weak(self.food)) + 0.2 * self.sways()).min(0.6)
    }

    /// How much of the colour red is gone.
    pub fn faded(&self) -> f32 {
        let t = ((self.likeness as f32 - 3.0) / 6.0).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    }

    pub fn has(&self, what: What) -> u32 {
        self.pack[what as usize]
    }

    /// False if there is no room for it.
    pub fn take(&mut self, id: FindId, what: What) -> bool {
        let room = self.has(what) < ROOM[what as usize];
        if room {
            self.pack[what as usize] += 1;
            self.taken.insert(id);
        }
        room
    }

    /// Uses up so many. False if there are not enough.
    pub fn spend(&mut self, what: What, count: u32) -> bool {
        let enough = self.has(what) >= count;
        if enough {
            self.pack[what as usize] -= count;
        }
        enough
    }

    pub fn eat(&mut self) -> bool {
        let some = self.spend(What::Caps, 1);
        if some {
            // It tastes of less and less.
            self.food = (self.food + MEAL * (0.5 + 0.5 * self.own())).min(1.0);
        }
        some
    }

    pub fn warm(&mut self) -> bool {
        let some = self.spend(What::Cell, 1);
        if some {
            self.warmth = (self.warmth + CELL).min(1.0);
        }
        some
    }

    /// One of them has you. `open` is how many wounds it closes. True if you are one of them now.
    pub fn mend(&mut self, open: u32) -> bool {
        self.likeness = (self.likeness + 1 + open.min(3)).min(ALIKE);
        self.mendings += 1;
        (self.warmth, self.food, self.faint) = (1.0, 1.0, 0.0);
        (self.ember, self.attention) = (false, 0.0);
        self.likeness >= ALIKE
    }

    // ---- In a save ----

    pub const KEYS: [&'static str; 5] = ["needs", "likeness", "pack", "notes", "ember"];

    pub fn write(&self) -> Vec<String> {
        let mut lines = vec![
            format!("needs = {:.4} {:.4} {:.4}", self.warmth, self.food, self.attention),
            format!("likeness = {} {}", self.likeness, self.mendings),
            format!("pack = {} {} {}", self.pack[0], self.pack[1], self.pack[2]),
            format!("notes = {}", self.notes),
        ];
        if self.ember {
            lines.push("ember = 1".into());
        }
        lines.extend(self.taken.iter().map(|([x, y, z], n)| format!("taken = {x} {y} {z} {n}")));
        lines
    }

    /// One line of it. False if that makes no sense.
    pub fn read(&mut self, key: &str, value: &str) -> bool {
        self.understand(key, value).is_some()
    }

    fn understand(&mut self, key: &str, value: &str) -> Option<()> {
        let all: Vec<&str> = value.split_whitespace().collect();
        let share = |t: &str| t.parse::<f32>().ok().filter(|v| (0.0..=1.0).contains(v));
        match (key, &all[..]) {
            ("needs", [a, b, c]) => (self.warmth, self.food, self.attention) = (share(a)?, share(b)?, share(c)?),
            ("likeness", [a, b]) => (self.likeness, self.mendings) = (a.parse().ok().filter(|n| *n < ALIKE)?, b.parse().ok()?),
            ("pack", [a, b, c]) => {
                let pack = [a.parse().ok()?, b.parse().ok()?, c.parse().ok()?];
                self.pack = pack.iter().zip(ROOM).all(|(n, most)| *n <= most).then_some(pack)?;
            }
            ("notes", [a]) => self.notes = a.parse().ok()?,
            ("ember", ["1"]) => self.ember = true,
            ("taken", [x, y, z, n]) => {
                self.taken.insert(([x.parse().ok()?, y.parse().ok()?, z.parse().ok()?], n.parse().ok()?));
            }
            _ => return None,
        }
        Some(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nobody_lasts_long_without_anything_and_a_meal_helps() {
        let mut l = Life::default();
        let mut minutes = 0.0;
        while !l.pass(Doing { pace: 3.0, ..Doing::default() }, 1.0) {
            minutes += 1.0 / 60.0;
        }
        assert!((8.0..16.0).contains(&minutes), "{minutes} minutes");
        assert!(l.slow() > 0.3 && !l.eat() && !l.warm());
        l.pack = [1, 0, 1];
        assert!(l.eat() && l.warm());
        assert!(!l.pass(Doing::default(), 1.0) && l.faint == 0.0 && l.slow() == 0.0);
    }

    #[test]
    fn every_mending_takes_more_and_the_last_one_everything() {
        let mut l = Life { ember: true, ..Life::default() };
        let (mut slow, mut count) = (-1.0, 0);
        loop {
            count += 1;
            let over = l.mend((count % 2) as u32);
            assert!(!l.ember && l.warmth == 1.0 && l.food == 1.0);
            assert!(l.slow() > slow);
            slow = l.slow();
            if over {
                break;
            }
        }
        assert!((6..=10).contains(&count) && l.faded() == 1.0, "{count}");
        // And it can be survived at least that far by whoever still runs.
        assert!(slow < 0.3);
    }

    #[test]
    fn pockets_are_small() {
        let mut l = Life::default();
        let at = |n| ([0; 3], n);
        assert!((0..ROOM[0] as u8).all(|n| l.take(at(n), What::Caps)));
        assert!(!l.take(at(99), What::Caps) && !l.taken.contains(&at(99)));
        assert!(l.take(at(20), What::Linen) && !l.spend(What::Linen, 2) && l.spend(What::Linen, 1));
    }
}
