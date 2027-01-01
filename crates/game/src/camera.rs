//! Where you look from, and how it flies when it is not in a body.

use crate::body::EYE;
use cubit_world::city::Address;
use glam::{DVec3, Vec3};

#[derive(Clone, Copy, Debug)]
pub struct Camera {
    pub position: DVec3,
    /// Radians. 0 looks west, towards the centre of the city; positive turns left, to the south.
    pub yaw: f32,
    pub pitch: f32,
    /// Metres per second.
    pub speed: f64,
}

/// The hall behind the gate you arrive at.
pub const EAST: Address = Address { side: 0, hall: 0, storey: 0 };

/// Places worth looking from, in the eastern hall. `inward` is in stadia from the gate.
pub const VIEWS: [(&str, [f64; 3], [f32; 2]); 5] = [
    // name, [stadia inward, metres above the street, metres across], [yaw, pitch] in degrees
    ("arrival", [1.4, EYE, 14.0], [-6.0, 9.0]),
    ("gate", [5.6, 60.0, -30.0], [176.0, 8.0]),
    ("nave", [2.2, 620.0, 120.0], [-12.0, -6.0]),
    ("below", [4.3, -330.0, 100.0], [-24.0, 14.0]),
    ("outside", [-9.0, 700.0, 900.0], [152.0 + 180.0, -14.0]),
];

impl Camera {
    pub fn at_view(index: usize) -> Camera {
        let (_, place, direction) = VIEWS[index];
        Camera::looking(place, direction)
    }

    /// In the units of `VIEWS`.
    pub fn looking(place: [f64; 3], direction: [f32; 2]) -> Camera {
        Camera::within(EAST, place, direction)
    }

    /// The same in any other hall.
    pub fn within(hall: Address, place: [f64; 3], [yaw, pitch]: [f32; 2]) -> Camera {
        Camera {
            position: hall.place(place),
            yaw: yaw.to_radians(),
            pitch: pitch.to_radians(),
            speed: 12.0,
        }
    }

    pub fn forward(&self) -> Vec3 {
        let (sy, cy) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        Vec3::new(-cy * cp, sp, sy * cp)
    }

    /// By a movement of the mouse: right, and towards you.
    pub fn turn(&mut self, dx: f64, dy: f64) {
        const SENSITIVITY: f64 = 0.0018;
        self.yaw = (self.yaw - (dx * SENSITIVITY) as f32) % std::f32::consts::TAU;
        self.pitch = (self.pitch - (dy * SENSITIVITY) as f32).clamp(-1.55, 1.55);
    }

    /// `push` is right, up, forward, each from -1 to 1.
    pub fn fly(&mut self, push: Vec3, fast: bool, dt: f64) {
        let forward = self.forward();
        let right = forward.cross(Vec3::Y).normalize();
        let way = right * push.x + Vec3::Y * push.y + forward * push.z;
        if way != Vec3::ZERO {
            let speed = self.speed * if fast { 10.0 } else { 1.0 };
            self.position += way.normalize().as_dvec3() * speed * dt;
        }
    }

    pub fn change_speed(&mut self, notches: f64) {
        self.speed = (self.speed * 1.25f64.powf(notches)).clamp(0.5, 5000.0);
    }
}

/// How the camera is moving, smoothed. It follows a start at once and lets go more slowly, so that
/// what hides during motion does not flicker at every small correction.
#[derive(Default)]
pub struct Motion {
    pub turn: Vec3,
    pub velocity: Vec3,
    last: Option<(DVec3, Vec3)>,
}

impl Motion {
    pub fn follow(&mut self, camera: &Camera, dt: f64) {
        let now = (camera.position, camera.forward());
        let (position, forward) = self.last.replace(now).unwrap_or(now);
        if dt <= 0.0 {
            return;
        }
        let ease = |from: Vec3, to: Vec3| {
            let seconds = if to.length() > from.length() { 0.05 } else { 0.22 };
            from.lerp(to, 1.0 - (-dt as f32 / seconds).exp())
        };
        self.turn = ease(self.turn, forward.cross(now.1) / dt as f32);
        self.velocity = ease(self.velocity, ((now.0 - position) / dt).as_vec3());
    }

    /// Call after jumping somewhere, which is not motion.
    pub fn forget(&mut self) {
        *self = Motion::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mouse_right_turns_right_and_d_moves_right() {
        let mut c = Camera::at_view(0);
        (c.yaw, c.pitch) = (0.0, 0.0);
        assert!((c.forward() - Vec3::NEG_X).length() < 1e-6);
        // Facing west, right is north, which is -Z.
        let start = c.position;
        c.fly(Vec3::X, false, 1.0);
        assert!(c.position.z < start.z - 1.0);
        c.turn(100.0, 0.0);
        assert!(c.forward().z < -0.1);
    }

    #[test]
    fn motion_starts_fast_fades_and_survives_a_jump() {
        let mut c = Camera::at_view(0);
        let mut m = Motion::default();
        m.follow(&c, 0.016);
        for _ in 0..30 {
            c.turn(10.0, 0.0);
            m.follow(&c, 0.016);
        }
        // 0.018 radians every 16 ms, and a little less because the camera looks up.
        assert!((m.turn.length() - 1.12).abs() < 0.05, "{}", m.turn);
        for _ in 0..90 {
            m.follow(&c, 0.016);
        }
        assert!(m.turn.length() < 0.01);
        c = Camera::at_view(1);
        m.forget();
        m.follow(&c, 0.016);
        assert_eq!((m.turn, m.velocity), (Vec3::ZERO, Vec3::ZERO));
    }
}
