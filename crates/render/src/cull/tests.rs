//! Hiding may never change a picture. Every test here compares one drawn with it and one without.
//! They need Vulkan, and say so and pass where there is none.

use super::*;
use crate::{Page, Renderer, Stats, View};
use cubit_world::city::Address;
use cubit_world::{generate, wanted, ChunkGeometry, ChunkId, Style};
use glam::{DVec3, Vec3};

const EAST: Address = Address { side: 0, hall: 0, storey: 0 };
/// As in crates/game/src/camera.rs: arrival, gate, nave, below and outside.
const VIEWS: [([f64; 3], [f32; 2]); 5] = [
    ([1.4, 1.68, 14.0], [-6.0, 9.0]),
    ([5.6, 60.0, -30.0], [176.0, 8.0]),
    ([2.2, 620.0, 120.0], [-12.0, -6.0]),
    ([4.3, -330.0, 100.0], [-24.0, 14.0]),
    ([-9.0, 700.0, 900.0], [332.0, -14.0]),
];

/// How many cameras to try.
const CAMERAS: usize = 16;

struct Stage {
    renderer: Renderer,
}

fn stage(width: u32, height: u32) -> Option<Stage> {
    let ready = Renderer::offscreen(width, height).and_then(|mut r| {
        r.set_hiding(true)?;
        Ok(r)
    });
    match ready {
        Ok(renderer) => Some(Stage { renderer }),
        Err(e) => {
            println!("SKIPPED, because nothing can be drawn here: {e}");
            None
        }
    }
}

fn look(yaw: f32, pitch: f32) -> Vec3 {
    let ((sy, cy), (sp, cp)) = (yaw.to_radians().sin_cos(), pitch.to_radians().sin_cos());
    Vec3::new(-cy * cp, sp, sy * cp)
}

fn view(style: Style, position: DVec3, forward: Vec3) -> View<'static> {
    View {
        style,
        position,
        forward,
        fov_y: 1.13,
        time: 3.0,
        exposure: 1.0,
        lamp: Some(crate::Lamp { at: Vec3::new(0.1, -0.4, 0.1), aim: forward }),
        turn: Vec3::ZERO,
        velocity: Vec3::ZERO,
        hands: None,
        closed: 0.0,
        districts: Default::default(),
        actors: &[],
        glows: Default::default(),
        faded: 0.0,
    }
}

fn at(style: Style, hall: Address, (place, [yaw, pitch]): ([f64; 3], [f32; 2])) -> View<'static> {
    view(style, hall.place(place), look(yaw, pitch))
}

/// Everything around a place.
fn city(style: Style, place: DVec3) -> Vec<(ChunkId, ChunkGeometry)> {
    let ids = wanted(place);
    let share = ids.len().div_ceil(4).max(1);
    std::thread::scope(|s| {
        let parts: Vec<_> = ids.chunks(share).map(|c| s.spawn(move || c.iter().map(|id| (*id, generate(style, *id, &Default::default()))).collect::<Vec<_>>())).collect();
        parts.into_iter().flat_map(|p| p.join().unwrap()).collect()
    })
}

impl Stage {
    fn load(&mut self, style: Style, place: DVec3) {
        for (id, geometry) in city(style, place) {
            assert!(self.renderer.add_chunk(style, id, &geometry));
        }
        // From far away, because nobody looks at these frames.
        let away = view(style, place + DVec3::Y * 1e7, Vec3::new(0.01, 1.0, 0.0));
        while !self.renderer.is_settled() {
            self.renderer.render(&away, &Page::default()).unwrap();
        }
    }

    fn draw(&mut self, view: &View, hiding: bool) -> (Vec<u8>, Stats) {
        self.renderer.set_hiding(hiding).unwrap();
        self.renderer.render(view, &Page::default()).unwrap();
        (self.renderer.capture().unwrap(), self.renderer.stats)
    }

    /// Without the sun, frames are quick, and shadows are not what is tested here. Something must
    /// have been drawn before.
    fn without_sun(&mut self, style: Style) {
        self.renderer.suns[style as usize] = None;
    }

    /// Draws both ways, and returns how many pixels differ and what was hidden.
    fn compare(&mut self, view: &View) -> (usize, Sifted, Stats) {
        let (mut on, mut stats) = self.draw(view, true);
        // Shadow maps are drawn over several frames, and both pictures need the same ones.
        while stats.shadows > 0 {
            (on, stats) = self.draw(view, true);
        }
        let (off, plain) = self.draw(view, false);
        assert!(plain.sifted.is_none(), "it hides even when it is off");
        let sifted = stats.sifted.expect("it hides nothing even when it is on");
        (differences(&on, &off), sifted, stats)
    }

