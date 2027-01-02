//! `city.txt`, beside the program: where you are, how you are, everything you changed, and every district
//! and orb that is not as it was. It is
//! text, so that it can be looked at, sent and repaired.
//!
//! Losing a save is the worst thing this program can do to anyone. Three rules prevent it:
//!
//! 1. Only a file that does not exist is no save. One that cannot be read, or is newer than this
//!    program, is left alone, and nothing is saved until the next start.
//! 2. Before a file is replaced by less than it held, or by somebody who has not read it, a copy of it
//!    is kept under a name of its own. If that fails, it is not replaced.
//! 3. A new version is complete and on the disk before it takes the place of the old one.
//!
//! It holds no names, no folders, no dates and nothing about the computer.

use crate::life::Life;
use cubit_world::edits::GENERATOR;
use cubit_world::power::{District, Orb};
use cubit_world::{Change, Edits, Kind, PartId, Power};
use glam::{DVec3, IVec3};
use std::fs::{self, File, OpenOptions};
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::thread::JoinHandle;

const FILE: &str = "city.txt";
const TITLE: &str = "cubit save ";
/// Raise it when an older program could not make sense of the file any more.
/// 2: districts and orbs. 3: what somebody needs, carries and has read.
const FORMAT: u32 = 3;

#[derive(Clone, Debug, Default)]
pub struct Save {
    /// Where you last stood, in the coordinates of the engine.
    pub feet: Option<DVec3>,
    /// Yaw and pitch, in degrees.
    pub look: [f32; 2],
    /// Wounds closed with gold, and open ones.
    pub wounds: Option<[usize; 2]>,
    /// Where you wake after you were lost, if that is not the gate.
    pub home: Option<DVec3>,
    pub edits: Edits,
    pub power: Power,
    pub life: Life,
    /// From before anybody in here needed anything.
    pub early: bool,
    /// Changes in the file that could not be read, or are of things this city does not have.
    pub lost: usize,
}

/// What was in the folder.
#[derive(Clone, Debug)]
pub enum Found {
    /// No file at all.
    Nothing,
    Whole(Save),
    /// Some of it could not be understood, or is not in this city. This is the rest.
    Damaged(Save),
    /// Made by an older version of the city, in which some of it may have been elsewhere.
    Older(Save),
    /// Made by a newer version.
    Newer,
    /// It is there, but the system does not let us read it.
    Unreadable,
}

impl Found {
    /// What could be read, if anything.
    pub fn save(self) -> Option<Save> {
        match self {
            Found::Whole(s) | Found::Damaged(s) | Found::Older(s) => Some(s),
            Found::Nothing | Found::Newer | Found::Unreadable => None,
        }
    }
}

fn place(v: DVec3) -> String {
    format!("{:.4} {:.4} {:.4}", v.x, v.y, v.z)
}

fn numbers<const N: usize>(text: &str) -> Option<[f64; N]> {
    let all: Vec<f64> = text.split_whitespace().map(|n| n.parse().ok()).collect::<Option<_>>()?;
    // Ten times the size of the city. Whatever is further away was not written by us.
    all.try_into().ok().filter(|a: &[f64; N]| a.iter().all(|n| n.abs() < 2.0e7))
}

fn change(text: &str) -> Option<(PartId, Change)> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let &[x, y, z, kind, place, how] = &words[..] else { return None };
    let cell = IVec3::new(x.parse().ok()?, y.parse().ok()?, z.parse().ok()?);
    let kind = Kind::ALL.into_iter().find(|k| k.name() == kind)?;
    let place = place.parse().ok().filter(|p: &u8| *p < 8)?;
    let how = Change::ALL.into_iter().find(|c| c.name() == how).filter(|c| kind.allows(*c))?;
    let id = PartId { cell, part: kind.part(place) };
    id.exists().then_some((id, how))
}

