//! The player's hands. One hand is sculpted as a distance field, skinned with triangles and hung on
//! bones; the other is its mirror image. Posing them is the game's business, drawing them is ours.
//!
//! At rest a right hand lies palm down with the wrist at the origin: fingers along -Z, thumb towards
//! -X, the back of the hand up. Units are metres.

use crate::sculpt::{join, limb, skin, smooth};
use bytemuck::{Pod, Zeroable};
use glam::{Mat3, Quat, Vec3};

/// Places on the two hands where the skin can part. The first is the one you arrive with.
pub const SEAMS: usize = 6;
const SEAM_POINTS: usize = 24;

/// How one hand is held. Everything is relative to the eye: X right, Y up, -Z ahead.
#[derive(Clone, Copy, Debug)]
pub struct HandPose {
    pub wrist: Vec3,
    /// Turns the hand from its position at rest. The left hand's rest is the mirror of the right's.
    pub turn: Quat,
    pub elbow: Vec3,
    /// How far each finger is closed, from the thumb on: 0 straight, 1 a fist.
    pub curl: [f32; 5],
    /// How far the fingers are apart: 0 side by side, 1 as wide as they go.
    pub spread: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Hands {
    /// Right, then left.
    pub poses: [HandPose; 2],
    /// For every seam, how much of its length is open, and how much of that has been closed with gold.
    pub seams: [[f32; 2]; SEAMS],
}

/// Mirrors `HandVertex` in shaders/hand.glsl.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct HandVertex {
    pos: [f32; 3],
    normal: [f32; 3],
    rest: [f32; 3],
    /// Where the lines of the engraving run: along the finger, and around it.
    way: [f32; 2],
    /// Across and along the nearest fingernail, which ends at 1, and metres past the nearest knuckle.
    mark: [f32; 3],
    /// 1 in the open, 0 in a fold.
    open: f32,
    /// 0 skin, 1 cloth, and for skin plus 2 times one more than the seam that passes here.
    kind: u32,
}

/// The joints of the thumb and the four fingers, from the knuckle to the tip, with their radii.
const FINGERS: [[(Vec3, f32); 4]; 5] = [
    [
        (Vec3::new(-0.0195, -0.0100, -0.0080), 0.0155),
        (Vec3::new(-0.0475, -0.0150, -0.0385), 0.0122),
        (Vec3::new(-0.0655, -0.0175, -0.0640), 0.0106),
        (Vec3::new(-0.0785, -0.0180, -0.0850), 0.0084),
    ],
    [
        (Vec3::new(-0.0291, 0.0000, -0.0860), 0.0104),
        (Vec3::new(-0.0339, 0.0010, -0.1326), 0.0088),
        (Vec3::new(-0.0360, 0.0000, -0.1602), 0.0079),
        (Vec3::new(-0.0370, -0.0010, -0.1803), 0.0068),
    ],
    [
        (Vec3::new(-0.0082, 0.0020, -0.0910), 0.0106),
        (Vec3::new(-0.0093, 0.0030, -0.1419), 0.0089),
        (Vec3::new(-0.0098, 0.0020, -0.1737), 0.0080),
        (Vec3::new(-0.0100, 0.0010, -0.1959), 0.0069),
    ],
    [
        (Vec3::new(0.0121, 0.0010, -0.0860), 0.0099),
        (Vec3::new(0.0153, 0.0020, -0.1326), 0.0084),
        (Vec3::new(0.0171, 0.0010, -0.1623), 0.0075),
        (Vec3::new(0.0180, 0.0000, -0.1835), 0.0065),
    ],
    [
        (Vec3::new(0.0306, -0.0020, -0.0760), 0.0088),
        (Vec3::new(0.0369, -0.0010, -0.1120), 0.0073),
        (Vec3::new(0.0404, -0.0020, -0.1332), 0.0066),
        (Vec3::new(0.0422, -0.0030, -0.1513), 0.0057),
    ],
];

