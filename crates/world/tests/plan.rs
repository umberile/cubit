//! The plan of the whole cube: that it is connected, closed, affordable, and always the same.

use cubit_world::city::*;
use cubit_world::edits::GENERATOR;
use cubit_world::measure::{cell_at, HALF_CITY};
use cubit_world::*;
use glam::{DVec3, IVec3};
use std::collections::{HashSet, VecDeque};

const SIX: [IVec3; 6] = [IVec3::X, IVec3::NEG_X, IVec3::Y, IVec3::NEG_Y, IVec3::Z, IVec3::NEG_Z];

fn hall(side: i32, hall: i32, storey: i32) -> Address {
    Address { side, hall, storey }
}

fn cell(at: Address, g: i32, y: i32, z: i32) -> IVec3 {
    at.base() + IVec3::new(HALF_CITY - 1 - g, y, z)
}

/// A repeatable stream of numbers below `n`.
fn dice(seed: u64) -> impl FnMut(i32) -> i32 {
    let mut rng = rng::Rng::at(IVec3::ZERO, seed);
    move |n| rng.below(n as u32) as i32
}

/// The last open cell of a hall before it ends, or reaches the open centre.
fn end(at: Address) -> i32 {
    let x = (at.hall.abs() * HALL + 4).max(if at.hall == 0 { HEART } else { 0 }).max(at.hall.abs() * HALL + 2);
    HALF_CITY - 1 - x
}

/// A few places of every kind, in the order the fingerprints below use.
fn places() -> Vec<(&'static str, DVec3)> {
    vec![
        ("gate", hall(0, 0, 0).place([1.4, 2.0, 14.0])),
        ("another gate", hall(2, -33, 0).place([1.4, 2.0, 14.0])),
        ("court", hall(1, 5, 40).place([453.0, 2.0, 0.0])),
        ("chasm", hall(1, 5, 40).place([549.0, 2.0, 0.0])),
        ("top", hall(3, 20, 155).place([300.0, 2.0, 0.0])),
        ("amethyst", hall(0, 0, 0).place([300.0, -26_000.0, 0.0])),
        ("heart", hall(2, 0, 3).place([5878.5, 2.0, 0.0])),
        ("outside", hall(3, 33, 0).place([-9.0, 700.0, 900.0])),
    ]
}

/// What was there before the rest of the city is still where it was.
#[test]
fn the_first_slice_is_unchanged() {
    let old = |c: IVec3| {
        let g = inward(c);
        let a = c.z.abs();
        g < 0
            || g == 0 && a <= 1 && (0..3).contains(&c.y)
            || g > 0 && (-7..40).contains(&c.y) && (a <= nave_half_width(c.y) || g % 12 == 8 && a <= 60 && (-3..10).contains(&c.y))
    };
    for g in -3..WALL {
        for y in -20..50 {
            for z in -70..=70 {
                let c = IVec3::new(HALF_CITY - 1 - g, y, z);
                assert_eq!(is_open(c), old(c), "{c}");
            }
        }
    }
}

#[test]
fn there_are_twelve_gates() {
    for side in 0..4 {
        let row = |y| (-6000..6000).filter(move |z| is_open(IVec3::new(HALF_CITY - 1, y, side * SIDE + z))).collect::<Vec<_>>();
        assert_eq!(row(0), [-3994, -3993, -3992, -1, 0, 1, 3992, 3993, 3994], "side {side}");
        assert!(row(3).is_empty() && row(-1).is_empty() && row(STOREY).is_empty());
    }
}