/// Four numbers that say which one, and how it is: a number, or a word for the worst.
fn state(text: &str, worst: &str) -> Option<([i32; 4], Option<f64>)> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let &[a, b, c, d, how] = &words[..] else { return None };
    let which = [a.parse().ok()?, b.parse().ok()?, c.parse().ok()?, d.parse().ok()?];
    Some((which, if how == worst { None } else { Some(how.parse().ok()?) }))
}

fn district(text: &str, power: &mut Power) -> bool {
    let Some(([side, hall, storey, number], how)) = state(text, "lost") else { return false };
    power.restore(District { side, hall, storey, number }, how)
}

fn orb(text: &str, power: &mut Power) -> bool {
    let Some(([side, hall, storey, reach], how)) = state(text, "dark") else { return false };
    power.restore_orb(Orb { side, hall, storey, reach }, how)
}

fn wounds(text: &str) -> Option<[usize; 2]> {
    let (gold, open) = text.split_once(',')?;
    let count = |t: &str, word: &str| t.trim().strip_suffix(word)?.trim().parse().ok().filter(|n| *n < 100);
    Some([count(gold, "gold")?, count(open, "open")?])
}

impl Save {
    pub fn write(&self) -> String {
        let mut lines = vec![format!("{TITLE}{FORMAT}"), format!("generator = {GENERATOR}")];
        if let Some(feet) = self.feet {
            lines.push(format!("feet = {}", place(feet)));
            lines.push(format!("look = {:.2} {:.2}", self.look[0], self.look[1]));
        }
        if let Some([gold, open]) = self.wounds {
            lines.push(format!("wounds = {gold} gold, {open} open"));
        }
        if let Some(home) = self.home {
            lines.push(format!("home = {}", place(home)));
        }
        lines.extend(self.life.write());
        for (PartId { cell: c, part }, how) in self.edits.iter() {
            let kind = Kind::of(part).map_or("", Kind::name);
            lines.push(format!("change = {} {} {} {kind} {} {}", c.x, c.y, c.z, part & 7, how.name()));
        }
        let (districts, orbs) = self.power.parts();
        let how = |v: Option<f64>, worst: &str| v.map_or(worst.into(), |v| format!("{v:.6}"));
        // Orbs first: one that is dark touches every district it paid for.
        for (Orb { side, hall, storey, reach }, v) in &orbs {
            lines.push(format!("orb = {side} {hall} {storey} {reach} {}", how(*v, "dark")));
        }
        for (District { side, hall, storey, number }, v) in &districts {
            lines.push(format!("district = {side} {hall} {storey} {number} {}", how(*v, "lost")));
        }
        // If this is missing, so is something before it.
        lines.push(format!("end = {}", self.life.taken.len() + self.edits.len() + orbs.len() + districts.len()));
        lines.join("\r\n") + "\r\n"
    }

