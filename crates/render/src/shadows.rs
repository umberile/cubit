//! Which shadow maps to draw again.
//!
//! The sun and the city stand still, so a shadow map stays right for as long as it covers what you
//! look at. Each one is fixed to a place in the world and kept until you have moved or turned away
//! from it, or something in it has loaded. Then at most one is drawn again in every frame, so that no
//! frame has to pay for all of them.

use crate::targets::{CASCADES, SHADOW_SIZE};
use cubit_world::Style;
use glam::{DVec3, Mat4, Vec3, Vec4};

/// Half-width of each map in metres, and how deep the light's view is.
pub const RADIUS: [f32; CASCADES] = [90.0, 420.0, 2000.0, 9500.0];
const SUN_RANGE: f32 = 30_000.0;

// Shares of a map's half-width.
/// How far ahead of the camera its middle belongs.
const AHEAD: f32 = 0.6;
/// How far the middle may be from there, and how far the camera may go, before it is drawn again.
const DRIFT: f64 = 0.25;
const WALK: f64 = 0.05;
/// Further than this it is of no use, and cannot wait for its turn.
const LOST: f64 = 0.6;

/// How far the camera can go before a map is drawn again, in metres. Detail shrinks away with its
/// distance from the camera. It has to be drawn into the map as if seen from this much further away,
/// or its old shadow would be larger than itself, and cover it.
pub fn slack(cascade: usize) -> f32 {
    RADIUS[cascade] * WALK as f32
}

pub fn texel(cascade: usize) -> f32 {
    2.0 * RADIUS[cascade] / SHADOW_SIZE as f32
}

#[derive(Clone, Copy)]
struct Map {
    /// Its middle, measured across the light in the world.
    middle: [f64; 2],
    /// Where the camera was. Depths are measured from there.
    camera: DVec3,
    /// The frame it was drawn in.
    drawn: u64,
    /// Something in it has loaded since.
    changed: bool,
}

/// The directions of the light's view.
#[derive(Clone, Copy)]
struct Light {
    sun: Vec3,
    side: Vec3,
    top: Vec3,
}

pub struct Shadows {
    style: Option<Style>,
    light: Light,
    maps: [Option<Map>; CASCADES],
    camera: DVec3,
    frame: u64,
}

impl Shadows {
    pub fn new() -> Shadows {
        let light = Light { sun: Vec3::Y, side: Vec3::X, top: Vec3::Z };
        Shadows { style: None, light, maps: [None; CASCADES], camera: DVec3::ZERO, frame: 0 }
    }

    /// Forgets every map.
    pub fn clear(&mut self) {
        (self.style, self.maps) = (None, [None; CASCADES]);
    }

    /// Something with these bounds, relative to the camera of the last `follow`, was not there when
    /// the map was drawn.
    pub fn change(&mut self, cascade: usize, mid: Vec3, half: Vec3) {
        if self.covers(cascade, mid, half) {
            self.maps[cascade].as_mut().unwrap().changed = true;
        }
    }

    /// Sets the camera. Call before anything else in a frame.
    pub fn follow(&mut self, style: Style, sun: Vec3, camera: DVec3) {
        if self.style != Some(style) {
            let side = sun.cross(Vec3::Y).try_normalize().unwrap_or(Vec3::X);
            self.light = Light { sun, side, top: side.cross(sun) };
            (self.style, self.maps) = (Some(style), [None; CASCADES]);
        }
        self.camera = camera;
        self.frame += 1;
    }

    /// Chooses the maps to draw in this frame, and moves them to where they belong.
    pub fn choose(&mut self, forward: Vec3) -> [bool; CASCADES] {
        let Light { side, top, .. } = self.light;
        let mut chosen = [false; CASCADES];
        let mut waiting: Option<(u64, usize)> = None;
        let wanted: [[f64; 2]; CASCADES] = std::array::from_fn(|i| {
            // In whole texels of the world, so that shadow edges stay put when a map moves.
            let texel = texel(i) as f64;
            [side, top].map(|axis| {
                let at = self.camera.dot(axis.as_dvec3()) + (forward * RADIUS[i] * AHEAD).dot(axis) as f64;
                (at / texel).floor() * texel
            })
        });
        for i in 0..CASCADES {
            let radius = RADIUS[i] as f64;
            let Some(map) = &self.maps[i] else {
                chosen[i] = true;
                continue;
            };
            let drift = (0..2).map(|a| (map.middle[a] - wanted[i][a]).abs()).fold(0.0, f64::max) / radius;
            let walked = map.camera.distance(self.camera) / radius;
            if drift.max(walked) > LOST {
                chosen[i] = true;
            } else if (map.changed || drift > DRIFT || walked > WALK) && waiting.is_none_or(|(d, _)| map.drawn < d) {
                waiting = Some((map.drawn, i));
            }
        }
        if let (Some((_, i)), false) = (waiting, chosen.contains(&true)) {
            chosen[i] = true;
        }
        for i in (0..CASCADES).filter(|i| chosen[*i]) {
            let map = Map { middle: wanted[i], camera: self.camera, drawn: self.frame, changed: false };
            self.maps[i] = Some(map);
        }
        chosen
    }

    /// The middle of a map across the light, seen from the camera.
    fn middle(&self, cascade: usize) -> Option<[f32; 2]> {
        let map = self.maps[cascade]?;
        let axes = [self.light.side, self.light.top];
        Some(std::array::from_fn(|a| (map.middle[a] - self.camera.dot(axes[a].as_dvec3())) as f32))
    }