/// Together with the next two, this proves that every place can be reached from every other, by
/// walking, falling, climbing, and the cages that stand in every hall.
#[test]
fn every_hall_is_one_street_from_end_to_end() {
    let mut pick = dice(1);
    for side in 0..4 {
        for storey in 0..STOREYS {
            for number in -LAST_HALL..=LAST_HALL {
                let at = hall(side, number, storey);
                let (from, to) = (if at.has_gate() { 1 } else { WALL }, end(at));
                let free = |g: i32| (-1..=1).all(|z| (0..LOWER_VAULT).all(|y| is_open(cell(at, g, y, z))));
                for g in [from, to].into_iter().chain((0..12).map(|_| from + pick(to - from + 1))) {
                    assert!(free(g), "{at:?} is blocked {g} cells in");
                }
                assert!(!is_open(cell(at, from - 1, 0, 0)) || at.has_gate() && from == 1, "{at:?} has no outer end");
                if number == LAST_HALL {
                    continue;
                }
                // Where a street crosses both this hall and the next, they meet in the middle.
                let next = hall(side, number + 1, storey);
                let first = WALL.div_euclid(12) * 12 + 20;
                let g = first + 12 * pick((to.min(end(next)) - first) / 12);
                for y in -3..10 {
                    assert!(is_open(cell(at, g, y, HALL / 2)) && is_open(cell(next, g, y, -HALL / 2)), "{at:?} at {g}");
                }
            }
        }
    }
}

/// Nothing open is cut off from the street of its hall.
#[test]
fn everything_touches_a_street() {
    let mut kinds = HashSet::new();
    for (at, from, to) in [
        (hall(0, 0, 0), 1, 700),
        (hall(0, 0, 0), 5300, 5995),
        (hall(1, -7, 80), 128, 900),
        (hall(2, 46, 155), 128, 431),
        (hall(3, 1, 3), 5400, 5876),
        (hall(1, 33, 0), 1, 500),
        (hall(3, -33, 0), 1700, 2010),
        (hall(2, 12, 40), 1000, 1600),
    ] {
        let low = if at.storey == 0 { -12 * FOUNDATION - 2 } else { ABYSS };
        let inside = |c: IVec3| {
            let l = c - at.base();
            (from..=to).contains(&inward(c)) && (low..STOREY + ABYSS).contains(&l.y) && l.z.abs() <= HALL / 2
        };
        let start = cell(at, from, 0, 0);
        let (mut seen, mut queue) = (HashSet::from([start]), VecDeque::from([start]));
        while let Some(c) = queue.pop_front() {
            kinds.insert(format!("{:?}", spot(c).unwrap().part));
            for next in SIX.map(|way| c + way) {
                if inside(next) && is_open(next) && seen.insert(next) {
                    queue.push_back(next);
                }
            }
        }
        let mut open = 0;
        for g in from..=to {
            for y in low..STOREY + ABYSS {
                for z in -HALL / 2..=HALL / 2 {
                    open += is_open(cell(at, g, y, z)) as usize;
                }
            }
        }
        assert_eq!(seen.len(), open, "{at:?} from {from} to {to}");
    }
    // Eleven galleries, because jasper's is the depth under the nave, and every other kind but the
    // outside and the gate.
    assert_eq!(kinds.len(), 11 + 6, "{kinds:?}");
}

/// The wedges lie side by side in the engine, but they have to fit together in the cube.
#[test]
fn the_wedges_never_overlap() {
    let mut pick = dice(2);
    let mut open = 0;
    while open < 20_000 {
        let side = pick(4);
        let c = IVec3::new(pick(HALF_CITY), pick(12_000) - 144, side * SIDE + pick(12_000) - 6000);
        if !is_open(c) {
            continue;
        }
        open += 1;
        let t = truth(measure::cell_origin(c) + DVec3::splat(STADION / 2.0)) / STADION;
        let [out, along] = match side {
            0 => [t.x, t.z],
            1 => [-t.z, t.x],
            2 => [-t.x, -t.z],
            _ => [t.z, -t.x],
        };
        assert!(out > along.abs(), "{c} on side {side} is really at {t}");
        assert!(t.abs().max_element() < 12_000.0 && t.x.abs().max(t.z.abs()) < 6000.0);
    }
    assert!(!is_open(IVec3::new(5990, 0, 4 * SIDE)) && !is_open(IVec3::new(5990, 0, -SIDE)), "there are only four sides");
}