    /// Takes whatever can be understood. Anything else makes it a damaged save, and never an empty one
    /// without saying so.
    pub fn read(text: &str) -> Found {
        let (mut save, mut whole) = (Save::default(), true);
        let (mut titled, mut generator, mut end) = (false, None, None);
        let mut changes = 0;
        for line in text.split_inclusive('\n') {
            // A number at the very end may have lost some of its digits.
            let finished = line.ends_with('\n');
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            if let Some(format) = line.strip_prefix(TITLE) {
                titled = match format.parse::<u32>() {
                    Ok(f) if f > FORMAT => return Found::Newer,
                    Ok(f) => {
                        save.early = f < 3;
                        f > 0
                    }
                    Err(_) => false,
                };
                continue;
            }
            let Some((key, value)) = line.split_once('=') else {
                whole = false;
                continue;
            };
            let value = value.trim();
            let sound = match key.trim() {
                "generator" if finished => {
                    generator = value.parse::<u32>().ok();
                    generator.is_some()
                }
                "feet" if finished => {
                    save.feet = numbers(value).map(DVec3::from_array);
                    save.feet.is_some()
                }
                "look" if finished => {
                    let look = numbers(value);
                    save.look = look.map_or([0.0; 2], |l: [f64; 2]| l.map(|d| d as f32));
                    look.is_some()
                }
                "home" if finished => {
                    save.home = numbers(value).map(DVec3::from_array);
                    save.home.is_some()
                }
                "wounds" => {
                    save.wounds = wounds(value);
                    save.wounds.is_some()
                }
                "change" => {
                    changes += 1;
                    let known = change(value);
                    if let Some((id, how)) = known {
                        save.edits.set(id, Some(how));
                    } else {
                        save.lost += 1;
                    }
                    known.is_some()
                }
                // Without the end of the line, a number is another number.
                "orb" if finished => {
                    changes += 1;
                    orb(value, &mut save.power)
                }
                "district" if finished => {
                    changes += 1;
                    district(value, &mut save.power)
                }
                "taken" if finished => {
                    changes += 1;
                    save.life.read("taken", value)
                }
                key if finished && Life::KEYS.contains(&key) => save.life.read(key, value),
                "end" => {
                    end = value.parse::<usize>().ok();
                    end == Some(changes)
                }
                _ => false,
            };
            whole &= sound;
        }
        match generator {
            Some(g) if g > GENERATOR => Found::Newer,
            Some(g) if g < GENERATOR => Found::Older(save),
            Some(_) if whole && titled && end.is_some() => Found::Whole(save),
            _ => Found::Damaged(save),
        }
    }

    /// Reads a file wherever it is, for pictures.
    pub fn from_file(path: &Path) -> Found {
        match fs::read(path) {
            // One bad byte costs one line.
            Ok(bytes) => Save::read(&String::from_utf8_lossy(&bytes)),
            Err(e) if e.kind() == ErrorKind::NotFound => Found::Nothing,
            Err(_) => Found::Unreadable,
        }
    }
}

/// Keeps the file up to date, on a thread of its own, because a disk can take its time.
pub struct Keeper {
    /// None for a visit that leaves no trace.
    folder: Option<PathBuf>,
    writer: Option<(mpsc::Sender<String>, JoinHandle<()>)>,
    /// The last attempt to write failed.
    failed: Arc<AtomicBool>,
}

impl Keeper {
    /// Reads what is there. Afterwards `is_saving` says whether it will be replaced.
    pub fn open(folder: &Path) -> (Keeper, Found) {
        let mut keeper = Keeper::none();
        keeper.folder = Some(folder.to_owned());
        let found = Save::from_file(&folder.join(FILE));
        let safe = match found {
            // Only the city will be kept of an early one.
            Found::Whole(ref s) if s.early => keeper.keep_copy(),
            Found::Nothing | Found::Whole(_) => true,
            Found::Damaged(_) | Found::Older(_) => keeper.keep_copy(),
            Found::Newer | Found::Unreadable => false,
        };
        if safe {
            keeper.start();
        }
        (keeper, found)
    }

    /// One that never writes anything.
    pub fn none() -> Keeper {
        Keeper { folder: None, writer: None, failed: Arc::default() }
    }

    fn start(&mut self) {
        let Some(folder) = self.folder.clone() else { return };
        let (send, receive) = mpsc::channel::<String>();
        let failed = self.failed.clone();
        let mut known = fs::read(folder.join(FILE)).ok();
        let thread = std::thread::spawn(move || {
            while let Ok(mut text) = receive.recv() {
                // Another program may have it open for a moment.
                let done = (0..10).any(|n| {
                    std::thread::sleep(std::time::Duration::from_millis(if n > 0 { 100 } else { 0 }));
                    // Only the newest matters.
                    text = receive.try_iter().last().unwrap_or(std::mem::take(&mut text));
                    replace(&folder, &text, &mut known).is_ok()
                });
                failed.store(!done, Ordering::Relaxed);
            }
        });
        self.writer = Some((send, thread));
    }

    pub fn is_saving(&self) -> bool {
        self.writer.is_some()
    }

    pub fn has_failed(&self) -> bool {
        self.failed.load(Ordering::Relaxed)
    }

