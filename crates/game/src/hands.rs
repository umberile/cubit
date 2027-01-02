//! What the player's hands are doing, and what has happened to them.

use cubit_render::{HandPose, Hands, SEAMS};
use glam::{EulerRot, Quat, Vec3};

/// A way of holding the right hand. The left does the same, mirrored.
struct Hold {
    wrist: [f32; 3],
    /// Degrees the hand is turned to the left, up, and rolled over to the left.
    turn: [f32; 3],
    elbow: [f32; 3],
    curl: [f32; 5],
    spread: f32,
}

const IDLE: Hold = Hold {
    wrist: [0.185, -0.205, -0.330],
    turn: [26.0, 40.0, 16.0],
    elbow: [0.290, -0.42, -0.10],
    curl: [0.20, 0.24, 0.30, 0.36, 0.42],
    spread: 0.3,
};
const RUN: Hold = Hold {
    wrist: [0.165, -0.165, -0.330],
    turn: [22.0, 30.0, 14.0],
    elbow: [0.275, -0.37, -0.10],
    curl: [0.28, 0.74, 0.80, 0.84, 0.88],
    spread: 0.1,
};
const FALL: Hold = Hold {
    wrist: [0.215, -0.085, -0.370],
    turn: [-10.0, 34.0, -8.0],
    elbow: [0.290, -0.34, -0.12],
    curl: [0.02, 0.10, 0.06, 0.08, 0.14],
    spread: 1.0,
};
const REACH: Hold = Hold {
    wrist: [0.135, -0.030, -0.400],
    turn: [6.0, 64.0, 2.0],
    elbow: [0.245, -0.32, -0.16],
    curl: [0.25, 0.28, 0.26, 0.28, 0.32],
    spread: 0.5,
};
const PULL: Hold = Hold { wrist: [0.145, -0.225, -0.370], turn: [6.0, 52.0, 2.0], ..REACH };
const LOOK: Hold = Hold {
    wrist: [0.095, -0.150, -0.340],
    turn: [7.0, 62.0, 6.0],
    elbow: [0.215, -0.40, -0.17],
    curl: [0.14, 0.10, 0.12, 0.16, 0.22],
    spread: 0.55,
};
/// Around something upright, with the thumb on top.
const GRIP: Hold = Hold {
    wrist: [0.215, -0.198, -0.300],
    turn: [16.0, 14.0, -72.0],
    elbow: [0.300, -0.36, -0.04],
    curl: [0.62, 0.84, 0.86, 0.88, 0.90],
    spread: 0.0,
};

/// What a hand in `GRIP` holds: where that is, and which way is up along it.
pub fn held(p: &HandPose) -> (Vec3, Vec3) {
    (p.wrist + p.turn * Vec3::new(0.004, -0.030, -0.088), p.turn * Vec3::new(-1.0, 0.10, -0.16).normalize())
}

