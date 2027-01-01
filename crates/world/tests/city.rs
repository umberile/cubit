use cubit_world::city::is_open;
use cubit_world::measure::{cell_at, cell_origin, CITY_STADIA, HALF_CITY};
use cubit_world::*;
use glam::{DVec3, IVec3, Vec3};

const SPAWN: DVec3 = DVec3::new((HALF_CITY - 6) as f64 * STADION, 2.0, 0.0);

fn fingerprint(style: Style, ids: &[ChunkId]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    let mut eat = |v: u32| h = (h ^ v as u64).wrapping_mul(0x0000_0100_0000_01b3);
    for &id in ids {
        for p in generate(style, id, &Edits::default()).pieces {
            p.pos.to_array().iter().chain(&p.half.to_array()).chain(&p.rot.to_array()).for_each(|f| eat(f.to_bits()));
            eat(p.shape.0 as u32 | (p.material as u32) << 8 | (p.seed as u32) << 16);
        }
    }
    h
}

/// The city is one fixed place. If this fails and you did not mean to change the city, the
/// generator has become platform-dependent or order-dependent. If you did mean to, update it.
#[test]
fn the_city_has_not_changed() {
    let near: Vec<_> = wanted(SPAWN).into_iter().take(400).collect();
    let got = fingerprint(Style::Basilica, &near);
    assert_eq!(got, 0xa152_bdcb_3fed_2fd7, "the city is now {got:#018x}");
}

#[test]
fn the_city_is_twelve_thousand_stadia() {
    assert_eq!(CITY_STADIA as f64 * STADION, 2_220_000.0);
}

#[test]
fn cells_and_positions_agree_even_at_the_far_corner() {
    for c in [IVec3::ZERO, IVec3::new(-3, -7, 1), IVec3::new(HALF_CITY - 1, 11_855, -HALF_CITY)] {
        assert_eq!(cell_at(cell_origin(c)), c);
        assert_eq!(cell_at(cell_origin(c) + DVec3::splat(STADION - 1e-6)), c);
    }
}

/// The reason positions are f64 and rendering is camera-relative.
#[test]
fn a_millimetre_survives_at_the_edge_of_the_city() {
    let id = ChunkId { tier: 2, coord: IVec3::new(HALF_CITY - 1, 11_855, HALF_CITY - 1) };
    let camera = id.origin() + DVec3::new(20.0, 2.0, 20.0);
    let moved = camera + DVec3::new(0.001, 0.0, 0.0);
    let relative = |cam: DVec3| (id.origin() - cam).as_vec3() + Vec3::new(30.0, 2.0, 30.0);
    let shift = relative(camera).x - relative(moved).x;
    assert!((shift - 0.001).abs() < 1e-5, "camera-relative shift was {shift}");
    // The naive way loses it completely.
    assert_eq!(camera.x as f32, moved.x as f32);
}

#[test]
fn pieces_are_finite_and_inside_their_bounds() {
    for (style, id) in Style::ALL.into_iter().flat_map(|s| wanted(SPAWN).into_iter().take(1500).map(move |id| (s, id))) {
        let g = generate(style, id, &Edits::default());
        let mut counted = 0;
        for r in &g.ranges {
            counted += r.len();
        }
        assert_eq!(counted, g.pieces.len());
        for p in &g.pieces {
            assert!(p.pos.is_finite() && p.rot.is_normalized(), "{p:?}");
            assert!(p.half.min_element() > 0.0, "{p:?}");
            assert!((p.shape.0 as usize) < Shape::COUNT, "{p:?}");
            assert!((p.pos - p.extent()).cmpge(g.min).all() && (p.pos + p.extent()).cmple(g.max).all());
        }
    }
}

#[test]
fn the_view_fits_its_budget_in_every_style() {
    let ids = wanted(SPAWN);
    for style in Style::ALL {
        let mut per_tier = [0usize; 3];
        let mut largest = 0;
        for &id in &ids {
            let n = generate(style, id, &Edits::default()).pieces.len();
            per_tier[id.tier as usize] += n;
            largest = largest.max(n);
        }
        println!("{:10} pieces per tier {per_tier:?}, largest chunk {largest}", style.name());
        assert!(per_tier.iter().sum::<usize>() < 600_000, "{style:?} {per_tier:?}");
        // A chunk has to fit in one upload.
        assert!(largest < 100_000, "{style:?} {largest}");
    }
}

#[test]
fn the_gate_is_open_and_you_can_stand_inside_it() {
    assert!(is_open(IVec3::new(HALF_CITY - 1, 0, 0)));
    assert!(is_open(IVec3::new(HALF_CITY, 0, 0)));
    assert!(!is_open(IVec3::new(HALF_CITY - 1, 0, 2)));
    assert!(is_open(cell_at(SPAWN)));
}
