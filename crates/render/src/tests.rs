//! Changing chunks while they are drawn, and choosing what to draw. The first needs Vulkan; where there
//! is none, it is not tested.

use super::*;
use cubit_world::city::Address;
use cubit_world::{generate, Change, Edits, Kind, PartId};
use glam::IVec3;

const STYLE: Style = Style::Refined;

fn renderer() -> Option<Renderer> {
    let r = Renderer::offscreen(64, 36);
    if let Err(e) = &r {
        eprintln!("skipped: {e}");
    }
    r.ok()
}

/// A chunk with a gatehouse in it, open and walled up.
fn both() -> (ChunkId, ChunkGeometry, ChunkGeometry) {
    let cell = Address { side: 0, hall: 0, storey: 0 }.base() + IVec3::new(5991, -1, 2);
    let id = ChunkId { tier: 1, coord: cell.div_euclid(IVec3::splat(TIERS[1].cells)) };
    let mut edits = Edits::default();
    let open = generate(STYLE, id, &edits);
    edits.set(PartId { cell, part: Kind::Gatehouse.part(0) }, Some(Change::Sealed));
    (id, open, generate(STYLE, id, &edits))
}

fn draw(r: &mut Renderer) {
    let view = View {
        style: STYLE,
        position: both().0.origin() + DVec3::new(90.0, 180.0, 90.0),
        forward: Vec3::X,
        fov_y: 1.0,
        time: 0.0,
        exposure: 1.0,
        lamp: None,
        turn: Default::default(),
        velocity: Default::default(),
        hands: None,
        closed: 0.0,
        districts: Default::default(),
        actors: &[],
        glows: Default::default(),
        faded: 0.0,
    };
    r.render(&view, &Page::default()).unwrap();
}

#[test]
fn a_changed_chunk_is_there_in_the_very_next_picture() {
    let Some(mut r) = renderer() else { return };
    let (id, open, sealed) = both();
    assert!(r.add_chunk(STYLE, id, &open));
    // Changed twice before anything was drawn, and then once more after.
    for now in [&sealed, &open] {
        assert!(r.replace_chunk(STYLE, id, now));
        assert_eq!(r.uploads.len(), 1, "what is out of date is not sent");
    }
    draw(&mut r);
    // A queue that takes many pictures to work off does not hold it up.
    let many = UPLOAD_BYTES / (open.pieces.len() * size_of::<Instance>()) + 2;
    for i in 1..=many as i32 {
        r.add_chunk(STYLE, ChunkId { coord: id.coord + IVec3::Y * 100 * i, ..id }, &open);
    }
    assert!(r.replace_chunk(STYLE, id, &sealed));
    draw(&mut r);
    assert!(!r.is_settled(), "there was a queue");
    let c = &r.chunks[&(STYLE, id)];
    assert!(c.ready && c.len as usize == sealed.pieces.len());
    assert!(c.min.cmple(open.min.min(sealed.min)).all() && c.max.cmpge(open.max.max(sealed.max)).all());
}

#[test]
fn without_room_the_old_one_stays() {
    let Some(mut r) = renderer() else { return };
    let (id, open, sealed) = both();
    assert!(sealed.pieces.len() > open.pieces.len());
    r.pool = RangePool::new(open.pieces.len() as u32 + 1);
    assert!(r.add_chunk(STYLE, id, &open));
    for drawn in [false, true] {
        let start = r.chunks[&(STYLE, id)].start;
        assert!(!r.replace_chunk(STYLE, id, &sealed));
        let c = &r.chunks[&(STYLE, id)];
        assert_eq!((c.start, c.len as usize, c.ready), (start, open.pieces.len(), drawn));
        assert_eq!(r.uploads.len(), !drawn as usize);
        draw(&mut r);
    }
    assert!(r.retired.is_empty(), "nothing was given back that is still in use");
}

#[test]
fn runs_keep_what_they_must_and_bridge_only_small_gaps() {
    let piece = |x: f32| Instance { pos: [x, 0.0, 0.0], half: [0.5; 3], rot: [0; 4], tag: 0 };
    // Scattered, but the same every time.
    let pieces: Vec<_> = (0..3000u32).map(|i| piece((i.wrapping_mul(2_654_435_761) >> 20) as f32)).collect();
    for limit in [0.0, 300.0, 1000.0, 2500.0, 5000.0] {
        let keep = |mid: Vec3, radius: f32| mid.x - radius < limit;
        let found = runs(&pieces, 100..2900, keep);
        let wanted = |i: u32| keep(Vec3::from(pieces[i as usize].pos), 0.87);
        for i in 0..3000 {
            let drawn = found.iter().filter(|r| r.contains(&i)).count();
            assert!(drawn <= 1);
            assert!(drawn == 1 || !wanted(i) || !(100..2900).contains(&i), "piece {i} is missing");
        }
        assert!(found.iter().all(|r| r.start >= 100 && r.end <= 2900 && wanted(r.start) && wanted(r.end - 1)));
        assert!(found.windows(2).all(|w| w[1].start > w[0].end + 4), "a gap this small should have been bridged");
    }
    assert!(runs(&pieces, 5..5, |_, _| true).is_empty());
    assert_eq!(runs(&pieces, 5..700, |_, _| true), vec![5..700]);
}