    /// Whether something with these bounds, relative to the camera, can throw a shadow into a map.
    pub fn covers(&self, cascade: usize, mid: Vec3, half: Vec3) -> bool {
        let Some([x, y]) = self.middle(cascade) else { return false };
        let over = |axis: Vec3, at: f32| (mid.dot(axis) - at).abs() < RADIUS[cascade] + half.dot(axis.abs());
        over(self.light.side, x) && over(self.light.top, y)
    }

    /// From a place relative to the camera to a place in the map.
    pub fn projection(&self, cascade: usize) -> Mat4 {
        let (Some([x, y]), Some(map)) = (self.middle(cascade), self.maps[cascade]) else { return Mat4::IDENTITY };
        let Light { sun, side, top } = self.light;
        let radius = RADIUS[cascade];
        let since = (self.camera - map.camera).as_vec3();
        // Written as rows: across, up, and away from the sun.
        Mat4::from_cols(
            (side / radius).extend(-x / radius),
            (top / radius).extend(-y / radius),
            (-sun / (2.0 * SUN_RANGE)).extend(0.5 - sun.dot(since) / (2.0 * SUN_RANGE)),
            Vec4::W,
        )
        .transpose()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HERE: DVec3 = DVec3::new(1.1e6, 1.7, -340.0);

    fn step(s: &mut Shadows, camera: DVec3, forward: Vec3) -> usize {
        s.follow(Style::Refined, Vec3::new(-0.5, 0.7, 0.3).normalize(), camera);
        s.choose(forward).iter().filter(|c| **c).count()
    }

    #[test]
    fn standing_still_draws_everything_once() {
        let mut s = Shadows::new();
        assert_eq!(step(&mut s, HERE, Vec3::NEG_X), CASCADES);
        assert!((0..100).all(|_| step(&mut s, HERE, Vec3::NEG_X) == 0));
        // A little looking around costs nothing either.
        assert!((0..100).all(|i| step(&mut s, HERE, Vec3::new(-1.0, 0.0, (i as f32 * 0.2).sin() * 0.15).normalize()) == 0));
        // Somewhere else, nothing that was drawn is of use.
        assert_eq!(step(&mut s, HERE + DVec3::X * 50_000.0, Vec3::NEG_X), CASCADES);
    }

    #[test]
    fn what_loads_is_drawn_soon_and_one_map_at_a_time() {
        let mut s = Shadows::new();
        step(&mut s, HERE, Vec3::NEG_X);
        for i in 0..CASCADES {
            s.change(i, Vec3::new(-50.0, 0.0, 0.0), Vec3::ONE);
        }
        assert!((0..CASCADES).all(|_| step(&mut s, HERE, Vec3::NEG_X) == 1));
        assert_eq!(step(&mut s, HERE, Vec3::NEG_X), 0);
        // It is too far to the side for all but the widest map.
        (0..CASCADES).for_each(|i| s.change(i, Vec3::new(0.0, 0.0, 6000.0), Vec3::ONE));
        assert_eq!(step(&mut s, HERE, Vec3::NEG_X), 1);
        assert_eq!(step(&mut s, HERE, Vec3::NEG_X), 0);
    }

    #[test]
    fn running_and_turning_always_keeps_what_is_near_covered() {
        let mut s = Shadows::new();
        step(&mut s, HERE, Vec3::NEG_X);
        let mut drawn = 0;
        for i in 0..2000 {
            // Two turns a minute while running, at 60 frames a second.
            let (time, angle) = (i as f32 / 60.0, i as f32 / 60.0 * 0.21);
            let forward = Vec3::new(-angle.cos(), 0.0, angle.sin());
            let n = step(&mut s, HERE + DVec3::X * time as f64 * -8.5, forward);
            assert!(n <= 1);
            drawn += n;
            for (c, radius) in RADIUS.iter().enumerate() {
                let p = s.projection(c).project_point3(forward * radius * 0.6);
                assert!(p.x.abs() < 0.3 && p.y.abs() < 0.3, "{c} {p}");
            }
        }
        assert!(drawn < 200, "{drawn} of 8000");
    }

    #[test]
    fn a_quick_look_around_is_cheap() {
        // As in the measuring tour: once around in seven seconds, at 100 frames a second.
        let mut s = Shadows::new();
        step(&mut s, HERE, Vec3::NEG_X);
        let turned = (0..700).map(|i| (i as f32 / 700.0 * std::f32::consts::TAU).sin_cos());
        let drawn: usize = turned.map(|(sin, cos)| step(&mut s, HERE, Vec3::new(-cos, 0.0, sin))).sum();
        println!("{drawn} of {} maps drawn", 700 * CASCADES);
        assert!(drawn < 140);
    }

    #[test]
    fn a_kept_map_shows_the_same_place() {
        let mut s = Shadows::new();
        step(&mut s, HERE, Vec3::NEG_X);
        let place = HERE + DVec3::new(-30.0, 4.0, 12.0);
        let before = s.projection(0).project_point3((place - HERE).as_vec3());
        let moved = HERE + DVec3::new(-3.0, 1.0, 2.0);
        assert_eq!(step(&mut s, moved, Vec3::NEG_X), 0);
        let after = s.projection(0).project_point3((place - moved).as_vec3());
        assert!((before - after).abs().max_element() < 1e-6, "{before} {after}");
    }
}
