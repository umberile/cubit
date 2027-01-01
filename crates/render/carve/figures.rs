//! The statues of Tenebrae, as distance fields in units of one head: the feet are at y = 0, the crown at
//! y = 8, and they face +Z. What makes stone look cut and not kneaded is in three things, and all of
//! them are here: folds are round on top and sharp at the bottom, one thing ends where the next begins,
//! and there is something small to find once you stand in front of it.

use crate::sculpt::{join, limb, smooth};
use super::stone::hash;
use glam::{IVec3, Mat3, Vec2, Vec3};
use std::f32::consts::{PI, TAU};

const fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

fn ball(p: Vec3, centre: Vec3, radii: Vec3) -> f32 {
    let q = (p - centre) / radii;
    let k = q.length();
    k * (k - 1.0) / (q / radii).length().max(1e-6)
}

/// What is left of `a` after `b` is cut from it, with an edge rounded over `k`.
fn cut(a: f32, b: f32, k: f32) -> f32 {
    -join(-a, b, k)
}

fn block(p: Vec3, centre: Vec3, half: Vec3, round: f32) -> f32 {
    let q = (p - centre).abs() - half + round;
    q.max(Vec3::ZERO).length() + q.max_element().min(0.0) - round
}

fn mirror(p: Vec3) -> Vec3 {
    v(p.x.abs(), p.y, p.z)
}

/// From 0 in a sharp valley at every whole number to 1 on the round back between two of them.
fn roll(u: f32) -> f32 {
    let s = 2.0 * (u - u.floor()) - 1.0;
    ((1.02 - s * s).sqrt() - 0.141) / 0.869
}

/// Like `roll`, but no two are equally deep. `n` of them go around.
fn folds(u: f32, n: i32, seed: i32) -> f32 {
    roll(u) * (0.45 + 0.55 * hash(IVec3::new((u.floor() as i32).rem_euclid(n), seed, 0)))
}

/// How flat bodies are: depth over width.
const FLAT: f32 = 0.76;

// ---------------------------------------------------------------------------------------------
// Heads and hands

/// A face with its eyes lowered. The middle of the head is at the origin, and it is 1 high.
fn face(p: Vec3) -> f32 {
    if p.length() > 1.4 {
        return p.length() - 0.9;
    }
    let m = mirror(p);
    let mut d = ball(p, v(0.0, 0.12, -0.06), v(0.335, 0.39, 0.41));
    d = join(d, ball(p, v(0.0, -0.16, 0.09), v(0.245, 0.33, 0.27)), 0.12);
    d = join(d, ball(p, v(0.0, -0.405, 0.245), v(0.085, 0.070, 0.075)), 0.09);
    d = join(d, ball(m, v(0.165, -0.055, 0.225), v(0.105, 0.085, 0.10)), 0.10);
    // The mouth stands out a little, and then it is cut.
    d = join(d, ball(p, v(0.0, -0.245, 0.275), v(0.125, 0.10, 0.105)), 0.07);
    // Brows, and the hollows under them.
    d = join(d, limb(m, v(0.035, 0.085, 0.335), v(0.215, 0.085, 0.235), 0.038, 0.030), 0.05);
    d = cut(d, ball(m, v(0.118, 0.015, 0.375), v(0.088, 0.050, 0.070)), 0.035);
    let eye = (m - v(0.118, 0.006, 0.250)).length() - 0.078;
    let lid = (m.y + 0.022 - 1.6 * (m.x - 0.118).powi(2)).abs();
    d = join(d, eye + 0.012 * smooth(0.014, 0.0, lid), 0.012);
    // The nose, in one line with the forehead.
    d = join(d, limb(p, v(0.0, 0.10, 0.335), v(0.0, -0.105, 0.418), 0.024, 0.036), 0.045);
    d = join(d, ball(p, v(0.0, -0.118, 0.425), v(0.040, 0.034, 0.042)), 0.02);
    d = join(d, ball(m, v(0.043, -0.130, 0.380), v(0.026, 0.024, 0.036)), 0.018);
    d = cut(d, ball(m, v(0.020, -0.155, 0.408), v(0.012, 0.014, 0.018)), 0.01);
    d = cut(d, limb(p, v(0.0, -0.168, 0.405), v(0.0, -0.200, 0.400), 0.008, 0.010), 0.02);
    // Lips.
    d = join(d, ball(m, v(0.030, -0.222, 0.368), v(0.062, 0.018, 0.024)), 0.014);
    d = join(d, ball(p, v(0.0, -0.266, 0.358), v(0.060, 0.021, 0.024)), 0.014);
    d = cut(d, ball(p, v(0.0, -0.2435 + 0.25 * p.x * p.x, 0.392), v(0.088, 0.005, 0.045)), 0.008);
    cut(d, ball(p, v(0.0, -0.315, 0.395), v(0.060, 0.022, 0.030)), 0.03)
}

