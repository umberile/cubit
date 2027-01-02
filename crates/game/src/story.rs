//! What happens to you: what you find and need, who comes for you, and how it ends.
//!
//! It only happens on foot, in the style the game is played in. Everywhere else it waits.

use crate::angels::{Angel, Deed, Kind, Prey};
use crate::body::{Stance, EYE};
use crate::camera::Camera;
use crate::changes::Changes;
use crate::keys::{Action, Keys};
use crate::life::{Doing, Life, LOW, ALIKE};
use crate::log;
use crate::menu;
use crate::places::{self, What, Find, CAGES_STOP, CAMPS, WRAPS};
use crate::player::Player;
use crate::solid::Solids;
use cubit_render::{wrapped, HandPose, Align, Face, Glow, Page, DIM, GOLD, GLOWS, MOST_ACTORS, PALE};
use cubit_sound::Cue;
use cubit_world::city::{shade, Address};
use cubit_world::measure::cell_at;
use cubit_world::power::{Mood, Near, LENGTH};
use cubit_world::stops::Stop;
use cubit_world::{Piece, STADION};
use glam::{DVec3, IVec3, Mat3, Vec3};

/// Seconds of walking through a clean street until somebody is sent.
const PATIENCE: f32 = 230.0;
/// And seconds between two Menders while you carry fire.
const PURSUIT: f32 = 48.0;
/// How near you have to be to take or read something, in metres.
const REACH: f32 = 2.3;
/// From how far away what lies about is drawn.
const SEEN: f32 = 110.0;
/// Within this many metres a fire warms you.
const WARMS: f32 = 7.0;
/// How long the lines at the lower left stay when something has changed, in seconds.
const STAYS: f32 = 5.0;

/// Something to read. The city stands still meanwhile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leaf {
    Note(usize),
    /// You carried it out.
    Carried,
    /// You are one of them.
    Citizen { mendings: u32 },
}

/// What is close enough to be used.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Hand {
    Note(usize),
    /// An index into what lies about.
    Find(usize),
    Fire,
}

struct Laid {
    find: Find,
    /// Where it lies, once that is known. What lies nowhere is never seen.
    at: Option<DVec3>,
    asked: bool,
}

pub struct Story {
    angels: Vec<Angel>,
    laid: Vec<Laid>,
    /// The cell around which that is.
    around: Option<IVec3>,
    pub leaf: Option<Leaf>,
    /// Seconds for which what you need and carry stays on the screen.
    shows: f32,
    /// And whether you wanted to see it.
    looks: bool,
    /// What you see of a Measurer that looks at you, and how sure it is.
    measured: f32,
    /// What of it was low when it was last said.
    low: [bool; 2],
    time: f32,
    /// Counts everybody who was ever sent.
    sent: u32,
}