impl Hold {
    fn pose(&self, left: bool) -> HandPose {
        let [yaw, pitch, roll] = self.turn.map(f32::to_radians);
        let q = Quat::from_euler(EulerRot::YXZ, yaw, pitch, roll);
        let side = if left { -1.0 } else { 1.0 };
        let mirror = Vec3::new(side, 1.0, 1.0);
        HandPose {
            wrist: Vec3::from(self.wrist) * mirror,
            turn: Quat::from_xyzw(q.x, q.y * side, q.z * side, q.w),
            elbow: Vec3::from(self.elbow) * mirror,
            curl: self.curl,
            spread: self.spread,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Doing {
    Idle,
    Running,
    Falling,
    Climbing,
    /// Holding them up to look at them.
    Looking,
}

impl Doing {
    pub const ALL: [(&str, Doing); 5] = [
        ("idle", Doing::Idle),
        ("run", Doing::Running),
        ("fall", Doing::Falling),
        ("climb", Doing::Climbing),
        ("look", Doing::Looking),
    ];
}

pub struct Motion {
    poses: [HandPose; 2],
    sway: f32,
}

impl Motion {
    pub fn new(doing: Doing) -> Motion {
        let mut m = Motion { poses: [IDLE.pose(false), IDLE.pose(true)], sway: 0.0 };
        m.follow(doing, false, 0.0, 0.0, 1.0e6);
        m
    }

    /// The same with something in the right hand.
    pub fn gripping(doing: Doing) -> Motion {
        let mut m = Motion::new(doing);
        m.follow(doing, true, 0.0, 0.0, 1.0e6);
        m
    }

    /// `climbed` is how many metres of wall have gone by, which decides whose turn it is to reach.
    pub fn follow(&mut self, doing: Doing, grips: bool, pace: f32, climbed: f32, dt: f32) {
        for (i, pose) in self.poses.iter_mut().enumerate() {
            let left = i == 1;
            let hold = match doing {
                _ if grips && !left => &GRIP,
                Doing::Idle => &IDLE,
                Doing::Running => &RUN,
                Doing::Falling => &FALL,
                Doing::Looking => &LOOK,
                Doing::Climbing if ((climbed / 0.55) as u32 % 2 == 0) == left => &PULL,
                Doing::Climbing => &REACH,
            };
            let to = hold.pose(left);
            let seconds = match doing {
                Doing::Climbing => 0.07,
                Doing::Falling => 0.16,
                _ => 0.13,
            };
            let t = 1.0 - (-dt / seconds).exp();
            pose.wrist = pose.wrist.lerp(to.wrist, t);
            pose.elbow = pose.elbow.lerp(to.elbow, t);
            pose.turn = pose.turn.slerp(to.turn, t);
            pose.spread += (to.spread - pose.spread) * t;
            for (c, to) in pose.curl.iter_mut().zip(to.curl) {
                *c += (to - *c) * t;
            }
        }
        // Arms swing only as much as the legs do.
        self.sway += (pace.min(8.5) - self.sway) * (1.0 - (-dt / 0.15).exp());
    }

    /// `strides` counts steps, `time` is in seconds.
    pub fn poses(&self, strides: f32, time: f32, doing: Doing) -> [HandPose; 2] {
        let mut poses = self.poses;
        for (i, p) in poses.iter_mut().enumerate() {
            let side = i as f32 * std::f32::consts::PI;
            let stride = (strides * std::f32::consts::PI + side).sin();
            let much = self.sway / 8.5;
            let breath = (time * 1.5 + side * 0.15).sin() * 0.0022;
            let swing = Vec3::new(0.0, stride * 0.050 * much.sqrt() * much + breath, -stride * 0.045 * much);
            let shiver = if doing == Doing::Falling { (time * 31.0 + side).sin() * 0.0025 } else { 0.0 };
            let shift = swing + Vec3::new(shiver, shiver * 0.7, 0.0);
            p.wrist += shift;
            p.elbow += shift * 0.5;
            p.turn = Quat::from_rotation_x(stride * 0.16 * much) * p.turn;
        }
        poses
    }
}

/// The order in which the body gives way: hand by hand.
const ORDER: [usize; SEAMS] = [0, 3, 1, 4, 2, 5];
const TEARS: f32 = 0.9;
const MENDS: f32 = 2.6;

/// What has broken, and what has been done about it. Wounds stay black until an angel closes them, and
/// what it closes is gold for good.
#[derive(Clone, Debug)]
pub struct Wounds {
    seams: [[f32; 2]; SEAMS],
    broken: [bool; SEAMS],
    mending: [bool; SEAMS],
}

impl Wounds {
    /// You arrive with one scar.
    pub fn new() -> Wounds {
        Wounds::with(0, 1)
    }

    /// Some wounds closed with gold, and then some that are open.
    pub fn with(gold: usize, black: usize) -> Wounds {
        let mut w = Wounds { seams: [[0.0; 2]; SEAMS], broken: [false; SEAMS], mending: [false; SEAMS] };
        for (i, &s) in ORDER.iter().enumerate() {
            w.broken[s] = i < gold + black;
            w.mending[s] = i < gold;
            w.seams[s] = [w.broken[s] as u32 as f32, w.mending[s] as u32 as f32];
        }
        w
    }

    /// Opens the next wound. False if there is nothing left that has not broken before.
    pub fn open(&mut self) -> bool {
        let next = ORDER.into_iter().find(|&s| !self.broken[s]);
        next.inspect(|&s| self.broken[s] = true).is_some()
    }

    /// Closes everything that is open. False if nothing is.
    pub fn mend(&mut self) -> bool {
        let any = self.black() > 0;
        self.mending = self.broken;
        any
    }

    /// Ties up the last one that is open. It heals by itself, and leaves no gold. False if nothing is open.
    pub fn bind(&mut self) -> bool {
        let last = ORDER.into_iter().rev().find(|&s| self.broken[s] && !self.mending[s]);
        last.inspect(|&s| self.broken[s] = false).is_some()
    }

    pub fn black(&self) -> usize {
        (0..SEAMS).filter(|&s| self.broken[s] && !self.mending[s]).count()
    }

    pub fn gold(&self) -> usize {
        self.mending.iter().filter(|m| **m).count()
    }

    pub fn follow(&mut self, dt: f32) {
        for s in 0..SEAMS {
            if self.broken[s] {
                self.seams[s][0] = (self.seams[s][0] + dt / TEARS).min(1.0);
            } else {
                self.seams[s][0] = (self.seams[s][0] - dt / MENDS).max(0.0);
            }
            if self.mending[s] && self.seams[s][0] >= 1.0 {
                self.seams[s][1] = (self.seams[s][1] + dt / MENDS).min(1.0);
            }
        }
    }

    pub fn on(&self, poses: [HandPose; 2]) -> Hands {
        Hands { poses, seams: self.seams }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wounds_are_black_until_mended_and_gold_for_good() {
        let mut w = Wounds::new();
        assert_eq!((w.black(), w.gold()), (1, 0));
        assert!(w.open() && w.mend());
        for _ in 0..400 {
            w.follow(0.01);
        }
        assert_eq!((w.black(), w.gold()), (0, 2));
        assert_eq!(w.seams[0], [1.0, 1.0]);
        assert_eq!(w.seams[3], [1.0, 1.0]);
        assert!(!w.mend());
        // What is only tied up is gone, and can open again.
        assert!(w.open() && w.bind() && !w.bind());
        (0..400).for_each(|_| w.follow(0.01));
        assert_eq!((w.black(), w.gold(), w.seams[1]), (0, 2, [0.0, 0.0]));
        while w.open() {}
        assert_eq!((w.black(), w.gold()), (SEAMS - 2, 2));
    }

    #[test]
    fn hands_come_to_rest_where_they_are_held() {
        let mut m = Motion::new(Doing::Falling);
        for _ in 0..300 {
            m.follow(Doing::Looking, false, 0.0, 0.0, 0.01);
        }
        let [right, left] = m.poses(0.0, 0.0, Doing::Looking);
        assert!((right.wrist - Vec3::from(LOOK.wrist)).length() < 0.01);
        assert!((right.wrist.x + left.wrist.x).abs() < 0.001);
    }
}