/// Distance to a round finger, in its own frame.
fn finger(p: Vec3, joints: &[(Vec3, f32); 4]) -> f32 {
    let mut d = f32::MAX;
    for w in joints.windows(2) {
        // Slimmer between the joints than at them.
        let middle = (w[0].0.lerp(w[1].0, 0.5), (w[0].1 + w[1].1) * 0.5 * 0.94);
        d = join(d, limb(p, w[0].0, middle.0, w[0].1, middle.1), 0.003);
        d = join(d, limb(p, middle.0, w[1].0, middle.1, w[1].1), 0.003);
    }
    // The first two knuckles stand out a little on the back.
    for (at, r) in &joints[1..3] {
        d = join(d, p.distance(*at + Vec3::Y * r * 0.30) - r * 0.80, 0.004);
    }
    d
}

/// The hand, the wrist and the start of the forearm.
fn flesh(p: Vec3) -> f32 {
    let flat = |c: Vec3, r: Vec3| {
        let q = (p - c) / r;
        let k = q.length();
        k * (k - 1.0) / (q / r).length().max(1e-6)
    };
    // The palm is flatter than it is wide, so its bones are measured in a space stretched upwards.
    let high = |v: Vec3| Vec3::new(v.x, v.y * 1.25, v.z);
    let mut palm = f32::MAX;
    for (i, f) in FINGERS[1..].iter().enumerate() {
        let foot = Vec3::new(-0.0165 + 0.0110 * i as f32, 0.001, -0.010);
        let knuckle = f[0].0 + Vec3::new(0.0, -0.002, 0.004);
        palm = join(palm, limb(high(p), high(foot), high(knuckle), 0.0155, 0.0132), 0.012);
    }
    // The heel of the thumb and the outer edge of the palm.
    palm = join(palm, flat(Vec3::new(-0.0265, -0.0125, -0.0270), Vec3::new(0.0170, 0.0140, 0.0270)), 0.012);
    palm = join(palm, flat(Vec3::new(0.0190, -0.011, -0.037), Vec3::new(0.0145, 0.0125, 0.034)), 0.012);
    // A hollow in the middle of it.
    palm = -join(-palm, flat(Vec3::new(0.000, -0.0300, -0.056), Vec3::new(0.022, 0.0135, 0.028)), 0.010);

    // Wrist and forearm: an oval that grows towards the elbow.
    let t = smooth(-0.01, 0.16, p.z);
    let oval = Vec3::new(p.x / (0.0250 + 0.011 * t), (p.y + 0.001) / (0.0180 + 0.015 * t), 0.0).length();
    let arm = ((oval - 1.0) * (0.0180 + 0.015 * t)).max(-0.020 - p.z).max(p.z - 0.150);
    let mut d = join(palm, arm, 0.022);
    // The bump of the bone on the outer side of the wrist.
    d = join(d, p.distance(Vec3::new(0.0185, 0.0100, 0.016)) - 0.0085, 0.010);

    for (i, f) in FINGERS.iter().enumerate() {
        d = join(d, finger(p, f), if i == 0 { 0.009 } else { 0.0065 });
        if i > 0 {
            // Knuckles, and the tendons that run to them.
            let top = f[0].0 + Vec3::new(0.0, f[0].1 * 0.42, 0.001);
            d = join(d, p.distance(top) - 0.0086, 0.006);
            let root = Vec3::new(-0.008 + 0.005 * i as f32, 0.0150, -0.012);
            d = join(d, limb(p, root, top + Vec3::new(0.0, 0.0024, 0.006), 0.0030, 0.0036), 0.0045);
        }
    }
    // The tendon of the thumb, along the edge of the wrist.
    let cord = limb(p, Vec3::new(-0.0200, 0.0070, 0.012), Vec3::new(-0.0455, -0.0050, -0.036), 0.0030, 0.0030);
    d = join(d, cord, 0.009);
    nails(p, d)
}

