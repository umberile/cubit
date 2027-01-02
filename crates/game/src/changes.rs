//! Changing the city: what you aim at, what can be done to it, and keeping it.

use crate::body::{Body, Stance};
use crate::camera::Camera;
use crate::hands::Wounds;
use crate::life::Life;
use crate::log;
use crate::places;
use crate::player::Player;
use crate::save::{Found, Keeper, Save};
use crate::solid::Hindrance;
use crate::keys::{Action, Keys};
use cubit_render::{Align, Face, Page, DIM, PALE};
use cubit_sound::Cue;
use cubit_world::edits::Verb;
use cubit_world::power::{self, News, Near, Power, LIVING};
use cubit_world::stops::{ground, stop_foot, stop_near};
use cubit_world::{Change, Edits, Kind, PartId, Style};
use glam::{DVec3, IVec3};
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// How far you can reach, in metres from the eye.
const REACH: f32 = 30.0;
/// Where you are is written down this often, if you moved.
const EVERY: Duration = Duration::from_secs(10);
/// How long a message stays.
const STAYS: Duration = Duration::from_secs(6);

pub struct Changes {
    pub edits: Arc<Edits>,
    /// Who pays for the light.
    pub power: Power,
    /// What you need, carry and know.
    pub life: Life,
    keeper: Keeper,
    /// The right mouse button is held.
    pub aiming: bool,
    target: Option<PartId>,
    /// The menu or a sheet lies over whatever there is to say.
    pub covered: bool,
    /// What there is to say, and since when it can be read.
    notice: Option<(String, Option<Instant>)>,
    /// What the next save will say, apart from the changes themselves.
    now: Save,
    /// Where you stood when it was last written, and when that was.
    kept: (Option<DVec3>, Instant),
    /// That nothing can be written has been said.
    told: bool,
}

impl Changes {
    /// Reads what was kept in a folder. Without one, nothing is read or written.
    pub fn open(folder: Option<&Path>) -> Changes {
        let (keeper, found) = folder.map_or((Keeper::none(), Found::Nothing), Keeper::open);
        let many = |n: usize| if n == 1 { "1 change".into() } else { format!("{n} changes") };
        let lost = "Nothing you do now will be kept.";
        let saves = keeper.is_saving();
        let fresh = || Save { power: as_it_begins(), ..Save::default() };
        let (what, mut now, notice) = match found {
            Found::Nothing => ("none", fresh(), None),
            Found::Whole(s) if s.early && saves => ("early", s, Some("Somebody new walks in. The city is as you left it.".into())),
            Found::Whole(s) if !s.early => ("whole", s, None),
            Found::Damaged(s) if saves => {
                let text = format!("Part of your save was damaged. {} could be kept.", many(s.edits.len()));
                ("damaged", s, Some(text))
            }
            Found::Older(s) if saves => {
                let (held, all) = (s.edits.len(), many(s.edits.len() + s.lost));
                ("older", s, Some(format!("The city was rebuilt. {held} of {all} still hold.")))
            }
            Found::Whole(s) | Found::Damaged(s) | Found::Older(s) => ("not safe to replace", s, Some(format!("Your save could not be copied. {lost}"))),
            Found::Newer => ("newer", fresh(), Some(format!("Your save is from a newer version. {lost}"))),
            Found::Unreadable => ("unreadable", fresh(), Some(format!("Your save could not be read. {lost}"))),
        };
        if folder.is_some() {
            log::line(&format!("save: {what}, {}", many(now.edits.len())));
        }
        if now.early {
            // Whoever that was did not need anything yet. Their city stays.
            darken(&mut now.power);
            now = Save { edits: now.edits, power: now.power, ..Save::default() };
        }
        Changes {
            edits: Arc::new(now.edits.clone()),
            power: now.power.clone(),
            life: now.life.clone(),
            keeper,
            aiming: false,
            target: None,
            covered: false,
            notice: notice.map(|n| (n, None)),
            now,
            kept: (None, Instant::now()),
            told: false,
        }
    }

    /// Time goes by, and you are somewhere in it. Returns what there is to hear.
    pub fn live(&mut self, player: &Player, flying: bool, dt: f64) -> Vec<Cue> {
        let here = (!flying && player.journey.is_none()).then(|| (player.body.feet, LIVING * leak(player)));
        self.power.pass(dt, here);
        self.tell(player)
    }

    /// The same for a ride in a cage: time passes while you sleep, and the cage has to be paid for.
    pub fn ride(&mut self, player: &Player, km: f64) -> Vec<Cue> {
        self.power.charge(player.body.feet, power::RIDE);
        self.power.sleep((km * 15.0).clamp(60.0, 3600.0));
        self.tell(player)
    }

    fn tell(&mut self, player: &Player) -> Vec<Cue> {
        let here = power::District::at(player.body.feet).map(|(d, _)| (d.side, d.hall, d.storey, d.number));
        let mut cues = Vec::new();
        for news in self.power.news() {
            let (where_, near, text, cue) = match news {
                News::Lost(d) => ((d.side, d.hall, d.storey), d.number, "district", Cue::Dark),
                News::Dark(o) => ((o.side, o.hall, o.storey), o.reach * 6 + 1, "orb", Cue::Orb),
            };
            log::line(&format!("{text} dark: hall {},{},{}, {} stadia inside", where_.0, where_.1, where_.2, near * power::LENGTH));
            // Further away than that, nobody hears it.
            if here.is_some_and(|(a, b, c, n)| (a, b, c) == where_ && (n - near).abs() < 8) && !cues.contains(&cue) {
                cues.push(cue);
            }
        }
        cues
    }

    /// The state of a place, for the title of the window and the log. In the game itself there is no number.
    pub fn mood(&self, place: DVec3) -> String {
        self.power.mood(place).map_or(String::new(), |(m, left)| format!(", {}, orb {:.0}%", m.name(), left * 100.0))
    }

    /// The districts around a place, for eyes and ears.
    pub fn near(&self, place: DVec3) -> Near {
        self.power.near(place)
    }

    pub fn say(&mut self, text: &str) {
        self.notice = Some((text.into(), None));
    }