/// Chunks that are left out because they belong to another storey must not be missed.
#[test]
fn whatever_is_near_is_loaded() {
    let mut pick = dice(3);
    for (name, from) in places() {
        let here = cell_at(from);
        let loaded: HashSet<_> = wanted(from).into_iter().filter(|id| id.tier == 2).map(|id| id.coord).collect();
        for _ in 0..4000 {
            let c = here + IVec3::new(pick(5) - 2, pick(5) - 2, pick(5) - 2);
            let same = spot(c).is_some_and(|s| s.storey == spot(here).unwrap().storey);
            assert!(!same || loaded.contains(&c), "{c} is missing near the {name}");
        }
        assert!(wanted(from).iter().all(|id| wants(from, *id, 1.0)));
    }
}

/// This is the city of generator version 1, in the style the game is made in. If it fails and you did
/// not mean to change the city, something has gone wrong. If you did, put in the new numbers, and ask
/// what it does to a save: when something that can be changed has moved, disappeared or got another
/// number, or the plan is different, `GENERATOR` has to go up as well.
#[test]
fn the_whole_city_has_not_changed() {
    let prints: Vec<String> = places()
        .iter()
        .map(|(name, at)| {
            let ids: Vec<_> = wanted(*at).into_iter().take(150).collect();
            format!("{name} {:#018x}", fingerprint(&ids))
        })
        .collect();
    let version_1 = [
        "gate 0xbf9ca92436e8af62",
        "another gate 0xb900ff6e347b2cd8",
        "court 0x52983bbe082b5c0c",
        "chasm 0x73056aab78258481",
        "top 0x2ce2ff2414e4ed94",
        "amethyst 0xd59b81bc61509913",
        "heart 0x28c53f203adcb624",
        "outside 0x974e60a7e62a726f",
    ];
    assert_eq!(GENERATOR, 1, "these numbers are of another version");
    assert_eq!(prints, version_1, "the city is now {prints:#?}");
}

fn fingerprint(ids: &[ChunkId]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    let mut eat = |v: u32| h = (h ^ v as u64).wrapping_mul(0x0000_0100_0000_01b3);
    for &id in ids {
        for p in generate(Style::Refined, id, &Edits::default()).pieces {
            p.pos.to_array().iter().chain(&p.half.to_array()).chain(&p.rot.to_array()).for_each(|f| eat(f.to_bits()));
            eat(p.shape.0 as u32 | (p.material as u32) << 8 | (p.seed as u32) << 16);
            eat(p.part as u32);
        }
    }
    h
}

#[test]
fn any_view_in_the_city_fits_its_budget() {
    let mut pick = dice(4);
    let mut views = places();
    for i in 0..36 {
        let (number, deep) = (pick(91) - 45, i % 4 == 0);
        let at = hall(pick(4), number, if deep { 0 } else { pick(STOREYS) });
        let g = (WALL + pick(end(at) - WALL)) as f64 + 0.5;
        let height = if deep { -(pick(26_000) as f64) } else { [2.0, 600.0, 3000.0][pick(3) as usize] };
        views.push(("somewhere", at.place([g, height, 0.0])));
    }
    let threads: Vec<_> = (0..4)
        .map(|n| {
            let views = views.clone();
            std::thread::spawn(move || {
                let mine = views.into_iter().skip(n).step_by(4);
                mine.map(|(name, at)| (wanted(at).iter().map(|id| generate(Style::Refined, *id, &Edits::default()).pieces.len()).sum::<usize>(), name, at)).max_by_key(|v| v.0).unwrap()
            })
        })
        .collect();
    let most = threads.into_iter().map(|t| t.join().unwrap()).max_by_key(|v| v.0).unwrap();
    println!("the fullest view has {} pieces: {} at {:?}", most.0, most.1, most.2);
    assert!(most.0 < 400_000, "{most:?}");
}
