//! Going somewhere else by cage: the sheet on which you choose where, and the sleep on the way.
//!
//! What can be chosen comes from `stops.rs` alone, so there is no way to ask for a place that does
//! not exist.

use cubit_render::{Align, Face, Page, INK, PAPER};
use cubit_world::city::{truth, DEEP, GATE_HALL, LAST_HALL, STONES};
use cubit_world::rng::Rng;
use cubit_world::stops::{corner, stop_foot, Row, Stop, DEEPEST, HIGHEST};
use cubit_world::STADION;
use winit::keyboard::KeyCode;

pub const SIDES: [&str; 4] = ["East", "North", "West", "South"];

/// Seconds until the eyes are shut, and the time they take to open again.
const SHUTS: f32 = 0.8;
const OPENS: f32 = 1.4;
/// Nobody sleeps longer than this, even if the place is not complete yet.
pub const MOST: f32 = 30.0;

/// Kilometres from one stop to another, straight through the city.
pub fn distance(a: Stop, b: Stop) -> f64 {
    let at = |s| truth(stop_foot(s).expect("only real stops are ever chosen"));
    at(a).distance(at(b)) / 1000.0
}

/// How long you sleep through so many kilometres, in seconds.
pub fn sleep(km: f64) -> f32 {
    2.0 + 6.0 * (km / 2220.0).sqrt() as f32
}

/// Whole numbers, with commas where the thousands are.
fn grouped(n: i64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, d) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(d);
    }
    out
}

/// Short distances get a decimal.
fn kilometres(km: f64) -> String {
    if km < 10.0 { format!("{km:.1} km") } else { format!("{} km", grouped(km.round() as i64)) }
}

fn has_gate(hall: i32) -> bool {
    hall % GATE_HALL == 0
}

/// A hall, counted from the middle one as you see them on your way in.
fn hall_name(hall: i32) -> String {
    match hall {
        0 => "the middle one".into(),
        1.. => format!("{hall} to the left"),
        _ => format!("{} to the right", -hall),
    }
}

fn level_name(level: i32) -> String {
    match level {
        0 => "street level".into(),
        1.. => format!("storey {level}"),
        _ => STONES[(-1 - level) as usize].into(),
    }
}

/// Where a stop is, in three lines for somebody who has never seen a plan of the city.
fn describe(s: Stop) -> [String; 3] {
    let side = SIDES[s.side as usize];
    let hall = match s.hall {
        0 => "the middle hall".into(),
        h => {
            let (many, way) = (h.abs(), if h > 0 { "left" } else { "right" });
            format!("{many} hall{} {way} of the middle one", if many == 1 { "" } else { "s" })
        }
    };
    let gate = if s.level == 0 && has_gate(s.hall) { ", which has a gate" } else { "" };
    let up = stop_foot(s).map_or(0.0, |f| f.y / 1000.0);
    let height = match s.level {
        0 => "On the lowest street, where the gates are".into(),
        1.. => format!("Storey {} of {HIGHEST}, {} above the gates", s.level, kilometres(up)),
        deep => {
            let stone = STONES[(-1 - deep) as usize];
            format!("In {stone}, foundation {} of {}, {} down", -deep, DEEP.len(), kilometres(-up))
        }
    };
    let far = format!("{} inward, {} from the outer wall", stadia(s.g), kilometres(s.g as f64 * STADION / 1000.0));
    [format!("{side} side, {hall}{gate}"), height, far]
}

fn stadia(n: i32) -> String {
    format!("{} {}", grouped(n as i64), if n == 1 { "stadion" } else { "stadia" })
}

/// The same in few words, for the log.
pub fn brief(s: Stop) -> String {
    format!("{} side, hall {}, {}, {} in", SIDES[s.side as usize].to_lowercase(), s.hall, level_name(s.level), stadia(s.g))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Line {
    Side,
    Hall,
    Height,
    Inward,
    Go,
    Corner,
    Wherever,
    Stay,
}

const LINES: [Line; 8] = [Line::Side, Line::Hall, Line::Height, Line::Inward, Line::Go, Line::Corner, Line::Wherever, Line::Stay];

/// What has to happen after something was pressed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Nothing,
    Close,
    Go(Stop),
}