    pub fn say_gone(&mut self, player: &Player) {
        let whence = if player.home.is_some() { "last cage" } else { "gate" };
        self.say(&format!("The place where you stood is gone. You wake at the {whence}."));
    }

    /// For whoever has never been here. Nothing else on the screen says what can be done.
    pub fn greet(&mut self) {
        if self.notice.is_none() && self.now.wounds.is_none() && self.keeper.is_saving() {
            self.greet_next();
        }
    }

    /// The same for whoever comes after you.
    pub fn greet_next(&mut self) {
        self.say("Somebody has left a lamp burning, just ahead of you.");
    }

    /// Gives the player what was kept. `place` is false when somebody asked to start somewhere else.
    pub fn resume(&mut self, player: &mut Player, camera: &mut Camera, place: bool) {
        if let Some([gold, open]) = self.now.wounds {
            player.wounds = Wounds::with(gold, open);
        }
        let home = self.now.home.and_then(stop_near);
        // Whoever starts at a cage of their own choice has just used that one.
        player.home = if place { home.or(player.home) } else { player.home.or(home) };
        let Some(feet) = self.now.feet.filter(|_| place) else { return };
        let feet = feet + DVec3::Y * ground(player.solids.style, feet);
        let Some(body) = player.solids.room_near(feet, 1.5).map(Body::standing) else {
            // That a save cannot be kept matters more.
            if self.notice.is_none() {
                self.say_gone(player);
            }
            if player.home.is_some() {
                player.body = Body::standing(player.wakes_at());
                *camera = Camera { position: player.eye(), yaw: 0.0, pitch: 0.0, ..*camera };
            }
            return;
        };
        player.body = body;
        let [yaw, pitch] = self.now.look.map(f32::to_radians);
        *camera = Camera { position: player.eye(), yaw, pitch: pitch.clamp(-1.55, 1.55), ..*camera };
    }

    /// Once in every frame: where you are, and what you aim at.
    pub fn follow(&mut self, player: &Player, camera: &Camera, flying: bool) {
        // Opening the window can take longer than a message stays, and so can a look at the menu.
        if let Some((_, since)) = self.notice.as_mut().filter(|_| !self.covered) {
            since.get_or_insert_with(Instant::now);
        }
        if !flying && player.body.stance == Stance::Ground {
            // As in the style the game starts in, whatever style this is.
            let feet = player.body.feet;
            self.now.feet = Some(feet - DVec3::Y * ground(player.solids.style, feet));
            self.now.look = [camera.yaw, camera.pitch].map(f32::to_degrees);
        }
        self.target = if self.aiming && !flying && player.closed() < 0.5 { player.solids.aim(camera.position, camera.forward(), REACH) } else { None };
        let moved = match (self.now.feet, self.kept.0) {
            (Some(a), Some(b)) => a.distance(b) > 1.0,
            (now, _) => now.is_some(),
        };
        if (moved || !self.power.is_untouched() || self.keeper.has_failed()) && self.kept.1.elapsed() > EVERY {
            self.keep(player);
        }
        // Once it works again, the next time it does not is worth saying.
        self.told &= self.keeper.has_failed();
        if self.keeper.has_failed() && !self.told {
            self.told = true;
            log::line("save: could not be written");
            self.say("Your save could not be written. What you do now may be lost.");
        }
    }

    /// Writes everything down.
    pub fn keep(&mut self, player: &Player) {
        self.now.wounds = Some([player.wounds.gold(), player.wounds.black()]);
        self.now.home = player.home.and_then(stop_foot);
        self.now.edits = (*self.edits).clone();
        self.now.power = self.power.clone();
        self.now.life = self.life.clone();
        self.keeper.put(&self.now);
        self.kept = (self.now.feet, Instant::now());
    }

    /// What an action does to what you aim at.
    pub fn verb(action: Action) -> Option<Verb> {
        match action {
            Action::Break => Some(Verb::Break),
            Action::Seal => Some(Verb::Seal),
            Action::LetDown => Some(Verb::LetDown),
            Action::Rebuild => Some(Verb::Rebuild),
            _ => None,
        }
    }

    /// Does it, in this very frame. Returns the cell to draw anew, and what it sounds like.
    pub fn act(&mut self, verb: Verb, player: &mut Player) -> Option<(IVec3, Cue)> {
        let id = self.target?;
        let kind = id.kind()?;
        let (_, to) = kind.verbs(self.edits.get(id)).find(|(v, _)| *v == verb)?;
        let mut edits = (*self.edits).clone();
        edits.set(id, to);
        let climbing = player.body.stance == Stance::Climbing;
        match player.solids.hindrance(&player.body.capsule(), climbing, &edits, id.cell) {
            Some(Hindrance::Standing) => self.say(if climbing { "You are holding on to it." } else { "You are standing on it." }),
            Some(Hindrance::Between) => self.say("You are in the way."),
            None => {
                log::line(&format!("changed: {} {} at {}", kind.name(), to.map_or("rebuilt", Change::name), id.cell));
                self.power.disturb(player.body.feet, upset(kind, self.edits.get(id), to));
                self.edits = Arc::new(edits);
                player.solids.change(&self.edits, &[id.cell]);
                self.keep(player);
                let cue = match verb {
                    Verb::Break => Cue::Smash,
                    Verb::LetDown => Cue::Chain,
                    Verb::Rebuild if kind == Kind::Drawbridge => Cue::Chain,
                    Verb::Seal | Verb::Rebuild => Cue::Stones,
                };
                return Some((id.cell, cue));
            }
        }
        None
    }

    /// Everything as it was made, and you at the gate. The old file is kept as a copy. If it cannot be,
    /// nothing happens. Returns the cells to draw anew.
    pub fn begin_again(&mut self, player: &mut Player, camera: &mut Camera) -> Option<Vec<IVec3>> {
        self.keep(player);
        if !self.keeper.begin_again() {
            log::line("save: could not be copied, so nothing begins again");
            self.say("Your save could not be copied, so nothing was changed.");
            return None;
        }
        log::line("save: begun again");
        let cells = self.edits.iter().map(|(id, _)| id.cell).collect();
        let mut edits = (*self.edits).clone();
        edits.clear();
        self.edits = Arc::new(edits);
        self.power = as_it_begins();
        self.somebody_new(player, camera);
        Some(cells)
    }

