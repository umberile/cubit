//! Who pays for the light, and what happens when nobody does.

use cubit_world::city::{self, Address};
use cubit_world::power::{has_orb, District, Mood, News, Orb, Power, LIVING, PURSE};
use glam::DVec3;

const GATE: Address = Address { side: 0, hall: 0, storey: 0 };
/// The orb behind the first gate.
const FIRST: Orb = Orb { side: 0, hall: 0, storey: 0, reach: 0 };

/// In the street of the first hall, that many stadia inward.
fn street(inward: f64) -> DVec3 {
    GATE.place([inward, 0.0, 0.0])
}

/// Minutes until a district is lost to somebody who stays in it.
fn lasts(power: &mut Power, inward: f64, rate: f64) -> Option<f64> {
    for second in 0..20_000 {
        power.pass(1.0, Some((street(inward), rate)));
        if power.news().iter().any(|n| matches!(n, News::Lost(_))) {
            return Some(second as f64 / 60.0);
        }
    }
    None
}

#[test]
fn a_city_nobody_walks_in_stays_as_it_is() {
    let mut p = Power::default();
    p.pass(3600.0, None);
    assert!(p.is_untouched() && p.news().is_empty() && !p.near(street(3.0)).worn);
    assert_eq!(p.mood(street(3.0)), Some((Mood::Kept, 1.0)));
}

#[test]
fn living_in_a_district_kills_it_and_going_away_in_time_does_not() {
    let mut p = Power::default();
    let time = lasts(&mut p, 3.0, LIVING).unwrap();
    assert!((13.0..17.0).contains(&time), "took {time} minutes");
    assert_eq!(p.mood(street(3.0)).unwrap().0, Mood::Dark);
    p.pass(10.0, None);
    let near = p.near(street(3.0));
    assert_eq!(near.all[(0 - near.first) as usize][0], 0.0, "its light is out");
    assert!(near.worn);

    let mut p = Power::default();
    p.pass(8.0 * 60.0, Some((street(3.0), LIVING)));
    assert_eq!(p.mood(street(3.0)).unwrap().0, Mood::Failing);
    let left = p.left(FIRST);
    p.pass(3600.0 * 2.0, None);
    assert_eq!(p.mood(street(3.0)).unwrap().0, Mood::Kept);
    assert!(p.left(FIRST) < left - 0.08, "and it was paid for");
    assert!(p.news().is_empty());
}

#[test]
fn the_reserve_only_falls() {
    let mut p = Power::default();
    let mut last = 1.0;
    for i in 0..2000 {
        let at = (i % 40) as f64;
        p.pass(5.0, (i % 3 > 0).then_some((street(at), LIVING)));
        p.disturb(street(at), if i % 2 == 0 { 0.03 } else { -0.03 });
        let left = p.left(FIRST);
        assert!(left <= last && left >= 0.0);
        last = left;
    }
    assert!(last < 1.0);
}

#[test]
fn an_empty_orb_leaves_everything_it_paid_for_to_fall_apart() {
    let mut p = Power::default();
    p.charge(street(3.0), PURSE);
    assert!(p.is_dark(FIRST));
    assert_eq!(p.news(), [News::Dark(FIRST)]);
    assert_eq!(p.near(street(3.0)).all[13][2], 0.0, "and it can be seen");
    p.sleep(9.9 * 60.0);
    assert!(p.news().is_empty());
    p.sleep(60.0);
    let lost: Vec<_> = p.news().into_iter().filter(|n| matches!(n, News::Lost(_))).collect();
    assert!((5..200).contains(&lost.len()), "{} districts", lost.len());
    // Its neighbour goes on paying, and holds the line.
    p.sleep(600.0);
    assert!(p.news().is_empty());
    let (districts, orbs) = p.parts();
    assert!(orbs.len() > 1, "somebody else has begun to pay");
    assert!(districts.iter().all(|(d, v)| d.side == 0 && d.hall == 0 && v.is_none_or(|v| v < 0.2)));
}

