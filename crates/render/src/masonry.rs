//! What a mason makes with a template: a profile, drawn along a line, around a corner, around an axis or
//! around an arch. All of it fits the box from -1 to 1.

use crate::meshes::Meshes;
use glam::{Vec2, Vec3};
use std::f32::consts::{PI, TAU};

/// A line of straight and round parts. What is solid lies to its left.
#[derive(Clone)]
pub struct Profile {
    at: Vec2,
    /// From, to, and which way the surface faces at both ends.
    parts: Vec<[Vec2; 4]>,
}

impl Profile {
    pub fn from(x: f32, y: f32) -> Profile {
        Profile { at: Vec2::new(x, y), parts: Vec::new() }
    }

    fn part(&mut self, to: Vec2, normals: [Vec2; 2]) {
        self.parts.push([self.at, to, normals[0], normals[1]]);
        self.at = to;
    }

    pub fn line(mut self, x: f32, y: f32) -> Profile {
        let to = Vec2::new(x, y);
        let n = -(to - self.at).perp().normalize();
        self.part(to, [n; 2]);
        self
    }

    /// A quarter of an ellipse that starts out along `first`, which is X or Y, in so many cuts.
    fn quarter(mut self, x: f32, y: f32, along_x: bool, cuts: usize) -> Profile {
        let (from, to) = (self.at, Vec2::new(x, y));
        let middle = if along_x { Vec2::new(from.x, to.y) } else { Vec2::new(to.x, from.y) };
        let place = |t: f32| {
            let (s, c) = (t * PI / 2.0).sin_cos();
            let way = (to - middle) * c - (from - middle) * s;
            (middle + (from - middle) * c + (to - middle) * s, -way.perp().normalize())
        };
        for i in 0..cuts {
            let (a, b) = (place(i as f32 / cuts as f32), place((i + 1) as f32 / cuts as f32));
            self.part(b.0, [a.1, b.1]);
        }
        self
    }

    pub fn round_x(self, x: f32, y: f32, cuts: usize) -> Profile {
        self.quarter(x, y, true, cuts)
    }

    pub fn round_y(self, x: f32, y: f32, cuts: usize) -> Profile {
        self.quarter(x, y, false, cuts)
    }

    /// Puts a surface through it: `at` says where a point of it is at each of the places along the way,
    /// and which way it faces there.
    fn sweep(&self, m: &mut Meshes, steps: usize, at: impl Fn(usize, Vec2, Vec2) -> (Vec3, Vec3)) {
        for [a, b, na, nb] in &self.parts {
            let mut last = None;
            for i in 0..=steps {
                let [p, q] = [(a, na), (b, nb)].map(|(p, n)| {
                    let (pos, normal) = at(i, *p, *n);
                    m.vertex(pos, Vec3::ZERO, normal)
                });
                if let Some((p0, q0)) = last {
                    m.quad(p0, p, q, q0);
                }
                last = Some((p, q));
            }
        }
    }
}

/// Along X, with the same front on both sides. The profile is half of it: (Z, Y), from the middle at the bottom
/// to the middle at the top.
pub fn handrail(m: &mut Meshes, p: &Profile) {
    for s in [-1.0, 1.0] {
        p.sweep(m, 1, |i, p, n| {
            (Vec3::new((i as f32 * 2.0 - 1.0) * s, p.y, p.x * s), Vec3::new(0.0, n.y, n.x * s))
        });
        for x in [-1.0, 1.0] {
            for [a, b, ..] in p.parts.iter().filter(|[a, b, ..]| b.y - a.y > 1e-4) {
                let at = |z: f32, y: f32| Vec3::new(x, y, z * s);
                m.flat(&[at(0.0, a.y), at(a.x, a.y), at(b.x, b.y), at(0.0, b.y)], Vec3::X * x);
            }
        }
    }
}

/// Along X. The profile is (Z, Y), from the back at the bottom to the back at the top.
pub fn moulding(m: &mut Meshes, p: &Profile) {
    p.sweep(m, 1, |i, p, n| (Vec3::new(i as f32 * 2.0 - 1.0, p.y, p.x), Vec3::new(0.0, n.y, n.x)));
    for x in [-1.0, 1.0] {
        for [a, b, ..] in &p.parts {
            if b.y - a.y > 1e-4 {
                let at = |z: f32, y: f32| Vec3::new(x, y, z);
                m.flat(&[at(-1.0, a.y), at(a.x, a.y), at(b.x, b.y), at(-1.0, b.y)], Vec3::X * x);
            }
        }
    }
    m.flat(&[Vec3::new(-1.0, -1.0, -1.0), Vec3::new(1.0, -1.0, -1.0), Vec3::new(1.0, 1.0, -1.0), Vec3::new(-1.0, 1.0, -1.0)], Vec3::NEG_Z);
}

