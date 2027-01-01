//! What players can change, and that changing it leaves everything else alone.

use cubit_world::city::*;
use cubit_world::edits::{Kind, Verb};
use cubit_world::measure::HALF_CITY;
use cubit_world::*;
use glam::{IVec3, Vec3};
use std::collections::HashSet;

fn cell(at: Address, g: i32, y: i32, z: i32) -> IVec3 {
    at.base() + IVec3::new(HALF_CITY - 1 - g, y, z)
}

/// Every piece of a cell, as something that can be compared.
fn pieces(c: IVec3, edits: &Edits) -> Vec<(u8, u8, String)> {
    let mut all = Vec::new();
    for tier in 0..3 {
        let mut out = Vec::new();
        Style::Refined.build_cell(c, tier, Vec3::ZERO, edits, &mut out);
        all.extend(out.into_iter().map(|p| (tier, p.part, format!("{p:?}"))));
    }
    all
}

fn parts(c: IVec3) -> HashSet<u8> {
    pieces(c, &Edits::default()).into_iter().map(|p| p.1).filter(|p| *p != 0).collect()
}

/// Cells around a few crossings, near gates and far from them.
fn crossings() -> Vec<IVec3> {
    let mut cells = Vec::new();
    for (side, hall, storey, g) in [(0, 0, 0, 8), (2, -33, 0, 8), (0, 0, 0, 212), (1, 5, 40, 548), (3, 20, 155, 308), (1, 3, 40, 212)] {
        let at = Address { side, hall, storey };
        cells.extend((-2..=2).map(|z| cell(at, g, -1, z)));
    }
    cells
}

#[test]
fn a_change_touches_its_own_part_and_nothing_else() {
    let none = Edits::default();
    let mut kinds = HashSet::new();
    for c in crossings() {
        let before = pieces(c, &none);
        for part in parts(c) {
            let (id, kind) = (PartId { cell: c, part }, Kind::of(part).unwrap());
            assert!(id.exists());
            kinds.insert(kind);
            for change in Change::ALL.into_iter().filter(|c| kind.allows(*c)) {
                let mut edits = Edits::default();
                edits.set(id, Some(change));
                let after = pieces(c, &edits);
                let rest = |all: &[(u8, u8, String)]| all.iter().filter(|p| p.1 != part).cloned().collect::<Vec<_>>();
                assert_eq!(rest(&before), rest(&after), "{kind:?} {change:?} at {c} moved something else");
                assert_ne!(before, after, "{kind:?} {change:?} at {c} changes nothing");
                assert!(after.iter().any(|p| p.1 == part), "{kind:?} {change:?} at {c} leaves nothing to rebuild it by");
                // And back.
                edits.set(id, None);
                assert!(edits.is_empty());
                assert_eq!(before, pieces(c, &edits));
            }
        }
    }
    assert_eq!(kinds.len(), Kind::ALL.len(), "{kinds:?}");
}

#[test]
fn only_the_chunks_around_a_change_are_different() {
    let at = Address { side: 0, hall: 0, storey: 0 };
    let id = PartId { cell: cell(at, 8, -1, 1), part: Kind::Drawbridge.part(0) };
    let mut edits = Edits::default();
    edits.set(id, Some(Change::Lowered));
    let mut changed = Vec::new();
    for chunk in wanted(at.place([6.0, 2.0, 0.0])).into_iter().take(2000) {
        let print = |edits: &Edits| generate(Style::Refined, chunk, edits).pieces.iter().map(|p| format!("{p:?}")).collect::<Vec<_>>();
        let first = chunk.first_cell();
        let holds = (id.cell - first).cmpge(IVec3::ZERO).all() && (id.cell - first).cmplt(IVec3::splat(TIERS[chunk.tier as usize].cells)).all();
        let same = print(&Edits::default()) == print(&edits);
        assert!(same || holds, "{chunk:?}");
        changed.extend((!same).then_some(chunk.tier));
    }
    assert_eq!(changed.len(), 2, "the deck and its details: {changed:?}");
}