impl Story {
    pub fn new() -> Story {
        // Different every time.
        let sent = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |t| t.subsec_nanos());
        Story { angels: Vec::new(), laid: Vec::new(), around: None, leaf: None, shows: 0.0, looks: false, measured: 0.0, low: [false; 2], time: 0.0, sent }
    }

    /// With a leaf open, for pictures.
    pub fn reading(leaf: Leaf) -> Story {
        Story { leaf: Some(leaf), ..Story::new() }
    }

    /// As if you were looking at everything you have, while somebody looks at you. For pictures.
    pub fn print_all(&mut self, page: &mut Page, life: &Life, keys: &Keys, size: [f32; 2]) {
        (self.looks, self.measured) = (true, 0.6);
        self.print(page, life, keys, size);
    }

    /// Nobody is after you any more, and everything lies where it lay.
    pub fn forget(&mut self) {
        self.angels.clear();
        self.around = None;
        self.measured = 0.0;
    }

    /// A moment of it.
    pub fn step(&mut self, changes: &mut Changes, player: &mut Player, camera: &mut Camera, lamp: bool, dt: f32) -> Vec<Cue> {
        let mut cues = Vec::new();
        self.time += dt;
        self.shows = (self.shows - dt).max(0.0);
        self.looks = player.looking;
        let feet = player.body.feet;
        self.lay(feet, &player.solids);

        let asleep = player.journey.is_some();
        let away = asleep || player.lost;
        if away {
            self.angels.clear();
        }
        // To fall out of the city is to lose what you carried.
        if player.lost && changes.life.ember {
            changes.life.ember = false;
            changes.say("The fire is gone.");
        }
        let pace = player.body.velocity.length();
        let climbs = player.body.stance == Stance::Climbing;
        let far = places::hearth().distance(feet) as f32;
        let doing = Doing { pace, climbs, fire: if far < WARMS { 1.0 / 25.0 } else { 0.0 } };
        let fainted = !away && changes.life.pass(doing, dt);
        self.warn(&mut changes.life, doing.fire > 0.0);

        let shows = conspicuous(changes, player, pace, climbs, lamp);
        if !away {
            cues.extend(self.call(changes, feet, shows, dt));
        }
        let prey = Prey { feet, shows, away, fire: changes.life.ember };
        let mut touched = false;
        let mut called = false;
        for a in &mut self.angels {
            match a.step(&prey, &player.solids, dt) {
                Some(Deed::Found) => {
                    called = true;
                    cues.push(Cue::Found);
                }
                Some(Deed::Gathers) => cues.push(Cue::Gather),
                Some(Deed::Touched) => touched = true,
                None => {}
            }
        }
        self.angels.retain(|a| !a.gone);
        if called {
            log::line("story: a Measurer found you, and calls a Mender");
            self.send(Kind::Mender, feet);
        }
        let sure = self.angels.iter().filter(|a| a.kind == Kind::Measurer && !a.is_leaving()).map(|a| a.sure).fold(0.0, f32::max);
        self.measured += (sure - self.measured) * (1.0 - (-dt / 0.12).exp());

        if (touched || fainted) && !away {
            cues.extend(self.mended(changes, player, camera, touched));
        } else if changes.life.ember && shade(feet).inward < -(0.06 * STADION as f32) {
            log::line(&format!("story: carried the fire out, after {} mendings", changes.life.mendings));
            self.end(Leaf::Carried, changes, player, camera);
            cues.push(Cue::Fire);
        }
        cues
    }

    /// Says once that something runs out.
    fn warn(&mut self, life: &mut Life, at_fire: bool) {
        let low = [life.warmth < LOW, life.food < LOW];
        if low != self.low || at_fire && life.warmth < 0.99 {
            self.shows = STAYS;
        }
        self.low = low;
    }

    /// Whether somebody is sent.
    fn call(&mut self, changes: &mut Changes, feet: DVec3, shows: f32, dt: f32) -> Option<Cue> {
        let life = &mut changes.life;
        let menders = self.angels.iter().filter(|a| a.kind == Kind::Mender && !a.is_leaving()).count();
        // Near a gate they all come.
        let most = if shade(feet).inward < 4.0 * STADION as f32 { 2 } else { 1 };
        life.attention += if life.ember {
            // While one is after you, nobody else is sent.
            if menders < most { dt / PURSUIT } else { 0.0 }
        } else if shows > 0.12 {
            shows * dt / PATIENCE
        } else {
            -dt / 300.0
        };
        life.attention = life.attention.clamp(0.0, 1.0);
        if life.attention < 1.0 {
            return None;
        }
        if life.ember {
            if menders < most {
                life.attention = 0.0;
                log::line("story: a Mender comes for the fire");
                self.send(Kind::Mender, feet);
                return Some(Cue::Found);
            }
        } else if self.angels.is_empty() {
            life.attention = 0.25;
            log::line("story: a Measurer comes");
            self.send(Kind::Measurer, feet);
        }
        None
    }

    fn send(&mut self, kind: Kind, feet: DVec3) {
        self.sent = self.sent.wrapping_add(1);
        // From the light, unless you are so close to the gate that they would be far behind you.
        let outside = self.sent % 3 == 0 && shade(feet).inward > 2.0 * STADION as f32;
        self.angels.push(match kind {
            Kind::Measurer => Angel::measurer(feet, outside, self.sent),
            Kind::Mender => Angel::mender(feet, outside, self.sent),
        });
    }

    /// One of them has you, or you fell over and they found you.
    fn mended(&mut self, changes: &mut Changes, player: &mut Player, camera: &mut Camera, touched: bool) -> Vec<Cue> {
        let open = player.wounds.black();
        if open == 0 {
            // There is always something they find.
            player.wounds.open();
        }
        player.mend();
        let had_fire = changes.life.ember;
        let over = changes.life.mend(open as u32);
        log::line(&format!("story: mended{}. {} of {ALIKE} like them, {} times so far", if touched { "" } else { ", after falling over" }, changes.life.likeness, changes.life.mendings));
        self.forget();
        if over {
            let mendings = changes.life.mendings;
            self.end(Leaf::Citizen { mendings }, changes, player, camera);
            return vec![Cue::Mend];
        }
        player.carry_home();
        self.shows = 14.0;
        changes.say(match (had_fire, changes.life.likeness) {
            (true, _) => "It was so kind. You are warm, and the fire is gone.",
            (_, 0..=2) => "You are warm, and not hungry. Something is missing, and you cannot say what.",
            (_, 3..=4) => "You are warm. There seems to be no reason to hurry any more.",
            (_, 5..=6) => "You are warm. There was a colour in the lamp. You are sure of it.",
            (_, 7..=8) => "You are warm. You try to think of your name, and think of the street.",
            _ => "You are warm. They are so kind. You would like to help.",
        });
        changes.keep(player);
        vec![Cue::Mend]
    }

    /// It is over, and already somebody new stands at the gate.
    fn end(&mut self, leaf: Leaf, changes: &mut Changes, player: &mut Player, camera: &mut Camera) {
        self.forget();
        changes.somebody_new(player, camera);
        self.leaf = Some(leaf);
        self.shows = 0.0;
    }

    /// Finds out what lies around you. At most one look at the ground in every frame.
    fn lay(&mut self, feet: DVec3, solids: &Solids) {
        let here = cell_at(feet + DVec3::Y * 0.5);
        if self.around != Some(here) {
            self.around = Some(here);
            let mut old = std::mem::take(&mut self.laid);
            for x in -1..=1 {
                for y in -1..=1 {
                    for find in places::finds(here + IVec3::new(x, y, 0)) {
                        let known = old.iter().position(|l| l.find.id == find.id).map(|i| old.swap_remove(i));
                        self.laid.push(known.unwrap_or(Laid { find, at: None, asked: false }));
                    }
                }
            }
        }
        let near = self.laid.iter_mut().filter(|l| !l.asked && l.find.above.distance(feet) < SEEN as f64);
        if let Some(l) = near.min_by(|a, b| a.find.above.distance(feet).total_cmp(&b.find.above.distance(feet))) {
            l.asked = true;
            // Something on top of a wall is of no use to anybody.
            let top = l.find.above.y;
            l.at = solids.floor_under(l.find.above, 40.0).filter(|y| top - y > 1.0).map(|y| l.find.above.with_y(y));
        }
    }

    /// What lies about that somebody could see and take.
    fn there<'a>(&'a self, life: &'a Life, districts: &'a Near) -> impl Iterator<Item = (usize, &'a Laid, DVec3)> {
        self.laid.iter().enumerate().filter_map(|(i, l)| {
            let at = l.at?;
            (disorder(districts, at) >= l.find.needs && !life.taken.contains(&l.find.id)).then_some((i, l, at))
        })
    }

    fn hand(&self, life: &Life, districts: &Near, player: &Player) -> Option<Hand> {
        if !player.can_leave() {
            return None;
        }
        let feet = player.body.feet;
        let near = |at: DVec3, reach: f32| (at.distance(feet) as f32) < reach;
        if let Some(i) = CAMPS.iter().position(|c| near(c.lamp().with_y(c.place().y), REACH)) {
            return Some(Hand::Note(i));
        }
        let find = self.there(life, districts).filter(|(.., at)| near(*at, REACH));
        if let Some((i, ..)) = find.min_by(|a, b| a.2.distance(feet).total_cmp(&b.2.distance(feet))) {
            return Some(Hand::Find(i));
        }
        (near(places::hearth(), 3.4) && !life.ember).then_some(Hand::Fire)
    }

    /// The key for using things was pressed. None if there is nothing to use.
    pub fn use_it(&mut self, changes: &mut Changes, player: &mut Player) -> Option<Cue> {
        let districts = changes.near(player.body.feet);
        let hand = self.hand(&changes.life, &districts, player)?;
        self.shows = STAYS;
        match hand {
            Hand::Note(i) => {
                changes.life.notes |= 1 << i;
                self.leaf = Some(Leaf::Note(i));
                log::line(&format!("story: read note {}", i + 1));
                changes.keep(player);
                Some(Cue::Page)
            }
            Hand::Find(i) => {
                let find = self.laid[i].find;
                if changes.life.take(find.id, find.what) {
                    return Some(Cue::Take);
                }
                changes.say(&format!("You can carry no more {}.", find.what.name()));
                None
            }
            Hand::Fire if changes.life.spend(What::Linen, WRAPS) => {
                changes.life.ember = true;
                changes.life.attention = 0.5;
                log::line("story: took the fire");
                changes.say("It burns. Now it has to go out through a gate.");
                changes.keep(player);
                Some(Cue::Fire)
            }
            Hand::Fire => {
                changes.say(&format!("It takes {WRAPS} strips of linen to carry it. You have {}.", changes.life.has(What::Linen)));
                None
            }
        }
    }

    /// Uses up something you carry. Returns what that sounds like.
    pub fn consume(&mut self, action: Action, changes: &mut Changes, player: &mut Player) -> Option<Cue> {
        let life = &mut changes.life;
        let (done, cue, none) = match action {
            Action::Eat if life.food > 0.97 => (false, Cue::Eat, "You are not hungry."),
            Action::Eat => (life.eat(), Cue::Eat, "You have nothing to eat. Grey caps grow where the city fails."),
            Action::Warm if life.warmth > 0.97 => (false, Cue::Warm, "You are warm."),
            Action::Warm => (life.warm(), Cue::Warm, "You have no warm cells. They are found where the city fails."),
            _ if player.wounds.black() == 0 => (false, Cue::Tear, "Nothing is open."),
            _ if life.has(What::Linen) == 0 => (false, Cue::Tear, "You have no linen to bind it with."),
            _ => (player.bind() && life.spend(What::Linen, 1), Cue::Tear, ""),
        };
        self.shows = STAYS;
        if !done {
            changes.say(none);
        }
        done.then_some(cue)
    }

    /// Cages do not take fire to a gate. Where it goes instead.
    pub fn diverted(life: &Life, to: Stop) -> Stop {
        let stops = life.ember && to.level == 0 && to.g < CAGES_STOP;
        if stops { Stop { g: CAGES_STOP, ..to } } else { to }
    }

    /// How close they are, for your ears: one that looks for you, and one that has found you.
    pub fn heard(&self, eye: DVec3) -> [f32; 2] {
        let near = |kind: Kind, reach: f32| {
            let of = self.angels.iter().filter(|a| a.kind == kind);
            of.map(|a| (1.0 - a.distance(eye) / reach).clamp(0.0, 1.0)).fold(0.0, f32::max)
        };
        [near(Kind::Measurer, 120.0), near(Kind::Mender, 130.0)]
    }

    // ---- For the eyes ----

    /// Puts one of them in front of you, for pictures.
    pub fn pose(&mut self, kind: Kind, camera: &Camera, away: f64) {
        let ahead = camera.forward().with_y(0.0).normalize().as_dvec3();
        let at = camera.position - DVec3::Y * EYE + ahead * away;
        self.angels.push(Angel::posed(kind, at, camera.position));
    }

    /// Finds everything around a place at once, for pictures.
    pub fn look_around(&mut self, feet: DVec3, solids: &Solids) {
        for _ in 0..200 {
            self.lay(feet, solids);
        }
    }

    /// Everything that is not part of the city, and the light it gives. `hand` is the right one, and how much
    /// wider than it is it is drawn.
    pub fn show(&self, life: &Life, districts: &Near, camera: &Camera, hand: Option<(HandPose, f32)>, seconds: f32, out: &mut Vec<Piece>) -> [Glow; GLOWS] {
        let eye = camera.position;
        let mut glows: Vec<Glow> = Vec::new();
        for a in &self.angels {
            a.pieces(eye, seconds, out);
            glows.push(a.glow(eye));
        }
        if let (true, Some((hand, wide))) = (life.ember, hand) {
            let forward = camera.forward();
            let right = forward.cross(Vec3::Y).normalize();
            let axes = Mat3::from_cols(right, right.cross(forward), -forward);
            let at = places::brand(&hand, axes, wide, seconds, out);
            glows.push(Glow { at, reach: 30.0, color: Vec3::new(1.0, 0.55, 0.22) * 7.0 * places::flicker(seconds) });
        }
        if places::hearth().distance(eye) < 900.0 {
            places::fire(eye, seconds, out);
            let at = (places::hearth() - eye).as_vec3() + Vec3::Y * 1.1;
            glows.push(Glow { at, reach: 110.0, color: Vec3::new(1.0, 0.47, 0.17) * 95.0 * places::flicker(seconds) });
        }
        for c in &CAMPS {
            if c.place().distance(eye) < 500.0 {
                c.pieces(eye, out);
                let at = (c.lamp() - eye).as_vec3() + Vec3::Y * 0.25;
                glows.push(Glow { at, reach: 16.0, color: Vec3::new(1.0, 0.78, 0.48) * 3.2 });
            }
        }
        for (_, l, at) in self.there(life, districts) {
            if at.distance(eye) < SEEN as f64 && out.len() + 16 < MOST_ACTORS {
                places::lying(l.find.what, (at - eye).as_vec3(), l.find.turn, out);
            }
        }
        // The brightest where you are.
        glows.sort_by(|a, b| {
            let here = |g: &Glow| g.color.x * (1.0 - g.at.length() / (g.reach + 150.0)).max(0.0) / (20.0 + g.at.length_squared()).sqrt();
            here(b).total_cmp(&here(a))
        });
        glows.resize(GLOWS, Glow::default());
        glows.try_into().expect("as many as there can be")
    }

    /// What can be done here, in one line.
    pub fn prompt(&self, changes: &Changes, player: &Player, keys: &Keys) -> Option<String> {
        let districts = changes.near(player.body.feet);
        let key = keys.name(Action::Cage);
        Some(match self.hand(&changes.life, &districts, player)? {
            Hand::Note(_) => format!("Press {key} to read what is written here."),
            Hand::Find(i) => format!("Press {key} to take {}.", self.laid[i].find.what.one()),
            Hand::Fire if changes.life.has(What::Linen) >= WRAPS => format!("Press {key} to wrap a brand and take the fire with you."),
            Hand::Fire => format!("It takes {WRAPS} strips of linen to carry it. You have {}.", changes.life.has(What::Linen)),
        })
    }

    /// What you need and carry, and that somebody is looking at you.
    pub fn print(&self, page: &mut Page, life: &Life, keys: &Keys, size: [f32; 2]) {
        let [w, h] = size;
        let u = (h / 900.0).min(w / 720.0);
        if self.measured > 0.01 {
            // A line that is drawn out from the middle, and when it is complete they know.
            let (half, y) = (w * 0.30 * self.measured, h * 0.14);
            let thin = (2.0 * u).max(1.0);
            page.flat([w * 0.5 - w * 0.30, y, w * 0.5 + w * 0.30, y + thin], [0.0; 3], 0.35);
            page.flat([w * 0.5 - half, y, w * 0.5 + half, y + thin], GOLD, 1.0);
            for x in [w * 0.5 - half, w * 0.5 + half] {
                page.flat([x - thin * 0.5, y - 6.0 * u, x + thin * 0.5, y + 7.0 * u], GOLD, 1.0);
            }
        }
        let low = life.warmth < LOW || life.food < LOW;
        if !self.looks && self.shows <= 0.0 && !low {
            return;
        }
        let (left, wide, bottom) = (40.0 * u, 232.0 * u, h - 46.0 * u);
        let row = 27.0 * u;
        let mut lines: Vec<(String, String, bool)> = Vec::new();
        for (what, action) in [(What::Caps, Action::Eat), (What::Cell, Action::Warm), (What::Linen, Action::Mend)] {
            let count = life.has(what);
            let name = match what {
                What::Caps => "Grey caps",
                What::Linen => "Linen",
                What::Cell => "Warm cells",
            };
            lines.push((format!("{}   {name}", keys.name(action)), count.to_string(), count > 0));
        }
        let top = bottom - row * (lines.len() as f32 + 3.0) - 12.0 * u;
        page.slab([left - 14.0 * u, top - 20.0 * u, left + wide + 14.0 * u, bottom + 10.0 * u], 14.0 * u);
        let mut y = top + 4.0 * u;
        for (name, share) in [("Warmth", life.warmth), ("Food", life.food)] {
            let color = if share < LOW { GOLD } else { PALE };
            page.text([left, y + 6.0 * u], name, Face::Roman, 18.0 * u, Align::Left, color);
            let (from, to) = (left + 84.0 * u, left + wide);
            page.flat([from, y - 1.5 * u, to, y + 1.5 * u], DIM, 0.30);
            page.flat([from, y - 1.5 * u, from + (to - from) * share, y + 1.5 * u], color, 1.0);
            y += row;
        }
        // Twelve strokes. The golden ones are theirs.
        page.text([left, y + 6.0 * u], "Yours", Face::Roman, 18.0 * u, Align::Left, PALE);
        for i in 0..ALIKE {
            let x = left + 84.0 * u + (wide - 84.0 * u) * (i as f32 + 0.5) / ALIKE as f32;
            let theirs = i >= ALIKE - life.likeness;
            let thin = (1.4 * u).max(1.0);
            page.flat([x - thin, y - 6.0 * u, x + thin, y + 6.0 * u], if theirs { GOLD } else { PALE }, if theirs { 0.45 } else { 1.0 });
        }
        y += row + 8.0 * u;
        for (name, count, some) in lines {
            let color = if some { PALE } else { DIM };
            page.text([left, y + 6.0 * u], &name, Face::Roman, 18.0 * u, Align::Left, color);
            page.text([left + wide, y + 6.0 * u], &count, Face::Roman, 18.0 * u, Align::Right, color);
            y += row;
        }
        if self.looks {
            // Where you were going.
            let (text, middle) = (aim(life), w * 0.5);
            let rows = wrapped(text, Face::Roman, 21.0 * u, 640.0 * u);
            page.slab([middle - 345.0 * u, 34.0 * u, middle + 345.0 * u, (54.0 + 28.0 * rows.len() as f32) * u], 16.0 * u);
            for (i, r) in rows.iter().enumerate() {
                page.text([middle, (64.0 + 28.0 * i as f32) * u], r, Face::Roman, 21.0 * u, Align::Middle, PALE);
            }
        }
    }

    /// The leaf that is open.
    pub fn page(&self, keys: &Keys, size: [f32; 2]) -> Option<Page> {
        let ended = |mendings: u32| match mendings {
            1 => "They only had to mend you once.".to_string(),
            n => format!("They had to mend you {n} times."),
        };
        Some(match self.leaf? {
            Leaf::Note(i) => {
                let c = &CAMPS[i];
                leaf(c.title, &c.note.iter().map(|t| t.to_string()).collect::<Vec<_>>(), &format!("{} or Esc puts it back.", keys.name(Action::Cage)), size)
            }
            Leaf::Carried => leaf(
                "You carried it out",
                &[
                    "There is nothing out here. No wind, no stars, and no light but the one in your hand.".into(),
                    "You put it down, and it does not go out. It has more room than any fire ever had, and it takes its time.".into(),
                    "Behind you, in the wall of the city, one lamp goes dark. Nobody comes to mend it.".into(),
                ],
                &again(keys),
                size,
            ),
            Leaf::Citizen { mendings } => leaf(
                "You are well now",
                &[
                    format!("Nothing hurts. You are not hungry, and you have never been cold. {}", ended(mendings)),
                    "You walk along the white street. There is a crack in one of the stones. You stop, and stay beside it until somebody comes to close it.".into(),
                    "At the gate stands a person with a scar on one hand. Something is wrong with them. You would like so much to help.".into(),
                ],
                &again(keys),
                size,
            ),
        })
    }
}

