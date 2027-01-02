//! What Esc opens. The city stands still behind it, and shows at once what a setting does.

use crate::keys::{Action, Bound, Input, Keys};
use crate::settings::{Setting, Settings};
use cubit_render::{Align, Face, Page, DIM, GOLD, PALE};
use winit::keyboard::KeyCode;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Row {
    Continue,
    Set(Setting),
    /// To the other leaf.
    Keys,
    Restore,
    Quit,
    /// Everything you changed is undone. Asks once more.
    Again,
    Key(Action),
    RestoreKeys,
    Back,
}

/// Rows, each with the heading above it.
type Rows = &'static [(Option<&'static str>, Row)];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leaf {
    Settings,
    Keys,
}

impl Leaf {
    fn rows(self) -> Rows {
        match self {
            Leaf::Settings => &[
                (None, Row::Continue),
                (Some("Picture"), Row::Set(Setting::Brightness)),
                (None, Row::Set(Setting::View)),
                (None, Row::Set(Setting::Resolution)),
                (None, Row::Set(Setting::FullScreen)),
                (None, Row::Set(Setting::VSync)),
                (Some("Mouse and keys"), Row::Set(Setting::MouseSpeed)),
                (None, Row::Set(Setting::InvertMouse)),
                (None, Row::Keys),
                (Some("Sound"), Row::Set(Setting::Volume)),
                (None, Row::Restore),
                (None, Row::Quit),
                (None, Row::Again),
            ],
            Leaf::Keys => &[
                (Some("Body"), Row::Key(Action::Forward)),
                (None, Row::Key(Action::Back)),
                (None, Row::Key(Action::Left)),
                (None, Row::Key(Action::Right)),
                (None, Row::Key(Action::Jump)),
                (None, Row::Key(Action::Run)),
                (Some("Hands"), Row::Key(Action::Cage)),
                (None, Row::Key(Action::Lamp)),
                (None, Row::Key(Action::Aim)),
                (None, Row::Key(Action::Break)),
                (None, Row::Key(Action::Seal)),
                (None, Row::Key(Action::LetDown)),
                (None, Row::Key(Action::Rebuild)),
                (None, Row::Key(Action::Mend)),
                (None, Row::Key(Action::Eat)),
                (None, Row::Key(Action::Warm)),
                (None, Row::Key(Action::Look)),
                (Some("Other"), Row::Key(Action::Mute)),
                (None, Row::Key(Action::Leave)),
                (None, Row::Key(Action::Down)),
                (None, Row::RestoreKeys),
                (None, Row::Back),
            ],
        }
    }

    /// Where the first row begins, how tall a row is, a heading, and a gap.
    fn sizes(self) -> [f32; 4] {
        match self {
            Leaf::Settings => [116.0, 38.0, 44.0, 16.0],
            Leaf::Keys => [70.0, 27.8, 33.0, 11.0],
        }
    }
}

/// What has to happen after something was pressed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Nothing,
    Changed,
    Close,
    Quit,
    Again,
}

pub struct Menu {
    leaf: Leaf,
    row: usize,
    /// The slider being dragged.
    held: Option<usize>,
    mouse: [f32; 2],
    /// The choices could not be kept.
    pub unsaved: bool,
    /// Begin again was pressed once.
    sure: bool,
    /// Whatever is pressed next becomes the key for this.
    waiting: Option<Action>,
    /// What became of the last one.
    answer: Option<String>,
}

/// Where things are, in pixels.
struct Layout {
    /// Pixels in a unit. The page is drawn on a window 900 units high.
    unit: f32,
    page: [f32; 4],
    rows: Vec<[f32; 4]>,
    /// Left and right end of every slider.
    bar: [f32; 2],
}

const WIDE: f32 = 560.0;
const TALL: f32 = 858.0;

impl Layout {
    fn new(leaf: Leaf, [w, h]: [f32; 2]) -> Layout {
        let unit = (h / 900.0).min(w / (WIDE + 60.0));
        let left = (w * 0.06).min((w - WIDE * unit) * 0.5);
        let top = (h - TALL * unit) * 0.5;
        let page = [left, top, left + WIDE * unit, top + TALL * unit];
        let [first, tall, over, gap] = leaf.sizes();
        let mut y = top + first * unit;
        let row = |(heading, row): &(Option<&str>, Row)| {
            // Room for a heading, and gaps before the last ones.
            y += unit * if heading.is_some() { over } else if matches!(row, Row::Restore | Row::Again | Row::RestoreKeys) { gap } else { 0.0 };
            let rect = [left + 30.0 * unit, y, page[2] - 30.0 * unit, y + tall * unit];
            y = rect[3];
            rect
        };
        Layout { unit, page, rows: leaf.rows().iter().map(row).collect(), bar: [left + 262.0 * unit, page[2] - 130.0 * unit] }
    }