#[test]
fn a_drawbridge_waits_behind_every_gate_and_leaves_a_way_out() {
    let bridge = Kind::Drawbridge.part(0);
    let house = Kind::Gatehouse.part(0);
    for side in 0..4 {
        for hall in [-33, 0, 33] {
            let at = Address { side, hall, storey: 0 };
            assert!(parts(cell(at, 8, -1, 1)).contains(&bridge), "{at:?}");
            assert!(!parts(cell(at, 8, -1, -1)).contains(&bridge), "{at:?}");
        }
    }
    let (mut sides, mut bridges) = (0, 0);
    for storey in 0..40 {
        for hall in -20..20 {
            let at = Address { side: storey % 4, hall, storey };
            let g = 20 + 12 * (20 + (storey * 7 + hall).rem_euclid(150));
            let [south, north] = [1, -1].map(|z| parts(cell(at, g, -1, z)).contains(&bridge));
            assert!(!(south && north), "{at:?} {g}: no way out");
            assert!([2, -2].into_iter().all(|z| parts(cell(at, g, -1, z)).contains(&house)), "{at:?} {g}");
            sides += 2;
            bridges += south as i32 + north as i32;
        }
    }
    let share = bridges as f64 / sides as f64;
    assert!((0.21..0.29).contains(&share), "{share}");
}

#[test]
fn every_state_has_a_way_on_and_a_way_back() {
    for kind in Kind::ALL {
        for now in Change::ALL.into_iter().filter(|c| kind.allows(*c)).map(Some).chain([None]) {
            let verbs: Vec<_> = kind.verbs(now).collect();
            assert!(!verbs.is_empty() && verbs.iter().all(|(_, to)| *to != now), "{kind:?} {now:?}");
            assert_eq!(verbs.contains(&(Verb::Rebuild, None)), now.is_some());
            assert!(verbs.iter().all(|(_, to)| to.is_none_or(|c| kind.allows(c))));
        }
    }
    let can = |kind: Kind, now| kind.verbs(now).map(|v| v.0).collect::<Vec<_>>();
    assert_eq!(can(Kind::Drawbridge, None), [Verb::LetDown, Verb::Break]);
    assert_eq!(can(Kind::Drawbridge, Some(Change::Lowered)), [Verb::Break, Verb::Rebuild]);
    assert_eq!(can(Kind::Drawbridge, Some(Change::Broken)), [Verb::Rebuild]);
    assert_eq!(can(Kind::Gatehouse, None), [Verb::Seal]);
    assert_eq!(can(Kind::Statue, None), [Verb::Break]);
    // A name that begins another could be misread in half a line.
    for a in Change::ALL {
        assert!(Change::ALL.into_iter().all(|b| a == b || !b.name().starts_with(a.name())));
    }
}

#[test]
fn what_the_city_does_not_have_does_not_exist() {
    let at = Address { side: 0, hall: 0, storey: 0 };
    for (c, part) in [
        (cell(at, 8, -1, -1), Kind::Drawbridge.part(0)),
        (cell(at, 8, -1, 2), Kind::Gatehouse.part(1)),
        (cell(at, 9, -1, 2), Kind::Gatehouse.part(0)),
        (cell(at, 8, -1, 0), 0),
        (cell(at, 8, -1, 0), 255),
        (IVec3::MAX, Kind::Statue.part(0)),
        (IVec3::MIN, Kind::Statue.part(0)),
    ] {
        assert!(!PartId { cell: c, part }.exists(), "{c} {part}");
    }
}

/// Nothing of the plain city can be changed by accident, and the other styles have no parts at all.
#[test]
fn only_these_things_are_parts() {
    for style in Style::ALL {
        let mut kinds = HashSet::new();
        for c in crossings() {
            for tier in 0..3 {
                let mut out = Vec::new();
                style.build_cell(c, tier, Vec3::ZERO, &Edits::default(), &mut out);
                kinds.extend(out.iter().map(|p| p.part).filter(|p| *p != 0));
            }
        }
        let engraved = matches!(style, Style::Engraving | Style::Refined);
        assert!(kinds.iter().all(|p| Kind::of(*p).is_some()));
        assert_eq!(kinds.is_empty(), !engraved, "{style:?}");
    }
}