/// Nails lie in shallow beds on the backs of the fingertips.
fn nails(p: Vec3, mut d: f32) -> f32 {
    for (i, f) in FINGERS.iter().enumerate() {
        let q = nail_frame(i, p);
        let r = f[3].1;
        // A plate, curved like the finger but flatter along it.
        let plate = Vec3::new(q.x, q.y + r * 0.55, 0.0).length() - r * 1.50;
        let plate = plate.max(q.x.abs() - r * 0.74).max(q.z.abs() - r * 0.95).max(-q.y);
        d = join(d, plate, 0.0008);
    }
    d
}

/// A point as seen from the middle of a fingernail: across it, out of it and along the finger.
fn nail_frame(finger: usize, p: Vec3) -> Vec3 {
    let f = &FINGERS[finger];
    let along = (f[3].0 - f[2].0).normalize();
    let up = nail_up(finger, along);
    let q = p - (f[3].0 + along * f[3].1 * 0.05);
    Vec3::new(q.dot(along.cross(up)), q.dot(up), q.dot(along))
}

fn nail_up(finger: usize, along: Vec3) -> Vec3 {
    // The thumb is turned on its side.
    let up = if finger == 0 { Vec3::new(-0.55, 0.80, 0.0) } else { Vec3::Y };
    (up - along * up.dot(along)).normalize()
}

/// A wide sleeve of heavy cloth, rolled back at the wrist.
fn sleeve(p: Vec3) -> f32 {
    let angle = p.x.atan2(p.y);
    let t = smooth(0.060, 0.330, p.z);
    let fold = (angle * 3.0 + p.z * 34.0).sin() * 0.0030 + (angle * 7.0 - p.z * 21.0 + 1.3).sin() * 0.0016;
    let crease = (p.z * 120.0 + (angle * 2.0).sin() * 2.2).sin() * 0.0017 * smooth(0.10, 0.14, p.z);
    let radius = 0.0440 + 0.020 * t + fold + crease;
    let round = Vec3::new(p.x, (p.y + 0.002) * 1.14, 0.0).length();
    let tube = ((round - radius).abs() - 0.0045).max(0.072 - p.z).max(p.z - 0.330);
    // The hem is turned over.
    let hem = Vec3::new(round - radius - 0.0006, 0.0, p.z - 0.0750 - 0.002 * (angle * 2.0 + 0.6).sin()).length() - 0.0066;
    join(tube, hem, 0.003) * 0.8
}

const BONES: usize = 17;
/// Bone 0 is the forearm and 1 the hand. Every finger has three more.
fn bone(finger: usize, part: usize) -> usize {
    2 + finger * 3 + part
}

/// A corner of the hand at rest, with the bones that move it.
struct Corner {
    rest: Vec3,
    normal: Vec3,
    way: [f32; 2],
    mark: [f32; 3],
    open: f32,
    /// For the right hand and the left.
    kind: [u32; 2],
    bones: [(u8, f32); 3],
}

pub struct HandModel {
    corners: Vec<Corner>,
    /// Triangles of the right hand, then of the left, which is a mirror image and so wound the other way.
    pub indices: Vec<u32>,
    /// Points along every seam, at rest. The last number is how far along it is, from 0 to 1.
    pub seams: [[[f32; 4]; SEAM_POINTS]; SEAMS],
}