    fn row_at(&self, [x, y]: [f32; 2]) -> Option<usize> {
        self.rows.iter().position(|r| x >= r[0] && x < r[2] && y >= r[1] && y < r[3])
    }
}

impl Menu {
    /// `mouse` is where the pointer is, in pixels.
    pub fn new(mouse: [f32; 2]) -> Menu {
        Menu { leaf: Leaf::Settings, row: 0, held: None, mouse, unsaved: false, sure: false, waiting: None, answer: None }
    }

    /// Opened at one of its leaves, for a picture.
    pub fn at(leaf: Leaf) -> Menu {
        Menu { leaf, ..Menu::new([-1.0; 2]) }
    }

    fn here(&self) -> Row {
        self.leaf.rows()[self.row].1
    }

    /// Whether the next key is a choice, whatever else it means.
    pub fn is_waiting(&self) -> bool {
        self.waiting.is_some()
    }

    /// To a row, which may be the same.
    fn go(&mut self, row: usize) {
        if row != self.row {
            self.answer = None;
        }
        self.row = row;
        self.sure &= self.here() == Row::Again;
    }

    fn turn_to(&mut self, leaf: Leaf, row: Row) {
        self.leaf = leaf;
        self.go(leaf.rows().iter().position(|r| r.1 == row).unwrap_or(0));
        self.answer = None;
    }

    /// Moves a setting by steps, and a switch to its other side.
    fn nudge(&self, settings: &mut Settings, steps: i32) -> Act {
        let Row::Set(s) = self.here() else { return Act::Nothing };
        let (a, before) = (s.about(), *settings);
        if a.is_switch() {
            settings.toggle(s);
        } else {
            settings.set(s, settings.get(s) + steps * a.step);
        }
        if *settings == before { Act::Nothing } else { Act::Changed }
    }

    fn choose(&mut self, settings: &mut Settings) -> Act {
        match self.here() {
            Row::Continue => return Act::Close,
            Row::Quit => return Act::Quit,
            Row::Again if self.sure => return Act::Again,
            Row::Again => self.sure = true,
            Row::Restore => {
                let keys = settings.keys;
                *settings = Settings::default();
                settings.keys = keys;
                return Act::Changed;
            }
            Row::Set(s) if s.about().is_switch() => return self.nudge(settings, 1),
            Row::Set(_) => {}
            Row::Keys => self.turn_to(Leaf::Keys, Row::Key(Action::Forward)),
            Row::Back => self.turn_to(Leaf::Settings, Row::Keys),
            Row::RestoreKeys => {
                settings.keys = Keys::default();
                self.answer = Some("Every key is what it usually is.".into());
                return Act::Changed;
            }
            Row::Key(a) => (self.waiting, self.answer) = (Some(a), None),
        }
        Act::Nothing
    }

    /// Gives the key that was waited for. Returns `None` if nobody waited for one.
    pub fn bind(&mut self, input: Input, settings: &mut Settings) -> Option<Act> {
        let action = self.waiting?;
        if input == Input::Key(KeyCode::Escape) {
            self.waiting = None;
            return Some(Act::Nothing);
        }
        let bound = settings.keys.bind(action, input);
        self.answer = match bound {
            Bound::Yes => None,
            Bound::Swapped(other) => Some(format!("That was the key for “{}”, which is now {}.", other.about().label, settings.keys.name(other))),
            // Still waiting for one that can be used.
            Bound::No => Some("That one is taken, and cannot be changed. Press another.".into()),
        };
        if bound == Bound::No {
            return Some(Act::Nothing);
        }
        self.waiting = None;
        Some(Act::Changed)
    }

