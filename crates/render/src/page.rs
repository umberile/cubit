//! Writing, boxes and tones laid over the finished picture.
//!
//! A `Page` says what goes where, in pixels from the top left. `Press` turns it into something the GPU
//! can draw. Letters are cut once per size, so they are always as sharp as the screen.

use bytemuck::{Pod, Zeroable};
use fontdue::{Font, FontSettings};
use std::collections::HashMap;

/// The colours of the sheet, as the screen shows them.
pub const PAPER: [f32; 3] = [0.928, 0.888, 0.800];
pub const INK: [f32; 3] = [0.155, 0.135, 0.125];

/// The Fell types, cut in the 17th century.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Face {
    Roman,
    Italic,
    /// Small letters are small capitals.
    Capitals,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Align {
    Left,
    Middle,
    Right,
}

#[derive(Clone, Debug)]
enum Item {
    Flat { rect: [f32; 4], color: [f32; 4], kind: u32, tone: [f32; 2], gap: f32 },
    Text { at: [f32; 2], text: String, face: Face, size: f32, align: Align, color: [f32; 4] },
}

/// What to lay over the picture. Later things cover earlier ones.
#[derive(Clone, Debug, Default)]
pub struct Page {
    items: Vec<Item>,
}

impl Page {
    /// Rectangles are left, top, right, bottom.
    pub fn flat(&mut self, rect: [f32; 4], [r, g, b]: [f32; 3], a: f32) {
        self.items.push(Item::Flat { rect, color: [r, g, b, a], kind: 1, tone: [0.0; 2], gap: 0.0 });
    }

    pub fn paper(&mut self, rect: [f32; 4]) {
        let [r, g, b] = PAPER;
        self.items.push(Item::Flat { rect, color: [r, g, b, 1.0], kind: 2, tone: [0.0; 2], gap: 0.0 });
    }

    /// Engraved shading, from one darkness to another.
    pub fn tone(&mut self, rect: [f32; 4], [r, g, b]: [f32; 3], tone: [f32; 2], gap: f32) {
        self.items.push(Item::Flat { rect, color: [r, g, b, 1.0], kind: 3, tone, gap });
    }

    /// An outline, drawn inwards.
    pub fn frame(&mut self, [l, t, r, b]: [f32; 4], color: [f32; 3], width: f32) {
        for side in [[l, t, r, t + width], [l, b - width, r, b], [l, t, l + width, b], [r - width, t, r, b]] {
            self.flat(side, color, 1.0);
        }
    }

    /// `at` is on the line the letters stand on.
    pub fn text(&mut self, at: [f32; 2], text: &str, face: Face, size: f32, align: Align, [r, g, b]: [f32; 3]) {
        self.items.push(Item::Text { at, text: text.into(), face, size, align, color: [r, g, b, 1.0] });
    }

    /// Everything written on it, for tests.
    pub fn words(&self) -> impl Iterator<Item = &str> {
        self.items.iter().filter_map(|i| if let Item::Text { text, .. } = i { Some(text.as_str()) } else { None })
    }
}

/// Mirrors `Quad` in shaders/page.glsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Quad {
    rect: [f32; 4],
    color: [f32; 4],
    from: [f32; 2],
    gap: f32,
    kind: u32,
}

pub const MOST_QUADS: usize = 4096;
/// Width and height of the sheet of letters. Also in shaders/page.glsl.
pub const SHEET: usize = 1024;

/// Where a letter is on the sheet, and how it sits on the line.
#[derive(Clone, Copy)]
struct Letter {
    from: [f32; 2],
    size: [f32; 2],
    offset: [f32; 2],
    advance: f32,
}

pub struct Press {
    fonts: [Font; 3],
    letters: HashMap<(Face, char, u32), Letter>,
    pub sheet: Vec<u8>,
    /// Counts changes of the sheet.
    pub version: u64,
    /// The next free place, and the height of this row.
    next: [usize; 2],
    tall: usize,
}

impl Press {
    pub fn new() -> Press {
        let font = |bytes: &[u8]| Font::from_bytes(bytes, FontSettings { scale: 48.0, ..Default::default() }).expect("the fonts are part of the program");
        Press {
            fonts: [
                font(include_bytes!("../fonts/fell.ttf")),
                font(include_bytes!("../fonts/fell-italic.ttf")),
                font(include_bytes!("../fonts/fell-capitals.ttf")),
            ],
            letters: HashMap::new(),
            sheet: vec![0; SHEET * SHEET],
            version: 1,
            next: [0, 0],
            tall: 0,
        }
    }