    /// Somebody else walks in through the gate. The city stays as it is.
    pub fn somebody_new(&mut self, player: &mut Player, camera: &mut Camera) {
        self.life = Life::default();
        *camera = Camera { speed: camera.speed, ..Camera::at_view(0) };
        *player = Player::at(camera, player.solids.style, self.edits.clone());
        self.now = Save::default();
        self.follow(player, camera, false);
        self.keep(player);
    }

    /// Lays over the picture what there is to say. `foot` is whether the foot of the page is free.
    pub fn print(&self, page: &mut Page, [w, h]: [f32; 2], keys: &Keys, style: Style, flying: bool, foot: bool) {
        let u = (h / 900.0).min(w / 720.0);
        let (middle, low) = (w * 0.5, h - 34.0 * u);
        let sheet = |page: &mut Page, wide: f32, low: f32, tall: f32| {
            let rect = [middle - wide * u, low - tall * u, middle + wide * u, low];
            page.slab(rect, 16.0 * u);
        };
        if let Some((text, _)) = self.notice.as_ref().filter(|(_, since)| since.is_none_or(|s| s.elapsed() < STAYS)) {
            let low = low - 96.0 * u;
            sheet(page, 335.0, low, 44.0);
            page.text([middle, low - 15.0 * u], text, Face::Roman, 21.0 * u, Align::Middle, PALE);
        }
        if !self.aiming || !foot {
            return;
        }
        // A cross with an open middle and a dark edge, so that it can be seen on anything.
        let (x, y) = ((w * 0.5).round(), (h * 0.5).round());
        let thin = (1.6 * u).max(1.0).round();
        let long = u.max(0.6);
        let (from, to) = if self.target.is_some() { (4.0 * long, 15.0 * long) } else { (3.0 * long, 8.0 * long) };
        for (color, more) in [([0.0; 3], thin), (PALE, 0.0)] {
            for s in [-1.0, 1.0] {
                let (a, b) = if s < 0.0 { (-to, -from) } else { (from, to) };
                let half = thin * 0.5 + more;
                page.flat([x + a - more, y - half, x + b + more, y + half], color, if more > 0.0 { 0.6 } else { 1.0 });
                page.flat([x - half, y + a - more, x + half, y + b + more], color, if more > 0.0 { 0.6 } else { 1.0 });
            }
        }
        let Some((name, rest)) = self.target.and_then(|id| describe(id.kind()?, self.edits.get(id), keys)) else {
            let why = match style {
                _ if flying => format!("You have no hands out here. {} takes you back to them.", keys.name(Action::Leave)),
                style if style.is_whole() => "Nothing within reach can be changed.".into(),
                _ => "Nothing can be changed in this style.".into(),
            };
            sheet(page, 265.0, low, 44.0);
            return page.text([middle, low - 15.0 * u], &why, Face::Roman, 21.0 * u, Align::Middle, PALE);
        };
        sheet(page, 335.0, low, 84.0);
        page.text([middle, low - 51.0 * u], name, Face::Capitals, 21.0 * u, Align::Middle, PALE);
        page.text([middle, low - 18.0 * u], &rest, Face::Roman, 21.0 * u, Align::Middle, DIM);
    }
}

/// The district somebody before you has left dark.
fn darken(power: &mut Power) {
    let [side, hall, storey] = [places::FIRST.side, places::FIRST.hall, places::FIRST.storey];
    power.restore(power::District { side, hall, storey, number: places::LOST }, None);
}

pub fn as_it_begins() -> Power {
    let mut power = Power::default();
    darken(&mut power);
    power
}

/// How much disorder a body makes, compared with one that walks. Gold makes you more like them.
fn leak(player: &Player) -> f64 {
    let pace = player.body.velocity.length();
    let does = match player.body.stance {
        Stance::Climbing => 1.3,
        _ if pace > 5.0 => 1.6,
        _ if pace > 0.5 => 1.0,
        // Even when you stand still you are warm.
        _ => 0.5,
    };
    let (gold, open) = (player.wounds.gold() as f64, player.wounds.black() as f64);
    // Under the street nobody looks so closely.
    let below = if cubit_world::city::shade(player.body.feet).height < -20.0 { 0.4 } else { 1.0 };
    does * (1.0 + 0.15 * open) * (1.0 - 0.08 * gold) * below
}

/// What a thing in this state adds to the disorder of its district.
fn unrest(kind: Kind, state: Option<Change>) -> f64 {
    match (kind, state) {
        (_, None) => 0.0,
        // That is what it is for.
        (_, Some(Change::Lowered)) => 0.02,
        (Kind::Statue, _) => 0.06,
        (Kind::Drawbridge, _) => 0.10,
        (Kind::Gatehouse, _) => 0.08,
    }
}

/// What changing it does, all at once. Putting it right takes back only half of what was done.
fn upset(kind: Kind, from: Option<Change>, to: Option<Change>) -> f64 {
    let more = unrest(kind, to) - unrest(kind, from);
    if more < 0.0 { more * 0.5 } else { more }
}