    /// Hands over a new version. It is written as soon as the last one is.
    pub fn put(&self, save: &Save) {
        if let Some((send, _)) = &self.writer {
            let _ = send.send(save.write());
        }
    }

    /// Waits until everything handed over is written, and stops.
    fn finish(&mut self) {
        if let Some((send, thread)) = self.writer.take() {
            drop(send);
            let _ = thread.join();
        }
    }

    /// Lets a new story start in the file, and keeps the old one as a copy. False if it could not be
    /// kept. Then nothing was done.
    pub fn begin_again(&mut self) -> bool {
        let was_saving = self.is_saving();
        self.finish();
        let gone = |f: &PathBuf| matches!(fs::symlink_metadata(f.join(FILE)), Err(e) if e.kind() == ErrorKind::NotFound);
        // While the newest version cannot be written, a copy would not have what was done last.
        let safe = self.folder.as_ref().is_none_or(gone) || !self.has_failed() && self.keep_copy();
        if safe || was_saving {
            self.start();
        }
        safe
    }

    fn keep_copy(&self) -> bool {
        self.folder.as_ref().is_some_and(|f| keep_copy(f))
    }
}

impl Drop for Keeper {
    fn drop(&mut self) {
        self.finish();
    }
}

/// Copies the file to a name that is still free. Nothing may be written if this fails.
fn keep_copy(folder: &Path) -> bool {
    for n in 1..1000 {
        let to = folder.join(format!("city-copy-{n}.txt"));
        let made = OpenOptions::new().write(true).create_new(true).open(&to);
        let mut copy = match made {
            Ok(file) => file,
            Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
            Err(_) => return false,
        };
        let kept = File::open(folder.join(FILE))
            .and_then(|mut file| io::copy(&mut file, &mut copy))
            .and_then(|_| copy.sync_all())
            .is_ok();
        if !kept {
            drop(copy);
            let _ = fs::remove_file(to);
        }
        return kept;
    }
    false
}