    /// Draws both ways, and insists that nobody can tell.
    fn check(&mut self, name: &str, view: &View) -> Sifted {
        let (wrong, s, stats) = self.compare(view);
        println!(
            "{name}: {:.2}M of {:.2}M triangles drawn, and {:.2}M for walls. Pieces: {} drawn, {} hidden, {} outside",
            s.triangles as f32 / 1e6,
            stats.city as f32 / 1e6,
            s.wall_triangles as f32 / 1e6,
            s.drawn,
            s.hidden,
            s.outside
        );
        assert_eq!(wrong, 0, "{name}: pixels differ");
        s
    }
}

fn differences(a: &[u8], b: &[u8]) -> usize {
    a.chunks(4).zip(b.chunks(4)).filter(|(a, b)| a != b).count()
}

/// In two halves, so that they can run side by side.
#[test]
fn three_styles_look_the_same() {
    styles_look_the_same(&Style::ALL[..3]);
}

#[test]
fn the_other_three_styles_look_the_same() {
    styles_look_the_same(&Style::ALL[3..]);
}

fn styles_look_the_same(styles: &[Style]) {
    let Some(mut s) = stage(256, 144) else { return };
    for &style in styles {
        s.load(style, EAST.place(VIEWS[0].0));
        for (name, i) in [("arrival", 0), ("below", 3), ("outside", 4)] {
            s.check(&format!("{style:?} {name}"), &at(style, EAST, VIEWS[i]));
            s.without_sun(style);
        }
        s.renderer.clear_style(style);
    }
}

#[test]
fn places_all_over_the_city_look_the_same() {
    let style = Style::Refined;
    let Some(mut s) = stage(256, 144) else { return };
    let places = [
        ("court", [1, 5, 40], ([453.0, 1.7, 14.0], [-20.0, 16.0])),
        ("chasm", [1, 5, 40], ([549.0, 1.7, 20.0], [-30.0, -14.0])),
        ("heart", [2, 0, 3], ([5878.9, 1.7, 20.0], [0.0, -8.0])),
        ("foundation", [3, 0, 0], ([200.0, -26080.0, 30.0], [20.0, 10.0])),
    ];
    for (name, [side, hall, storey], v) in places {
        let view = at(style, Address { side, hall, storey }, v);
        s.load(style, view.position);
        s.check(name, &view);
        s.without_sun(style);
        if name == "foundation" {
            // The pyramid has to fit pictures of any size.
            for share in [0.999, 0.61, 0.507, 0.23, 0.01] {
                s.renderer.set_resolution(share);
                s.check(&format!("{name} at {share}"), &view);
            }
        }
        s.renderer.clear_style(style);
    }
}

/// A picture can be a single pixel, and a level of the pyramid one block wide and hundreds high.
#[test]
fn pictures_of_any_shape_look_the_same() {
    let style = Style::Refined;
    let view = at(style, Address { side: 3, hall: 0, storey: 0 }, ([200.0, -26080.0, 30.0], [20.0, 10.0]));
    for (width, height) in [(1, 1), (17, 1000), (1000, 17), (255, 257)] {
        let Some(mut s) = stage(width, height) else { return };
        s.load(style, view.position);
        let sifted = s.check(&format!("{width}x{height}"), &view);
        assert!(sifted.hidden > 0, "nothing is hidden at {width}x{height}");
    }
}

#[test]
fn no_camera_sees_a_difference() {
    let style = Style::Refined;
    let Some(mut s) = stage(256, 144) else { return };
    let gate = EAST.place(VIEWS[0].0);
    s.load(style, gate);
    s.check("once with the sun", &at(style, EAST, VIEWS[0]));
    s.without_sun(style);

    // Anywhere, also inside of walls, and looking along the surface of one.
    let mut state = 7u32;
    let mut random = || {
        state = state.wrapping_mul(747_796_405).wrapping_add(2_891_336_453);
        ((state ^ state >> 15) >> 8) as f32 / (1 << 24) as f32
    };
    let mut views = Vec::new();
    for i in 0..CAMERAS {
        let mut place = gate + DVec3::new(random() as f64 * -2500.0, random() as f64 * 900.0 - 300.0, random() as f64 * 800.0 - 400.0);
        let mut forward = look(random() * 360.0, random() * 120.0 - 60.0);
        if i % 4 == 0 {
            place.z = if i % 8 == 0 { 277.5 } else { -277.5 } + random() as f64 * 4.0 - 2.0;
            forward = Vec3::new(if random() > 0.5 { -1.0 } else { 1.0 }, 0.0, random() * 0.02 - 0.01).normalize();
        }
        views.push(view(style, place, forward));
    }
    let wrong: Vec<_> = views.iter().map(|v| s.compare(v).0).collect();
    assert!(wrong.iter().all(|n| *n == 0), "pixels differ: {wrong:?}");

    // Nothing of an earlier frame may be left in a later one.
    let (first, _) = s.draw(&views[1], true);
    s.draw(&views[2], true);
    s.draw(&at(style, EAST, VIEWS[4]), true);
    assert_eq!(differences(&first, &s.draw(&views[1], true).0), 0, "it remembers another view");

    // If something in front of walls is taken for hidden, these tests have to notice.
    let sifted = s.check("arrival", &at(style, EAST, VIEWS[0]));
    s.renderer.hiding.as_mut().unwrap().margin = 0.9;
    let wrong = s.compare(&at(style, EAST, VIEWS[0])).0;
    println!("with a wrong margin {wrong} pixels differ");
    assert!(wrong > 50, "the test is blind");

    // And it has to be worth it.
    let all = sifted.drawn + sifted.hidden + sifted.outside;
    assert!(sifted.hidden * 10 > all * 3, "only {} of {all} pieces are hidden", sifted.hidden);
    assert!(sifted.triangles > 0 && sifted.walls > 0);
}

