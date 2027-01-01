//! The page that Esc opens. The city stands still behind it, and shows at once what a setting does.

use crate::settings::{Setting, Settings};
use cubit_render::{Align, Face, Page, INK, PAPER};
use winit::keyboard::KeyCode;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Row {
    Continue,
    Set(Setting),
    Restore,
    Quit,
    /// Everything you changed is undone. Asks once more.
    Again,
}

/// The rows, each with the heading above it.
const ROWS: [(Option<&str>, Row); 12] = [
    (None, Row::Continue),
    (Some("Picture"), Row::Set(Setting::Brightness)),
    (None, Row::Set(Setting::View)),
    (None, Row::Set(Setting::Resolution)),
    (None, Row::Set(Setting::FullScreen)),
    (None, Row::Set(Setting::VSync)),
    (Some("Mouse"), Row::Set(Setting::MouseSpeed)),
    (None, Row::Set(Setting::InvertMouse)),
    (Some("Sound"), Row::Set(Setting::Volume)),
    (None, Row::Restore),
    (None, Row::Quit),
    (None, Row::Again),
];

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
    row: usize,
    /// The slider being dragged.
    held: Option<usize>,
    mouse: [f32; 2],
    /// The choices could not be kept.
    pub unsaved: bool,
    /// Begin again was pressed once.
    sure: bool,
}

/// Where things are, in pixels.
struct Layout {
    /// Pixels in a unit. The page is drawn on a window 900 units high.
    unit: f32,
    page: [f32; 4],
    rows: [[f32; 4]; ROWS.len()],
    /// Left and right end of every slider.
    bar: [f32; 2],
}

const WIDE: f32 = 560.0;
const TALL: f32 = 858.0;
const ROW: f32 = 42.0;

impl Layout {
    fn new([w, h]: [f32; 2]) -> Layout {
        let unit = (h / 900.0).min(w / (WIDE + 60.0));
        let left = (w * 0.06).min((w - WIDE * unit) * 0.5);
        let top = (h - TALL * unit) * 0.5;
        let page = [left, top, left + WIDE * unit, top + TALL * unit];
        let mut y = top + 112.0 * unit;
        let rows = ROWS.map(|(heading, row)| {
            // Room for a heading, and gaps before the last three.
            y += unit * if heading.is_some() { 46.0 } else if matches!(row, Row::Restore | Row::Again) { 20.0 } else { 0.0 };
            let rect = [left + 30.0 * unit, y, page[2] - 30.0 * unit, y + ROW * unit];
            y = rect[3];
            rect
        });
        Layout { unit, page, rows, bar: [left + 262.0 * unit, page[2] - 122.0 * unit] }
    }

    fn row_at(&self, [x, y]: [f32; 2]) -> Option<usize> {
        self.rows.iter().position(|r| x >= r[0] && x < r[2] && y >= r[1] && y < r[3])
    }
}

impl Menu {
    /// `mouse` is where the pointer is, in pixels.
    pub fn new(mouse: [f32; 2]) -> Menu {
        Menu { row: 0, held: None, mouse, unsaved: false, sure: false }
    }

    /// Moves a setting by steps, and a switch to its other side.
    fn nudge(&self, settings: &mut Settings, steps: i32) -> Act {
        let Row::Set(s) = ROWS[self.row].1 else { return Act::Nothing };
        let (a, before) = (s.about(), *settings);
        if a.is_switch() {
            settings.toggle(s);
        } else {
            settings.set(s, settings.get(s) + steps * a.step);
        }
        if *settings == before { Act::Nothing } else { Act::Changed }
    }

    fn choose(&mut self, settings: &mut Settings) -> Act {
        match ROWS[self.row].1 {
            Row::Continue => Act::Close,
            Row::Quit => Act::Quit,
            Row::Again if self.sure => Act::Again,
            Row::Again => {
                self.sure = true;
                Act::Nothing
            }
            Row::Restore => {
                *settings = Settings::default();
                Act::Changed
            }
            Row::Set(s) if s.about().is_switch() => self.nudge(settings, 1),
            Row::Set(_) => Act::Nothing,
        }
    }