/// Around a square. The profile is (half the width, Y), from the bottom up. A tall, upright part of it gets a
/// sunk panel on every side.
pub fn squared(m: &mut Meshes, p: &Profile) {
    for side in 0..4 {
        let (s, c) = [(0.0, 1.0), (1.0, 0.0), (0.0, -1.0), (-1.0, 0.0)][side];
        let turn = |v: Vec3| Vec3::new(v.x * c - v.z * s, v.y, v.x * s + v.z * c);
        let (tall, rest): (Vec<_>, Vec<_>) = p.parts.iter().partition(|[a, b, ..]| a.x == b.x && b.y - a.y > 1.0);
        let rest = Profile { at: p.at, parts: rest };
        rest.sweep(m, 1, |i, p, n| (turn(Vec3::new(p.x, p.y, p.x * (i as f32 * 2.0 - 1.0))), turn(n.extend(0.0))));
        for [a, b, ..] in tall {
            // Rectangles one inside the other: the frame, its slope, and what lies deeper.
            let (mid, half) = ((a.y + b.y) / 2.0, Vec2::new(a.x, (b.y - a.y) / 2.0));
            let corner = |k: usize, i: usize| {
                let (less, deep) = [(0.0, 0.0), (0.17, 0.0), (0.205, 0.035)][k];
                let (u, v) = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)][i % 4];
                turn(Vec3::new(a.x - deep, mid + v * (half.y - less), u * (half.x - less)))
            };
            let out = turn(Vec3::X);
            for k in 0..2 {
                (0..4).for_each(|i| m.flat(&[corner(k, i), corner(k, i + 1), corner(k + 1, i + 1), corner(k + 1, i)], out));
            }
            m.flat(&[corner(2, 0), corner(2, 1), corner(2, 2), corner(2, 3)], out);
        }
    }
    let (foot, top) = (p.parts[0][0], p.at);
    for (e, way) in [(foot, -1.0), (top, 1.0)] {
        let at = |x: f32, z: f32| Vec3::new(x * e.x, e.y, z * e.x);
        m.flat(&[at(-1.0, -1.0), at(1.0, -1.0), at(1.0, 1.0), at(-1.0, 1.0)], Vec3::Y * way);
    }
}

/// Around Y, like something turned on a lathe. The profile is (radius, Y), from the bottom up.
pub fn turned(m: &mut Meshes, p: &Profile, sides: usize) {
    let way = |i: usize| (i as f32 / sides as f32 * TAU).sin_cos();
    p.sweep(m, sides, |i, p, n| {
        let (s, c) = way(i);
        (Vec3::new(p.x * c, p.y, p.x * s), Vec3::new(n.x * c, n.y, n.x * s))
    });
    for (e, up) in [(p.parts[0][0], -1.0), (p.at, 1.0)] {
        let rim: Vec<Vec3> = (0..sides).map(way).map(|(s, c)| Vec3::new(e.x * c, e.y, e.x * s)).collect();
        m.flat(&rim, Vec3::Y * up);
    }
}