/// Seams as points seen from above: across, along, and whether they run over the back (1) or the palm
/// (-1). The first three are on the right hand, the others on the left.
const PATHS: [&[(f32, f32, f32)]; SEAMS] = [
    &[(-0.024, -0.083, 1.0), (-0.014, -0.066, 1.0), (-0.010, -0.050, 1.0), (0.006, -0.036, 1.0), (0.013, -0.012, 1.0), (0.015, 0.012, 1.0), (0.008, 0.045, 1.0)],
    &[(0.013, -0.152, 1.0), (0.017, -0.132, 1.0), (0.013, -0.108, 1.0), (0.017, -0.088, 1.0), (0.027, -0.070, 1.0), (0.034, -0.050, 1.0)],
    &[(-0.036, -0.150, 1.0), (-0.033, -0.128, 1.0), (-0.034, -0.106, 1.0), (-0.027, -0.060, 1.0), (-0.022, -0.030, 1.0), (-0.018, -0.006, 1.0)],
    &[(0.026, -0.082, 1.0), (0.018, -0.062, 1.0), (0.004, -0.052, 1.0), (-0.004, -0.032, 1.0), (-0.018, -0.018, 1.0), (-0.016, 0.014, 1.0), (-0.020, 0.040, 1.0)],
    &[(-0.0115, -0.168, 1.0), (-0.008, -0.142, 1.0), (-0.011, -0.116, 1.0), (-0.006, -0.092, 1.0), (-0.012, -0.070, 1.0), (-0.024, -0.050, 1.0), (-0.030, -0.030, 1.0)],
    &[(0.039, -0.126, 1.0), (0.035, -0.104, 1.0), (0.033, -0.078, 1.0), (0.026, -0.046, 1.0), (0.019, -0.022, 1.0), (0.021, 0.010, 1.0)],
];

impl HandModel {
    pub fn new() -> HandModel {
        let mut corners: Vec<Corner> = Vec::new();
        let mut quads: Vec<[u32; 4]> = Vec::new();
        let seams = std::array::from_fn(seam);

        let box_of = |low: Vec3, high: Vec3, cuts: [usize; 3]| {
            move |i: usize, j: usize, k: usize| {
                low + (high - low) * Vec3::new(i as f32 / cuts[0] as f32, j as f32 / cuts[1] as f32, k as f32 / cuts[2] as f32)
            }
        };
        const SKIN: [usize; 3] = [56, 28, 128];
        let corner = box_of(Vec3::new(-0.096, -0.042, -0.214), Vec3::new(0.054, 0.032, 0.156), SKIN);
        let mut put = |p: Vec3, n: Vec3| {
            let open = (flesh(p + n * 0.007) / 0.007).min(flesh(p + n * 0.018) / 0.018).clamp(0.0, 1.0);
            let (bones, way) = hang(p);
            let kind = [0..SEAMS / 2, SEAMS / 2..SEAMS].map(|own| {
                let near = own.map(|s| (near_seam(&seams[s], p), s as u32)).min_by(|a, b| a.0.total_cmp(&b.0));
                near.filter(|n| n.0 < 0.0085).map_or(0, |n| (n.1 + 1) * 2)
            });
            corners.push(Corner { rest: p, normal: n, way, mark: marks(p), open, kind, bones });
            corners.len() as u32 - 1
        };
        skin(SKIN, corner, flesh, 0.0006, &mut put, |q| quads.push(q));
        const CLOTH: [usize; 3] = [44, 44, 54];
        let corner = box_of(Vec3::new(-0.086, -0.082, 0.056), Vec3::new(0.086, 0.082, 0.340), CLOTH);
        let mut put = |p: Vec3, n: Vec3| {
            // Dark inside the sleeve.
            let inside = n.dot(Vec3::new(p.x, p.y, 0.0)) < 0.0 && p.z > 0.078;
            let open = if inside { 0.05 } else { (sleeve(p + n * 0.006) / 0.005).clamp(0.0, 1.0) };
            corners.push(Corner {
                rest: p,
                normal: n,
                way: [p.z + 0.004 * (p.x.atan2(p.y) * 3.0).sin(), p.x.atan2(p.y) * 0.05],
                mark: [9.0, 9.0, 1.0],
                open,
                kind: [1; 2],
                bones: [(0, 1.0), (0, 0.0), (0, 0.0)],
            });
            corners.len() as u32 - 1
        };
        skin(CLOTH, corner, sleeve, 0.0008, &mut put, |q| quads.push(q));

        let count = corners.len() as u32;
        let mut indices = Vec::new();
        let mut left = Vec::new();
        for q in quads {
            for t in [[q[0], q[1], q[2]], [q[0], q[2], q[3]]] {
                indices.extend(t);
                left.extend([t[0], t[2], t[1]].map(|i| i + count));
            }
        }
        indices.extend(left);
        HandModel { corners, indices, seams }
    }