/// `known` is what the file held when we last read or wrote it.
fn replace(folder: &Path, text: &str, known: &mut Option<Vec<u8>>) -> io::Result<()> {
    // The game can run twice, and people put older saves back while it runs.
    match fs::read(folder.join(FILE)) {
        Ok(now) if known.as_ref() != Some(&now) => {
            if !keep_copy(folder) {
                return Err(ErrorKind::Other.into());
            }
            // One copy is enough, however often the rest has to be tried.
            *known = Some(now);
        }
        Err(e) if e.kind() != ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    let new = folder.join("city.new");
    let mut file = File::create(&new)?;
    file.write_all(text.as_bytes())?;
    // Or the new name could reach the disk before the contents do.
    file.sync_all()?;
    drop(file);
    fs::rename(new, folder.join(FILE))?;
    *known = Some(text.into());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::log;

    fn some() -> Save {
        let mut s = Save { feet: Some(DVec3::new(1_109_741.25, -0.0001, 14.5)), look: [-6.25, 9.0], wounds: Some([1, 2]), ..Save::default() };
        s.life = Life { warmth: 0.5, likeness: 3, pack: [1, 2, 0], notes: 3, ember: true, attention: 0.25, mendings: 2, ..Life::default() };
        s.life.taken.insert(([5980, 0, 0], 4));
        s.home = Some(DVec3::new(-3.0, 14_060.0, 3_031_040.125));
        let at = |x, z| IVec3::new(x, -1, z);
        for (cell, kind, place, how) in [
            (at(5991, 1), Kind::Drawbridge, 0, Change::Lowered),
            (at(5991, -2), Kind::Gatehouse, 0, Change::Sealed),
            (at(5990, 0), Kind::Statue, 7, Change::Broken),
            (at(5980, 0), Kind::Statue, 0, Change::Broken),
        ] {
            s.edits.set(PartId { cell, part: kind.part(place) }, Some(how));
        }
        let district = |number| District { side: 0, hall: 0, storey: 0, number };
        assert!(s.power.restore_orb(Orb { side: 0, hall: 0, storey: 0, reach: 0 }, Some(1.25)));
        assert!(s.power.restore(district(3), None) && s.power.restore(district(12), Some(0.375)));
        s
    }

    fn folder(name: &str) -> PathBuf {
        // Beside the test program, and not the player's.
        let f = log::folder().unwrap().join(format!("save-{name}"));
        let _ = fs::remove_dir_all(&f);
        fs::create_dir_all(&f).unwrap();
        f
    }

    fn files(f: &Path) -> Vec<String> {
        let mut all: Vec<_> = fs::read_dir(f).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
        all.sort();
        all
    }

    #[test]
    fn it_survives_being_written_and_read() {
        let s = some();
        let Found::Whole(r) = Save::read(&s.write()) else { panic!("{}", s.write()) };
        assert_eq!(r.write(), s.write());
        assert_eq!(r.life, s.life);
        assert!(r.feet.unwrap().distance(s.feet.unwrap()) < 1e-3 && r.home.unwrap().distance(s.home.unwrap()) < 1e-3);
        assert_eq!((r.look, r.wounds, r.edits.len(), r.lost), (s.look, s.wounds, 4, 0));
        assert!(matches!(Save::read(&Save::default().write()), Found::Whole(_)), "an empty one is a save too");
        // Edited by hand: other line endings, spaces, and nothing after the last line.
        let by_hand = s.write().replace("\r\n", "\n").replace(" = ", "=");
        assert!(matches!(Save::read(by_hand.trim_end()), Found::Whole(_)));
    }

    #[test]
    fn what_became_of_the_light_is_in_it_too() {
        let s = some();
        let r = Save::read(&s.write()).save().unwrap();
        assert_eq!(r.power.parts(), s.power.parts());
        assert_eq!((r.power.parts().0.len(), r.power.parts().1.len()), (2, 1));
        // An orb that is dark has more to it than one line.
        let dark = s.write().replace("orb = 0 0 0 0 1.250000", "orb = 0 0 0 0 dark");
        let Found::Whole(mut r) = Save::read(&dark) else { panic!("{dark}") };
        r.power.sleep(700.0);
        assert!(r.power.parts().0.iter().filter(|d| d.1.is_none()).count() > 5);
        // A save from before there were any.
        let old = "cubit save 1\r\ngenerator = 1\r\nchange = 5991 -1 1 drawbridge 0 let-down\r\nend = 1\r\n";
        assert!(matches!(Save::read(old), Found::Whole(s) if s.edits.len() == 1 && s.power.is_untouched()));
        // And what nobody could have written is a damaged one.
        for bad in ["district = 0 0 0 3 1.5", "district = 9 0 0 3 lost", "orb = 0 0 0 0 -1", "orb = 0 0 0 0 nan", "district = 0 0 0 99999999999 lost"] {
            let text = format!("cubit save 2\ngenerator = 1\n{bad}\nend = 1\n");
            assert!(matches!(Save::read(&text), Found::Damaged(s) if s.power.is_untouched()), "{bad}");
        }
    }

    /// A crash or a full disk can cut a file anywhere.
    #[test]
    fn cut_anywhere_it_keeps_every_change_that_is_still_there() {
        let text = some().write();
        let changes: Vec<usize> = text.match_indices("change = ").map(|(i, _)| i + text[i..].find("\r\n").unwrap()).collect();
        for cut in 0..text.len() {
            let found = Save::read(&text[..cut]);
            let whole = matches!(found, Found::Whole(_));
            let s = found.save().unwrap();
            assert_eq!(s.edits.len(), changes.iter().filter(|end| **end <= cut).count(), "cut at {cut}");
            assert_eq!(whole, cut > text.trim_end().len() - 1, "cut at {cut}");
            // Nothing is ever half a number.
            assert!(s.feet.is_none_or(|f| f.distance(some().feet.unwrap()) < 1e-3), "cut at {cut}: {:?}", s.feet);
            assert!(s.home.is_none_or(|f| f.distance(some().home.unwrap()) < 1e-3), "cut at {cut}: {:?}", s.home);
            assert!(s.wounds.is_none_or(|w| w == [1, 2]));
        }
    }

    #[test]
    fn one_bad_byte_costs_one_line() {
        let bytes = some().write().into_bytes();
        let f = folder("bytes");
        for i in 0..bytes.len() {
            let mut bad = bytes.clone();
            bad[i] = 0xff;
            fs::write(f.join(FILE), bad).unwrap();
            let s = Save::from_file(&f.join(FILE)).save().unwrap();
            // Where a line ended, it joins two of them.
            let least = if bytes[i] == b'\n' { 2 } else { 3 };
            assert!(s.edits.len() >= least, "byte {i}");
        }
        // Nonsense of every other kind.
        for text in ["", "\0\0\0", "cubit save 1", "cubit save -1", "=", "change", "change = ", "change = 1 2 3 4 5 6 7", "end = x", "feet = nan 0 0\n", "feet = 1e300 0 0\n"] {
            let s = Save::read(text);
            assert!(matches!(&s, Found::Damaged(d) if d.edits.is_empty() && d.feet.is_none()), "{text:?} {s:?}");
        }
    }

    #[test]
    fn what_this_city_does_not_have_is_not_believed() {
        let text = some().write();
        for (from, to) in [("5991 -1 1 drawbridge", "5991 -1 -1 drawbridge"), ("statue 7 broken", "statue 7 sealed"), ("statue 7", "statue 9"), ("5990", "2147483647")] {
            let Found::Damaged(s) = Save::read(&text.replace(from, to)) else { panic!("{to}") };
            assert_eq!((s.edits.len(), s.lost), (3, 1), "{to}");
        }
    }

    #[test]
    fn the_newest_version_ends_in_the_file_and_nothing_else_is_left() {
        let f = folder("writes");
        let (keeper, found) = Keeper::open(&f);
        assert!(matches!(found, Found::Nothing) && keeper.is_saving());
        let mut s = some();
        for i in 0..50 {
            s.look[0] = i as f32;
            keeper.put(&s);
        }
        drop(keeper);
        assert_eq!(files(&f), ["city.txt"]);
        let Found::Whole(r) = Save::from_file(&f.join(FILE)) else { panic!() };
        assert_eq!(r.look[0], 49.0);
        // Opening a good one makes no copies.
        drop(Keeper::open(&f));
        assert_eq!(files(&f), ["city.txt"]);
    }

    #[test]
    fn what_cannot_be_read_is_never_overwritten() {
        // A file from a newer program or city.
        let newer = format!("save {}", FORMAT + 1);
        for (from, to) in [(format!("save {FORMAT}").as_str(), newer.as_str()), ("generator = 1", "generator = 2")] {
            let f = folder("newer");
            let text = some().write().replace(from, to);
            fs::write(f.join(FILE), &text).unwrap();
            let (keeper, found) = Keeper::open(&f);
            assert!(matches!(found, Found::Newer) && !keeper.is_saving());
            keeper.put(&Save::default());
            drop(keeper);
            assert_eq!(fs::read_to_string(f.join(FILE)).unwrap(), text);
            assert_eq!(files(&f), ["city.txt"]);
        }
        // Something there that is no file stands for every other reason not to get at it.
        let f = folder("unreadable");
        fs::create_dir(f.join(FILE)).unwrap();
        let (mut keeper, found) = Keeper::open(&f);
        assert!(matches!(found, Found::Unreadable) && !keeper.is_saving());
        keeper.put(&some());
        assert!(!keeper.begin_again() && !keeper.is_saving(), "not even when asked to begin again");
        keeper.put(&some());
        drop(keeper);
        assert!(f.join(FILE).is_dir());
        assert_eq!(files(&f), ["city.txt"]);
    }

    #[test]
    fn a_damaged_or_older_one_is_copied_before_it_is_replaced() {
        let f = folder("copies");
        let text = some().write();
        let damaged = text.replace("drawbridge", "drawbrid");
        let older = text.replace("generator = 1", "generator = 0");
        for (i, old) in [&damaged, &older, &damaged].into_iter().enumerate() {
            fs::write(f.join(FILE), old).unwrap();
            let (keeper, found) = Keeper::open(&f);
            assert!(keeper.is_saving());
            keeper.put(&found.save().unwrap());
            drop(keeper);
            assert_eq!(&fs::read_to_string(f.join(format!("city-copy-{}.txt", i + 1))).unwrap(), old, "each has a name of its own");
            assert!(matches!(Save::from_file(&f.join(FILE)), Found::Whole(_)));
        }
        // No name is free: then it stays as it is.
        (1..1000).for_each(|n| fs::write(f.join(format!("city-copy-{n}.txt")), "").unwrap());
        fs::write(f.join(FILE), &damaged).unwrap();
        let (keeper, found) = Keeper::open(&f);
        assert!(matches!(found, Found::Damaged(_)) && !keeper.is_saving());
        keeper.put(&Save::default());
        drop(keeper);
        assert_eq!(fs::read_to_string(f.join(FILE)).unwrap(), damaged);
    }

    /// The game was started twice, or someone put an older save back while it ran.
    #[test]
    fn what_somebody_else_wrote_is_copied_before_it_is_replaced() {
        let f = folder("twice");
        let (one, _) = Keeper::open(&f);
        let (two, _) = Keeper::open(&f);
        one.put(&some());
        drop(one);
        two.put(&Save::default());
        two.put(&Save::default());
        drop(two);
        assert_eq!(fs::read_to_string(f.join("city-copy-1.txt")).unwrap(), some().write());
        assert_eq!(files(&f), ["city-copy-1.txt", "city.txt"]);
        // When that cannot be done, what is there stays.
        fs::remove_file(f.join("city-copy-1.txt")).unwrap();
        let (keeper, _) = Keeper::open(&f);
        fs::write(f.join(FILE), some().write()).unwrap();
        (1..1000).for_each(|n| fs::write(f.join(format!("city-copy-{n}.txt")), "").unwrap());
        keeper.put(&Save::default());
        drop(keeper);
        assert_eq!(fs::read_to_string(f.join(FILE)).unwrap(), some().write());
    }

    #[test]
    fn a_file_that_cannot_be_replaced_is_copied_only_once() {
        let f = folder("once");
        let (keeper, _) = Keeper::open(&f);
        fs::write(f.join(FILE), some().write()).unwrap();
        fs::create_dir(f.join("city.new")).unwrap();
        keeper.put(&Save::default());
        drop(keeper);
        assert_eq!(files(&f), ["city-copy-1.txt", "city.new", "city.txt"]);
    }

    /// Otherwise the copy would be of an older state, and the last changes nowhere.
    #[test]
    fn nothing_begins_again_while_the_last_changes_are_not_written() {
        let f = folder("stuck");
        let (mut keeper, _) = Keeper::open(&f);
        keeper.put(&Save::default());
        keeper.finish();
        keeper.start();
        // In the way of every new version.
        fs::create_dir(f.join("city.new")).unwrap();
        keeper.put(&some());
        assert!(!keeper.begin_again() && keeper.has_failed() && keeper.is_saving());
        fs::remove_dir(f.join("city.new")).unwrap();
        keeper.put(&some());
        assert!(keeper.begin_again());
        assert_eq!(fs::read_to_string(f.join("city-copy-1.txt")).unwrap(), some().write());
    }

    #[test]
    fn a_visit_without_a_folder_leaves_nothing() {
        let mut k = Keeper::none();
        k.put(&some());
        assert!(k.begin_again() || !k.is_saving());
        assert!(!k.is_saving() && !k.has_failed());
    }
}