    pub fn key(&mut self, code: KeyCode, repeat: bool, settings: &mut Settings) -> Act {
        if self.is_waiting() {
            // The Enter that asked for it may still be held down.
            return if repeat { Act::Nothing } else { self.bind(Input::Key(code), settings).unwrap_or(Act::Nothing) };
        }
        let rows = self.leaf.rows().len();
        let switch = matches!(self.here(), Row::Set(s) if s.about().is_switch());
        match code {
            KeyCode::ArrowUp | KeyCode::KeyW => self.go((self.row + rows - 1) % rows),
            KeyCode::ArrowDown | KeyCode::KeyS => self.go((self.row + 1) % rows),
            // Held down, a slider slides on, but a switch does not flicker.
            _ if repeat && switch => {}
            KeyCode::ArrowLeft | KeyCode::KeyA => return self.nudge(settings, -1),
            KeyCode::ArrowRight | KeyCode::KeyD => return self.nudge(settings, 1),
            _ if repeat => {}
            KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Space => return self.choose(settings),
            KeyCode::Escape if self.leaf == Leaf::Keys => self.turn_to(Leaf::Settings, Row::Keys),
            KeyCode::Escape => return Act::Close,
            _ => {}
        }
        Act::Nothing
    }

    fn slide(&self, layout: &Layout, settings: &mut Settings) -> Act {
        let Some(Row::Set(s)) = self.held.map(|i| self.leaf.rows()[i].1) else { return Act::Nothing };
        let (a, before) = (s.about(), *settings);
        let share = ((self.mouse[0] - layout.bar[0]) / (layout.bar[1] - layout.bar[0])).clamp(0.0, 1.0);
        let steps = (share * ((a.most - a.least) / a.step) as f32).round() as i32;
        settings.set(s, a.least + steps * a.step);
        if *settings == before { Act::Nothing } else { Act::Changed }
    }

    pub fn point(&mut self, at: [f32; 2], size: [f32; 2], settings: &mut Settings) -> Act {
        let layout = Layout::new(self.leaf, size);
        self.mouse = at;
        if self.held.is_none() && !self.is_waiting() {
            self.go(layout.row_at(at).unwrap_or(self.row));
        }
        self.slide(&layout, settings)
    }

    pub fn press(&mut self, size: [f32; 2], settings: &mut Settings) -> Act {
        if self.waiting.take().is_some() {
            return Act::Nothing;
        }
        let layout = Layout::new(self.leaf, size);
        let Some(row) = layout.row_at(self.mouse) else { return Act::Nothing };
        self.go(row);
        match self.here() {
            Row::Set(s) if !s.about().is_switch() => {
                // A click on the name is not a click on the slider.
                if self.mouse[0] > layout.bar[0] - 14.0 * layout.unit {
                    self.held = Some(row);
                }
                self.slide(&layout, settings)
            }
            _ => self.choose(settings),
        }
    }

    pub fn release(&mut self) {
        self.held = None;
    }