#[test]
fn nothing_is_missing_while_the_city_loads() {
    let style = Style::Refined;
    let Some(mut s) = stage(256, 144) else { return };
    let view = at(style, EAST, VIEWS[2]);
    // Shadow maps have to be wiped once before anything reads them.
    s.draw(&view, true);
    s.without_sun(style);
    let mut chunks = city(style, view.position);
    // Not nearest first, so that there are gaps, and things behind them.
    chunks.sort_by_key(|(id, _)| (id.coord.x.wrapping_mul(31) ^ id.coord.y.wrapping_mul(17) ^ id.coord.z) & 7);
    let mut before = Vec::new();
    for part in chunks.chunks(chunks.len().div_ceil(8)) {
        for (id, geometry) in part {
            s.renderer.add_chunk(style, *id, geometry);
        }
        // What arrives in a frame is already drawn in it.
        while !s.renderer.is_settled() {
            let (on, _) = s.draw(&view, true);
            if s.renderer.is_settled() {
                assert_eq!(differences(&on, &s.draw(&view, false).0), 0);
                assert!(on != before, "nothing came");
                before = on;
            }
        }
    }
    // What is gone must not hide anything.
    for (id, _) in chunks.iter().step_by(2) {
        s.renderer.remove_chunk(style, *id);
    }
    s.check("half of it gone", &view);
}

#[test]
fn batches_hold_everything_once_and_in_order() {
    let piece = |first_index, instance_count, first_instance| Indirect {
        index_count: 36,
        instance_count,
        first_index,
        vertex_offset: 0,
        first_instance,
    };
    let indirect = [piece(0, 1, 5), piece(9, 64, 100), piece(0, 65, 200), piece(9, 300, 1000), piece(4, 7, 3)];
    let draws: Vec<_> = (0..5).map(|i| DrawData { origin: [i as f32; 3], radius: i as f32 + 0.5 }).collect();
    let (batches, cut) = cut(&draws, &indirect, &(0..4), &(4..5), |i| i.first_index == 0).unwrap();
    assert_eq!(cut, Cut { opaque: 0..9, glass: 9..10, walls: 10..13 });
    let pieces = |r: &DrawRange| -> Vec<u32> {
        batches[r.start as usize..r.end as usize].iter().flat_map(|b| b.first..b.first + b.count).collect()
    };
    assert_eq!(pieces(&cut.opaque), (5..6).chain(100..164).chain(200..265).chain(1000..1300).collect::<Vec<_>>());
    assert_eq!(pieces(&cut.glass), [3, 4, 5, 6, 7, 8, 9]);
    assert_eq!(pieces(&cut.walls), (5..6).chain(200..265).collect::<Vec<_>>());
    let mut slot = 0;
    for b in &batches {
        assert!(b.slot == slot && (1..=BATCH).contains(&b.count));
        assert!(b.radius == b.origin[0] + 0.5 && b.index_count == 36);
        slot += b.count;
    }

    // More than fits is for somebody else.
    let many = vec![piece(1, 1, 0); MAX_BATCHES + 1];
    let draws = vec![DrawData { origin: [0.0; 3], radius: 1.0 }; MAX_BATCHES + 1];
    let all = MAX_BATCHES as u32;
    assert!(super::cut(&draws, &many, &(0..all), &(0..0), |_| false).is_some());
    assert!(super::cut(&draws, &many, &(0..all), &(all..all + 1), |_| false).is_none());
    assert!(super::cut(&draws, &[piece(1, MAX_PLACES + 1, 0)], &(0..1), &(0..0), |_| false).is_none());
}

/// The shaders count on these. Every member is 4 or 8 bytes wide, so equal sizes mean equal layouts.
#[test]
fn sizes_match_the_shaders() {
    assert_eq!(size_of::<Batch>(), 9 * 4);
    assert_eq!(size_of::<Push>(), 3 * 8 + 2 * 4);
    assert_eq!(size_of::<Sifted>(), 6 * 4);
    assert_eq!(size_of::<crate::FrameData>() % 8, 0);
    assert_eq!(std::mem::offset_of!(crate::FrameData, batches) % 8, 0);
}