/// A column with hollows all the way up.
pub fn fluted(m: &mut Meshes, flutes: usize, cuts: usize) {
    let step = TAU / flutes as f32;
    let polar = |a: f32, r: f32| Vec2::new(a.cos(), a.sin()) * r;
    let mut ring: Vec<[Vec2; 4]> = Vec::new();
    for i in 0..flutes {
        let a = i as f32 * step;
        let (from, to) = (a + step * 0.10, a + step * 0.90);
        let (p, q) = (polar(a - step * 0.10, 1.0), polar(from, 1.0));
        ring.push([p, q, p, q]);
        let hollow = |t: f32| polar(from + (to - from) * t, 1.0 - 0.34 * step * (1.0 - (2.0 * t - 1.0).powi(2)).max(0.0).sqrt());
        let slope = |t: f32| {
            let d = hollow((t + 0.01).min(1.0)) - hollow((t - 0.01).max(0.0));
            -d.perp().normalize()
        };
        for k in 0..cuts {
            let (t0, t1) = (k as f32 / cuts as f32, (k + 1) as f32 / cuts as f32);
            ring.push([hollow(t0), hollow(t1), slope(t0), slope(t1)]);
        }
    }
    for [a, b, na, nb] in ring {
        let up = |p: Vec2, y: f32| Vec3::new(p.x, y, p.y);
        let v = [(a, na, -1.0), (b, nb, -1.0), (b, nb, 1.0), (a, na, 1.0)].map(|(p, n, y)| m.vertex(up(p, y), Vec3::ZERO, up(n, 0.0)));
        m.quad(v[0], v[1], v[2], v[3]);
        for y in [-1.0, 1.0] {
            m.flat(&[Vec3::Y * y, up(a, y), up(b, y)], Vec3::Y * y);
        }
    }
}

/// Radius of a round opening where it is narrowest, and how high its middle is. See `round` in
/// `styles/engraving.rs`.
const OPEN: f32 = 0.74;
const MIDDLE: f32 = 0.10;
/// How much wider it is at both faces of the wall.
const WIDER: f32 = 0.088;

/// From one face of a wall through an opening to the other: two steps with a roll between them. The
/// profile is (how much wider than `OPEN`, Z).
fn reveal(fine: bool) -> Profile {
    if !fine {
        // The same steps, without what is rounded.
        let half = [(WIDER, 1.0), (WIDER, 0.80), (0.055, 0.74), (0.045, 0.50), (0.0, 0.36)];
        let back = half.iter().rev().map(|(x, z)| (*x, -z));
        return half[1..].iter().copied().chain(back).fold(Profile::from(WIDER, 1.0), |p, (x, z)| p.line(x, z));
    }
    let c = 5;
    let half = |p: Profile, s: f32| {
        // Written from the face inwards, and then back out.
        let steps: [(f32, f32, u8); 8] = [
            (WIDER, 1.0, 0),
            (WIDER, 0.80, 0),
            (0.070, 0.80, 0),
            (0.050, 0.66, 1),
            (0.050, 0.52, 0),
            (0.030, 0.46, 2),
            (0.030, 0.36, 0),
            (0.0, 0.36, 0),
        ];
        let mut p = p;
        let go = |p: Profile, (x, z, kind): (f32, f32, u8), out: bool| match (kind, out) {
            (0, _) => p.line(x, z),
            (1, false) | (2, true) => p.round_x(x, z, c),
            _ => p.round_y(x, z, c),
        };
        if s > 0.0 {
            for k in &steps[1..] {
                p = go(p, *k, false);
            }
        } else {
            for i in (0..7).rev() {
                p = go(p, (steps[i].0, -steps[i].1, steps[i + 1].2), true);
            }
        }
        p
    };
    let p = half(Profile::from(WIDER, 1.0), 1.0).line(0.0, -0.36);
    half(p, -1.0)
}