pub struct Sheet {
    here: Stop,
    side: i32,
    hall: i32,
    level: i32,
    /// Stadia inward, as they were asked for. The stop nearest to that is taken, so that passing
    /// through a short hall does not forget how far in you wanted to be.
    inward: i32,
    line: usize,
    /// The slider being dragged.
    held: Option<usize>,
    /// What the wheel has turned and was not yet a whole notch.
    turned: f64,
    mouse: [f32; 2],
    luck: Rng,
}

/// Where things are, in pixels.
struct Layout {
    /// Pixels in a unit. The page is drawn on a window 900 units high.
    unit: f32,
    page: [f32; 4],
    lines: [[f32; 4]; LINES.len()],
    /// What is chosen, in words.
    words: [f32; 4],
    /// Left and right end of every slider.
    bar: [f32; 2],
    /// Left and right end of the names of the sides.
    sides: [f32; 2],
}

const WIDE: f32 = 680.0;
const TALL: f32 = 770.0;
const ROW: f32 = 42.0;

impl Layout {
    fn new([w, h]: [f32; 2]) -> Layout {
        let unit = (h / 900.0).min(w / (WIDE + 60.0));
        let (left, top) = ((w - WIDE * unit) * 0.5, (h - TALL * unit) * 0.5);
        let page = [left, top, left + WIDE * unit, top + TALL * unit];
        let (from, to) = (left + 30.0 * unit, page[2] - 30.0 * unit);
        let mut y = top + 168.0 * unit;
        let mut words = [from, 0.0, to, 0.0];
        let lines = LINES.map(|line| {
            if line == Line::Go {
                // What was chosen so far is written out before you go there.
                (words[1], words[3]) = (y + 16.0 * unit, y + 176.0 * unit);
                y = words[3] + 16.0 * unit;
            }
            let rect = [from, y, to, y + ROW * unit];
            y = rect[3];
            rect
        });
        let inner = from + 108.0 * unit;
        Layout { unit, page, lines, words, bar: [inner, to - 196.0 * unit], sides: [inner, to - 12.0 * unit] }
    }

    fn line_at(&self, [x, y]: [f32; 2]) -> Option<usize> {
        self.lines.iter().position(|r| x >= r[0] && x < r[2] && y >= r[1] && y < r[3])
    }
}

impl Sheet {
    /// `here` is the cage you stand at, `mouse` where the pointer is, and `luck` any number.
    pub fn new(here: Stop, mouse: [f32; 2], luck: u64) -> Sheet {
        let luck = Rng::at(glam::IVec3::new(here.g, luck as i32, (luck >> 32) as i32), luck);
        Sheet { here, side: here.side, hall: here.hall, level: here.level, inward: here.g, line: 0, held: None, turned: 0.0, mouse, luck }
    }

    fn row(&self) -> Row {
        Row::of(self.side, self.level, self.hall).expect("these three are kept where there are halls")
    }

    /// The stop all the choices add up to.
    pub fn chosen(&self) -> Stop {
        self.row().stop(self.row().index(self.inward))
    }

    /// A slider's lowest value, and how many steps it has.
    fn range(&self, line: Line) -> Option<(i32, i32)> {
        match line {
            Line::Hall => Some((-LAST_HALL, 2 * LAST_HALL)),
            Line::Height => Some((DEEPEST, HIGHEST - DEEPEST)),
            Line::Inward => Some((0, self.row().len() - 1)),
            _ => None,
        }
    }

    fn get(&self, line: Line) -> i32 {
        match line {
            // To the left on the sheet is to the left in the city.
            Line::Hall => -self.hall,
            Line::Height => self.level,
            _ => self.row().index(self.inward),
        }
    }

    fn set(&mut self, line: Line, value: i32) {
        let Some((least, steps)) = self.range(line) else { return };
        let value = value.clamp(least, least + steps);
        match line {
            Line::Hall => self.hall = -value,
            Line::Height => self.level = value,
            _ if value != self.get(line) => self.inward = self.row().stop(value).g,
            _ => {}
        }
    }

    /// Whether a line does anything at the moment.
    fn works(&self, line: Line) -> bool {
        match line {
            Line::Go => self.chosen() != self.here,
            Line::Corner => self.hall != 0,
            _ => true,
        }
    }