    /// Corners of both hands together.
    pub fn len(&self) -> usize {
        self.corners.len() * 2
    }

    /// Writes both hands, posed. `place` turns a position relative to the eye into one in the world
    /// around it, and `axes` does the same for directions.
    pub fn pose(&self, hands: &Hands, out: &mut [HandVertex], place: impl Fn(Vec3) -> Vec3, axes: Mat3) {
        for (side, pose) in hands.poses.iter().enumerate() {
            let bones = skeleton(pose, side == 1);
            let mirror = if side == 1 { Vec3::new(-1.0, 1.0, 1.0) } else { Vec3::ONE };
            let out = &mut out[side * self.corners.len()..][..self.corners.len()];
            for (v, c) in out.iter_mut().zip(&self.corners) {
                let (rest, normal) = (c.rest * mirror, c.normal * mirror);
                let (mut p, mut n) = (Vec3::ZERO, Vec3::ZERO);
                for &(b, w) in &c.bones {
                    if w > 0.0 {
                        let (turn, shift) = &bones[b as usize];
                        p += (*turn * rest + *shift) * w;
                        n += *turn * normal * w;
                    }
                }
                *v = HandVertex {
                    pos: place(p).into(),
                    normal: (axes * n.normalize_or(Vec3::Y)).into(),
                    rest: c.rest.into(),
                    way: c.way,
                    mark: c.mark,
                    open: c.open,
                    kind: c.kind[side],
                };
            }
        }
    }
}

/// The nearest finger.
fn finger_of(p: Vec3) -> usize {
    (0..5).min_by(|&a, &b| bones_of(a, p).total_cmp(&bones_of(b, p))).unwrap()
}

fn bones_of(finger: usize, p: Vec3) -> f32 {
    FINGERS[finger].windows(2).map(|w| limb(p, w[0].0, w[1].0, w[0].1, w[1].1)).fold(f32::MAX, f32::min)
}

/// Where a point is relative to what is drawn on fingers: see `HandVertex::mark`.
fn marks(p: Vec3) -> [f32; 3] {
    let i = finger_of(p);
    let f = &FINGERS[i];
    let q = nail_frame(i, p);
    let r = f[3].1;
    // The underside has no nail and no creases.
    let back = q.y > 0.1 * r;
    // Far away on the same side, so that nothing in between passes for the edge of a nail.
    let nail = [q.x / (r * 0.74), q.z / (r * 0.98)].map(|v| if back { v.clamp(-9.0, 9.0) } else { 9.0 * v.signum() });
    let axis = (f[3].0 - f[1].0).normalize();
    let past = [f[1].0, f[2].0].map(|j| (p - j).dot(axis)).into_iter().min_by(|a, b| a.abs().total_cmp(&b.abs())).unwrap();
    let up = nail_up(i, axis);
    let top = bones_of(i, p) < 0.0035 && (p - f[1].0).dot(up) > 0.15 * f[1].1;
    [nail[0], nail[1], if top { past } else { past.signum() }]
}