#[test]
fn a_lost_district_drains_the_orb_next_to_it_for_ever() {
    let mut p = Power::default();
    lasts(&mut p, 3.0, LIVING);
    let before = p.left(FIRST);
    p.sleep(3600.0);
    let after = p.left(FIRST);
    assert!(after < before - 0.1 && after > 0.2, "{before} to {after}");
    assert!(p.news().is_empty(), "but the line holds");
    // Somebody next to it has less time than elsewhere.
    let time = lasts(&mut p, 11.0, LIVING).unwrap();
    assert!(time < 12.0, "took {time} minutes");
}

#[test]
fn every_district_has_an_orb_and_every_orb_its_districts() {
    // The foundations, the void and the centre have none.
    assert!(District::at(GATE.place([200.0, -3000.0, 0.0])).is_none());
    assert!(District::at(street(-2.0)).is_none());
    assert!(District::at(DVec3::new(0.0, 0.0, 0.0)).is_none());
    for (at, from) in [(GATE, 0), (Address { side: 2, hall: 7, storey: 40 }, 20), (Address { side: 1, hall: -33, storey: 0 }, 0)] {
        let mut orbs = std::collections::BTreeSet::new();
        for g in (from * 8..1400).step_by(8) {
            let place = at.place([g as f64 + 4.0, 0.0, 0.0]);
            let (d, share) = District::at(place).unwrap();
            assert_eq!((d.side, d.hall, d.storey, d.number, share), (at.side, at.hall, at.storey, g / 8, 1.0));
            let mut p = Power::default();
            p.charge(place, 1.0);
            let (_, paid) = p.parts();
            let orb = paid[0].0;
            assert!(orb.exists() && has_orb(at, orb.reach * city::REACH + 10));
            orbs.insert(orb);
        }
        assert!((3..20).contains(&orbs.len()), "{} orbs", orbs.len());
    }
}

#[test]
fn what_is_kept_comes_back_the_same() {
    let mut p = Power::default();
    lasts(&mut p, 3.0, LIVING);
    p.pass(300.0, Some((street(30.0), LIVING)));
    p.charge(street(700.0), PURSE);
    p.news();
    let (districts, orbs) = p.parts();
    let mut q = Power::default();
    assert!(orbs.iter().all(|(o, v)| q.restore_orb(*o, *v)));
    assert!(districts.iter().all(|(d, v)| q.restore(*d, *v)));
    assert!(q.news().is_empty());
    for power in [&mut p, &mut q] {
        power.sleep(1200.0);
    }
    assert_eq!(p.parts(), q.parts());
    assert_eq!(p.news(), q.news());
    // And what cannot be is not taken.
    let here = District { side: 0, hall: 0, storey: 0, number: 3 };
    assert!(!q.restore(District { number: -1, ..here }, None) && !q.restore(District { storey: 9999, ..here }, None));
    assert!(!q.restore(District { number: i32::MAX, ..here }, None) && !q.restore(District { side: -7, ..here }, None));
    assert!(!q.restore(here, Some(1.0)) && !q.restore(here, Some(-0.1)) && !q.restore(here, Some(f64::NAN)));
    assert!(!q.restore_orb(Orb { reach: i32::MIN, ..FIRST }, None) && !q.restore_orb(Orb { reach: i32::MAX, ..FIRST }, None));
    assert!(!q.restore_orb(FIRST, Some(PURSE)));
}

#[test]
fn a_long_sleep_in_a_ruined_city_is_short() {
    let mut p = Power::default();
    for n in 0..60 {
        p.charge(street(n as f64 * 90.0), PURSE);
    }
    let start = std::time::Instant::now();
    p.sleep(3600.0);
    let took = start.elapsed().as_secs_f32();
    println!("{} districts, {took:.2} s for an hour", p.parts().0.len());
    assert!(took < 5.0);
}