    fn nudge(&mut self, steps: i32) {
        match LINES[self.line] {
            Line::Side => self.side = (self.side + steps.signum()).rem_euclid(4),
            line if self.range(line).is_some() => self.set(line, self.get(line) + steps),
            _ => {}
        }
    }

    fn choose(&mut self) -> Act {
        let line = LINES[self.line];
        if !self.works(line) {
            return Act::Nothing;
        }
        match line {
            Line::Go => return Act::Go(self.chosen()),
            Line::Stay => return Act::Close,
            Line::Wherever => {
                let mut to = self.here;
                while to == self.here {
                    to = Stop::any(&mut self.luck);
                }
                return Act::Go(to);
            }
            Line::Corner => (self.side, self.hall) = corner(self.side, self.hall),
            // That was the choice. On to the next thing to do.
            _ => self.line = LINES.iter().position(|l| *l == Line::Go).unwrap(),
        }
        Act::Nothing
    }

    /// `fast` takes ten steps at once.
    pub fn key(&mut self, code: KeyCode, repeat: bool, fast: bool) -> Act {
        let steps = if fast { 10 } else { 1 };
        match code {
            KeyCode::ArrowUp | KeyCode::KeyW => self.line = (self.line + LINES.len() - 1) % LINES.len(),
            KeyCode::ArrowDown | KeyCode::KeyS => self.line = (self.line + 1) % LINES.len(),
            KeyCode::ArrowLeft | KeyCode::KeyA => self.nudge(-steps),
            KeyCode::ArrowRight | KeyCode::KeyD => self.nudge(steps),
            _ if repeat => {}
            KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Space => return self.choose(),
            KeyCode::Escape | KeyCode::KeyE => return Act::Close,
            _ => {}
        }
        Act::Nothing
    }

    fn slide(&mut self, layout: &Layout) {
        let Some(line) = self.held.map(|i| LINES[i]) else { return };
        let Some((least, steps)) = self.range(line) else { return };
        let share = ((self.mouse[0] - layout.bar[0]) / (layout.bar[1] - layout.bar[0])).clamp(0.0, 1.0);
        self.set(line, least + (share * steps as f32).round() as i32);
    }

    pub fn point(&mut self, at: [f32; 2], size: [f32; 2]) {
        let layout = Layout::new(size);
        self.mouse = at;
        if self.held.is_none() {
            self.line = layout.line_at(at).unwrap_or(self.line);
        }
        self.slide(&layout);
    }

    pub fn press(&mut self, size: [f32; 2]) -> Act {
        let layout = Layout::new(size);
        let Some(line) = layout.line_at(self.mouse) else { return Act::Nothing };
        self.line = line;
        match LINES[line] {
            Line::Side => {
                let [from, to] = layout.sides;
                let share = (self.mouse[0] - from) / (to - from);
                if share >= 0.0 {
                    self.side = ((share * 4.0) as i32).min(3);
                }
                Act::Nothing
            }
            l if self.range(l).is_some() => {
                // A click on the name is not a click on the slider, and neither is one on the number.
                let edge = 14.0 * layout.unit;
                if self.mouse[0] > layout.bar[0] - edge && self.mouse[0] < layout.bar[1] + edge {
                    self.held = Some(line);
                    self.slide(&layout);
                }
                Act::Nothing
            }
            _ => self.choose(),
        }
    }

    pub fn release(&mut self) {
        self.held = None;
    }

    /// The wheel is for the last few steps, which are finer than a hand on a slider.
    pub fn wheel(&mut self, notches: f64, fast: bool) {
        if self.held.is_none() {
            // Some wheels turn in small parts of a notch, and sideways is none at all.
            self.turned += notches;
            let whole = self.turned.trunc();
            self.turned -= whole;
            self.nudge(whole as i32 * if fast { 10 } else { 1 });
        }
    }