/// Which bones move a point, and where the lines run there.
fn hang(p: Vec3) -> ([(u8, f32); 3], [f32; 2]) {
    let i = finger_of(p);
    let j = &FINGERS[i];
    // How far past each joint the point is, blended over about the finger's thickness.
    let past = |k: usize| {
        let before = if k == 0 { if i == 0 { Vec3::new(-0.6, 0.0, -0.8) } else { Vec3::NEG_Z } } else { j[k].0 - j[k - 1].0 };
        let axis = (before.normalize() + (j[k + 1].0 - j[k].0).normalize()).normalize();
        let wide = j[k].1 * if k == 0 { 1.35 } else { 0.85 };
        smooth(-wide, wide, (p - j[k].0).dot(axis))
    };
    let mut s = [past(0), past(1), past(2)];
    // Lines turn towards the thumb over a wider stretch than the flesh does.
    let own = if i == 0 { smooth(-0.024, 0.016, (p - j[0].0).dot((j[1].0 - j[0].0).normalize()) - 0.012) * smooth(0.020, -0.002, bones_of(0, p)) } else { 0.0 };
    if i == 0 {
        // Only what belongs to the thumb turns with it, not the palm beside it.
        s[0] *= smooth(0.010, 0.0, bones_of(0, p));
    }
    let hand = smooth(0.022, -0.012, p.z);
    let weights = [
        (0, 1.0 - hand),
        (1, hand * (1.0 - s[0])),
        (bone(i, 0), hand * s[0] * (1.0 - s[1])),
        (bone(i, 1), hand * s[0] * s[1] * (1.0 - s[2])),
        (bone(i, 2), hand * s[0] * s[1] * s[2]),
    ];
    let mut w = weights.map(|(b, w)| (b as u8, w));
    w.sort_by(|a, b| b.1.total_cmp(&a.1));
    let sum: f32 = w[..3].iter().map(|x| x.1).sum();
    let bones = [0, 1, 2].map(|k| (w[k].0, w[k].1 / sum));

    // Rings around the thumb where it stands apart, and across everything else.
    let axis = (j[2].0 - j[0].0).normalize();
    let along = -p.z * (1.0 - own) + ((p - j[0].0).dot(axis) - j[0].0.z) * own;
    // They sag towards the edges, which is what makes them read as going around.
    let bow = (p - j[1].0).cross(axis).length() * 0.35;
    (bones, [along - bow * s[0], p.x + p.y * 0.6])
}

/// Where every bone takes the points that hang on it.
fn skeleton(pose: &HandPose, left: bool) -> [(Mat3, Vec3); BONES] {
    let mirror = if left { Vec3::new(-1.0, 1.0, 1.0) } else { Vec3::ONE };
    let side = mirror.x;
    let hand = Mat3::from_quat(pose.turn);
    let mut out = [(hand, pose.wrist); BONES];
    // The forearm runs to the elbow, and turns along with the hand.
    let back = (pose.elbow - pose.wrist).normalize_or(Vec3::Z);
    let up = (hand.y_axis - back * hand.y_axis.dot(back)).normalize_or(Vec3::Y);
    out[0].0 = Mat3::from_cols(up.cross(back), up, back);

    for (i, joints) in FINGERS.iter().enumerate() {
        let curl = pose.curl[i];
        let fan = if i == 0 { -0.30 } else { (i as f32 - 2.3) * 0.13 } * (pose.spread - 0.25) * side;
        let angles = if i == 0 { [0.45, 0.75, 0.95] } else { [1.35, 1.65, 1.10] };
        // Turning about this axis closes the finger towards the palm.
        let axis = if i == 0 { Vec3::new(-0.35, 0.75, 0.55).normalize() } else { Vec3::X };
        let axis = if left { Vec3::new(axis.x, -axis.y, -axis.z) } else { axis };
        let (mut turn, mut shift) = (hand, pose.wrist);
        for part in 0..3 {
            let pivot = joints[part].0 * mirror;
            let mut local = Quat::from_axis_angle(axis, -curl * angles[part]);
            if part == 0 {
                local = Quat::from_rotation_y(-fan) * local;
            }
            shift += turn * (pivot - local * pivot);
            turn *= Mat3::from_quat(local);
            out[bone(i, part)] = (turn, shift);
        }
    }
    out
}

fn near_seam(points: &[[f32; 4]; SEAM_POINTS], p: Vec3) -> f32 {
    points
        .windows(2)
        .map(|w| limb(p, Vec3::new(w[0][0], w[0][1], w[0][2]), Vec3::new(w[1][0], w[1][1], w[1][2]), 0.0, 0.0))
        .fold(f32::MAX, f32::min)
}

