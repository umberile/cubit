//! Bone, pearl and skin with light behind them.
//!
//! Nothing here has a flat face, so every shape is grown in code. Long things are skins drawn over
//! a formula (`drape`). Things that branch are fields of distance (`grow`), which is what makes
//! their parts flow into each other like bone. Both work in metres, in the proportions the shape
//! is used at, and only then squeeze the result into the box from -1 to 1.

use super::{spirv, Look};
use crate::meshes::{Meshes, ShapeSet};
use cubit_world::Shape;
use glam::{Vec2, Vec3};
use std::f32::consts::{PI, TAU};

pub fn look() -> Look {
    Look {
        surface: spirv!("ossuary_surface.frag"),
        air: spirv!("ossuary_air.frag"),
        glass: None,
        // Nearly along the nave, or the side walls would keep all of it out.
        sun: Some(Vec3::new(-0.74, 0.67, 0.045)),
        shapes,
    }
}

/// Slots, sizes and materials must match `crates/world/src/styles/ossuary.rs`.
fn shapes(m: &mut Meshes, set: &mut ShapeSet) {
    let slot = |i: u8| Shape(Shape::OWN + i);
    set.define(m, slot(0), |m| ring(m, [110, 16]));
    set.define_far(m, slot(0), |m| ring(m, [64, 9]));
    for (i, parting) in [(1, 0.35), (2, 0.8)] {
        set.define(m, slot(i), |m| skin(m, parting, [34, 14]));
        set.define_far(m, slot(i), |m| skin(m, parting, [22, 10]));
    }
    set.define(m, slot(3), |m| vertebra(m, 24));
    set.define_far(m, slot(3), |m| vertebra(m, 14));
    set.define(m, slot(4), |m| lace(m, [19, 19, 7]));
    set.define_far(m, slot(4), |m| lace(m, [9, 9, 4]));
    set.define(m, slot(5), |m| flow(m, 19));
    set.define_far(m, slot(5), |m| flow(m, 6));
    set.define(m, slot(6), |m| tongue(m, 9, 32));
    set.define_far(m, slot(6), |m| tongue(m, 2, 20));
    set.define(m, slot(7), |m| lips(m, [90, 64]));
    set.define_far(m, slot(7), |m| lips(m, [48, 32]));
    set.define(m, slot(8), |m| long_bone(m, [20, 14]));
    set.define_far(m, slot(8), |m| long_bone(m, [10, 7]));
    set.define(m, slot(9), |m| tendon(m, [18, 7]));
    set.define_far(m, slot(9), |m| tendon(m, [8, 4]));
    set.define(m, slot(10), |m| pearl(m, [11, 16]));
    set.define_far(m, slot(10), |m| pearl(m, [5, 7]));
    set.define(m, slot(11), |m| shell(m, 54, 8));
    set.define_far(m, slot(11), |m| shell(m, 36, 6));
}

// ---------------------------------------------------------------------------------------------
// Tools

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The smaller of two distances, blended where they are within about `k` of each other.
fn blend(a: f32, b: f32, k: f32) -> f32 {
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.min(b) - h * h * k * 0.25
}