fn again(keys: &Keys) -> String {
    format!("Somebody new walks in. The city is as you left it. {} to go on.", keys.name(Action::Cage))
}

/// A page with something written on it.
fn leaf(title: &str, text: &[String], foot: &str, [w, h]: [f32; 2]) -> Page {
    let u = (h / 900.0).min(w / 760.0);
    let mut page = Page::default();
    let (size, leading, wide) = (23.0 * u, 33.0 * u, 560.0 * u);
    let blocks: Vec<Vec<String>> = text.iter().map(|t| wrapped(t, Face::Roman, size, wide)).collect();
    let rows: usize = blocks.iter().map(Vec::len).sum();
    let tall = 168.0 * u + leading * rows as f32 + 17.0 * u * blocks.len() as f32;
    let (left, top) = ((w - wide) * 0.5, (h - tall) * 0.5);
    page.flat([0.0, 0.0, w, h], [0.0; 3], 0.35);
    menu::slab(&mut page, [left - 62.0 * u, top, left + wide + 62.0 * u, top + tall], u);
    page.text([w * 0.5, top + 62.0 * u], title, Face::Capitals, 27.0 * u, Align::Middle, GOLD);
    page.line([left, left + wide], top + 80.0 * u, (1.5 * u).max(1.0), GOLD);
    let mut y = top + 122.0 * u;
    for b in &blocks {
        for line in b {
            page.text([left, y], line, Face::Roman, size, Align::Left, PALE);
            y += leading;
        }
        y += 17.0 * u;
    }
    page.text([w * 0.5, top + tall - 26.0 * u], foot, Face::Roman, 18.0 * u, Align::Middle, DIM);
    page
}

