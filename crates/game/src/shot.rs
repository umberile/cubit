//! Pictures without a window: for checking changes, and for machines with no screen.

use crate::{angels::Kind, life::Life, solid::Solids, story::Story, camera::Camera, lamp, menu::{Leaf, Menu}, travel::Sheet, settings::Settings, streamer::Streamer, window::EXPOSURE, window::FOV_Y};
use cubit_render::{hand_width, Hands, Page, Renderer, Stats, View};
use cubit_world::{Edits, Power, Style};
use std::{fs::File, io::BufWriter, sync::Arc, time::Duration};

/// What can lie over the picture.
#[derive(Clone, Copy, Debug)]
pub enum Open {
    Menu(Leaf),
    Sheet,
    /// Something to read.
    Story(crate::story::Leaf),
}

pub struct Shot<'a> {
    pub path: &'a str,
    pub size: (u32, u32),
    pub camera: Camera,
    pub style: Style,
    /// What players have changed.
    pub edits: Arc<Edits>,
    /// And how the districts are.
    pub power: Power,
    pub lamp: bool,
    /// As if the camera were turning that many radians per second.
    pub turning: f32,
    pub hands: Option<Hands>,
    /// With something open.
    pub open: Option<Open>,
    /// What somebody carries and needs.
    pub life: Life,
    /// With one of them so many metres ahead.
    pub angel: Option<(Kind, f64)>,
    /// With what you need and carry on the screen.
    pub needs: bool,
    /// Leaving out what is behind walls.
    pub hiding: bool,
    pub settings: Settings,
}

pub fn take(shot: Shot) -> Result<(), String> {
    let Shot { path, size: (width, height), camera, style, edits, power, lamp, turning, hands, open, life, angel, needs, hiding, settings } = shot;
    let mut renderer = Renderer::offscreen(width, height)?;
    renderer.set_resolution(settings.resolution());
    if hiding {
        renderer.set_hiding(true)?;
    }
    let mut streamer = Streamer::new(style, edits.clone());
    // Look away while loading, so that waiting for uploads costs almost nothing to draw.
    let away = View {
        style,
        position: camera.position + glam::DVec3::Y * 1.0e7,
        forward: glam::Vec3::new(0.01, 1.0, 0.0),
        fov_y: 0.1,
        time: 3.0,
        exposure: EXPOSURE * settings.exposure(),
        lamp: lamp.then(|| lamp::still(camera.forward())),
        turn: glam::Vec3::Y * turning,
        velocity: glam::Vec3::ZERO,
        hands: None,
        closed: 0.0,
        districts: power.near(camera.position),
        actors: &[],
        glows: Default::default(),
        faded: 0.0,
    };
    loop {
        streamer.update(camera.position, &mut renderer);
        if streamer.is_settled() && renderer.is_settled() {
            break;
        }
        if renderer.is_settled() {
            std::thread::sleep(Duration::from_millis(2));
        } else {
            renderer.render(&away, &Page::default())?;
        }
    }
    let size = [width as f32, height as f32];
    let mut page = match open {
        Some(Open::Menu(leaf)) => Menu::at(leaf).page(&settings, size),
        Some(Open::Sheet) => Sheet::new(cubit_world::stops::Row::of(0, 0, 0).expect("the first hall").stop(0), [-1.0; 2], 0).page(size),
        Some(Open::Story(leaf)) => Story::reading(leaf).page(&settings.keys, size).unwrap_or_default(),
        None => Page::default(),
    };
    let mut story = Story::new();
    let (mut actors, mut glows) = (Vec::new(), Default::default());
    if style == Style::PLAYED {
        let districts = power.near(camera.position);
        let mut solids = Solids::new(style, edits);
        let feet = camera.position - glam::DVec3::Y * crate::body::EYE;
        solids.has_room(&crate::body::Body::standing(feet).capsule());
        story.look_around(feet, &solids);
        if let Some((kind, away)) = angel {
            story.pose(kind, &camera, away);
        }
        glows = story.show(&life, &districts, &camera, hands.map(|h| (h.poses[0], hand_width(FOV_Y))), 3.0, &mut actors);
        if needs {
            story.print_all(&mut page, &life, &settings.keys, size);
        }
    }
    renderer.render(&View { position: camera.position, forward: camera.forward(), fov_y: FOV_Y, hands, actors: &actors, glows, faded: life.faded(), ..away }, &page)?;
    let pixels = renderer.capture().expect("offscreen renderers can be captured");

    let fail = |e: &dyn std::fmt::Display| format!("Could not write {path}: {e}");
    let file = BufWriter::new(File::create(path).map_err(|e| fail(&e))?);
    let mut encoder = png::Encoder::new(file, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(|e| fail(&e))?;
    writer.write_image_data(&pixels).map_err(|e| fail(&e))?;
    writer.finish().map_err(|e| fail(&e))?;
    println!("{path}: {} on {}", summary(&renderer), renderer.device_name());
    Ok(())
}

pub fn summary(r: &Renderer) -> String {
    let s = r.stats;
    format!("{} pieces, {:.1}M triangles, {} draws{}", s.pieces, s.triangles as f64 / 1e6, s.draws, hidden(&s))
}

/// What hiding left of the city, if it is on.
pub fn hidden(s: &Stats) -> String {
    let Some(c) = s.sifted else { return String::new() };
    let m = |triangles: u32| triangles as f64 / 1e6;
    format!(
        ", city {:.2}M of {:.2}M triangles, {} pieces hidden, walls {:.2}M",
        m(c.triangles),
        s.city as f64 / 1e6,
        c.hidden,
        m(c.wall_triangles)
    )
}
