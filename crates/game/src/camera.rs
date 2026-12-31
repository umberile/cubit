//! A free camera. Walking, falling and touching things come with the player (roadmap M2).

use cubit_world::{measure::HALF_CITY, STADION};
use glam::{DVec3, Vec3};

/// Eye height of an ordinary person, which is what you are.
pub const EYE: f64 = 1.68;

#[derive(Clone, Copy, Debug)]
pub struct Camera {
    pub position: DVec3,
    /// Radians. 0 looks west, towards the centre of the city; positive turns left, to the south.
    pub yaw: f32,
    pub pitch: f32,
    /// Metres per second.
    pub speed: f64,
}

/// Places worth looking from. `inward` is in stadia from the eastern gate.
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
        let (_, [inward, height, across], [yaw, pitch]) = VIEWS[index];
        Camera {
            position: DVec3::new((HALF_CITY as f64 - inward) * STADION, height, across),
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
}
