//! What players change. The city itself is always generated, and a save holds only differences from
//! it. They are kept by what a person would call one thing, and not by the number of a piece, so that
//! one more baluster somewhere does not spoil them.
//!
//! Everything is fixed unless a style labels it with a part. Floors, walls and the street never are.

use crate::styles::Style;
use glam::{IVec3, Vec3};
use std::collections::BTreeMap;

/// The version of everything that decides where things are. A save says which one it was made in. Raise
/// it when the plan changes, or when something that can be changed moves, disappears or gets another
/// number. `tests/plan.rs` notices every change to the city, and asks.
pub const GENERATOR: u32 = 1;

/// A kind of thing that can be changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Statue = 1,
    Drawbridge = 2,
    Gatehouse = 3,
}

/// What was done to it. A thing nobody has touched has none.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Change {
    Broken,
    Sealed,
    Lowered,
}

/// What can be done.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Verb {
    Break,
    Seal,
    LetDown,
    Rebuild,
}

impl Kind {
    pub const ALL: [Kind; 3] = [Kind::Statue, Kind::Drawbridge, Kind::Gatehouse];

    /// In `Piece::part`: the kind, and which of up to eight of them in a cell.
    pub fn part(self, place: u8) -> u8 {
        (self as u8) << 3 | place
    }

    pub fn of(part: u8) -> Option<Kind> {
        Kind::ALL.into_iter().find(|k| *k as u8 == part >> 3)
    }

    /// Its name in a save, and for the log.
    pub fn name(self) -> &'static str {
        match self {
            Kind::Statue => "statue",
            Kind::Drawbridge => "drawbridge",
            Kind::Gatehouse => "gatehouse",
        }
    }

    pub fn allows(self, change: Change) -> bool {
        match change {
            Change::Broken => self != Kind::Gatehouse,
            Change::Sealed => self == Kind::Gatehouse,
            Change::Lowered => self == Kind::Drawbridge,
        }
    }

    /// Everything that can be done to one in this state, and what that makes of it.
    pub fn verbs(self, now: Option<Change>) -> impl Iterator<Item = (Verb, Option<Change>)> {
        let whole = now.is_none();
        [
            (Verb::LetDown, Some(Change::Lowered), whole),
            (Verb::Break, Some(Change::Broken), now != Some(Change::Broken)),
            (Verb::Seal, Some(Change::Sealed), whole),
            (Verb::Rebuild, None, !whole),
        ]
        .into_iter()
        .filter(move |(_, to, fits)| *fits && to.is_none_or(|c| self.allows(c)))
        .map(|(verb, to, _)| (verb, to))
    }
}

impl Change {
    pub const ALL: [Change; 3] = [Change::Broken, Change::Sealed, Change::Lowered];

    /// In a save. None of these may be the beginning of another, or half a line could be misread.
    pub fn name(self) -> &'static str {
        match self {
            Change::Broken => "broken",
            Change::Sealed => "sealed",
            Change::Lowered => "let-down",
        }
    }
}

/// One thing in the city that can be changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PartId {
    pub cell: IVec3,
    pub part: u8,
}

impl PartId {
    pub fn kind(self) -> Option<Kind> {
        Kind::of(self.part)
    }

    /// Whether the city has such a thing. A save can come from another version, or be damaged.
    pub fn exists(self) -> bool {
        // Far beyond every wall, and near enough that no sum overflows.
        let far = IVec3::splat(1 << 20);
        if self.kind().is_none() || self.cell != self.cell.clamp(-far, far) {
            return false;
        }
        let mut pieces = Vec::new();
        (0..3).any(|tier| {
            Style::Refined.build_cell(self.cell, tier, Vec3::ZERO, &Edits::default(), &mut pieces);
            pieces.iter().any(|p| p.part == self.part)
        })
    }
}

/// Every change there is.
#[derive(Clone, Debug, Default)]
pub struct Edits {
    map: BTreeMap<([i32; 3], u8), Change>,
    /// Grows with every change, so that what was generated before one can be told from what came after.
    pub revision: u64,
}

impl Edits {
    pub fn get(&self, id: PartId) -> Option<Change> {
        self.map.get(&(id.cell.to_array(), id.part)).copied()
    }

    /// `None` makes it as it was generated.
    pub fn set(&mut self, id: PartId, to: Option<Change>) {
        let key = (id.cell.to_array(), id.part);
        match to {
            Some(change) => self.map.insert(key, change),
            None => self.map.remove(&key),
        };
        self.revision += 1;
    }

    /// Forgets everything.
    pub fn clear(&mut self) {
        self.map.clear();
        self.revision += 1;
    }

    pub fn iter(&self) -> impl Iterator<Item = (PartId, Change)> + '_ {
        self.map.iter().map(|((cell, part), change)| (PartId { cell: IVec3::from(*cell), part: *part }, *change))
    }

    pub fn len(&self) -> usize {
        self.map.len()
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }
}