/// A wall one bay wide with a round arch cut through it, down to the floor. Like `opening` in
/// `styles/engraving.rs`, but a mason has been there.
pub fn archway(m: &mut Meshes, cuts: usize, fine: bool) {
    let n = cuts + 2;
    // Up one side, around, and down the other.
    let place = |i: usize, wider: f32| {
        let r = OPEN + wider;
        match i {
            0 => Vec2::new(-r, -1.0),
            _ if i == n => Vec2::new(r, -1.0),
            _ => {
                let a = PI * (1.0 - (i - 1) as f32 / cuts as f32);
                Vec2::new(a.cos() * r, MIDDLE + a.sin() * r)
            }
        }
    };
    let out = |i: usize| {
        let a = PI * (1.0 - (i.clamp(1, n - 1) - 1) as f32 / cuts as f32);
        Vec2::new(a.cos(), a.sin())
    };
    reveal(fine).sweep(m, n, |i, p, n| (place(i, p.x).extend(p.y), (out(i) * n.x).extend(n.y)));
    for z in [-1.0, 1.0] {
        let edge: Vec<Vec2> = (0..=n).map(|i| place(i, WIDER)).collect();
        // Straight out to the edge of the wall from every point.
        let rim = |i: usize| match i {
            0 => Vec2::new(-1.0, -1.0),
            _ if i == n => Vec2::new(1.0, -1.0),
            _ => {
                let d = out(i);
                let t = (1.0 / d.x.abs().max(1e-6)).min((1.0 - MIDDLE) / d.y.max(1e-6));
                (d * t + Vec2::Y * MIDDLE).clamp(Vec2::NEG_ONE, Vec2::ONE)
            }
        };
        for i in 0..n {
            let (a, b) = (rim(i), rim(i + 1));
            m.flat(&[edge[i], edge[i + 1], b, a].map(|p| p.extend(z)), Vec3::Z * z);
            // The corner between the two rims.
            if a.x.abs() == 1.0 && b.y == 1.0 && a.y < 1.0 || b.x.abs() == 1.0 && a.y == 1.0 && b.y < 1.0 {
                let corner = Vec2::new(if a.x + b.x < 0.0 { -1.0 } else { 1.0 }, 1.0);
                if a.distance(corner) > 1e-4 && b.distance(corner) > 1e-4 {
                    m.flat(&[a, b, corner].map(|p| p.extend(z)), Vec3::Z * z);
                }
            }
        }
    }
    for x in [-1.0, 1.0] {
        m.flat(&[Vec3::new(x, -1.0, -1.0), Vec3::new(x, -1.0, 1.0), Vec3::new(x, 1.0, 1.0), Vec3::new(x, 1.0, -1.0)], Vec3::X * x);
    }
}

/// What stands under one side of an `archway`, with the same edges: the opening is at -X. It is as wide as
/// that leaves it, from `OPEN` to 1.
pub fn jamb(m: &mut Meshes, fine: bool) {
    let place = |x: f32| (x / (1.0 - OPEN)) * 2.0 - 1.0;
    let p = reveal(fine);
    p.sweep(m, 1, |i, p, n| (Vec3::new(place(p.x), i as f32 * 2.0 - 1.0, p.y), Vec3::new(n.x, 0.0, n.y * 2.0 / (1.0 - OPEN))));
    let left = place(WIDER);
    for z in [-1.0, 1.0] {
        m.flat(&[Vec3::new(left, -1.0, z), Vec3::new(1.0, -1.0, z), Vec3::new(1.0, 1.0, z), Vec3::new(left, 1.0, z)], Vec3::Z * z);
    }
    m.flat(&[Vec3::new(1.0, -1.0, -1.0), Vec3::new(1.0, -1.0, 1.0), Vec3::new(1.0, 1.0, 1.0), Vec3::new(1.0, 1.0, -1.0)], Vec3::X);
}

/// Half a ring, standing free, with the same outline as `Shape::ARCH` and a step on each of its inner edges.
pub fn ring(m: &mut Meshes, cuts: usize, fine: bool) {
    let c = if fine { 4 } else { 1 };
    // (Radius, Z), around it once, from the middle of the inside.
    let p = Profile::from(0.86, -0.42)
        .line(0.876, -0.42)
        .round_y(0.892, -0.60, c)
        .line(0.892, -0.82)
        .line(0.908, -0.82)
        .line(0.908, -1.0)
        .line(0.985, -1.0)
        .line(0.985, -0.86)
        .line(1.0, -0.86)
        .line(1.0, 0.86)
        .line(0.985, 0.86)
        .line(0.985, 1.0)
        .line(0.908, 1.0)
        .line(0.908, 0.82)
        .line(0.892, 0.82)
        .line(0.892, 0.60)
        .round_x(0.876, 0.42, c)
        .line(0.86, 0.42)
        .line(0.86, -0.42);
    p.sweep(m, cuts, |i, p, n| {
        // Half as tall as it is wide.
        let (s, c) = (i as f32 / cuts as f32 * PI).sin_cos();
        (Vec3::new(c * p.x, s * p.x * 2.0 - 1.0, p.y), Vec3::new(c * n.x, s * n.x * 0.5, n.y))
    });
}

// ---------------------------------------------------------------------------------------------
// Doors

/// What a door is made for, in metres: half of its width and height. Iron is round only at that size.
const DOOR: Vec2 = Vec2::new(2.4, 4.0);
/// Planks in each of the two leaves. Also in `shaders/tenebrae/surface.frag`.
const PLANKS: usize = 5;