/// What you are after, as far as you know it.
fn aim(life: &Life) -> &'static str {
    match life.notes {
        _ if life.ember => "Out through a gate with it. Cages stop 8 stadia short. Then run.",
        n if n & 4 != 0 && life.has(What::Linen) < WRAPS => "Three strips of linen, to wrap a brand with. It is found where the city fails.",
        n if n & 4 != 0 => "Back to the fire under the street, wrap a brand, and carry it out through a gate.",
        n if n & 2 != 0 => "There is a fire under the street. A cage goes down to jasper, at 128 stadia in the middle hall. From there, inward.",
        n if n & 1 != 0 => "Somebody left another lamp. Middle hall, street level, 20 stadia inward. The cage goes there.",
        _ => "A lamp is burning, close to where you came in.",
    }
}

/// How far a place has slipped, from 0 to 1. What lies under the street has always been like that.
fn disorder(districts: &Near, at: DVec3) -> f32 {
    let inward = (shade(at).inward / STADION as f32 / LENGTH as f32).floor() as i32 - districts.first;
    districts.all.get(inward as usize).map_or(0.0, |[light, disorder, ..]| disorder.max(1.0 - light))
}

/// How much you stand out: 1 for somebody who walks through a clean street.
fn conspicuous(changes: &Changes, player: &Player, pace: f32, climbs: bool, lamp: bool) -> f32 {
    let does = if climbs { 1.2 } else if pace > 5.0 { 1.5 } else if pace > 0.5 { 1.0 } else { 0.30 };
    let feet = player.body.feet;
    let below = feet.y < Address::of(cell_at(feet)).base().y as f64 * STADION - 20.0;
    let clean = match changes.power.mood(feet) {
        _ if below => 0.30,
        Some((Mood::Kept, _)) | None => 1.0,
        Some((Mood::Strained, _)) => 0.7,
        Some((Mood::Failing, _)) => 0.35,
        Some((Mood::Dark, _)) => 0.15,
    };
    let light = if !lamp { 0.0 } else if clean < 0.5 { 0.25 } else { 0.05 };
    // They look for what is not like them.
    let like = 1.0 - 0.04 * changes.life.likeness as f32;
    let shows = (does * clean + light) * like;
    if changes.life.ember { shows.max(1.0) } else { shows }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::body::{Body, Wish};
    use crate::places::FIRST;
    use cubit_sound::Cue;
    use cubit_world::stops::stop_foot;
    use cubit_world::Style;

    const DT: f32 = 1.0 / 30.0;

    struct World {
        story: Story,
        changes: Changes,
        player: Player,
        camera: Camera,
    }

    fn world() -> World {
        let changes = Changes::open(None);
        let camera = Camera::at_view(0);
        let player = Player::at(&camera, Style::PLAYED, changes.edits.clone());
        World { story: Story::new(), changes, player, camera }
    }

    impl World {
        fn put(&mut self, at: DVec3) {
            self.player.body = Body::standing(at + DVec3::Y * 0.02);
        }

        fn live(&mut self, seconds: f32, wish: &Wish, lamp: bool, mut until: impl FnMut(&World, &[Cue]) -> bool) -> bool {
            for _ in 0..(seconds / DT) as usize {
                self.player.wait(true, DT);
                let wish = Wish { slow: self.changes.life.slow(), ..*wish };
                self.player.step(&wish, DT);
                self.camera.position = self.player.eye();
                let cues = self.story.step(&mut self.changes, &mut self.player, &mut self.camera, lamp, DT);
                if until(self, &cues) {
                    return true;
                }
            }
            false
        }

        fn use_it(&mut self) -> Option<Cue> {
            self.story.use_it(&mut self.changes, &mut self.player)
        }
    }

    #[test]
    fn it_can_be_won_from_the_first_lamp_to_the_last_step() {
        let mut w = world();
        for (i, c) in CAMPS.iter().enumerate() {
            w.put(c.lamp().with_y(c.place().y) + DVec3::Z * 1.2);
            w.live(1.0, &Wish::default(), false, |_, _| false);
            assert_eq!(w.use_it(), Some(Cue::Page));
            assert_eq!(w.story.leaf.take(), Some(Leaf::Note(i)));
            if i != 1 {
                continue;
            }
            // Around the second one lies enough to carry the fire with.
            for _ in 0..WRAPS {
                let taken = &w.changes.life.taken;
                let near: Vec<DVec3> = w.story.laid.iter().filter(|l| l.find.what == What::Linen && !taken.contains(&l.find.id)).map(|l| l.find.above - DVec3::Y * 2.5).collect();
                let at = near.into_iter().min_by(|a, b| a.distance(w.player.body.feet).total_cmp(&b.distance(w.player.body.feet))).expect("linen");
                w.put(at);
                w.live(4.0, &Wish::default(), false, |_, _| false);
                assert_eq!(w.use_it(), Some(Cue::Take));
            }
        }
        assert_eq!((w.changes.life.notes, w.changes.life.has(What::Linen)), (7, WRAPS));
        w.put(places::hearth() + DVec3::new(2.5, 0.0, 0.0));
        w.live(1.0, &Wish::default(), false, |_, _| false);
        assert_eq!(w.use_it(), Some(Cue::Fire));
        assert!(w.changes.life.ember && w.changes.life.has(What::Linen) == 0);
        // No cage takes it to a gate.
        let gate = Stop { side: 0, level: 0, hall: 0, g: 1 };
        let stops = Story::diverted(&w.changes.life, gate);
        assert!(stops.g == CAGES_STOP && stop_foot(stops).is_some());
        assert_eq!(Story::diverted(&Life::default(), gate), gate);
        // The last steps.
        w.put(FIRST.place([0.35, 0.0, 0.0]));
        let out = Wish { walk: Vec3::X, run: true, ..Wish::default() };
        assert!(w.live(25.0, &out, false, |w, _| w.story.leaf.is_some()), "{:?}", shade(w.player.body.feet));
        assert_eq!(w.story.leaf, Some(Leaf::Carried));
        // And somebody new stands at the gate, in the same city.
        assert_eq!(w.changes.life, Life::default());
        assert!(w.player.body.feet.distance(Camera::at_view(0).position) < 3.0);
        assert!(!w.changes.power.is_untouched());
    }

    #[test]
    fn whoever_walks_about_in_the_light_is_found_and_mended() {
        let mut w = world();
        w.put(FIRST.place([40.5, 0.0, 0.0]));
        let (mut waited, mut found, mut side) = (0.0, false, 0.0f32);
        // Back and forth, as somebody does who looks for something.
        let mended = (0..90).any(|_| {
            side = 1.0 - side;
            let wish = Wish { walk: Vec3::X * (side * 2.0 - 1.0), ..Wish::default() };
            w.live(8.0, &wish, true, |_, cues| {
                waited += DT;
                found |= cues.contains(&Cue::Found);
                cues.contains(&Cue::Mend)
            })
        });
        assert!(mended && found, "{waited} s, found: {found}");
        assert!((200.0..520.0).contains(&waited), "{waited} s");
        let life = &w.changes.life;
        // It closed the scar you came with, and that costs more.
        assert_eq!((life.likeness, life.mendings, life.warmth), (2, 1, 1.0));
        assert!(w.player.wounds.black() == 0 && w.player.wounds.gold() == 1 && w.story.angels.is_empty());
        // And you wake at the gate, since you have used no cage.
        assert!(w.live(12.0, &Wish::default(), false, |w, _| !w.player.lost && w.player.can_leave()));
        assert!(w.player.body.feet.distance(FIRST.place([1.4, 0.0, 14.0])) < 3.0);
    }

    #[test]
    fn nobody_comes_to_who_waits_in_the_dark() {
        let mut w = world();
        w.put(FIRST.place([20.3, 0.0, -33.0]));
        assert!(!w.live(400.0, &Wish::default(), false, |w, _| !w.story.angels.is_empty()));
        assert_eq!(w.changes.life.attention, 0.0);
    }

    #[test]
    fn whoever_falls_over_is_mended_and_in_the_end_it_is_over() {
        let mut w = world();
        w.put(FIRST.place([20.3, 0.0, -33.0]));
        let mut count = 0;
        while w.story.leaf.is_none() {
            w.changes.life.food = 0.0;
            assert!(w.live(80.0, &Wish::default(), false, |_, cues| cues.contains(&Cue::Mend)), "after {count}");
            count += 1;
            assert!(count < 20);
            w.live(12.0, &Wish::default(), false, |_, _| false);
        }
        assert!(matches!(w.story.leaf, Some(Leaf::Citizen { mendings }) if mendings == count), "{count}");
        assert_eq!(w.changes.life.likeness, 0);
    }

    #[test]
    fn fire_brings_them_and_it_is_lost_when_they_have_you() {
        let mut w = world();
        w.put(FIRST.place([12.5, 0.0, 0.0]));
        w.changes.life.ember = true;
        let caught = w.live(140.0, &Wish::default(), false, |_, cues| cues.contains(&Cue::Mend));
        assert!(caught && !w.changes.life.ember);
    }

    /// Runs from where the cage stops to the gate, and steps aside `late` seconds after one of them has
    /// gathered itself. Returns how often it was touched before, and how many seconds it took.
    fn last_run(late: f32, likeness: u32, luck: u32) -> (bool, f32, u32) {
        let mut w = world();
        w.story.sent = luck;
        w.put(FIRST.place([8.2, 0.0, 0.0]));
        (w.changes.life.ember, w.changes.life.likeness, w.changes.life.warmth, w.changes.life.food) = (true, likeness, 1.0, 1.0);
        let (mut since, mut side, mut time, mut rushes) = (f32::MAX, 1.0, 0.0, 0);
        while time < 900.0 {
            let aside = (late..late + 1.9).contains(&since);
            let walk = if aside { Vec3::new(0.35, 0.0, side).normalize() } else { Vec3::X };
            let mut over = None;
            w.live(DT * 1.5, &Wish { walk, run: true, ..Wish::default() }, true, |w, cues| {
                since += DT;
                if cues.contains(&Cue::Gather) {
                    (since, rushes) = (0.0, rushes + 1);
                    side = if shade(w.player.body.feet).across > 0.0 { -1.0 } else { 1.0 };
                }
                over = over.or(w.story.leaf.map(|_| true)).or(cues.contains(&Cue::Mend).then_some(false));
                over.is_some()
            });
            time += DT;
            if let Some(won) = over {
                return (won, time, rushes);
            }
        }
        (false, time, rushes)
    }

    #[test]
    fn the_last_run_can_be_won_by_who_steps_aside_and_not_by_who_does_not() {
        let won = |late: f32, likeness: u32| {
            let all: Vec<_> = (0..12).map(|luck| last_run(late, likeness, luck)).collect();
            let count = all.iter().filter(|r| r.0).count();
            println!("{late} s late, {likeness} like them: {count} of 12. {all:?}");
            count
        };
        let quick = won(0.5, 2);
        let slow = won(0.5, 9);
        let never = won(1.0e6, 2);
        assert!(quick >= 7 && slow < quick.max(1) + 3 && never <= 3, "{quick} {slow} {never}");
    }

    #[test]
    fn every_leaf_fits_on_the_screen() {
        for size in [[1600.0, 900.0], [3840.0, 2160.0], [640.0, 480.0], [1280.0, 1024.0]] {
            let u = (size[1] / 900.0f32).min(size[0] / 760.0);
            for c in &CAMPS {
                let rows: usize = c.note.iter().map(|t| wrapped(t, Face::Roman, 23.0 * u, 560.0 * u).len()).sum();
                let tall = (168.0 + 33.0 * rows as f32 + 17.0 * c.note.len() as f32) * u;
                assert!(tall < size[1] * 0.97, "{}: {tall} of {}", c.title, size[1]);
            }
        }
    }
}