    fn hint(&self) -> String {
        match LINES[self.line] {
            Line::Side => "The city is a cube. Every side has three gates.".into(),
            Line::Hall if has_gate(self.hall) && self.level == 0 => "This hall begins at a gate. Left and right are as you come in.".into(),
            Line::Hall => "Halls lie side by side and lead inward. Left and right are as you come in.".into(),
            Line::Height => format!("{HIGHEST} more streets lie above the lowest one, and twelve foundations below."),
            Line::Inward => "A stadion is 185 metres. The gates are at 0, and the light is at the other end.".into(),
            Line::Go if !self.works(Line::Go) => "You are there already. Choose another place first.".into(),
            Line::Go => "You sleep on the way.".into(),
            Line::Corner if self.hall == 0 => "The middle hall meets no other. It ends at the open centre.".into(),
            Line::Corner => "Every other hall ends where one from the next side does. This chooses that one.".into(),
            Line::Wherever => "You find out where when you wake up.".into(),
            Line::Stay => String::new(),
        }
    }

    pub fn page(&self, size: [f32; 2]) -> Page {
        let mut p = Page::default();
        let Layout { unit: u, page: [l, t, r, b], lines, words: [wl, wt, wr, wb], bar, sides } = Layout::new(size);
        let thin = (1.3 * u).max(1.0);
        let middle = (l + r) * 0.5;

        // The same sheet as the menu's.
        p.tone([l + 12.0 * u, t + 12.0 * u, r + 12.0 * u, b + 12.0 * u], INK, [0.75, 0.75], (4.5 * u).max(3.0));
        p.paper([l, t, r, b]);
        p.frame([l, t, r, b], INK, (3.0 * u).max(1.0));
        p.frame([l + 7.0 * u, t + 7.0 * u, r - 7.0 * u, b - 7.0 * u], INK, thin);
        p.text([middle, t + 76.0 * u], "Where to?", Face::Capitals, 56.0 * u, Align::Middle, INK);
        p.tone([l + 150.0 * u, t + 92.0 * u, middle, t + 97.0 * u], INK, [0.0, 0.9], (4.0 * u).max(3.0));
        p.tone([middle, t + 92.0 * u, r - 150.0 * u, t + 97.0 * u], INK, [0.9, 0.0], (4.0 * u).max(3.0));
        let [side, height, _] = describe(self.here);
        p.text([middle, t + 126.0 * u], &format!("You are here: {side}."), Face::Italic, 20.0 * u, Align::Middle, INK);
        p.text([middle, t + 149.0 * u], &format!("{height}."), Face::Italic, 20.0 * u, Align::Middle, INK);

        let to = self.chosen();
        for (i, (line, rect)) in LINES.into_iter().zip(lines).enumerate() {
            // Printed the other way around where you are, and pale where nothing can be done.
            let here = i == self.line;
            let (ink, paper) = if here { (PAPER, INK) } else { (INK, PAPER) };
            if here {
                p.flat(rect, INK, 1.0);
            }
            let ink = if self.works(line) { ink } else { std::array::from_fn(|i| 0.45 * ink[i] + 0.55 * paper[i]) };
            let foot = rect[1] + 29.0 * u;
            let mut write = |x: f32, text: &str, align| p.text([x, foot], text, Face::Roman, 26.0 * u, align, ink);
            let (left, right) = (rect[0] + 12.0 * u, rect[2] - 12.0 * u);
            let value = match line {
                Line::Side => {
                    write(left, "Side", Align::Left);
                    let step = (sides[1] - sides[0]) / 4.0;
                    for (n, name) in SIDES.into_iter().enumerate() {
                        let from = sides[0] + step * n as f32;
                        let chosen = n as i32 == self.side;
                        p.text([from + step * 0.5, foot], name, Face::Roman, 26.0 * u, Align::Middle, ink);
                        if chosen {
                            p.frame([from + 6.0 * u, rect[1] + 6.0 * u, from + step - 6.0 * u, rect[3] - 6.0 * u], ink, (2.0 * u).max(1.0));
                        }
                    }
                    continue;
                }
                Line::Go => {
                    write(middle, "Go", Align::Middle);
                    continue;
                }
                Line::Corner => {
                    write(middle, "Around the corner", Align::Middle);
                    continue;
                }
                Line::Wherever => {
                    write(middle, "Wherever it goes", Align::Middle);
                    continue;
                }
                Line::Stay => {
                    write(middle, "Stay here", Align::Middle);
                    continue;
                }
                Line::Hall => {
                    write(left, "Hall", Align::Left);
                    hall_name(self.hall)
                }
                Line::Height => {
                    write(left, "Height", Align::Left);
                    level_name(self.level)
                }
                Line::Inward => {
                    write(left, "Inward", Align::Left);
                    stadia(to.g)
                }
            };
            write(right, &value, Align::Right);
            let Some((least, steps)) = self.range(line) else { continue };
            let (top, low) = (rect[1] + 14.0 * u, rect[3] - 14.0 * u);
            let place = |v: i32| bar[0] + (bar[1] - bar[0]) * (v - least) as f32 / steps.max(1) as f32;
            // Down and out it is dark, as it is there.
            let dark = match line {
                Line::Hall => [0.25, 0.25],
                Line::Height => [0.95, 0.05],
                _ => [0.8, 0.05],
            };
            p.tone([bar[0], top, bar[1], low], ink, dark, (5.0 * u).max(3.0));
            p.frame([bar[0], top, bar[1], low], ink, thin);
            // Where the gates are.
            let gates: &[i32] = match line {
                Line::Hall => &[-GATE_HALL, 0, GATE_HALL],
                Line::Height => &[0],
                _ => &[],
            };
            for g in gates {
                let x = place(*g);
                p.flat([x - u, top - 5.0 * u, x + u, low + 5.0 * u], ink, 1.0);
            }
            let at = place(self.get(line));
            let knob = [at - 4.5 * u, top - 5.0 * u, at + 4.5 * u, low + 5.0 * u];
            p.flat(knob, paper, 1.0);
            p.frame(knob, ink, (2.0 * u).max(1.0));
        }

        p.frame([wl, wt, wr, wb], INK, thin);
        for (i, text) in describe(to).iter().enumerate() {
            p.text([middle, wt + (34.0 + 30.0 * i as f32) * u], text, Face::Roman, 24.0 * u, Align::Middle, INK);
        }
        p.tone([wl + 60.0 * u, wt + 109.0 * u, wr - 60.0 * u, wt + 113.0 * u], INK, [0.5, 0.5], (4.0 * u).max(3.0));
        let km = distance(self.here, to);
        let far = match to == self.here {
            true => "This is where you are".into(),
            false => format!("{} from here, a sleep of {:.0} seconds", kilometres(km), sleep(km)),
        };
        p.text([middle, wt + 142.0 * u], &far, Face::Italic, 25.0 * u, Align::Middle, INK);
        p.text([middle, b - 24.0 * u], &self.hint(), Face::Italic, 19.0 * u, Align::Middle, INK);
        p
    }
}