    pub fn page(&self, settings: &Settings, size: [f32; 2]) -> Page {
        let mut p = Page::default();
        let Layout { unit: u, page: [l, t, r, b], rows, bar } = Layout::new(self.leaf, size);
        let middle = (l + r) * 0.5;
        slab(&mut p, [l, t, r, b], u);
        if self.leaf == Leaf::Settings {
            p.text([middle, t + 78.0 * u], "Cubit", Face::Capitals, 58.0 * u, Align::Middle, PALE);
            p.line([l + 90.0 * u, r - 90.0 * u], t + 98.0 * u, hair(u), GOLD);
        } else {
            p.text([middle, t + 56.0 * u], "Keys", Face::Capitals, 34.0 * u, Align::Middle, PALE);
            p.line([l + 150.0 * u, r - 150.0 * u], t + 70.0 * u, hair(u), GOLD);
        }

        let letters = if self.leaf == Leaf::Settings { 24.0 } else { 20.0 } * u;
        for (i, ((heading, row), rect)) in self.leaf.rows().iter().zip(rows).enumerate() {
            let line = (rect[1] + rect[3]) * 0.5 + letters * 0.34;
            if let Some(h) = heading {
                let y = rect[1] - 7.0 * u;
                p.text([rect[0] + 12.0 * u, y], h, Face::Capitals, 15.0 * u, Align::Left, GOLD);
                p.fade([rect[0] + 170.0 * u, y - 5.0 * u, rect[2], y - 5.0 * u + hair(u)], GOLD, [0.45, 0.0]);
            }
            let here = i == self.row;
            if here {
                lit(&mut p, rect, u);
            }
            let words = |p: &mut Page, x: f32, text: &str, align, color| p.text([x, line], text, Face::Roman, letters, align, color);
            let (left, right) = (rect[0] + 12.0 * u, rect[2] - 12.0 * u);
            let single = |p: &mut Page, text: &str| words(p, middle, text, Align::Middle, PALE);
            match row {
                Row::Continue => single(&mut p, "Continue"),
                Row::Restore => single(&mut p, "Restore the usual settings"),
                Row::RestoreKeys => single(&mut p, "Restore the usual keys"),
                Row::Back => single(&mut p, "Back"),
                Row::Quit => single(&mut p, "Quit"),
                Row::Again if self.sure => single(&mut p, "Press again: everything you changed is lost"),
                Row::Again => single(&mut p, "Begin again"),
                Row::Keys => {
                    words(&mut p, left, "Keys", Align::Left, PALE);
                    words(&mut p, right, "Change", Align::Right, if here { PALE } else { DIM });
                }
                Row::Key(a) => {
                    words(&mut p, left, a.about().label, Align::Left, PALE);
                    let waits = self.waiting == Some(*a);
                    let name = if waits { "Press a key" } else { settings.keys.name(*a) };
                    words(&mut p, right, name, Align::Right, if waits { GOLD } else if here { PALE } else { DIM });
                }
                Row::Set(s) => {
                    let (a, v) = (s.about(), settings.get(*s));
                    words(&mut p, left, a.label, Align::Left, PALE);
                    if a.is_switch() {
                        words(&mut p, right, ["Off", "On"][v as usize], Align::Right, if v == 0 && !here { DIM } else { PALE });
                        continue;
                    }
                    words(&mut p, right, &format!("{v}{}", if *s == Setting::View { "°" } else { "%" }), Align::Right, PALE);
                    let share = (v - a.least) as f32 / (a.most - a.least) as f32;
                    slider(&mut p, bar, (rect[1] + rect[3]) * 0.5, share, u);
                }
            }
        }

        let hint = match self.here() {
            _ if self.unsaved => "This folder is read-only, so your choices are lost when you quit.".into(),
            _ if self.answer.is_some() => self.answer.clone().unwrap(),
            _ if self.is_waiting() => "Any key, or a mouse button other than the left. Esc leaves it as it is.".into(),
            Row::Set(Setting::Resolution) => {
                let side = |s: f32| (s * settings.resolution()).round();
                format!("{} × {}. {}", side(size[0]), side(size[1]), Setting::Resolution.about().hint)
            }
            Row::Set(Setting::Volume) => format!("{} turns all sound off and on again.", settings.keys.name(Action::Mute)),
            Row::Set(s) => s.about().hint.into(),
            Row::Key(a) => a.about().hint.into(),
            Row::Again => "You wake at the gate. Your old save is kept as a copy.".into(),
            _ => String::new(),
        };
        p.text([middle, b - 20.0 * u], &hint, Face::Roman, 16.5 * u, Align::Middle, DIM);
        p
    }
}

/// The thinnest line there is.
fn hair(u: f32) -> f32 {
    (1.3 * u).max(1.0)
}

/// What everything is written on: a dark slab with a fine line of gold inside its edge.
pub fn slab(p: &mut Page, [l, t, r, b]: [f32; 4], u: f32) {
    p.slab([l, t, r, b], 22.0 * u);
    let in_ = 7.0 * u;
    p.frame([l + in_, t + in_, r - in_, b - in_], GOLD.map(|c| c * 0.50), hair(u));
}

/// Light on the row where you are.
pub fn lit(p: &mut Page, [l, t, r, b]: [f32; 4], u: f32) {
    p.fade([l, t, r, b], GOLD, [0.30, 0.05]);
    p.flat([l, t, l + (3.0 * u).max(2.0), b], GOLD, 1.0);
}

/// A line with a handle on it, and gold up to there.
pub fn slider(p: &mut Page, [from, to]: [f32; 2], y: f32, share: f32, u: f32) {
    let (at, half) = (from + (to - from) * share, (1.5 * u).max(1.0));
    p.flat([from, y - half, to, y + half], DIM, 0.35);
    p.fade([from, y - half, at, y + half], GOLD, [0.45, 1.0]);
    p.flat([at - 4.0 * u, y - 10.0 * u, at + 4.0 * u, y + 10.0 * u], PALE, 1.0);
}

