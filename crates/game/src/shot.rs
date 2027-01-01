//! Pictures without a window: for checking changes, and for machines with no screen.

use crate::{camera::Camera, lamp, menu::Menu, settings::Settings, streamer::Streamer, window::EXPOSURE, window::FOV_Y};
use cubit_render::{Hands, Page, Renderer, View};
use cubit_world::{Edits, Style};
use std::{fs::File, io::BufWriter, sync::Arc, time::Duration};

pub struct Shot<'a> {
    pub path: &'a str,
    pub size: (u32, u32),
    pub camera: Camera,
    pub style: Style,
    /// What players have changed.
    pub edits: Arc<Edits>,
    pub lamp: bool,
    /// As if the camera were turning that many radians per second.
    pub turning: f32,
    pub hands: Option<Hands>,
    /// With the menu open.
    pub menu: bool,
    pub settings: Settings,
}

pub fn take(shot: Shot) -> Result<(), String> {
    let Shot { path, size: (width, height), camera, style, edits, lamp, turning, hands, menu, settings } = shot;
    let mut renderer = Renderer::offscreen(width, height)?;
    renderer.set_resolution(settings.resolution());
    let mut streamer = Streamer::new(style, edits);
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
    let page = if menu { Menu::new([-1.0; 2]).page(&settings, [width as f32, height as f32]) } else { Page::default() };
    renderer.render(&View { position: camera.position, forward: camera.forward(), fov_y: FOV_Y, hands, ..away }, &page)?;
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
    format!("{} pieces, {:.1}M triangles, {} draws", s.pieces, s.triangles as f64 / 1e6, s.draws)
}
