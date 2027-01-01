//! The lamp you carry. It hangs low at your left side, away from your eyes, or you would never see
//! a shadow it throws.

use cubit_render::Lamp;
use glam::{Mat3, Vec3};

/// Right, up and ahead of the eyes, in metres. Nothing solid comes this close to them.
const HANGS: Vec3 = Vec3::new(-0.24, -0.42, 0.06);

pub struct Carried {
    /// Where it shines. It follows your eyes a moment later.
    aim: Vec3,
    sway: f32,
}

impl Carried {
    pub fn new(forward: Vec3) -> Carried {
        Carried { aim: forward, sway: 0.0 }
    }

    /// `pace` is in metres per second.
    pub fn follow(&mut self, forward: Vec3, pace: f32, dt: f32) {
        let aim = self.aim.lerp(forward, 1.0 - (-dt / 0.07).exp());
        // Halfway through turning right around there is no direction left to keep.
        self.aim = aim.try_normalize().filter(|a| a.dot(forward) > 0.2).unwrap_or(forward);
        self.sway += (pace.min(8.5) / 8.5 - self.sway) * (1.0 - (-dt / 0.25).exp());
    }

    /// `strides` counts steps, `axes` are the camera's right, up and forward.
    pub fn light(&self, strides: f32, time: f32, axes: Mat3) -> Lamp {
        let step = (strides * std::f32::consts::PI).sin();
        let dip = (strides * std::f32::consts::TAU).cos();
        let much = self.sway.sqrt();
        // It never hangs quite still.
        let idle = Vec3::new((time * 0.9).sin(), (time * 0.63).cos() * 0.5, 0.0) * 0.004;
        let at = HANGS + Vec3::new(step * 0.05, dip * 0.025, step * 0.03) * much + idle;
        let aim = Vec3::new(step * 0.035, dip * 0.022 - 0.01, 0.0) * much + idle * 1.5;
        Lamp { at: axes * at, aim: (self.aim + axes * aim).normalize() }
    }
}

/// How it hangs when nothing moves.
pub fn still(forward: Vec3) -> Lamp {
    Carried::new(forward).light(0.0, 0.0, axes(forward))
}

pub fn axes(forward: Vec3) -> Mat3 {
    let right = forward.cross(Vec3::Y).normalize();
    Mat3::from_cols(right, right.cross(forward), forward)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_follows_the_eyes_and_stays_within_the_body() {
        let mut lamp = Carried::new(Vec3::X);
        for i in 0..400 {
            let forward = if i < 200 { Vec3::NEG_X } else { Vec3::Z };
            lamp.follow(forward, 8.5, 0.01);
            let l = lamp.light(i as f32 * 0.05, i as f32 * 0.01, axes(forward));
            // The body keeps a distance of 0.3 m from walls.
            assert!(l.at.with_y(0.0).length() < 0.34 && l.at.y.abs() < 0.5, "{}", l.at);
            assert!(l.aim.is_normalized());
            if i % 200 > 50 {
                assert!(l.aim.dot(forward) > 0.99);
            }
        }
    }
}