/// Lays a path onto the skin and roughens it: skin does not tear along a ruler.
fn seam(index: usize) -> [[f32; 4]; SEAM_POINTS] {
    let path = PATHS[index];
    std::array::from_fn(|i| {
        let t = i as f32 / (SEAM_POINTS - 1) as f32;
        let at = (t * (path.len() - 1) as f32).min(path.len() as f32 - 1.001);
        let (k, f) = (at as usize, at.fract());
        let (a, b) = (path[k], path[k + 1]);
        let (dx, dz) = ((b.0 - a.0), (b.1 - a.1));
        let long = dx.hypot(dz);
        let n = (i * 7 + index * 13) as f32;
        let off = if i == 0 || i == SEAM_POINTS - 1 { 0.0 } else { (n * 12.9898).sin() * 0.0012 };
        let (x, z) = (a.0 + dx * f - dz / long * off, a.1 + dz * f + dx / long * off);
        // Down onto the skin, in steps the field promises are safe.
        let mut y = 0.06 * a.2;
        for _ in 0..60 {
            y -= a.2 * flesh(Vec3::new(x, y, z)).max(0.0) * 0.8;
        }
        [x, y, z, t]
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const REST: HandPose =
        HandPose { wrist: Vec3::ZERO, turn: Quat::IDENTITY, elbow: Vec3::Z, curl: [0.0; 5], spread: 0.25 };

    fn posed(m: &HandModel, pose: HandPose) -> Vec<HandVertex> {
        let mut out = vec![HandVertex::zeroed(); m.len()];
        m.pose(&Hands { poses: [pose; 2], seams: [[0.0; 2]; SEAMS] }, &mut out, |p| p, Mat3::IDENTITY);
        out
    }

    #[test]
    fn the_skin_is_whole_and_stays_on_its_bones() {
        let m = HandModel::new();
        assert!(m.len() > 10_000 && m.len() < 60_000, "{} corners", m.len());
        let rest = posed(&m, REST);
        for (v, c) in rest.iter().zip(&m.corners) {
            assert!(Vec3::from(v.pos).distance(c.rest) < 1e-5);
            assert!((c.bones.iter().map(|b| b.1).sum::<f32>() - 1.0).abs() < 1e-4);
        }
        // Left is right in a mirror, and both are closed: every edge is crossed once each way.
        let half = m.len() / 2;
        assert!((rest[half].pos[0] + rest[0].pos[0]).abs() < 1e-6);
        let mut edges = std::collections::HashMap::new();
        for t in m.indices.chunks(3) {
            for e in 0..3 {
                *edges.entry((t[e], t[(e + 1) % 3])).or_insert(0i32) += 1;
            }
        }
        for (&(a, b), n) in &edges {
            let back = edges.get(&(b, a));
            assert!(back == Some(n), "there is a hole at {:?}: {n} against {back:?}", rest[a as usize].rest);
        }
        for s in &m.seams {
            assert!(s.iter().all(|p| flesh(Vec3::new(p[0], p[1], p[2])).abs() < 0.001), "a seam leaves the skin");
        }
    }

    #[test]
    fn closing_a_fist_brings_fingertips_to_the_palm() {
        let m = HandModel::new();
        let fist = posed(&m, HandPose { curl: [1.0; 5], ..REST });
        for side in [0, m.len() / 2] {
            let low = fist[side..side + m.len() / 2].iter().map(|v| v.pos[2]).fold(f32::MAX, f32::min);
            assert!(low > -0.155, "fingers still reach {low}");
        }
        let tip = m.corners.iter().position(|c| c.rest.z < -0.19).unwrap();
        let p = Vec3::from(fist[tip].pos);
        assert!(p.y < 0.0 && p.z > -0.12, "the middle fingertip is at {p}");
    }
}