/// A plate with slanted edges: its outline at the back, the same one further in at the front, and how far
/// forward both are. The outline runs counter-clockwise, seen from the front.
fn plate(m: &mut Meshes, outer: &[Vec2], inner: &[Vec2], back: f32, edge: f32, front: f32) {
    m.flat(&inner.iter().map(|p| p.extend(front)).collect::<Vec<_>>(), Vec3::Z);
    for i in 0..outer.len() {
        let j = (i + 1) % outer.len();
        let out = (-(outer[j] - outer[i]).perp()).normalize_or(Vec2::X);
        m.flat(&[outer[i].extend(edge), outer[j].extend(edge), inner[j].extend(front), inner[i].extend(front)], (out * 0.6).extend(0.8));
        m.flat(&[outer[i].extend(back), outer[j].extend(back), outer[j].extend(edge), outer[i].extend(edge)], out.extend(0.0));
    }
}

/// Two leaves of planks that fill the opening of an `archway`.
pub fn door(m: &mut Meshes, fine: bool) {
    // Behind the frame, where nobody sees how it ends.
    const MORE: f32 = 0.03;
    let wide = OPEN + MORE;
    let arch = |x: f32| MIDDLE + (wide * wide - x * x).max(0.0).sqrt();
    let cuts = if fine { 3 } else { 1 };
    let count = if fine { PLANKS * 2 } else { 2 };
    // What is between two planks is dark, and the same piece of wood.
    let all: Vec<Vec2> = (0..=16)
        .map(|i| { let a = PI * i as f32 / 16.0; Vec2::new(a.cos() * wide, MIDDLE + a.sin() * wide) })
        .chain([Vec2::new(-wide, -1.0), Vec2::new(wide, -1.0)])
        .collect();
    m.flat(&all.iter().map(|p| p.extend(0.62)).collect::<Vec<_>>(), Vec3::Z);
    for i in 0..count {
        // The outermost are as wide as the others where you see them.
        let edge = |i: usize| match i {
            0 => -wide,
            _ if i == count => wide,
            _ => (i as f32 / count as f32 * 2.0 - 1.0) * OPEN,
        };
        let (from, to) = (edge(i), edge(i + 1));
        let middle = i * 2 == count || i * 2 + 2 == count;
        let outline = |less: f32| {
            let (a, b) = (from + less, to - less);
            let mut out = vec![Vec2::new(a, -1.0), Vec2::new(b, -1.0)];
            out.extend((0..=cuts).map(|k| { let x = b + (a - b) * k as f32 / cuts as f32; Vec2::new(x, arch(x) - less) }));
            out
        };
        // Some have warped, and the two in the middle overlap.
        let front = 1.0 - if fine { [0.10, 0.0, 0.14, 0.05, 0.12][i % PLANKS] } else { 0.05 } - if middle && fine { 0.05 } else { 0.0 };
        plate(m, &outline(0.0045), &outline(0.0145), 0.3, front - 0.20, front);
    }
}