/// A rounded rod that changes thickness from one end to the other.
fn rod(p: Vec3, a: Vec3, b: Vec3, ra: f32, rb: f32) -> f32 {
    let t = ((p - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
    p.distance(a.lerp(b, t)) - (ra + (rb - ra) * t)
}

/// Adds a vertex given in metres. The scene shader divides normals by a piece's size when it
/// stretches it, so they are multiplied by it here.
fn place(m: &mut Meshes, p: Vec3, n: Vec3, half: Vec3) -> u32 {
    let n = (n * half).try_normalize().or(p.try_normalize()).unwrap_or(Vec3::Y);
    m.vertex((p / half).clamp(Vec3::NEG_ONE, Vec3::ONE), Vec3::ZERO, n)
}

/// A quad whose corners are already in order, anticlockwise from outside. `Meshes::quad` would work
/// the order out from the normals, which goes wrong on rims tighter than the grid.
fn face(m: &mut Meshes, [a, b, c, d]: [u32; 4]) {
    m.indices.extend([a, b, c, a, c, d]);
}

/// Covers a formula with triangles. `at(u, v)` runs over 0..1 on both axes, and the outside is
/// where going along `v` looks anticlockwise when `u` goes away from you.
fn drape(m: &mut Meshes, half: Vec3, [nu, nv]: [usize; 2], at: impl Fn(f32, f32) -> Vec3) {
    const E: f32 = 1e-3;
    let mut ids = Vec::with_capacity((nu + 1) * (nv + 1));
    for i in 0..=nu {
        for j in 0..=nv {
            let (u, v) = (i as f32 / nu as f32, j as f32 / nv as f32);
            let du = at((u + E).min(1.0), v) - at((u - E).max(0.0), v);
            let dv = at(u, v + E) - at(u, v - E);
            ids.push(place(m, at(u, v), du.cross(dv), half));
        }
    }
    let id = |i: usize, j: usize| ids[i * (nv + 1) + j];
    for i in 0..nu {
        for j in 0..nv {
            face(m, [id(i, j), id(i + 1, j), id(i + 1, j + 1), id(i, j + 1)]);
        }
    }
}

/// Turns a field of distances into a smooth surface where it crosses zero (surface nets). Where
/// the field is still solid at the edge of the box, the surface stays open and ends exactly there,
/// so that repeated pieces can join.
fn grow(m: &mut Meshes, half: Vec3, n: [usize; 3], field: impl Fn(Vec3) -> f32) {
    // One cell more than fits on every side. What lands outside is pulled back to the edge.
    let size = n.map(|n| n + 3);
    let step = half * 2.0 / Vec3::new(n[0] as f32, n[1] as f32, n[2] as f32);
    let point = |i: [usize; 3]| Vec3::new(i[0] as f32 - 1.0, i[1] as f32 - 1.0, i[2] as f32 - 1.0) * step - half;
    let index = |i: [usize; 3]| (i[0] * size[1] + i[1]) * size[2] + i[2];
    let mut values = Vec::with_capacity(size[0] * size[1] * size[2]);
    for x in 0..size[0] {
        for y in 0..size[1] {
            for z in 0..size[2] {
                values.push(field(point([x, y, z])));
            }
        }
    }
    let gradient = |p: Vec3| {
        let d = step.min_element() * 0.2;
        Vec3::from_array(Vec3::AXES.map(|a| field(p + a * d) - field(p - a * d))) / (2.0 * d)
    };

    // One vertex in every cell the surface passes through.
    let mut ids = vec![u32::MAX; values.len()];
    for x in 0..size[0] - 1 {
        for y in 0..size[1] - 1 {
            for z in 0..size[2] - 1 {
                let corner = |k: usize| [x + (k & 1), y + (k >> 1 & 1), z + (k >> 2)];
                let (mut sum, mut count) = (Vec3::ZERO, 0.0);
                for a in 0..8 {
                    for bit in [1, 2, 4] {
                        if a & bit != 0 {
                            continue;
                        }
                        let (i, j) = (corner(a), corner(a | bit));
                        let (va, vb) = (values[index(i)], values[index(j)]);
                        if (va < 0.0) != (vb < 0.0) {
                            sum += point(i).lerp(point(j), va / (va - vb));
                            count += 1.0;
                        }
                    }
                }
                if count == 0.0 {
                    continue;
                }
                let mut p = sum / count;
                let middle = p;
                for _ in 0..2 {
                    let g = gradient(p);
                    p -= g * (field(p) / g.length_squared().max(0.05));
                }
                let p = p.clamp(middle - step * 0.6, middle + step * 0.6);
                ids[index([x, y, z])] = place(m, p, gradient(p), half);
            }
        }
    }
    // One quad around every edge of the grid that the surface crosses.
    for x in 1..size[0] - 1 {
        for y in 1..size[1] - 1 {
            for z in 1..size[2] - 1 {
                let here = values[index([x, y, z])] < 0.0;
                for [s, t] in [[[1, 0, 0], [0, 1, 0]], [[0, 0, 1], [1, 0, 0]], [[0, 1, 0], [0, 0, 1]]] {
                    let along = [1 - s[0] - t[0], 1 - s[1] - t[1], 1 - s[2] - t[2]];
                    let next = [x + along[0], y + along[1], z + along[2]];
                    if here == (values[index(next)] < 0.0) {
                        continue;
                    }
                    let id = |s: [usize; 3], t: [usize; 3]| ids[index([x - s[0] - t[0], y - s[1] - t[1], z - s[2] - t[2]])];
                    let o = [0; 3];
                    let corners = [id(o, o), id(s, o), id(s, t), id(o, t)];
                    face(m, if here { corners } else { [corners[0], corners[3], corners[2], corners[1]] });
                }
            }
        }
    }
}

/// A hole in a wall.
struct Oval {
    at: Vec2,
    radius: Vec2,
}

impl Oval {
    /// Distance to the rim, negative inside. The pattern repeats every `TILE` on both axes.
    fn distance(&self, p: Vec2) -> f32 {
        let d = p - self.at;
        let q = d - (d / TILE).round() * TILE;
        let near = (q / self.radius).length().max(1e-3);
        near * (near - 1.0) / (q / (self.radius * self.radius)).length().max(1e-4)
    }
}

// ---------------------------------------------------------------------------------------------
// Shapes

/// Edge of the square that walls repeat in, and half of it with the overlap the generator gives.
const TILE: f32 = 185.0;
const TILE_HALF: f32 = TILE / 2.0 + 0.2;
/// The box of a ring, relative to where its plane crosses the middle of the street.
const RING_CENTRE: Vec3 = Vec3::new(-34.0, 455.0, 0.0);
const RING_HALF: Vec3 = Vec3::new(62.0, 560.0, 292.0);
/// Distance from one ring to the next.
const RING_STEP: f32 = TILE;

/// Half a ring as (across, up), from under the street to the crown, as in a real ribcage.
const RIB: [Vec2; 11] = [
    Vec2::new(30.0, -22.0),
    Vec2::new(90.0, -50.0),
    Vec2::new(150.0, -64.0),
    Vec2::new(212.0, -46.0),
    Vec2::new(256.0, 14.0),
    Vec2::new(273.0, 140.0),
    Vec2::new(268.0, 320.0),
    Vec2::new(236.0, 540.0),
    Vec2::new(170.0, 750.0),
    Vec2::new(90.0, 905.0),
    Vec2::new(0.0, 985.0),
];

/// A point on the centre line of a rib, for `s` from 0 to 1. `side` is 1 or -1.
fn rib(s: f32, side: f32) -> Vec3 {
    let last = RIB.len() - 1;
    let x = s.clamp(0.0, 1.0) * last as f32;
    let i = (x as usize).min(last - 1);
    let t = x - i as f32;
    let p = |k: usize| RIB[k.saturating_sub(1).min(last)];
    let (a, b, c, d) = (p(i), p(i + 1), p(i + 2), p(i + 3));
    let q = 0.5 * (2.0 * b + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t + (3.0 * b - a - 3.0 * c + d) * t * t * t);
    // Ribs sweep inward as they climb, like the ribs of anything that swims.
    let rise = (q.y.max(0.0) / 985.0).powf(1.6);
    Vec3::new(-64.0 * rise, q.y, q.x * side)
}

/// Which way is out of the nave at a point on a rib.
fn outward(s: f32, side: f32) -> Vec3 {
    let along = rib((s + 0.004).min(1.0), side) - rib((s - 0.004).max(0.0), side);
    (along.cross(Vec3::X) * side).normalize()
}

/// A closed ring of two ribs, joined at the crown.
fn ring(m: &mut Meshes, n: [usize; 2]) {
    let path = |u: f32| if u < 0.5 { rib(u * 2.0, 1.0) } else { rib(2.0 - u * 2.0, -1.0) };
    drape(m, RING_HALF, n, |u, v| {
        let along = (path(u + 0.003) - path(u - 0.003)).normalize();
        let a = (Vec3::X - along * along.x).normalize();
        let b = along.cross(a);
        let s = 1.0 - (2.0 * u - 1.0).abs();
        let swell = smooth(0.25, 0.5, s) * (1.0 - smooth(0.45, 0.85, s));
        let root = 1.0 - smooth(0.0, 0.12, s);
        let crown = smooth(0.88, 1.0, s);
        let radius = 12.0 + 7.0 * swell + 4.0 * root + 9.0 * crown + 0.5 * (s * 70.0).sin();
        let (sin, cos) = (-v * TAU).sin_cos();
        // Deeper than it is wide, with a keel on the side that faces the nave.
        let keel = 1.0 - 0.3 * sin.max(0.0);
        path(u) - RING_CENTRE + a * (radius * 0.82 * keel * cos) + b * (radius * 1.25 * sin)
    });
}

/// Skin between two rings. It hangs from each of them like the web of a hand, and the webs join
/// above a pointed arch, part around an almond of open air, and join again at the crown. `parting`
/// is how much of the span the almond takes.
fn skin(m: &mut Meshes, parting: f32, n: [usize; 2]) {
    let half = RING_HALF + Vec3::X * (RING_STEP / 2.0);
    for (side, far) in [(1.0, false), (1.0, true), (-1.0, false), (-1.0, true)] {
        drape(m, half, n, |u, v| {
            let v = if far == (side > 0.0) { 1.0 - v } else { v };
            let s = 0.47 + 0.53 * u;
            let arch = 1.0 - (PI / 2.0 * line(0.47, 0.69, s)).cos();
            let almond = (PI * line(0.73, 0.96, s)).sin().max(0.0).powf(0.8);
            let width = RING_STEP / 2.0 * (arch * (1.0 - parting * almond)).max(0.08) + 0.6;
            let (sin, cos) = (v * TAU).sin_cos();
            let across = (0.5 - 0.5 * cos) * width;
            let belly = 24.0 * (PI * across / RING_STEP).sin();
            // Thick where it leaves the bone, thin in the middle, with a rounded hem.
            let c = across / width;
            let thick = 1.2 + 9.0 * (1.0 - c).powi(5) + 2.6 * smooth(0.7, 0.97, c);
            let x = if far { across - RING_STEP } else { -across } + RING_STEP / 2.0;
            rib(s, side) - RING_CENTRE + Vec3::X * x + outward(s, side) * (belly + thick * sin)
        });
    }
}

fn line(a: f32, b: f32, x: f32) -> f32 {
    ((x - a) / (b - a)).clamp(0.0, 1.0)
}

/// One bone of a spine, lying along X, with its long process pointing down.
fn vertebra(m: &mut Meshes, n: usize) {
    let half = Vec3::new(25.0, 46.0, 52.0);
    grow(m, half, [n / 2 + 2, n, n], |p| {
        let q = Vec3::new(p.x, p.y, p.z.abs());
        let waist = 15.0 + 5.0 * (p.x / 22.0).powi(2).min(1.0);
        let round = Vec2::new(p.y - 14.0, p.z).length() - waist;
        let body = -blend(-round, -(p.x.abs() - 21.0), 8.0);
        let disc = Vec2::new(p.y - 14.0, p.z).length() - 13.0;
        let wing = rod(q, Vec3::new(2.0, 16.0, 12.0), Vec3::new(-5.0, 27.0, 45.0), 8.5, 5.0);
        let tip = rod(p, Vec3::new(2.0, 2.0, 0.0), Vec3::new(-12.0, -38.0, 0.0), 8.0, 5.0);
        let knob = p.distance(Vec3::new(-12.0, -37.0, 0.0)) - 7.5;
        let facet = rod(q, Vec3::new(-20.0, 0.0, 10.0), Vec3::new(20.0, 2.0, 12.0), 4.5, 4.5);
        let spine = blend(blend(body, tip, 12.0), knob, 6.0);
        blend(blend(blend(spine, wing, 14.0), facet, 6.0), disc, 5.0)
    });
}

/// A wall of bone worn through to the skin behind it. The holes are also listed in `surface.frag`,
/// which shades their rims, and the two largest in the generator, which puts pearls in them.
fn lace(m: &mut Meshes, n: [usize; 3]) {
    let holes = [
        (-46.0, 8.0, 31.0, 58.0),
        (47.0, -14.0, 28.0, 50.0),
        (2.0, 66.0, 15.0, 21.0),
        (1.0, -62.0, 17.0, 25.0),
        (-44.0, -73.0, 24.0, 14.0),
        (45.0, 62.0, 22.0, 17.0),
        (-34.0, 80.0, 14.0, 9.0),
        (47.0, -80.0, 18.0, 9.0),
    ]
    .map(|(x, y, rx, ry)| Oval { at: Vec2::new(x, y), radius: Vec2::new(rx, ry) });
    grow(m, Vec3::new(TILE_HALF, TILE_HALF, 30.0), n, |p| {
        let rim = holes.iter().map(|h| h.distance(p.truncate())).fold(f32::MAX, f32::min);
        let front = p.z - (14.0 + 11.0 * (-(rim - 4.0).powi(2) / 60.0).exp());
        let bone = -blend(-front, rim, 12.0);
        let back = p.z - (-20.0 + 10.0 * smooth(0.0, 26.0, -rim));
        blend(bone, back, 8.0)
    });
}

/// Something that ran down a wall, or across a floor, and set.
fn flow(m: &mut Meshes, n: usize) {
    let wave = |v: f32, times: f32, phase: f32| (v / TILE * TAU * times + phase).sin();
    let strands = [(-70.0, 20.0, 17.0, 0.0), (-28.0, 14.0, 12.0, 2.1), (6.0, 24.0, 22.0, 4.0), (48.0, 16.0, 13.0, 5.2), (80.0, 12.0, 15.0, 1.2)];
    drape(m, Vec3::new(TILE_HALF, TILE_HALF, 24.0), [n, n], |u, v| {
        let (x, y) = ((u * 2.0 - 1.0) * TILE_HALF, (v * 2.0 - 1.0) * TILE_HALF);
        let mut height = -12.0;
        for (at, tall, wide, phase) in strands {
            let d = x - at - 11.0 * wave(y, 1.0, phase);
            let d = d - (d / TILE).round() * TILE;
            let ridge = tall * (1.0 + 0.35 * wave(y, 2.0, phase * 3.0)) * (-(d / wide).powi(2)).exp() - 12.0;
            height = -blend(-height, -ridge, 9.0);
        }
        Vec3::new(x, y, height + 2.0 * wave(y, 3.0, x * 0.05))
    });
}

/// The back of a spine, or a tongue. Lies along X. `across` counts the vertices over its width.
fn tongue(m: &mut Meshes, per_bone: usize, across: usize) {
    const BONES: f32 = 4.0;
    let half = Vec3::new(TILE_HALF, 6.0, 54.0);
    drape(m, half, [per_bone * BONES as usize, across], |u, v| {
        // More vertices near the joints, where the shape changes.
        let bone = u * BONES;
        let t = bone.fract();
        let x = bone - 0.11 * (t * TAU).sin();
        let joint = (x - x.round()).abs() * TILE / BONES;
        let w = 1.0 - 2.0 * v;
        let (flat, roll) = ((w / 0.8).clamp(-1.0, 1.0), ((w.abs() - 0.8) / 0.2).max(0.0) * 2.6);
        let waist = 1.0 - 0.07 * (-(joint / 7.0).powi(2)).exp();
        let z = (flat * 46.0 + w.signum() * 6.5 * roll.sin()) * waist;
        let worn = 0.3 * (-(joint / 2.2).powi(2)).exp() + 0.25 * flat * flat + 0.12 * (-(z / 2.0).powi(2)).exp();
        Vec3::new((x / BONES * 2.0 - 1.0) * TILE_HALF, 6.0 * roll.cos() - worn, z)
    });
}

/// The rim of the gate: a horseshoe of folded lips. The opening it surrounds is round, and the
/// hole in the wall is square, so it is fattest at the corners.
fn lips(m: &mut Meshes, n: [usize; 2]) {
    let turn = |u: f32| ((1.0 - 2.0 * u) / 0.68).clamp(-1.0, 1.0) * PI / 2.0;
    let path = |u: f32| {
        let (sin, cos) = turn(u).sin_cos();
        let leg = ((1.0 - 2.0 * u).abs() - 0.68).max(0.0) / 0.32 * 250.0;
        Vec2::new(sin.signum() * sin.abs().powf(0.8) * 252.0, 200.0 + 320.0 * cos.max(0.0).powf(0.8) - leg)
    };
    drape(m, Vec3::new(112.0, 330.0, 330.0), n, |u, v| {
        let along = path((u + 0.004).min(1.0)) - path((u - 0.004).max(0.0));
        let out = Vec2::new(along.y, -along.x).normalize();
        let (sin, cos) = (-v * TAU).sin_cos();
        let fold = 1.0 + 0.10 * (v * TAU * 6.0).cos() + 0.02 * (u * 60.0).sin();
        let corner = (2.0 * turn(u)).sin().powi(2);
        let p = path(u) + out * (24.0 + 30.0 * fold * cos + 34.0 * corner * (1.0 + cos));
        Vec3::new(98.0 * fold * sin, p.y - 270.0, p.x)
    });
}

/// Upright, slender in the middle, with a knuckle at each end.
fn long_bone(m: &mut Meshes, n: [usize; 2]) {
    drape(m, Vec3::new(24.0, 100.0, 24.0), n, |u, v| {
        // More vertices towards the ends.
        let w = ((u * 2.0 - 1.0) * PI / 2.0).sin();
        let end = smooth(0.45, 0.93, w.abs());
        let close = (1.0 - ((w.abs() - 0.86) / 0.14).max(0.0).powi(2)).max(0.0).sqrt();
        let angle = -v * TAU;
        let radius = (11.5 + 10.0 * end * (1.0 + 0.16 * (angle * 2.0).cos())) * close;
        Vec3::new(radius * angle.sin(), w * 100.0, radius * angle.cos())
    });
}

/// A slack strand along X, flared where it holds on.
fn tendon(m: &mut Meshes, n: [usize; 2]) {
    drape(m, Vec3::new(80.0, 40.0, 5.0), n, |u, v| {
        let w = u * 2.0 - 1.0;
        let radius = 1.5 + 2.0 * w.abs().powi(9);
        let (sin, cos) = (-v * TAU).sin_cos();
        let along = Vec2::new(80.0, 146.0 * w).normalize();
        let across = along.perp() * radius * cos;
        Vec3::new(w * 80.0 + across.x, -38.0 + 73.0 * w * w + across.y, radius * sin)
    });
}

fn pearl(m: &mut Meshes, n: [usize; 2]) {
    drape(m, Vec3::ONE, n, |u, v| {
        let (up, out) = (-(u * PI).cos(), (u * PI).sin());
        let (sin, cos) = (-v * TAU).sin_cos();
        Vec3::new(out * sin, up, out * cos) * (0.97 + 0.03 * (up * 5.0 + sin * 2.0).sin())
    });
}

/// The outside of the city, grown in fluted layers like a scallop. One piece covers many cells. Its
/// upper and lower edges hang in the same curve as the layers, so blocks still fit together.
fn shell(m: &mut Meshes, across: usize, per_layer: usize) {
    const LAYERS: usize = 4;
    const HANG: f32 = 170.0;
    let half = Vec3::new(465.0, 372.0 + HANG / 2.0, 90.0);
    drape(m, half, [across, per_layer * LAYERS], |u, v| {
        // Layers meet at a sharp step, so most of the vertices go next to it.
        let (layer, t) = ((v * LAYERS as f32).floor(), (v * LAYERS as f32).fract().powf(1.6));
        let x = (u * 2.0 - 1.0) * half.x;
        let y = ((layer + t) / LAYERS as f32 * 2.0 - 1.0) * 372.0 + HANG * ((x / half.x).powi(2) - 0.5);
        // Each layer overhangs the one below.
        let lip = (1.0 - t).powf(1.2) * smooth(0.0, 0.10, t);
        let flute = (x / half.x * PI * 9.0).cos();
        Vec3::new(x, y, -60.0 + 105.0 * lip + 12.0 * flute * (0.35 + lip))
    });
}