/// What is written in the dark while you sleep.
pub fn dream(km: f64, [w, h]: [f32; 2]) -> Page {
    let u = (h / 900.0).min(w / 620.0);
    let mut p = Page::default();
    p.text([w * 0.5, h * 0.5], &kilometres(km), Face::Italic, 34.0 * u, Align::Middle, PAPER);
    p
}

/// What a journey asks of the body.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Turn {
    Nothing,
    /// The eyes are shut. Now is the time to be somewhere else.
    Move,
    /// They begin to open.
    Wake,
    Over,
}

/// On the way from one cage to another.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Journey {
    pub from: Stop,
    pub to: Stop,
    pub km: f64,
    /// Seconds since the eyes began to shut, and since they were shut.
    shuts: f32,
    pub slept: Option<f32>,
    /// How much of the sleep went by until everything around was there.
    pub loaded: Option<f32>,
    opens: Option<f32>,
}

impl Journey {
    pub fn new(from: Stop, to: Stop) -> Journey {
        Journey { from, to, km: distance(from, to), shuts: 0.0, slept: None, loaded: None, opens: None }
    }

    /// Moves on by a frame. Eyes open and shut in `dt`, which slow computers stretch, but sleep takes
    /// as long as it takes: `passed` is the true time.
    pub fn follow(&mut self, dt: f32, passed: f32, settled: bool) -> Turn {
        if let Some(t) = &mut self.opens {
            *t += dt;
            return if *t > OPENS { Turn::Over } else { Turn::Nothing };
        }
        let Some(t) = &mut self.slept else {
            self.shuts += dt;
            if self.shuts < SHUTS + 0.1 {
                return Turn::Nothing;
            }
            self.slept = Some(0.0);
            return Turn::Move;
        };
        *t += passed;
        if settled && self.loaded.is_none() {
            self.loaded = Some(*t);
        }
        if *t > sleep(self.km) && settled || *t > MOST {
            self.opens = Some(0.0);
            return Turn::Wake;
        }
        Turn::Nothing
    }