/// What holds a `door` together: three straps to a leaf, nails along them, and a ring to pull it by.
pub fn hinges(m: &mut Meshes, fine: bool) {
    let sides = if fine { 10 } else { 5 };
    let to = |p: Vec2| p / DOOR;
    for s in [-1.0, 1.0] {
        for y in [-3.0, -0.9, 1.15] {
            // From behind the frame towards the middle, where it ends like a leaf.
            let long = if y > 1.0 { 1.12 } else { 1.22 };
            let shape = |less: f32| -> Vec<Vec2> {
                let w = 0.105 - less;
                let line = [(1.86, -w), (1.86, w), (1.78 - long, w * 0.72), (1.78 - long - 0.04, w * 1.35), (1.62 - long, w * 1.1), (1.46 - long + less, 0.0),
                    (1.62 - long, -w * 1.1), (1.78 - long - 0.04, -w * 1.35), (1.78 - long, -w * 0.72)];
                let mut out: Vec<Vec2> = line.iter().map(|(x, v)| to(Vec2::new(x * s, y + v))).collect();
                if s < 0.0 {
                    out.reverse();
                }
                out
            };
            plate(m, &shape(0.0), &shape(0.022), 0.2, 0.72, 0.80);
            for i in 0..if fine { 5 } else { 0 } {
                nail(m, Vec2::new(s * (1.62 - i as f32 * 0.235), y), 0.042, 0.78, 0.97);
            }
        }
        // The plate behind the ring, the ring, and what it hangs on.
        let at = Vec2::new(s * 0.30, -2.55);
        let disc = |r: f32| (0..sides).map(|i| { let a = TAU * i as f32 / sides as f32; to(at + Vec2::new(a.cos(), a.sin()) * r) }).collect::<Vec<_>>();
        plate(m, &disc(0.15), &disc(0.125), 0.2, 0.70, 0.80);
        nail(m, at, 0.055, 0.78, 1.0);
        let (around, thick) = (if fine { 18 } else { 8 }, if fine { 6 } else { 3 });
        let middle = at - Vec2::Y * 0.16;
        let mut rows: Vec<Vec<u32>> = Vec::new();
        for i in 0..=around {
            let (sin, cos) = (TAU * i as f32 / around as f32).sin_cos();
            rows.push((0..=thick).map(|k| {
                let (up, out) = (TAU * k as f32 / thick as f32).sin_cos();
                let p = to(middle + Vec2::new(cos, sin) * (0.165 + 0.024 * out));
                m.vertex(p.extend(0.90 + 0.085 * up), Vec3::ZERO, Vec3::new(cos * out * DOOR.x, sin * out * DOOR.y, up * 0.34))
            }).collect());
        }
        for w in rows.windows(2) {
            for k in 0..thick {
                m.quad(w[0][k], w[1][k], w[1][k + 1], w[0][k + 1]);
            }
        }
    }
}

/// A nail with a head like a small pyramid.
fn nail(m: &mut Meshes, at: Vec2, r: f32, from: f32, to: f32) {
    let corner = |i: usize| ((at + [Vec2::new(r, 0.0), Vec2::new(0.0, r), Vec2::new(-r, 0.0), Vec2::new(0.0, -r)][i % 4]) / DOOR).extend(from);
    let tip = (at / DOOR).extend(to);
    for i in 0..4 {
        let (a, b) = (corner(i), corner(i + 1));
        m.flat(&[a, b, tip], ((a + b) / 2.0 - tip).with_z(0.0).normalize() + Vec3::Z * 0.5);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whoever looks at a door sees wood wherever the frame is open, and never through it.
    #[test]
    fn a_door_fills_its_frame() {
        for fine in [true, false] {
            let mut m = Meshes::default();
            door(&mut m, fine);
            let at = |i: u32| Vec3::from(m.vertices[i as usize].pos);
            let seen: Vec<[Vec2; 3]> = m
                .indices
                .chunks(3)
                .map(|t| [at(t[0]).truncate(), at(t[1]).truncate(), at(t[2]).truncate()])
                .filter(|[a, b, c]| (*b - *a).perp_dot(*c - *a) > 1e-9)
                .collect();
            for i in -40..=40 {
                for j in 0..=80 {
                    let p = Vec2::new(i as f32 / 40.0 * OPEN, -0.999 + j as f32 / 80.0 * (MIDDLE + OPEN + 0.999));
                    if p.y > MIDDLE && (p - Vec2::Y * MIDDLE).length() > OPEN {
                        continue;
                    }
                    let covers = |[a, b, c]: &[Vec2; 3]| [(a, b), (b, c), (c, a)].iter().all(|(a, b)| (**b - **a).perp_dot(p - **a) >= -1e-6);
                    assert!(seen.iter().any(covers), "fine {fine}: nothing at {p}");
                }
            }
        }
    }

    /// No part of a door or of its iron is turned inside out.
    #[test]
    fn doors_face_outwards() {
        for (build, fine) in [(door as fn(&mut Meshes, bool), true), (door, false), (hinges, true), (hinges, false)] {
            let mut m = Meshes::default();
            build(&mut m, fine);
            for t in m.indices.chunks(3) {
                let [a, b, c] = [t[0], t[1], t[2]].map(|i| &m.vertices[i as usize]);
                let way = (Vec3::from(b.pos) - Vec3::from(a.pos)).cross(Vec3::from(c.pos) - Vec3::from(a.pos));
                let normal = Vec3::from(a.normal) + Vec3::from(b.normal) + Vec3::from(c.normal);
                assert!(way.length() < 1e-9 || way.dot(normal) > -1e-9, "fine {fine}: {:?} faces {way}, and says {normal}", a.pos);
            }
        }
    }
}
