//! The cages: that they stand where there is room, and that there is one wherever somebody can end up.

use cubit_world::city::*;
use cubit_world::measure::cell_at;
use cubit_world::stops::*;
use cubit_world::*;
use glam::{DVec3, IVec3, Vec3};

fn check(s: Stop) {
    let foot = stop_foot(s).unwrap_or_else(|| panic!("{s:?} is offered and not there"));
    let above = cell_at(foot + DVec3::Y);
    let here = spot(above).unwrap_or_else(|| panic!("{s:?} is in the rock"));
    assert_eq!(stop_in(&here), Some(s));
    assert_eq!((here.side, here.hall, here.storey), (s.side, s.hall, s.level.max(0)), "{s:?}");
    // Room for the gallows, and for whoever looks up at them.
    assert!(is_open(above + IVec3::Y) && !here.in_chasm(), "{s:?}");
    match s.level {
        // The street is a slab over an open depth. It belongs to the cell below.
        0.. => assert!(is_open(above - IVec3::Y) && here.part == Part::Nave, "{s:?}"),
        -1 => assert!(!is_open(above - IVec3::Y) && here.part == Part::Nave, "{s:?}"),
        deep => assert!(!is_open(above - IVec3::Y) && here.part == Part::Deep((-1 - deep) as u8), "{s:?}"),
    }
    for style in Style::ALL {
        assert_eq!(stop_near(s.landing(style).unwrap()), Some(s), "{style:?}");
    }
    assert_eq!(stop_near(foot + DVec3::X * 6.0), None);
}

#[test]
fn there_are_cages_in_every_hall_on_every_level() {
    let mut count = 0u64;
    for side in 0..4 {
        for level in DEEPEST..=HIGHEST {
            for hall in -LAST_HALL..=LAST_HALL {
                let row = Row::of(side, level, hall).unwrap();
                assert!(row.len() > 1, "{row:?}");
                count += row.len() as u64;
                for i in [0, row.len() / 2, row.len() - 1] {
                    assert_eq!(row.index(row.stop(i).g), i);
                    check(row.stop(i));
                }
                // There is none further in.
                let last = row.stop(row.len() - 1);
                let step = if level < 0 { REACH } else { 12 };
                assert_eq!(stop_foot(Stop { g: last.g + step, ..last }), None);
                assert!(spot(cell_at(stop_foot(last).unwrap() + DVec3::new(-step as f64 * STADION, 1.0, 0.0))).is_none_or(|s| s.part == Part::Heart));
            }
        }
    }
    println!("{count} cages");
    for (side, level, hall) in [(4, 0, 0), (-1, 0, 0), (0, 156, 0), (0, -13, 0), (0, 0, 47), (0, 0, i32::MIN)] {
        assert_eq!(Row::of(side, level, hall), None);
    }
}

#[test]
fn whatever_luck_finds_is_a_place() {
    let mut luck = rng::Rng::at(IVec3::ZERO, 5);
    let mut deep = 0;
    for _ in 0..10_000 {
        let s = Stop::any(&mut luck);
        deep += (s.level < 0) as u32;
        check(s);
    }
    assert!((2000..3000).contains(&deep), "{deep} of them in the foundations");
}

#[test]
fn around_the_corner_is_the_hall_that_ends_where_this_one_does() {
    for side in 0..4 {
        for hall in -LAST_HALL..=LAST_HALL {
            let (next, other) = corner(side, hall);
            assert_eq!(corner(next, other), (side, hall));
            if hall == 0 {
                assert_eq!((next, other), (side, hall));
                continue;
            }
            let end = |side, hall| {
                let row = Row::of(side, 3, hall).unwrap();
                truth(stop_foot(row.stop(row.len() - 1)).unwrap())
            };
            let apart = end(side, hall).distance(end(next, other)) / STADION;
            assert!(next != side && apart < 30.0, "{side},{hall} and {next},{other} end {apart} stadia apart");
        }
    }
}

/// Only its own cell knows about a cage, and there it is added after everything else.
#[test]
fn a_cage_stands_in_every_style_and_reaches_nowhere() {
    for style in Style::ALL {
        for s in [Stop { side: 0, level: 0, hall: 0, g: 1 }, Stop { side: 3, level: 80, hall: 5, g: 200 }, Stop { side: 1, level: -6, hall: -9, g: 224 }] {
            let foot = stop_foot(s).unwrap();
            let cell = cell_at(foot + DVec3::Y);
            let mut pieces = Vec::new();
            style.build_cell(cell, 2, Vec3::ZERO, &Default::default(), &mut pieces);
            let at = (foot - measure::cell_origin(cell)).as_vec3() + Vec3::Y * s.rise(style) as f32;
            let near: Vec<_> = pieces.iter().rev().take_while(|p| (p.pos - at).abs().max_element() < 16.0).collect();
            assert!((90..200).contains(&near.len()), "{style:?} {s:?}: {} pieces", near.len());
            for p in near {
                assert!(((p.pos - at).abs() + p.extent()).max_element() < 24.0, "{p:?}");
            }
        }
    }
}