    /// 1 when the eyes are shut.
    pub fn closed(&self) -> f32 {
        let ease = |x: f32| x.clamp(0.0, 1.0).powi(2) * (3.0 - 2.0 * x.clamp(0.0, 1.0));
        match self.opens {
            Some(t) => 1.0 - ease(t / OPENS),
            None => ease(self.shuts / SHUTS),
        }
    }

    pub fn is_asleep(&self) -> bool {
        self.slept.is_some() && self.opens.is_none()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    const SIZE: [f32; 2] = [1600.0, 900.0];

    fn sheet() -> Sheet {
        Sheet::new(Stop { side: 0, level: 0, hall: 0, g: 1 }, [-1.0; 2], 7)
    }

    fn line(l: Line) -> usize {
        LINES.iter().position(|x| *x == l).unwrap()
    }

    #[test]
    fn it_never_offers_a_place_that_is_not_there() {
        let mut luck = Rng::at(glam::IVec3::ZERO, 8);
        let mut s = sheet();
        let mut seen = HashSet::new();
        let keys = [
            KeyCode::ArrowLeft,
            KeyCode::ArrowRight,
            KeyCode::ArrowRight,
            KeyCode::ArrowUp,
            KeyCode::ArrowDown,
            KeyCode::Enter,
        ];
        for _ in 0..40_000 {
            let act = match luck.below(4) {
                0 => {
                    s.point([luck.range(0.0, SIZE[0]), luck.range(0.0, SIZE[1])], SIZE);
                    if luck.chance(0.5) { s.press(SIZE) } else { Act::Nothing }
                }
                1 => {
                    s.release();
                    s.wheel(luck.range(-3.0, 3.0) as f64, luck.chance(0.5));
                    Act::Nothing
                }
                _ => s.key(keys[luck.below(keys.len() as u32) as usize], false, luck.chance(0.5)),
            };
            let to = if let Act::Go(to) = act { to } else { s.chosen() };
            assert!(stop_foot(to).is_some(), "{to:?}");
            assert!(act != Act::Go(s.here), "there is no journey to where you are");
            seen.insert((to.side, to.level, to.hall));
        }
        assert!(seen.len() > 2000, "only {} halls", seen.len());
    }

    #[test]
    fn everything_can_be_chosen_with_keys() {
        let mut s = sheet();
        let go = |s: &mut Sheet, l: Line| {
            while s.line != line(l) {
                s.key(KeyCode::ArrowDown, false, false);
            }
        };
        go(&mut s, Line::Go);
        assert_eq!(s.key(KeyCode::Enter, false, false), Act::Nothing, "already there");
        go(&mut s, Line::Side);
        s.key(KeyCode::ArrowRight, false, false);
        go(&mut s, Line::Hall);
        s.key(KeyCode::ArrowLeft, false, true);
        s.key(KeyCode::ArrowLeft, false, false);
        assert_eq!(s.chosen(), Stop { side: 1, level: 0, hall: 11, g: 128 }, "left is left");
        go(&mut s, Line::Height);
        for _ in 0..200 {
            s.key(KeyCode::KeyD, true, false);
        }
        assert_eq!(s.chosen().level, 155);
        s.key(KeyCode::Enter, false, false);
        assert_eq!(s.key(KeyCode::Enter, false, false), Act::Go(s.chosen()), "twice Enter is enough");
        go(&mut s, Line::Corner);
        s.key(KeyCode::Enter, false, false);
        assert_eq!((s.chosen().side, s.chosen().hall), (0, -11));
        go(&mut s, Line::Wherever);
        assert!(matches!(s.key(KeyCode::Enter, false, false), Act::Go(to) if to != s.here));
        assert_eq!(s.key(KeyCode::Escape, false, false), Act::Close);
    }

    #[test]
    fn a_short_hall_on_the_way_does_not_change_how_far_in() {
        let mut s = sheet();
        s.line = line(Line::Inward);
        for _ in 0..30 {
            s.key(KeyCode::ArrowRight, false, true);
        }
        let far = s.chosen().g;
        assert!(far > 3000);
        s.line = line(Line::Hall);
        for _ in 0..6 {
            s.key(KeyCode::ArrowLeft, false, true);
        }
        assert!(s.hall == LAST_HALL && s.chosen().g < 430);
        for _ in 0..46 {
            s.key(KeyCode::ArrowRight, false, false);
        }
        assert_eq!((s.hall, s.chosen().g), (0, far));
    }

    #[test]
    fn it_works_with_the_mouse() {
        let mut s = sheet();
        let l = Layout::new(SIZE);
        let y = |x: Line| (l.lines[line(x)][1] + l.lines[line(x)][3]) * 0.5;
        s.point([l.sides[0] + 0.6 * (l.sides[1] - l.sides[0]), y(Line::Side)], SIZE);
        s.press(SIZE);
        assert_eq!(s.side, 2);
        s.point([l.bar[0], y(Line::Height)], SIZE);
        assert_eq!(s.level, 0, "pointing is not pressing");
        s.press(SIZE);
        assert_eq!(s.level, -12);
        s.point([l.bar[1] + 300.0, y(Line::Go)], SIZE);
        assert_eq!((s.level, s.line), (155, line(Line::Height)));
        s.release();
        s.wheel(-1.0, false);
        assert_eq!(s.level, 154);
        for _ in 0..8 {
            s.wheel(-0.25, false);
            s.wheel(0.0, true);
        }
        assert_eq!(s.level, 152, "eight quarters are two");
        s.point([l.page[0] + 100.0, y(Line::Go)], SIZE);
        assert_eq!(s.press(SIZE), Act::Go(s.chosen()));
        s.point([2.0, 2.0], SIZE);
        assert_eq!(s.press(SIZE), Act::Nothing, "beside the page");
    }

    #[test]
    fn it_fits_into_any_window() {
        for size in [[1600.0, 900.0], [3840.0, 2160.0], [640.0, 480.0], [500.0, 1200.0], [3440.0, 1440.0]] {
            let l = Layout::new(size);
            assert!(l.page[0] >= 0.0 && l.page[1] >= 0.0 && l.page[2] <= size[0] && l.page[3] <= size[1], "{size:?}");
            assert!(l.lines[LINES.len() - 1][3] < l.page[3] - 44.0 * l.unit, "no room for the hint");
            assert!(l.lines.windows(2).all(|r| r[0][3] <= r[1][1] + 0.01));
        }
    }

    #[test]
    fn the_distance_is_the_true_one() {
        let at = |side, g| Stop { side, level: 0, hall: 0, g };
        let across = distance(at(0, 1), at(2, 1));
        assert!((across - 2219.0).abs() < 1.0, "{across} km from gate to gate");
        assert!((distance(at(0, 1), at(0, 8)) - 7.0 * 0.185).abs() < 1e-3);
        assert!((sleep(2220.0) - 8.0).abs() < 1e-3);
        assert_eq!((kilometres(1234567.4), kilometres(1.26), grouped(999)), ("1,234,567 km".into(), "1.3 km".into(), "999".into()));
    }

    #[test]
    fn you_sleep_as_long_as_it_takes() {
        let (from, to) = (Stop { side: 0, level: 0, hall: 0, g: 1 }, Stop { side: 2, level: 0, hall: 0, g: 1 });
        // When the place is there, and how long the sleep is then.
        for (ready, least, most) in [(0.0, 7.9, 8.1), (20.0, 19.9, 20.1), (99.0, 29.9, 30.1)] {
            let mut j = Journey::new(from, to);
            let (mut time, mut moves) = (0.0, 0);
            loop {
                let asleep = j.slept.unwrap_or(0.0);
                time += 0.02;
                assert!(time < 40.0);
                match j.follow(0.02, 0.02, asleep >= ready) {
                    Turn::Move => {
                        moves += 1;
                        assert_eq!(j.closed(), 1.0);
                    }
                    Turn::Wake => assert!(j.slept > Some(least) && j.slept < Some(most), "{j:?}"),
                    Turn::Over => break,
                    Turn::Nothing => {}
                }
            }
            assert_eq!((moves, j.closed()), (1, 0.0));
        }
    }
}