/// What it is, and what can be done.
fn describe(kind: Kind, now: Option<Change>, keys: &Keys) -> Option<(&'static str, String)> {
    let name = match (kind, now) {
        (Kind::Statue, None) => "A statue",
        (Kind::Statue, _) => "A broken statue",
        (Kind::Drawbridge, None) => "A drawbridge, drawn up",
        (Kind::Drawbridge, Some(Change::Lowered)) => "A drawbridge, let down",
        (Kind::Drawbridge, _) => "A broken drawbridge",
        (Kind::Gatehouse, None) => "An open gatehouse",
        (Kind::Gatehouse, _) => "A gatehouse, walled up",
    };
    let verbs = kind.verbs(now).map(|(verb, _)| {
        let (key, does) = match (verb, now) {
            (Verb::Break, _) => (Action::Break, "break it"),
            (Verb::Seal, _) => (Action::Seal, "wall it up"),
            (Verb::LetDown, _) => (Action::LetDown, "let it down"),
            (Verb::Rebuild, Some(Change::Lowered)) => (Action::Rebuild, "draw it up"),
            (Verb::Rebuild, Some(Change::Sealed)) => (Action::Rebuild, "open it again"),
            (Verb::Rebuild, _) => (Action::Rebuild, "rebuild it"),
        };
        format!("{}:  {does}", keys.name(key))
    });
    Some((name, verbs.collect::<Vec<_>>().join("      ")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use cubit_world::stops::Stop;
    use crate::body::Wish;
    use crate::camera::EAST;
    use glam::Vec3;
    use std::fs;
    use std::path::PathBuf;

    const DT: f32 = 1.0 / 60.0;
    /// The first crossing behind the gate, in stadia.
    const CROSSING: f64 = 8.5;

    fn cell(z: i32) -> IVec3 {
        EAST.base() + IVec3::new(5991, -1, z)
    }

    fn bridge() -> PartId {
        PartId { cell: cell(1), part: Kind::Drawbridge.part(0) }
    }

    fn house(z: i32) -> PartId {
        PartId { cell: cell(z), part: Kind::Gatehouse.part(0) }
    }

    fn edits(all: &[(PartId, Change)]) -> Arc<Edits> {
        let mut e = Edits::default();
        all.iter().for_each(|(id, c)| e.set(*id, Some(*c)));
        Arc::new(e)
    }

    /// `aside` is metres from the middle of the crossing street.
    fn standing(aside: f64, across: f64, edits: Arc<Edits>) -> (Player, Camera) {
        let camera = Camera::looking([CROSSING + aside / 185.0, 1.8, across], [0.0, 0.0]);
        let mut player = Player::at(&camera, Style::PLAYED, edits);
        for _ in 0..40 {
            player.step(&Wish::default(), DT);
        }
        (player, camera)
    }

    /// Runs across from one place to another, and says where it ended, and how deep.
    fn run(aside: f64, from: f64, to: f64, edits: Arc<Edits>) -> (f64, f64) {
        let (mut p, _) = standing(aside, from, edits);
        let (way, mut low) = (Vec3::Z * (to - from).signum() as f32, 0.0f64);
        for _ in 0..((to - from).abs() / 8.0 * 60.0) as usize {
            p.step(&Wish { walk: way, run: true, ..Wish::default() }, DT);
            low = low.min(p.body.feet.y);
        }
        assert_eq!(p.solids.leaks, 0);
        (p.body.feet.z, low)
    }

    fn folder(name: &str) -> PathBuf {
        // Beside the test program, and not the player's.
        let f = log::folder().unwrap().join(format!("changes-{name}"));
        let _ = fs::remove_dir_all(&f);
        fs::create_dir_all(&f).unwrap();
        f
    }

    /// Looks at a place, and aims.
    fn look(c: &mut Changes, p: &Player, at: DVec3) -> Option<PartId> {
        let way = (at - p.eye()).as_vec3().normalize();
        let camera = Camera { position: p.eye(), yaw: way.z.atan2(-way.x), pitch: way.y.asin(), speed: 1.0 };
        c.aiming = true;
        c.follow(p, &camera, false);
        c.target
    }

    fn at(aside: f64, height: f64, across: f64) -> DVec3 {
        EAST.place([CROSSING + aside / 185.0, height, across])
    }

    #[test]
    fn a_drawbridge_carries_you_only_when_it_is_down() {
        for aside in [-16.0, -8.0, 0.0, 8.0, 16.0] {
            for (from, to) in [(30.0, 262.0), (262.0, 30.0)] {
                let (end, low) = run(aside, from, to, edits(&[(bridge(), Change::Lowered)]));
                assert!((end - from) * (to - from).signum() > 225.0 && low > -0.6, "{aside} from {from}: to {end}, {low} deep");
            }
        }
        for state in [vec![], vec![(bridge(), Change::Broken)]] {
            for aside in [-16.0, 0.0, 16.0] {
                let (end, low) = run(aside, 30.0, 262.0, edits(&state));
                assert!(end < 160.0 || low < -50.0, "{state:?} {aside}: crossed to {end}");
            }
        }
        // The other side of the street has its stone.
        let (end, low) = run(0.0, -30.0, -262.0, Arc::default());
        assert!(end < -250.0 && low > -0.6, "{end} {low}");
    }

    /// No slit anywhere in the deck that a foot could find. The deepest place is the groove where the bevels of
    /// the street and of its kerb meet, 44 cm.
    #[test]
    fn a_lowered_drawbridge_has_no_holes() {
        let (p, _) = standing(0.0, 148.0, edits(&[(bridge(), Change::Lowered)]));
        for i in 0..=35 {
            for j in 0..=400 {
                let from = at(i as f64 - 17.5, 1.0, 46.0 + j as f64 * 0.5);
                let hit = p.solids.cast(from, Vec3::NEG_Y, 3.0);
                let down = hit.map_or(f32::MAX, |h| h.0);
                assert!((0.5..1.45).contains(&down), "{down} m down at {i} {j}");
            }
        }
    }

    #[test]
    fn a_sealed_gatehouse_stops_you_and_an_open_one_does_not() {
        for z in [2i32, -2] {
            let s = z.signum() as f64;
            for (from, to) in [(265.0, 330.0), (330.0, 265.0)] {
                for aside in [-5.0, 0.0, 5.0] {
                    let (end, low) = run(aside, s * from, s * to, Arc::default());
                    assert!((end - s * to).abs() < 12.0 && low > -0.6, "open, {aside}: {end} {low}");
                    let (end, _) = run(aside, s * from, s * to, edits(&[(house(z), Change::Sealed)]));
                    assert!((end.abs() - 292.5) * (from - 292.5) > 0.0, "sealed, {aside} from {from}: went through to {end}");
                }
            }
        }
    }

    /// Whatever is broken, what stays below it is fixed.
    #[test]
    fn nothing_that_breaks_opens_a_way_out_of_the_city() {
        let mut all = vec![(bridge(), Change::Broken)];
        all.extend((0..8).map(|i| (PartId { cell: cell(0), part: Kind::Statue.part(i) }, Change::Broken)));
        let (mut p, _) = standing(0.0, 0.0, edits(&all));
        // From here, everything down to the floor of the underlayer is known.
        p.solids.touch(&Body::standing(at(0.0, -500.0, 0.0)).capsule());
        for i in 0..60 {
            for j in 0..100 {
                let from = at(i as f64 * 3.0 - 89.0, 100.0, j as f64 * 3.0 - 20.0);
                let mut height = 0.0;
                while let Some((down, id)) = p.solids.cast(from - DVec3::Y * height, Vec3::NEG_Y, 2000.0) {
                    if id.part == 0 {
                        height = -1.0;
                        break;
                    }
                    height += down as f64 + 0.01;
                }
                assert_eq!(height, -1.0, "there is nothing under {i} {j}");
            }
        }
    }

    #[test]
    fn you_aim_at_things_from_both_sides_and_not_through_others() {
        let mut c = Changes::open(None);
        for (across, toward) in [(268.0, 292.0), (318.0, 292.0)] {
            let (p, _) = standing(0.0, across, Arc::default());
            assert_eq!(look(&mut c, &p, at(0.0, 4.0, toward)), Some(house(2)), "through the hole from {across}");
            assert_eq!(look(&mut c, &p, at(14.0, 10.0, toward)), Some(house(2)), "at the wall from {across}");
            assert_eq!(look(&mut c, &p, at(0.0, 0.0, across + 2.0)), None, "the street is fixed");
        }
        for (across, state) in [(40.0, vec![]), (258.0, vec![]), (40.0, vec![(bridge(), Change::Lowered)]), (40.0, vec![(bridge(), Change::Broken)])] {
            let (p, _) = standing(0.0, across, edits(&state));
            let end = if across < 100.0 { 58.0 } else { 240.0 };
            let high = if state.is_empty() { 5.0 } else { 0.0 };
            assert_eq!(look(&mut c, &p, at(3.0, high, end)), Some(bridge()), "{across} {state:?}");
            // Too far to reach, but not to see.
            assert_eq!(look(&mut c, &p, at(0.0, 5.0, 292.5)).filter(|_| across < 100.0 && !state.is_empty()), None);
        }
        let (p, _) = standing(-23.0, 30.0, Arc::default());
        let statue = look(&mut c, &p, at(-23.1, 15.0, 50.0)).unwrap();
        assert_eq!((statue.cell, statue.kind()), (cell(0), Some(Kind::Statue)));
    }

    #[test]
    fn nothing_changes_under_your_feet_or_inside_you() {
        let mut c = Changes::open(None);
        // On the bridge that would be broken or drawn up.
        c.edits = edits(&[(bridge(), Change::Lowered)]);
        let (mut p, _) = standing(4.0, 90.0, c.edits.clone());
        assert_eq!(look(&mut c, &p, at(4.0, 0.0, 95.0)), Some(bridge()));
        assert_eq!(c.act(Verb::Break, &mut p), None);
        assert_eq!(c.act(Verb::Rebuild, &mut p), None);
        assert_eq!(c.notice.as_ref().unwrap().0, "You are standing on it.");
        assert_eq!(c.edits.len(), 1);
        // On its very edge, half beside it.
        for i in 0..30 {
            let aside = 17.9 + i as f64 * 0.02;
            let (mut p, _) = standing(aside, 100.0, c.edits.clone());
            if p.body.stance == Stance::Ground {
                assert_eq!(look(&mut c, &p, at(0.0, 0.0, 100.0)), Some(bridge()));
                assert_eq!(c.act(Verb::Break, &mut p), None, "{aside}");
            }
        }
        // In the arch that would be filled.
        c.edits = Arc::default();
        let (mut p, _) = standing(1.0, 292.5, Arc::default());
        assert_eq!(look(&mut c, &p, at(9.0, 2.0, 292.5)), Some(house(2)));
        assert_eq!(c.act(Verb::Seal, &mut p), None);
        assert_eq!(c.notice.as_ref().unwrap().0, "You are in the way.");
        // A step back, and it works. Then the other way around.
        let (mut p, _) = standing(1.0, 284.0, Arc::default());
        assert_eq!(look(&mut c, &p, at(0.0, 2.0, 292.5)), Some(house(2)));
        assert!(c.act(Verb::Seal, &mut p).is_some());
        assert_eq!(c.edits.get(house(2)), Some(Change::Sealed));
        assert_eq!(c.act(Verb::Seal, &mut p), None, "once is enough");
        look(&mut c, &p, at(0.0, 2.0, 292.5));
        assert!(c.act(Verb::Rebuild, &mut p).is_some());
        assert!(c.edits.is_empty());
        // Right beside a post that stays where it is.
        let (mut p, _) = standing(18.5, 52.5, Arc::default());
        assert_eq!(look(&mut c, &p, at(20.0, 2.0, 57.0)), Some(bridge()));
        assert!(c.act(Verb::LetDown, &mut p).is_some(), "{:?}", c.notice);
    }

    #[test]
    fn changes_survive_other_styles() {
        let sealed = edits(&[(house(2), Change::Sealed)]);
        let (mut p, _) = standing(0.0, 265.0, sealed.clone());
        for style in [Style::Basilica, Style::Engraving, Style::Lattice, Style::PLAYED] {
            p.solids = crate::solid::Solids::new(style, sealed.clone());
            p.body = Body::standing(at(0.0, 0.2, 265.0));
            for _ in 0..400 {
                p.step(&Wish { walk: Vec3::Z, run: true, ..Wish::default() }, DT);
            }
            let stopped = p.body.feet.z < 292.0;
            assert_eq!(stopped, style.is_whole(), "{style:?} {}", p.body.feet.z);
        }
    }

    #[test]
    fn a_body_that_stays_kills_its_district_and_gold_makes_it_cleaner() {
        let f = folder("living");
        let mut c = Changes::open(Some(&f));
        let (mut p, mut camera) = standing(0.0, 0.0, c.edits.clone());
        let minutes = |p: &mut Player, c: &mut Changes, most: f64| {
            let mut heard = Vec::new();
            for second in 0..(most * 60.0) as u32 {
                // Back and forth.
                let way = if second / 20 % 2 == 0 { Vec3::X } else { Vec3::NEG_X };
                for _ in 0..4 {
                    p.step(&Wish { walk: way, ..Wish::default() }, DT);
                }
                heard.extend(c.live(p, false, 1.0));
                if heard.contains(&Cue::Dark) {
                    return Some(second as f64 / 60.0);
                }
            }
            None
        };
        let dirty = minutes(&mut p, &mut c, 30.0).expect("it was never lost");
        assert!((8.0..16.0).contains(&dirty), "{dirty} minutes");
        for _ in 0..5 {
            p.wounds.open();
            p.wounds.mend();
        }
        let mut fresh = Changes::open(None);
        let clean = minutes(&mut p, &mut fresh, 60.0).unwrap_or(60.0);
        assert!(clean > dirty * 1.5, "{dirty} minutes, and with gold {clean}");
        // It is still dark tomorrow.
        c.keep(&p);
        drop(c);
        let mut c = Changes::open(Some(&f));
        assert!(c.mood(p.body.feet).starts_with(", dark"), "{}", c.mood(p.body.feet));
        assert!(c.near(p.body.feet).worn);
        c.begin_again(&mut p, &mut camera).unwrap();
        assert!(c.mood(p.body.feet).starts_with(", kept"), "{}", c.mood(p.body.feet));
    }

    #[test]
    fn nothing_that_can_be_done_over_and_over_makes_a_district_better() {
        for kind in Kind::ALL {
            let mut states = vec![None];
            states.extend(Change::ALL.into_iter().filter(|c| kind.allows(*c)).map(Some));
            for from in &states {
                for to in &states {
                    let both = upset(kind, *from, *to) + upset(kind, *to, *from);
                    assert!(from == to || both > 0.0 || unrest(kind, *from) == unrest(kind, *to), "{kind:?} {from:?} {to:?}");
                }
            }
        }
    }

    /// What the whole of it is for: change something, quit, start, and find it changed.
    #[test]
    fn you_find_the_city_as_you_left_it() {
        let f = folder("milestone");
        let mut c = Changes::open(Some(&f));
        let (mut p, _) = standing(0.0, 40.0, c.edits.clone());
        p.wounds.open();
        p.wounds.mend();
        p.wounds.open();
        look(&mut c, &p, at(3.0, 5.0, 58.0));
        assert!(c.act(Verb::LetDown, &mut p).is_some());
        for _ in 0..60 * 40 {
            p.step(&Wish { walk: Vec3::Z, run: true, ..Wish::default() }, DT);
            if p.body.feet.z > 270.0 {
                break;
            }
        }
        look(&mut c, &p, at(0.0, 5.0, 292.5));
        assert!(c.act(Verb::Seal, &mut p).is_some(), "{:?} {:?} {}", c.target, c.notice, p.body.feet);
        c.keep(&p);
        drop(c);

        let mut c = Changes::open(Some(&f));
        assert_eq!((c.edits.get(bridge()), c.edits.get(house(2))), (Some(Change::Lowered), Some(Change::Sealed)));
        assert!(c.notice.is_none());
        let mut camera = Camera::at_view(0);
        let mut q = Player::at(&camera, Style::PLAYED, c.edits.clone());
        c.resume(&mut q, &mut camera, true);
        assert!(q.body.feet.distance(p.body.feet) < 0.1, "{} instead of {}", q.body.feet, p.body.feet);
        assert!(camera.forward().dot((at(0.0, 5.0, 292.5) - p.eye()).as_vec3().normalize()) > 0.999);
        assert_eq!((q.wounds.gold(), q.wounds.black()), (2, 1));
        // And across it goes home.
        for _ in 0..60 * 35 {
            q.step(&Wish { walk: Vec3::NEG_Z, run: true, ..Wish::default() }, DT);
        }
        assert!(q.body.feet.z < 30.0 && q.body.feet.y > -1.0, "{}", q.body.feet);

        // Asked to start elsewhere, the city is the same but you are where you wanted to be.
        let mut q = Player::at(&Camera::at_view(0), Style::PLAYED, c.edits.clone());
        c.resume(&mut q, &mut camera, false);
        assert!(q.body.feet.distance(Camera::at_view(0).position) < 2.0);

        // Begin again: everything is as it was, and the old file is still there.
        let old = fs::read_to_string(f.join("city.txt")).unwrap();
        c.now.feet = Save::from_file(&f.join("city.txt")).save().unwrap().feet;
        let cells = c.begin_again(&mut p, &mut camera).unwrap();
        assert_eq!(cells.len(), 2);
        assert!(c.edits.is_empty() && p.wounds.black() == 1 && p.body.feet.distance(EAST.place([1.4, 0.0, 14.0])) < 0.1);
        drop(c);
        assert_eq!(fs::read_to_string(f.join("city-copy-1.txt")).unwrap().lines().count(), old.lines().count());
        assert!(Save::from_file(&f.join("city.txt")).save().unwrap().edits.is_empty());
    }

    /// Opening the window takes seconds, and this must not be missed.
    #[test]
    fn a_warning_waits_until_it_can_be_read() {
        let f = folder("warning");
        let gone = at(0.0, 0.0, 120.0);
        fs::write(f.join("city.txt"), format!("cubit save 1\ngenerator = 1\nfeet = {} {} {}\nend = 3\n", gone.x, gone.y, gone.z)).unwrap();
        let mut c = Changes::open(Some(&f));
        let (mut p, mut camera) = standing(0.0, 0.0, c.edits.clone());
        c.resume(&mut p, &mut camera, true);
        let (text, since) = c.notice.clone().unwrap();
        assert!(text.contains("damaged") && since.is_none(), "{text}");
        c.follow(&p, &camera, false);
        assert!(c.notice.as_ref().unwrap().1.is_some());
    }

    #[test]
    fn you_wake_at_the_gate_only_if_your_place_is_gone() {
        let f = folder("places");
        let start = |feet: DVec3, state: &[(PartId, Change)]| {
            let mut c = Changes::open(Some(&f));
            c.now.feet = Some(feet);
            c.edits = edits(state);
            let mut camera = Camera::at_view(0);
            let mut p = Player::at(&camera, Style::PLAYED, c.edits.clone());
            c.resume(&mut p, &mut camera, true);
            p.body.feet.distance(feet) < 0.2
        };
        // Deep in an arch of the podium, where the plan says there is only wall.
        let arch = EAST.place([2.5, -0.1, 277.5 + 40.0]);
        let (mut p, _) = standing(0.0, 0.0, Arc::default());
        p.body = Body::standing(arch + DVec3::Y * 1.0);
        for _ in 0..60 {
            p.step(&Wish::default(), DT);
        }
        assert_eq!(p.body.stance, Stance::Ground);
        assert!(start(p.body.feet, &[]), "{}", p.body.feet);
        assert!(start(at(2.0, 0.0, 120.0), &[(bridge(), Change::Lowered)]));
        assert!(!start(at(0.0, 2.0, 292.5), &[(house(2), Change::Sealed)]), "inside the wall");
        assert!(!start(at(17.0, 3.0, 292.5), &[]), "so deep in its pier that no side of it is near");
        assert!(!start(at(2.0, 0.0, 120.0), &[]), "on a bridge that is not down");
        assert!(!start(at(900.0, 0.0, 600.0), &[]), "in solid stone");
    }

    #[test]
    fn the_last_cage_is_kept_and_you_wake_there_if_your_place_is_gone() {
        let f = folder("home");
        let cage = Stop { side: 1, level: -3, hall: 5, g: 176 };
        let mut c = Changes::open(Some(&f));
        let mut camera = Camera::at_view(0);
        let mut p = Player::at(&camera, Style::PLAYED, c.edits.clone());
        assert_eq!(p.home, None);
        p.home = Some(cage);
        c.follow(&p, &camera, false);
        // In solid stone, as if the city had been rebuilt.
        c.now.feet = Some(at(900.0, 0.0, 600.0));
        c.keep(&p);
        drop(c);
        let mut c = Changes::open(Some(&f));
        let mut p = Player::at(&camera, Style::PLAYED, c.edits.clone());
        c.resume(&mut p, &mut camera, true);
        assert_eq!((p.home, stop_near(p.body.feet)), (Some(cage), Some(cage)));
        assert!(camera.position.distance(p.eye()) < 1e-6);
        // Whoever asked for another place gets it, and still knows the cage.
        let mut camera = Camera::at_view(0);
        let mut p = Player::at(&camera, Style::PLAYED, c.edits.clone());
        c.resume(&mut p, &mut camera, false);
        assert_eq!((p.home, camera.position), (Some(cage), Camera::at_view(0).position));
        // To begin again is to forget it.
        c.begin_again(&mut p, &mut camera).unwrap();
        assert_eq!((p.home, c.now.home), (None, None));
    }

    #[test]
    fn nobody_reads_through_the_menu_or_aims_in_the_dark() {
        let mut c = Changes::open(None);
        let camera = Camera::at_view(0);
        let mut p = Player::at(&camera, Style::PLAYED, c.edits.clone());
        (c.covered, c.aiming) = (true, true);
        c.say("Something.");
        c.follow(&p, &camera, false);
        assert!(c.notice.as_ref().unwrap().1.is_none(), "the time to read it has not begun");
        c.covered = false;
        c.follow(&p, &camera, false);
        assert!(c.notice.as_ref().unwrap().1.is_some());
        let cage = Stop { side: 0, level: 0, hall: 0, g: 1 };
        p.leave(cage, Stop { g: 8, ..cage });
        while p.closed() < 0.6 {
            p.step(&Default::default(), DT);
        }
        c.target = Some(PartId { cell: glam::IVec3::ZERO, part: 8 });
        c.follow(&p, &camera, false);
        assert_eq!(c.target, None);
    }

    #[test]
    fn you_go_on_where_you_were_whatever_style_you_left_in() {
        let street = at(40.0, 0.0, -20.0);
        let deep = Stop { side: 2, level: -5, hall: 4, g: 176 };
        for style in Style::ALL {
            for begins in [street, deep.landing(style).unwrap()] {
                let camera = Camera { position: begins + DVec3::Y * crate::body::EYE, ..Camera::at_view(0) };
                let mut p = Player::at(&camera, style, Arc::default());
                for _ in 0..120 {
                    p.step(&Wish::default(), DT);
                }
                let mut c = Changes::open(None);
                c.follow(&p, &camera, false);
                let mut camera = Camera::at_view(0);
                let mut q = Player::at(&camera, Style::PLAYED, Arc::default());
                c.resume(&mut q, &mut camera, true);
                let off = q.body.feet - begins;
                assert!(c.notice.is_none() && off.with_y(0.0).length() < 1.0, "{style:?}: {begins} became {}", q.body.feet);
                for _ in 0..120 {
                    assert_eq!(q.step(&Wish::default(), DT), None, "{style:?}: woke and broke");
                }
            }
        }
    }

    #[test]
    fn another_style_walls_nobody_in() {
        for (aside, state) in [(0.0, vec![(house(2), Change::Sealed)]), (17.0, vec![]), (-15.0, vec![])] {
            let (mut p, _) = standing(0.0, 0.0, edits(&state));
            p.restyle(Style::Lattice);
            p.body = Body::standing(at(aside, 0.05, 292.5));
            for _ in 0..120 {
                p.step(&Wish::default(), DT);
            }
            assert_eq!(p.body.stance, Stance::Ground);
            p.restyle(Style::PLAYED);
            assert!(p.solids.has_room(&Body::standing(p.body.feet + DVec3::Y * 0.005).capsule()), "{aside}: stuck at {}", p.body.feet);
            assert!(p.body.feet.distance(at(aside, 0.0, 292.5)) < 20.0, "{aside}: sent to {}", p.body.feet);
        }
    }

    #[test]
    fn a_file_that_was_held_for_a_moment_costs_nothing() {
        let f = folder("held");
        let (file, aside) = (f.join("city.txt"), f.join("aside"));
        let mut c = Changes::open(Some(&f));
        let camera = Camera::at_view(0);
        let p = Player::at(&camera, Style::PLAYED, c.edits.clone());
        // Until it has happened, because a busy computer can take its time.
        let until = |c: &mut Changes, what: &dyn Fn(&Changes) -> bool| {
            for _ in 0..500 {
                c.follow(&p, &camera, false);
                if what(c) {
                    return;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            panic!("waited for nothing");
        };
        let written = |c: &Changes| file.is_file() && !c.keeper.has_failed();
        // A folder in its place can be neither read nor replaced, like a file somebody else has open.
        std::fs::create_dir(&file).unwrap();
        c.keep(&p);
        std::thread::sleep(Duration::from_millis(300));
        std::fs::rename(&file, &aside).unwrap();
        until(&mut c, &written);
        assert!(c.notice.is_none());
        // For good, it is said. And said again the next time.
        for _ in 0..2 {
            std::fs::remove_file(&file).unwrap();
            std::fs::rename(&aside, &file).unwrap();
            c.keep(&p);
            until(&mut c, &|c| c.notice.is_some());
            c.notice = None;
            std::fs::rename(&file, &aside).unwrap();
            c.keep(&p);
            until(&mut c, &written);
            assert!(c.notice.is_none());
        }
    }

    /// From before anybody in here needed anything.
    #[test]
    fn of_an_early_save_the_city_stays_and_somebody_new_walks_in() {
        let f = folder("early");
        let old = "cubit save 2\r\ngenerator = 1\r\nfeet = 1106000 0 0\r\nlook = 0 0\r\nwounds = 2 gold, 1 open\r\nchange = 5991 -1 1 drawbridge 0 let-down\r\ndistrict = 0 0 0 5 0.400000\r\nend = 2\r\n";
        fs::write(f.join("city.txt"), old).unwrap();
        let mut c = Changes::open(Some(&f));
        let mut camera = Camera::at_view(0);
        let mut p = Player::at(&camera, Style::PLAYED, c.edits.clone());
        c.resume(&mut p, &mut camera, true);
        assert!(c.notice.as_ref().is_some_and(|n| n.0.contains("as you left it")));
        assert_eq!((c.edits.len(), c.power.parts().0.len(), &c.life), (1, 2, &Life::default()));
        assert!(p.body.feet.distance(EAST.place([1.4, 0.0, 14.0])) < 0.1 && p.wounds.gold() == 0);
        c.keep(&p);
        drop(c);
        assert_eq!(fs::read_to_string(f.join("city-copy-1.txt")).unwrap(), old);
        // From now on it is a save like any other.
        let c = Changes::open(Some(&f));
        assert!(c.notice.is_none() && c.edits.len() == 1);
        drop(c);
        assert!(!f.join("city-copy-2.txt").exists());
    }

    #[test]
    fn only_strangers_are_greeted() {
        let f = folder("greeted");
        let mut c = Changes::open(Some(&f));
        c.greet();
        assert!(c.notice.is_some());
        let camera = Camera::at_view(0);
        c.keep(&Player::at(&camera, Style::PLAYED, c.edits.clone()));
        drop(c);
        let mut c = Changes::open(Some(&f));
        c.greet();
        assert!(c.notice.is_none());
    }

    /// Around the first crossing with its drawbridge, and around a cage deep down.
    #[test]
    fn another_style_drops_nobody() {
        let cage = Stop { side: 2, level: -5, hall: 4, g: 176 };
        let others = [Style::Basilica, Style::Monolith, Style::Lattice, Style::Ossuary];
        std::thread::scope(|s| {
            for (old, new) in others.into_iter().flat_map(|o| [(o, Style::PLAYED), (Style::PLAYED, o)]) {
                s.spawn(move || {
                    let crossing = [0.0, 77.0, 160.0, 238.0].map(|z| at(2.0, 0.2, z));
                    let deep = [(0.0, 0.0), (-31.0, 9.0), (17.0, -38.0)].map(|(x, z)| cage.landing(old).unwrap() + DVec3::new(x, 0.3, z));
                    for (begins, jumps) in crossing.into_iter().chain(deep).flat_map(|b| [(b, false), (b, true)]) {
                        let camera = Camera { position: begins + DVec3::Y * crate::body::EYE, ..Camera::at_view(0) };
                        let mut p = Player::at(&camera, old, Arc::default());
                        for i in 0..60 {
                            p.step(&Wish { jump: jumps && i == 52, ..Wish::default() }, DT);
                        }
                        if p.body.feet.distance(begins) > 3.0 {
                            continue;
                        }
                        p.restyle(new);
                        for _ in 0..150 {
                            assert_eq!(p.step(&Wish::default(), DT), None, "{old:?} {new:?} {jumps} at {begins}");
                        }
                        let body = Body::standing(p.body.feet + DVec3::Y * 0.005);
                        assert!(p.solids.has_room(&body.capsule()), "{old:?} {new:?} {jumps} at {begins}: ended at {}", body.feet);
                    }
                });
            }
        });
    }

    #[test]
    fn whoever_falls_goes_on_falling_and_whoever_climbs_needs_a_wall() {
        // High above the street, and nothing near.
        let (mut p, _) = standing(0.0, 0.0, Arc::default());
        p.body = Body::standing(at(20.0, 22.0, 0.0));
        p.step(&Wish::default(), DT);
        assert!(p.restyle(Style::Engraving) && p.body.stance == Stance::Air && p.body.feet.y > 21.0);
        // Climbing on nothing at all, far from any ground.
        p.body.stance = Stance::Climbing;
        assert!(!p.restyle(Style::PLAYED), "woken up elsewhere");
        for _ in 0..600 {
            assert_eq!(p.step(&Wish::default(), DT), None);
        }
        assert_eq!(p.body.stance, Stance::Ground);
    }
}