/// Hair, parted in the middle and drawn back into a knot.
fn hair(p: Vec3) -> f32 {
    if p.length() > 1.4 {
        return p.length() - 0.9;
    }
    let m = mirror(p);
    let body = ball(p, v(0.0, 0.145, -0.10), v(0.395, 0.415, 0.445));
    let knot = ball(p, v(0.0, 0.05, -0.56), v(0.19, 0.20, 0.17));
    // Waves run from the parting over the ears to the knot.
    let way = (m.x * 1.3).atan2(p.y + 0.25 + 0.55 * (p.z + 0.4).max(0.0));
    let wave = way * 5.2 + 0.22 * (p.z * 11.0 + way * 2.0).sin();
    let strand = roll(wave) * 0.040 + roll(wave * 3.0 + 0.3) * 0.010;
    let turned = (p.x * 11.0 + 3.0 * (p.y * 7.0).sin()).sin().abs() * 0.02;
    // The line where it begins: from the brow past the temples and behind the ears.
    let begins = (p.z - 0.085 - 0.78 * (p.y + 0.05) - 0.10 * (0.16 - m.x).max(0.0)).max(-0.44 - p.y);
    let body = (body + 0.025 - strand).max(begins * 0.7);
    join(body, knot + 0.02 - turned, 0.03)
}

/// A band around the head, with a stone in front.
fn circlet(p: Vec3) -> f32 {
    let body = ball(p, v(0.0, 0.145, -0.10), v(0.395, 0.415, 0.445));
    let band = (body - 0.045).max((p.y - 0.315 - 0.25 * (p.z - 0.3)).abs() - 0.026);
    band.min(ball(p, v(0.0, 0.325, 0.335), v(0.042, 0.052, 0.030)))
}

/// A hand with the wrist at the origin, fingers along +Y and the palm towards +Z. The thumb is at +X.
/// 0.78 long. `curl` bends the fingers towards the palm.
fn hand(p: Vec3, curl: f32) -> f32 {
    let away = p.distance(Vec3::Y * 0.35);
    if away > 1.0 {
        return away - 0.65;
    }
    let mut d = block(p, v(0.0, 0.20, 0.0), v(0.150, 0.185, 0.050), 0.048);
    d = join(d, limb(p, v(0.0, -0.10, 0.0), v(0.0, 0.08, 0.0), 0.088, 0.090), 0.07);
    // The ball of the thumb.
    d = join(d, ball(p, v(0.095, 0.13, 0.035), v(0.075, 0.13, 0.055)), 0.05);
    for (i, (x, long)) in [(0.113, 0.31), (0.040, 0.345), (-0.035, 0.325), (-0.108, 0.255)].into_iter().enumerate() {
        let r = 0.0385 - 0.002 * i as f32;
        let root = v(x, 0.345, 0.0);
        let bend = |a: f32| v(x * 0.12, a.cos(), a.sin()).normalize();
        let middle = root + bend(curl * 0.5) * long * 0.52;
        let tip = middle + bend(curl * 1.6) * long * 0.48;
        let finger = limb(p, root, middle, r * 1.06, r).min(limb(p, middle, tip, r, r * 0.78));
        // Knuckles.
        let finger = join(finger, (p - middle + Vec3::Z * 0.008).length() - r * 1.05, 0.02);
        d = join(d, finger, 0.016);
    }
    let (a, b, c) = (v(0.12, 0.08, 0.030), v(0.205, 0.255, 0.065), v(0.215, 0.395, 0.070));
    join(d, join(limb(p, a, b, 0.052, 0.042), limb(p, b, c, 0.042, 0.030), 0.02), 0.03)
}

// ---------------------------------------------------------------------------------------------
// Bodies

/// One arm, and what its hand does.
struct Arm {
    elbow: Vec3,
    wrist: Vec3,
    fingers: Vec3,
    palm: Vec3,
    curl: f32,
}