/// A line at the foot of the picture, for when the mouse is not taken yet.
pub fn note(text: &str, [w, h]: [f32; 2]) -> Page {
    let u = (h / 900.0).min(w / 620.0);
    let mut p = Page::default();
    let (middle, low) = (w * 0.5, h - 34.0 * u);
    p.slab([middle - 265.0 * u, low - 44.0 * u, middle + 265.0 * u, low], 16.0 * u);
    p.text([middle, low - 15.0 * u], text, Face::Roman, 21.0 * u, Align::Middle, PALE);
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: [f32; 2] = [1600.0, 900.0];

    fn row(r: Row) -> usize {
        Leaf::Settings.rows().iter().position(|x| x.1 == r).unwrap()
    }

    #[test]
    fn everything_can_be_reached_and_changed_with_keys() {
        let (mut m, mut s) = (Menu::new([-1.0; 2]), Settings::default());
        for setting in Setting::ALL {
            while m.here() != Row::Set(setting) {
                m.key(KeyCode::ArrowDown, false, &mut s);
            }
            let (a, before) = (setting.about(), s.get(setting));
            let way = if before == a.most { KeyCode::ArrowLeft } else { KeyCode::ArrowRight };
            assert_eq!(m.key(way, false, &mut s), Act::Changed, "{}", a.label);
            assert_ne!(s.get(setting), before);
            for _ in 0..200 {
                m.key(KeyCode::KeyA, true, &mut s);
            }
            assert!(a.is_switch() || s.get(setting) == a.least);
        }
        m.row = row(Row::Restore);
        assert_eq!(m.key(KeyCode::Enter, false, &mut s), Act::Changed);
        assert_eq!(s, Settings::default());
        m.key(KeyCode::ArrowDown, false, &mut s);
        assert_eq!(m.key(KeyCode::Enter, false, &mut s), Act::Quit);
        m.key(KeyCode::ArrowDown, false, &mut s);
        assert_eq!(m.key(KeyCode::Enter, false, &mut s), Act::Nothing, "it asks first");
        m.key(KeyCode::ArrowUp, false, &mut s);
        m.key(KeyCode::ArrowDown, false, &mut s);
        assert_eq!(m.key(KeyCode::Enter, false, &mut s), Act::Nothing, "and again after you went elsewhere");
        assert_eq!(m.key(KeyCode::Enter, false, &mut s), Act::Again);
        assert_eq!(m.key(KeyCode::Escape, false, &mut s), Act::Close);
    }

    #[test]
    fn sliders_follow_the_mouse_until_it_is_let_go() {
        let (mut m, mut s) = (Menu::new([-1.0; 2]), Settings::default());
        let l = Layout::new(Leaf::Settings, SIZE);
        let y = |r: Row| (l.rows[row(r)][1] + l.rows[row(r)][3]) * 0.5;
        let volume = y(Row::Set(Setting::Volume));
        m.point([(l.bar[0] + l.bar[1]) * 0.5, volume], SIZE, &mut s);
        assert_eq!(s.get(Setting::Volume), 100, "pointing is not pressing");
        m.press(SIZE, &mut s);
        assert_eq!(s.get(Setting::Volume), 50);
        // Far past the end, and over another row.
        m.point([0.0, y(Row::Quit)], SIZE, &mut s);
        assert_eq!((s.get(Setting::Volume), m.row), (0, row(Row::Set(Setting::Volume))));
        m.release();
        m.point([l.bar[1], volume], SIZE, &mut s);
        assert_eq!(s.get(Setting::Volume), 0);
        m.point([l.bar[0], y(Row::Quit)], SIZE, &mut s);
        assert_eq!(m.press(SIZE, &mut s), Act::Quit);
        m.point([5.0, 5.0], SIZE, &mut s);
        assert_eq!(m.press(SIZE, &mut s), Act::Nothing, "beside the page");
    }

    #[test]
    fn a_key_can_be_given_to_something_else() {
        let (mut m, mut s) = (Menu::new([-1.0; 2]), Settings::default());
        let tap = |m: &mut Menu, s: &mut Settings, code| m.key(code, false, s);
        while m.here() != Row::Keys {
            tap(&mut m, &mut s, KeyCode::ArrowDown);
        }
        tap(&mut m, &mut s, KeyCode::Enter);
        while m.here() != Row::Key(Action::Lamp) {
            tap(&mut m, &mut s, KeyCode::ArrowDown);
        }
        let hint = |m: &Menu, s: &Settings| m.page(s, SIZE).words().last().unwrap().to_owned();
        // Enter asks for it, and held down it is not the answer.
        tap(&mut m, &mut s, KeyCode::Enter);
        assert!(m.is_waiting() && hint(&m, &s).contains("Esc"));
        assert_eq!(m.key(KeyCode::Enter, true, &mut s), Act::Nothing);
        assert!(m.is_waiting());
        assert_eq!(tap(&mut m, &mut s, KeyCode::KeyL), Act::Changed);
        assert_eq!(s.keys.name(Action::Lamp), "L");
        // Nothing changes with Esc, nor with a click.
        for stop in [true, false] {
            tap(&mut m, &mut s, KeyCode::Enter);
            let act = if stop { tap(&mut m, &mut s, KeyCode::Escape) } else { m.press(SIZE, &mut s) };
            assert!(act == Act::Nothing && !m.is_waiting() && m.leaf == Leaf::Keys);
        }
        // What is fixed stays fixed, and it goes on waiting.
        tap(&mut m, &mut s, KeyCode::Enter);
        assert_eq!(tap(&mut m, &mut s, KeyCode::F12), Act::Nothing);
        assert!(m.is_waiting() && hint(&m, &s).contains("taken"));
        // One that something else had: they change places, and it says so.
        assert_eq!(tap(&mut m, &mut s, KeyCode::KeyW), Act::Changed);
        assert_eq!((s.keys.name(Action::Lamp), s.keys.name(Action::Forward)), ("W", "L"));
        assert!(hint(&m, &s).contains("Forward") && hint(&m, &s).contains('L'));
        // A button of the mouse.
        tap(&mut m, &mut s, KeyCode::Enter);
        assert_eq!(m.bind(Input::Mouse(winit::event::MouseButton::Middle), &mut s), Some(Act::Changed));
        assert_eq!(s.keys.name(Action::Lamp), "Middle mouse");
        // W still moves through the menu, whatever it does in the city.
        let before = m.row;
        tap(&mut m, &mut s, KeyCode::KeyW);
        assert_eq!(m.row, before - 1);
        // The usual settings leave the keys alone, and the usual keys the settings.
        s.set(Setting::Volume, 40);
        while m.here() != Row::RestoreKeys {
            tap(&mut m, &mut s, KeyCode::ArrowDown);
        }
        assert_eq!(tap(&mut m, &mut s, KeyCode::Enter), Act::Changed);
        assert!(s.keys == Keys::default() && s.get(Setting::Volume) == 40);
        assert_eq!(tap(&mut m, &mut s, KeyCode::Escape), Act::Nothing, "one leaf back");
        assert_eq!((m.leaf, m.here()), (Leaf::Settings, Row::Keys));
        s.keys.bind(Action::Lamp, Input::Key(KeyCode::KeyL));
        m.row = row(Row::Restore);
        tap(&mut m, &mut s, KeyCode::Enter);
        assert!(s.get(Setting::Volume) == 100 && s.keys.name(Action::Lamp) == "L");
    }

    #[test]
    fn it_fits_into_any_window() {
        for size in [[1600.0, 900.0], [3840.0, 2160.0], [640.0, 480.0], [500.0, 1200.0], [3440.0, 1440.0]] {
            for leaf in [Leaf::Settings, Leaf::Keys] {
                let l = Layout::new(leaf, size);
                assert!(l.page[0] >= 0.0 && l.page[1] >= 0.0 && l.page[2] <= size[0] && l.page[3] <= size[1], "{size:?}");
                let last = l.rows.last().unwrap()[3];
                assert!(last < l.page[3] - 40.0 * l.unit, "no room for the hint: {} in {leaf:?}", (l.page[3] - last) / l.unit);
                assert!(l.rows.windows(2).all(|r| r[0][3] <= r[1][1]));
            }
        }
        let words = |leaf| Menu::at(leaf).page(&Settings::default(), SIZE).words().map(str::to_owned).collect::<Vec<_>>();
        assert!(Setting::ALL.iter().all(|s| words(Leaf::Settings).iter().any(|w| w == s.about().label)));
        assert!(Action::ALL.iter().all(|a| words(Leaf::Keys).iter().any(|w| w == a.about().label)), "an action is missing");
    }
}