    pub fn key(&mut self, code: KeyCode, repeat: bool, settings: &mut Settings) -> Act {
        let switch = matches!(ROWS[self.row].1, Row::Set(s) if s.about().is_switch());
        match code {
            KeyCode::ArrowUp | KeyCode::KeyW => self.row = (self.row + ROWS.len() - 1) % ROWS.len(),
            KeyCode::ArrowDown | KeyCode::KeyS => self.row = (self.row + 1) % ROWS.len(),
            // Held down, a slider slides on, but a switch does not flicker.
            _ if repeat && switch => {}
            KeyCode::ArrowLeft | KeyCode::KeyA => return self.nudge(settings, -1),
            KeyCode::ArrowRight | KeyCode::KeyD => return self.nudge(settings, 1),
            _ if repeat => {}
            KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Space => return self.choose(settings),
            KeyCode::Escape => return Act::Close,
            _ => {}
        }
        self.sure &= ROWS[self.row].1 == Row::Again;
        Act::Nothing
    }

    fn slide(&self, layout: &Layout, settings: &mut Settings) -> Act {
        let Some(Row::Set(s)) = self.held.map(|i| ROWS[i].1) else { return Act::Nothing };
        let (a, before) = (s.about(), *settings);
        let share = ((self.mouse[0] - layout.bar[0]) / (layout.bar[1] - layout.bar[0])).clamp(0.0, 1.0);
        let steps = (share * ((a.most - a.least) / a.step) as f32).round() as i32;
        settings.set(s, a.least + steps * a.step);
        if *settings == before { Act::Nothing } else { Act::Changed }
    }

    pub fn point(&mut self, at: [f32; 2], size: [f32; 2], settings: &mut Settings) -> Act {
        let layout = Layout::new(size);
        self.mouse = at;
        if self.held.is_none() {
            self.row = layout.row_at(at).unwrap_or(self.row);
            self.sure &= ROWS[self.row].1 == Row::Again;
        }
        self.slide(&layout, settings)
    }