impl Arm {
    /// The same arm on the other side.
    fn mirrored(&self) -> Arm {
        let m = |a: Vec3| v(-a.x, a.y, a.z);
        Arm { elbow: m(self.elbow), wrist: m(self.wrist), fingers: m(self.fingers), palm: m(self.palm), curl: self.curl }
    }
}

const SHOULDER: Vec3 = v(0.60, 6.02, -0.02);

/// An arm in a wide sleeve. `side` is 1 for the one at +X.
fn arm(p: Vec3, arm: &Arm, side: f32) -> f32 {
    let away = p.distance((arm.elbow + arm.wrist) / 2.0 + Vec3::Y * 0.3);
    if away > 2.9 {
        return away - 2.4;
    }
    let Arm { elbow, wrist, .. } = *arm;
    let shoulder = v(SHOULDER.x * side, SHOULDER.y, SHOULDER.z);
    let along = |a: Vec3, b: Vec3| ((p - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
    // Long folds wind down the arm and gather in the crook of it.
    let winding = |a: Vec3, b: Vec3, t: f32| {
        let way = (b - a).normalize();
        let (u, w) = way.any_orthonormal_pair();
        let q = p - a;
        let (x, y) = (q.dot(u), q.dot(w));
        // At the very end of an arm they would all run together.
        (x.atan2(y) / TAU + 0.55 * t, smooth(0.13, 0.26, x.hypot(y)))
    };
    let t = along(shoulder, elbow);
    let (turn, out) = winding(shoulder, elbow, t);
    let wrinkle = folds(turn * 7.0, 7, 11) * out * (0.018 + 0.055 * smooth(0.1, 0.9, t));
    let upper = limb(p, shoulder, elbow, 0.270, 0.250) + 0.03 - wrinkle;
    let t = along(elbow, wrist);
    let (turn, out) = winding(elbow, wrist, -t);
    let wrinkle = folds(turn * 7.0, 7, 12) * out * (0.065 - 0.035 * t);
    let end = elbow.lerp(wrist, 0.90);
    let lower = limb(p, elbow, end, 0.235, 0.215) + 0.03 - wrinkle;
    let mut d = join(upper, lower, 0.05);
    // What hangs from the forearm: a curtain that gets longer towards the hand.
    let level = (wrist - elbow).with_y(0.0);
    let t = ((p - elbow).with_y(0.0).dot(level) / level.length_squared().max(0.02)).clamp(0.06, 0.93);
    let line = elbow.lerp(wrist, t);
    let drop = (0.16 + 1.20 * smooth(0.0, 0.9, t)) * smooth(0.0, 0.8, level.length() + 0.15 + t);
    let down = line.y - p.y;
    let apart = (p - line).with_y(0.0).length();
    let deep = smooth(0.1, 1.1, down);
    let pleat = folds(t * 4.3 + 0.25 * down, 97, 13) * 0.085 * deep;
    let hem = drop + 0.10 * roll(t * 4.3 + 0.25 * down);
    let curtain = (apart - 0.165 + 0.075 * deep - pleat).max(down - hem).max(-down - 0.05);
    d = join(d, curtain, 0.07);
    // The mouth of the sleeve is open, and dark inside.
    let way = (wrist - elbow).normalize();
    d = cut(d, limb(p, end + way * 0.25, end - way * 0.18, 0.165, 0.12), 0.02);
    let under = end - Vec3::Y * 0.42 * drop + way * 0.02;
    d = cut(d, limb(p, end, under, 0.13, 0.05) + 0.05 * smooth(0.0, 0.5, (end - p).dot(way)), 0.03);
    // The hand.
    let x = arm.fingers.cross(arm.palm).normalize() * -side;
    let y = arm.fingers.normalize();
    let to_hand = Mat3::from_cols(x, y, x.cross(y) * (x.cross(y).dot(arm.palm)).signum()).transpose();
    let bare = limb(p, elbow.lerp(wrist, 0.6), wrist, 0.13, 0.088);
    d.min(join(bare, hand(to_hand * (p - wrist) / 1.12, arm.curl) * 1.12, 0.03))
}

/// A gown: a skirt over a leading knee, a shorter layer over it, a girdle, and a chest under thin cloth.
fn gown(p: Vec3, around: i32) -> f32 {
    let q = v(p.x, p.y, p.z / FLAT);
    let (r, angle) = (q.x.hypot(q.z), q.x.atan2(q.z));
    let turn = angle / TAU;
    let low = smooth(4.9, 0.3, p.y);
    // One knee pushes the cloth forward. Over it the folds are drawn flat.
    let (hip, knee, foot) = (v(0.26, 4.0, 0.06), v(0.31, 2.45, 0.36), v(0.36, 0.3, 0.10));
    let leg = limb(p, hip, knee, 0.34, 0.235).min(limb(p, knee, foot, 0.235, 0.17));
    let drawn = smooth(0.34, 0.02, leg) * smooth(0.7, 1.8, p.y);
    let n = around as f32;
    let u = turn * n + 0.42 * (angle * 3.0 + 1.0).sin() + 0.20 * (p.y * 1.1 + angle * 2.0).sin();
    let fine = turn * n * 2.0 + 0.6 * (angle * 2.0 + p.y * 0.7).sin();
    let depth = (0.035 + 0.155 * low) * (1.0 - 0.80 * drawn);
    let fold = folds(u, around, 1) + 0.28 * folds(fine, around * 2, 2);
    let hips = 0.13 * smooth(1.25, 0.0, (p.y - 3.95).abs());
    let spread = 0.15 * smooth(0.60, 0.0, p.y).powi(2);
    let radius = 0.345 + 0.40 * low + hips + spread + depth * (fold - 0.55);
    let mut skirt = (r - radius).max(p.y - 4.9);
    skirt = join(skirt, leg + 0.02, 0.16);
    // The layer over it ends in a zigzag.
    let u = turn * n * 1.15_f32.round() + 0.35 * (angle * 2.0 + 0.4).sin() + 0.12 * (p.y * 2.0).sin();
    let over = folds(u, around, 3);
    let deep = 0.03 + 0.09 * smooth(4.9, 3.9, p.y);
    let hem = 3.62 + 0.26 * (angle * 2.0 + 0.6).sin() + 0.20 * over;
    let radius = 0.43 + 0.235 * smooth(4.9, 3.5, p.y) + 0.6 * hips + deep * (over - 0.5);
    let layer = (r - radius).max((hem - p.y) * 0.8).max(p.y - 4.9);
    let mut d = skirt.min(layer);
    // The chest. Fine pleats run from the shoulders to the girdle, and over the front the cloth sags.
    let front = smooth(-0.1, 0.35, p.z);
    let sag = p.y + 0.95 * p.x * p.x - 0.25 * p.x + 0.05 * (p.x * 9.0).sin();
    let hang = folds(sag * 3.9, 97, 17) * 0.055 * front * smooth(5.15, 5.45, p.y) * smooth(6.5, 6.2, p.y);
    let u = turn * n * 2.0 + 0.5 + 0.35 * (angle * 3.0 + p.y).sin();
    let pleat = folds(u, around * 2, 18) * (0.030 + 0.040 * smooth(5.6, 4.95, p.y)) * (1.0 - 0.6 * front * smooth(5.15, 5.5, p.y));
    let chest = limb(q, v(0.0, 4.95, 0.0), v(0.0, 5.72, 0.02), 0.395, 0.505);
    let m = mirror(p);
    let chest = join(chest, limb(m, v(0.0, 6.20, -0.02), SHOULDER, 0.265, 0.250), 0.22);
    let chest = join(chest, limb(m, v(0.06, 6.46, -0.07), v(0.52, 6.14, -0.04), 0.13, 0.16), 0.14);
    d = join(d, chest + 0.035 - hang - pleat, 0.03);
    // The seam around the neck.
    let (neck, tilt) = (p - v(0.0, 6.43, -0.01), 0.38);
    let (up, out) = (neck.y * 1.0 + neck.z * tilt, neck.x.hypot(neck.z * 1.05));
    d = d.min((up.hypot(out - 0.295) - 0.034) * 0.9);
    // The girdle: two cords.
    for y in [4.83, 4.93] {
        let (dy, dr) = (p.y - y, r - 0.455);
        d = d.min(dy.hypot(dr) - 0.052 + 0.008 * (angle * 40.0 + dy * 60.0).sin());
    }
    d
}

/// Cloth over the head that falls onto the shoulders. `opening` is how much of the face it shows, 0 for
/// none of it. `p` is seen from the middle of the head, and `q` from the feet.
fn hood(p: Vec3, q: Vec3, opening: f32) -> f32 {
    if p.length() > 2.6 {
        return p.length() - 2.3;
    }
    let angle = q.x.atan2(q.z + 0.15);
    let shell = ball(p, v(0.0, 0.10, -0.09), v(0.435, 0.515, 0.52));
    let down = limb(v(q.x, q.y, q.z / 0.86), v(0.0, 6.95, -0.14), v(0.0, 6.05, -0.10), 0.40, 0.70);
    // Few and broad folds if it is worn over the face, or it would look like a beard.
    let many = if opening > 0.0 { 2.55 } else { 1.45 };
    let u = angle * many + 0.45 * (angle * 2.0 + 0.6).sin() + 0.16 * (q.y * 2.3).sin() + 0.5;
    let broad = folds(u, 97, 5);
    let fold = (broad + 0.16 * roll(u * 3.0) * opening) * (0.105 * smooth(7.15, 6.2, q.y) + 0.020 * smooth(-0.1, 0.25, p.y));
    let hem = if opening > 0.0 { 5.62 } else { 5.05 } + 0.20 * broad + 0.12 * (angle * 3.0).sin();
    let mut d = join(shell, down.max(q.y - 7.3), 0.20) + 0.03 - fold;
    d = d.max((hem - q.y) * 0.9);
    if opening > 0.0 {
        // It parts under the chin.
        let parted = limb(v(q.x, q.y, q.z * 0.8), v(0.0, 6.62, 0.55), v(0.0, 5.45, 0.72), 0.20, 0.40);
        d = cut(d, parted, 0.05);
        // Folds that follow the edge, and a dark hollow.
        let hole = ball(p, v(0.0, -0.08, 0.52), v(0.300, 0.47, 0.60) * opening);
        d -= roll((hole * 6.5).clamp(0.0, 1.0)) * 0.026 * smooth(-0.45, 0.0, p.y);
        d = cut(d, hole, 0.03);
    }
    d
}

/// What a face is under cloth: a brow, a nose, and where the eyes have to be.
fn mask(p: Vec3) -> f32 {
    if p.length() > 1.4 {
        return p.length() - 0.9;
    }
    let m = mirror(p);
    let mut d = ball(p, v(0.0, 0.12, -0.06), v(0.335, 0.39, 0.41));
    d = join(d, ball(p, v(0.0, -0.17, 0.10), v(0.235, 0.33, 0.265)), 0.12);
    d = join(d, limb(m, v(0.03, 0.09, 0.335), v(0.20, 0.08, 0.245), 0.035, 0.030), 0.07);
    d = cut(d, ball(m, v(0.115, -0.005, 0.395), v(0.085, 0.060, 0.075)), 0.06);
    d = join(d, limb(p, v(0.0, 0.10, 0.325), v(0.0, -0.110, 0.405), 0.026, 0.038), 0.06);
    cut(d, ball(p, v(0.0, -0.245, 0.43), v(0.085, 0.030, 0.060)), 0.05)
}

/// The cloth of a veil that is worn over the face: you can tell who is under it, and that they look at you.
fn veiled(p: Vec3, q: Vec3) -> f32 {
    let under = mask(p) - 0.020;
    // Lower on the brow than a hood, or it would hide all there is to see.
    let over = hood(p + v(0.0, 0.0, 0.06), q + v(0.0, 0.0, 0.03), 0.0);
    let d = join(under, over, 0.07);
    // Drawn from the crown to the chin.
    let line = roll((p.x + 0.10 * (p.y * 3.0).sin()) / (0.16 + 0.10 * (0.5 - p.y)) * 0.55 + 0.5);
    d + 0.010 - 0.016 * line * smooth(0.05, 0.3, p.z)
}

#[derive(Clone, Copy, PartialEq)]
pub enum Pose {
    Praying,
    Veiled,
    Weeping,
}

fn bowed(p: Vec3, middle: Vec3, by: f32) -> Vec3 {
    let (s, c) = by.sin_cos();
    let q = p - middle;
    v(q.x, q.y * c + q.z * s, q.z * c - q.y * s)
}

/// An angel with its wings folded behind it.
pub fn angel(p: Vec3, pose: Pose, wings: &Wing) -> f32 {
    let mut d = gown(p, 14);
    let (left, curl) = match pose {
        Pose::Praying => (Arm { elbow: v(0.84, 4.85, 0.28), wrist: v(0.085, 5.62, 0.94), fingers: v(-0.03, 0.96, -0.20), palm: v(-1.0, 0.0, 0.0), curl: 0.0 }, 0.42),
        Pose::Veiled => (Arm { elbow: v(0.86, 4.72, 0.30), wrist: v(-0.02, 5.28, 0.70), fingers: v(-0.80, 0.58, -0.16), palm: v(0.0, -0.15, -1.0), curl: 0.25 }, 0.16),
        Pose::Weeping => (Arm { elbow: v(0.58, 5.20, 0.86), wrist: v(0.150, 6.46, 0.56), fingers: v(-0.10, 0.80, 0.42), palm: v(0.0, 0.52, -0.82), curl: 0.22 }, 0.62),
    };
    let mut right = left.mirrored();
    if pose == Pose::Veiled {
        // One lies over the other.
        right.wrist += v(0.0, -0.16, 0.11);
        right.elbow += v(0.0, -0.06, 0.04);
    }
    d = join(d, arm(p, &left, 1.0), 0.03);
    d = join(d, arm(p, &right, -1.0), 0.03);
    let middle = v(0.0, 7.16, if pose == Pose::Weeping { 0.26 } else { 0.14 });
    let h = bowed(p, middle, curl);
    d = join(d, limb(p, v(0.0, 6.1, -0.03), middle + v(0.0, -0.25, -0.11), 0.235, 0.205), 0.06);
    d = match pose {
        Pose::Praying => d.min(face(h)).min(hair(h)).min(circlet(h)),
        Pose::Veiled => join(d, veiled(h, p), 0.05),
        Pose::Weeping => join(d.min(face(h)), hood(h, p, 1.0), 0.02),
    };
    join(d, wings.field(p), 0.05) * 0.62
}

/// A hooded giant in a cloak, with its hands on a sword that stands between its feet.
pub fn giant(p: Vec3, wings: &Wing) -> f32 {
    let mut d = gown(p, 16);
    let left = Arm { elbow: v(0.80, 4.80, 0.02), wrist: v(0.27, 5.16, 0.50), fingers: v(-0.90, -0.12, 0.22), palm: v(0.0, -1.0, 0.1), curl: 0.9 };
    let mut right = left.mirrored();
    right.wrist.y += 0.10;
    d = join(d, arm(p, &left, 1.0), 0.03);
    d = join(d, arm(p, &right, -1.0), 0.03);
    // The cloak hangs from the shoulders and stands open in front.
    let q = v(p.x, p.y, p.z / 0.62);
    let (around, angle) = (q.x.hypot(q.z), q.x.atan2(q.z));
    let low = smooth(6.1, 0.0, p.y);
    let u = angle * 3.0 + 0.4 * (angle * 2.0).sin() + 0.14 * (p.y * 0.9).sin();
    let fold = folds(u, 97, 7) * (0.05 + 0.13 * low) + 0.022 * roll(u * 3.0);
    let radius = 0.80 + 0.13 * low - 0.52 * smooth(5.75, 6.55, p.y) + fold;
    let open = 0.62 + 0.42 * low + 0.05 * (p.y * 2.3).sin();
    let cloak = (around - radius).max(radius - 0.20 - 0.8 * fold - around).max((open - angle.abs()) * around).max(p.y - 6.5);
    d = join(d, cloak, 0.04);
    // A clasp, and the chain between its halves.
    let m = mirror(p);
    d = d.min(ball(m, v(0.34, 5.98, 0.44), v(0.085, 0.085, 0.05)));
    let middle = v(0.0, 7.16, 0.08);
    let h = bowed(p, middle, 0.30);
    d = d.min(face(h * 1.02) / 1.02);
    d = join(d, hood(h, p, 1.0), 0.02);
    // The sword: a blade with a ridge, a guard with open ends, a grip, and a pommel under the hands.
    let s = p - v(0.0, 0.0, 0.655);
    let wide = 0.105 + 0.012 * s.y;
    let blade = (s.x.abs() * 0.42 + s.z.abs() - wide * 0.42 - 0.012).max(s.x.abs() - wide).max(s.y - 4.25) * 0.9;
    let fuller = limb(mirror(s), v(0.0, 1.0, 0.085), v(0.0, 4.2, 0.085), 0.018, 0.026);
    d = d.min(cut(blade, fuller, 0.01));
    let guard = limb(m - v(0.0, 0.0, 0.655), v(0.0, 4.30, 0.0), v(0.52, 4.36, 0.0), 0.070, 0.052);
    d = d.min(guard).min(ball(m, v(0.55, 4.37, 0.655), v(0.085, 0.085, 0.075)));
    d = d.min(block(p, v(0.0, 4.30, 0.655), v(0.13, 0.11, 0.085), 0.02));
    let grip = limb(s, v(0.0, 4.35, 0.0), v(0.0, 5.10, 0.0), 0.068, 0.056) + 0.008 * roll(s.y * 14.0 + s.x.atan2(s.z) / TAU);
    d = d.min(grip).min(ball(s, v(0.0, 5.10, 0.0), v(0.115, 0.095, 0.115)));
    join(d, wings.field(p), 0.05) * 0.62
}

// ---------------------------------------------------------------------------------------------
// Wings

fn bezier(p: [Vec2; 4], t: f32) -> Vec2 {
    let [a, b, c, d] = p;
    let (ab, bc, cd) = (a.lerp(b, t), b.lerp(c, t), c.lerp(d, t));
    ab.lerp(bc, t).lerp(bc.lerp(cd, t), t)
}

struct Feather {
    root: Vec2,
    way: Vec2,
    long: f32,
    /// Half of it.
    wide: f32,
    /// How far it lies above the lowest ones.
    rise: f32,
    middle: Vec2,
    reach: f32,
}

/// A wing carved in relief on both of its sides, feather over feather.
pub struct Wing {
    feathers: Vec<Feather>,
    bone: Vec<Vec2>,
    /// Radius of the arm of the wing, at the shoulder and at the tip.
    arm: [f32; 2],
    /// Half of how thick it is under the feathers, and how high a feather is.
    thick: f32,
    high: f32,
    /// How far behind the body it is, and how much further its middle is swept back.
    back: f32,
    sweep: f32,
    wide: f32,
    /// There is one on each side.
    pair: bool,
}

impl Wing {
    /// Wings that are folded. `tips` is where the long feathers end, and each of `rows` is how many there
    /// are, how long, and how wide.
    fn folded(bone: [(f32, f32); 4], tips: [(f32, f32); 4], rows: &[(usize, f32, f32)], back: f32, sweep: f32, high: f32) -> Wing {
        let (bone, tips) = (bone.map(Vec2::from), tips.map(Vec2::from));
        let mut feathers = Vec::new();
        for (row, (count, long, wide)) in rows.iter().enumerate() {
            for i in 0..*count {
                let t = (i as f32 + 0.5) / *count as f32;
                let (root, tip) = (bezier(bone, t), bezier(tips, t));
                let some = hash(IVec3::new(i as i32, row as i32, 9));
                let tip = root.lerp(tip, long * (1.0 - 0.05 * some));
                feathers.push(Feather::new(root, tip, wide * (0.94 + 0.12 * some), row as f32 * 0.95));
            }
        }
        let wide = tips[3].x;
        Wing { feathers, bone: (0..=20).map(|i| bezier(bone, i as f32 / 20.0)).collect(), arm: [0.15, 0.09], thick: 0.045, high, back, sweep, wide, pair: true }
    }

    pub fn of_angel() -> Wing {
        let rows = [(11, 1.0, 0.33), (11, 0.62, 0.30), (12, 0.40, 0.26), (14, 0.25, 0.215), (17, 0.13, 0.165)];
        Wing::folded(
            [(0.22, 5.2), (0.32, 8.3), (1.25, 9.15), (1.82, 7.5)],
            [(0.42, 2.5), (0.85, 0.35), (1.60, 1.3), (1.86, 5.2)],
            &rows,
            0.46,
            0.42,
            0.085,
        )
    }

    pub fn of_giant() -> Wing {
        let rows = [(10, 1.0, 0.19), (10, 0.62, 0.17), (12, 0.40, 0.135), (14, 0.22, 0.105)];
        Wing::folded(
            [(0.30, 5.3), (0.42, 7.3), (0.85, 7.45), (1.00, 5.9)],
            [(0.34, 2.6), (0.48, 0.7), (0.90, 0.95), (1.00, 3.4)],
            &rows,
            0.40,
            0.06,
            0.060,
        )
    }

    /// One raised wing in metres, 150 wide and 480 high. The shoulder is at the lower left.
    pub fn raised() -> Wing {
        let bone = [(6.0, 70.0), (-2.0, 300.0), (28.0, 408.0), (92.0, 434.0)].map(Vec2::from);
        let mut feathers = Vec::new();
        for (row, (count, long, wide)) in [(18, 1.0, 14.5), (17, 0.68, 13.0), (17, 0.44, 11.5), (19, 0.25, 9.5), (22, 0.13, 7.5)].into_iter().enumerate() {
            for i in 0..count {
                let t = (i as f32 + 0.3) / (count as f32 - 0.4);
                let root = bezier(bone, t);
                // Near the body they hang; towards the tip they swing out and up.
                let turn = -1.45 + 2.15 * t * t;
                let some = hash(IVec3::new(i, row as i32, 4));
                let reach = (80.0 + 190.0 * (t * PI * 0.9).sin().max(0.0) * (1.0 - 0.45 * t)).min(250.0) * long * (1.0 - 0.06 * some);
                let tip = root + Vec2::new(turn.cos(), turn.sin()) * reach + Vec2::new(0.0, 20.0 * t * long);
                let tip = tip.clamp(Vec2::splat(4.0), Vec2::new(146.0, 476.0));
                feathers.push(Feather::new(root, tip, wide, row as f32 * 0.95));
            }
        }
        Wing { feathers, bone: (0..=24).map(|i| bezier(bone, i as f32 / 24.0)).collect(), arm: [9.0, 5.0], thick: 1.1, high: 1.35, back: 0.0, sweep: 0.0, wide: 150.0, pair: false }
    }

    pub fn field(&self, p: Vec3) -> f32 {
        let p = if self.pair { mirror(p) } else { p };
        let at = p.truncate();
        let z = p.z + self.back + self.sweep * ((at.x - 0.1) / self.wide * PI).clamp(0.0, PI).sin() * smooth(0.0, 5.0, at.y);
        // Nothing of it is this far away.
        let scale = self.thick / 0.045;
        if z.abs() > 0.9 * scale {
            return z.abs() - 0.45 * scale;
        }
        let (mut outline, mut high) = (f32::MAX, 0.0f32);
        for f in &self.feathers {
            let away = at.distance(f.middle) - f.reach;
            if away > 0.15 * scale {
                outline = outline.min(away);
                continue;
            }
            let (edge, h) = f.at(at);
            outline = outline.min(edge);
            high = high.max(h - 4.0 * edge.max(0.0) / self.high);
        }
        let plate = outline.max(z.abs() - self.thick - self.high * high);
        // The arm, along the upper edge.
        let mut arm = f32::MAX;
        let n = self.bone.len() - 1;
        for i in 0..n {
            let r = |i: usize| self.arm[0] + (self.arm[1] - self.arm[0]) * i as f32 / n as f32;
            let (a, b) = (self.bone[i], self.bone[i + 1]);
            arm = arm.min(limb(at.extend(z), a.extend(0.0), b.extend(0.0), r(i), r(i + 1)));
        }
        join(plate, arm, self.arm[0] * 0.5)
    }
}

impl Feather {
    fn new(root: Vec2, tip: Vec2, wide: f32, rise: f32) -> Feather {
        let long = root.distance(tip);
        Feather { root, way: (tip - root) / long, long, wide, rise, middle: (root + tip) / 2.0, reach: long / 2.0 + wide }
    }

    /// How far outside of it a place is, and how high it stands there, in feathers.
    fn at(&self, p: Vec2) -> (f32, f32) {
        let q = p - self.root;
        let (a, b) = (q.dot(self.way) / self.long, q.perp_dot(self.way));
        let end = ((a - 0.80) / 0.20).clamp(0.0, 1.0);
        let w = self.wide * (0.62 + 0.38 * smooth(0.0, 0.35, a)) * (1.0 - end * end).sqrt().max(0.02);
        let edge = if a > 1.0 { (p - self.root - self.way * self.long).length() } else if a < 0.0 { q.length() - self.wide * 0.6 } else { b.abs() - w };
        let t = (b / w).clamp(-1.0, 1.0);
        // One edge lies over the next feather, and a shaft runs down the middle.
        let shaft = smooth(0.16, 0.0, (b / self.wide).abs()) * 0.30 * (1.0 - 0.6 * a.clamp(0.0, 1.0));
        // Here and there the barbs have parted.
        let barb = roll((a * self.long - b.abs() * 0.9) / self.wide * 2.6);
        (edge, self.rise * 0.62 + 0.30 + 0.34 * t + 0.16 * (1.0 - t * t) + shaft + 0.045 * barb)
    }
}