    /// `None` if the sheet is full.
    fn letter(&mut self, face: Face, c: char, size: f32) -> Option<Letter> {
        let key = (face, c, size.to_bits());
        if let Some(l) = self.letters.get(&key) {
            return Some(*l);
        }
        let (m, pixels) = self.fonts[face as usize].rasterize(c, size);
        // One pixel apart, so that none shows a piece of its neighbour.
        if self.next[0] + m.width + 1 > SHEET {
            self.next = [0, self.next[1] + self.tall + 1];
            self.tall = 0;
        }
        if m.width + 1 > SHEET || self.next[1] + m.height + 1 > SHEET {
            return None;
        }
        let [x, y] = self.next;
        for (row, line) in pixels.chunks(m.width.max(1)).enumerate() {
            let start = (y + row) * SHEET + x;
            self.sheet[start..start + line.len()].copy_from_slice(line);
        }
        self.next[0] += m.width + 1;
        self.tall = self.tall.max(m.height);
        self.version += 1;
        let letter = Letter {
            from: [x as f32, y as f32],
            size: [m.width as f32, m.height as f32],
            offset: [m.xmin as f32, -(m.ymin as f32) - m.height as f32],
            advance: m.advance_width,
        };
        self.letters.insert(key, letter);
        Some(letter)
    }

    fn lay(&mut self, page: &Page, out: &mut Vec<Quad>) -> Option<()> {
        for item in &page.items {
            match item {
                Item::Flat { rect, color, kind, tone, gap } => {
                    out.push(Quad { rect: rect.map(f32::round), color: *color, from: *tone, gap: *gap, kind: *kind })
                }
                Item::Text { at, text, face, size, align, color } => {
                    // Whole sizes only, or a window being dragged would fill the sheet.
                    let size = size.round().clamp(6.0, 160.0);
                    let (start, mut x, mut last) = (out.len(), 0.0, None);
                    for c in text.chars() {
                        let l = self.letter(*face, c, size)?;
                        let font = &self.fonts[*face as usize];
                        x += last.and_then(|p| font.horizontal_kern(p, c, size)).unwrap_or(0.0);
                        last = Some(c);
                        let corner = [(at[0] + x + l.offset[0]).round(), (at[1] + l.offset[1]).round()];
                        if l.size[0] > 0.0 {
                            let rect = [corner[0], corner[1], corner[0] + l.size[0], corner[1] + l.size[1]];
                            out.push(Quad { rect, color: *color, from: l.from, gap: 0.0, kind: 0 });
                        }
                        x += l.advance;
                    }
                    let back = match align {
                        Align::Left => 0.0,
                        Align::Middle => x * 0.5,
                        Align::Right => x,
                    };
                    for q in &mut out[start..] {
                        q.rect[0] -= back.round();
                        q.rect[2] -= back.round();
                    }
                }
            }
        }
        Some(())
    }

    /// Cuts the letters it still lacks, and says what to draw.
    pub fn print(&mut self, page: &Page) -> Vec<Quad> {
        let mut out = Vec::new();
        if self.lay(page, &mut out).is_none() {
            // Full of sizes that are no longer used. Start over with what this page needs.
            self.letters.clear();
            self.sheet.fill(0);
            (self.next, self.tall) = ([0, 0], 0);
            self.version += 1;
            out.clear();
            let _ = self.lay(page, &mut out);
        }
        out.truncate(MOST_QUADS);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(text: &str, size: f32, align: Align) -> Page {
        let mut p = Page::default();
        p.text([500.0, 300.0], text, Face::Roman, size, align, INK);
        p
    }

    #[test]
    fn letters_stand_on_the_line_and_keep_to_their_side() {
        let mut press = Press::new();
        let left = press.print(&page("Brightness", 30.0, Align::Left));
        let right = press.print(&page("Brightness", 30.0, Align::Right));
        assert_eq!(left.len(), 10);
        assert!(left.iter().all(|q| q.rect[0] >= 495.0) && right.iter().all(|q| q.rect[2] <= 505.0));
        // B stands on the line, g hangs below it.
        assert!((left[0].rect[3] - 300.0).abs() <= 1.0 && left[3].rect[3] > 303.0, "{} {}", left[0].rect[3], left[3].rect[3]);
        // Cut once, used twice.
        let version = press.version;
        press.print(&page("Brightness", 30.0, Align::Middle));
        assert_eq!(press.version, version);
    }

    #[test]
    fn a_full_sheet_starts_over_and_loses_nothing() {
        let mut press = Press::new();
        for size in 20..160 {
            let quads = press.print(&page("The quick brown fox jumps, 0123456789 × % °", size as f32, Align::Left));
            assert_eq!(quads.len(), 35, "at {size}");
        }
    }

    #[test]
    fn every_face_has_the_signs_the_menu_uses() {
        for font in &Press::new().fonts {
            for c in "abcxyz ABCXYZ 0123456789 %°×·.,:?-'()/".chars() {
                assert!(c == ' ' || font.lookup_glyph_index(c) != 0, "{c} is missing");
            }
        }
    }
}