    pub fn press(&mut self, size: [f32; 2], settings: &mut Settings) -> Act {
        let layout = Layout::new(size);
        let Some(row) = layout.row_at(self.mouse) else { return Act::Nothing };
        self.row = row;
        match ROWS[row].1 {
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
        let Layout { unit: u, page: [l, t, r, b], rows, bar } = Layout::new(size);
        let thin = (1.3 * u).max(1.0);

        // A sheet, and the shade it casts.
        p.tone([l + 12.0 * u, t + 12.0 * u, r + 12.0 * u, b + 12.0 * u], INK, [0.75, 0.75], (4.5 * u).max(3.0));
        p.paper([l, t, r, b]);
        p.frame([l, t, r, b], INK, (3.0 * u).max(1.0));
        p.frame([l + 7.0 * u, t + 7.0 * u, r - 7.0 * u, b - 7.0 * u], INK, thin);

        let middle = (l + r) * 0.5;
        p.text([middle, t + 78.0 * u], "Cubit", Face::Capitals, 62.0 * u, Align::Middle, INK);
        p.tone([l + 120.0 * u, t + 94.0 * u, middle, t + 99.0 * u], INK, [0.0, 0.9], (4.0 * u).max(3.0));
        p.tone([middle, t + 94.0 * u, r - 120.0 * u, t + 99.0 * u], INK, [0.9, 0.0], (4.0 * u).max(3.0));

        for (i, ((heading, row), rect)) in ROWS.iter().zip(rows).enumerate() {
            let line = rect[1] + 29.0 * u;
            if let Some(h) = heading {
                let y = rect[1] - 9.0 * u;
                p.text([rect[0] + 10.0 * u, y], h, Face::Capitals, 21.0 * u, Align::Left, INK);
                p.flat([rect[0] + 100.0 * u, y - 6.0 * u, rect[2] - 10.0 * u, y - 6.0 * u + thin], INK, 1.0);
            }
            // Printed the other way around where you are.
            let here = i == self.row;
            let (ink, paper) = if here { (PAPER, INK) } else { (INK, PAPER) };
            if here {
                p.flat(rect, INK, 1.0);
            }
            let words = |p: &mut Page, x: f32, text: &str, align| p.text([x, line], text, Face::Roman, 27.0 * u, align, ink);
            let (left, right) = (rect[0] + 12.0 * u, rect[2] - 12.0 * u);
            match row {
                Row::Continue => words(&mut p, middle, "Continue", Align::Middle),
                Row::Restore => words(&mut p, middle, "Restore the usual settings", Align::Middle),
                Row::Quit => words(&mut p, middle, "Quit", Align::Middle),
                Row::Again if self.sure => words(&mut p, middle, "Press again: everything you changed is lost", Align::Middle),
                Row::Again => words(&mut p, middle, "Begin again", Align::Middle),
                Row::Set(s) => {
                    let (a, v) = (s.about(), settings.get(*s));
                    words(&mut p, left, a.label, Align::Left);
                    if a.is_switch() {
                        words(&mut p, right, ["Off", "On"][v as usize], Align::Right);
                        continue;
                    }
                    words(&mut p, right, &format!("{v}{}", if *s == Setting::View { "°" } else { "%" }), Align::Right);
                    let share = (v - a.least) as f32 / (a.most - a.least) as f32;
                    let (top, low) = (rect[1] + 14.0 * u, rect[3] - 14.0 * u);
                    let at = bar[0] + (bar[1] - bar[0]) * share;
                    // The further it is turned up, the darker it is shaded.
                    p.tone([bar[0], top, at, low], ink, [0.12, 0.12 + 0.8 * share], (5.0 * u).max(3.0));
                    p.frame([bar[0], top, bar[1], low], ink, thin);
                    let knob = [at - 4.5 * u, top - 5.0 * u, at + 4.5 * u, low + 5.0 * u];
                    p.flat(knob, paper, 1.0);
                    p.frame(knob, ink, (2.0 * u).max(1.0));
                }
            }
        }

        let hint = match ROWS[self.row].1 {
            _ if self.unsaved => "This folder is read-only, so your choices are lost when you quit.".into(),
            Row::Set(Setting::Resolution) => {
                let side = |s: f32| (s * settings.resolution()).round();
                format!("{} × {}. {}", side(size[0]), side(size[1]), Setting::Resolution.about().hint)
            }
            Row::Set(s) => s.about().hint.into(),
            Row::Again => "You wake at the gate. Your old save is kept as a copy.".into(),
            _ => String::new(),
        };
        p.text([middle, b - 24.0 * u], &hint, Face::Italic, 19.0 * u, Align::Middle, INK);
        p
    }
}

/// A line at the foot of the picture, for when the mouse is not taken yet.
pub fn note(text: &str, [w, h]: [f32; 2]) -> Page {
    let u = (h / 900.0).min(w / 620.0);
    let mut p = Page::default();
    let (middle, low) = (w * 0.5, h - 34.0 * u);
    let rect = [middle - 265.0 * u, low - 44.0 * u, middle + 265.0 * u, low];
    p.paper(rect);
    p.frame(rect, INK, (2.0 * u).max(1.0));
    p.text([middle, low - 14.0 * u], text, Face::Italic, 25.0 * u, Align::Middle, INK);
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: [f32; 2] = [1600.0, 900.0];

    fn row(r: Row) -> usize {
        ROWS.iter().position(|x| x.1 == r).unwrap()
    }

    #[test]
    fn everything_can_be_reached_and_changed_with_keys() {
        let (mut m, mut s) = (Menu::new([-1.0; 2]), Settings::default());
        for setting in Setting::ALL {
            while ROWS[m.row].1 != Row::Set(setting) {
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
        let l = Layout::new(SIZE);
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
    fn it_fits_into_any_window() {
        for size in [[1600.0, 900.0], [3840.0, 2160.0], [640.0, 480.0], [500.0, 1200.0], [3440.0, 1440.0]] {
            let l = Layout::new(size);
            assert!(l.page[0] >= 0.0 && l.page[1] >= 0.0 && l.page[2] <= size[0] && l.page[3] <= size[1], "{size:?}");
            assert!(l.rows[ROWS.len() - 1][3] < l.page[3] - 44.0 * l.unit, "no room for the hint");
            assert!(l.rows.windows(2).all(|r| r[0][3] <= r[1][1]));
        }
        let words: Vec<_> = Menu::new([-1.0; 2]).page(&Settings::default(), SIZE).words().map(str::to_owned).collect();
        assert!(Setting::ALL.iter().all(|s| words.iter().any(|w| w == s.about().label)));
    }
}
