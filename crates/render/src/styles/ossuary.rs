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
        shafts: None,
        glass: None,
        // Nearly along the nave, or the side walls would keep all of it out.
        hand: None,
        gilded: false,
        sun: Some(Vec3::new(-0.74, 0.67, 0.045)),
        shapes,
    }
}

/// Slots, sizes and materials must match `crates/world/src/styles/ossuary.rs`.
fn shapes(m: &mut Meshes, set: &mut ShapeSet) {
    let slot = |i: u8| Shape(Shape::OWN + i);
    // The shared column is straight. This style has no use for anything straight.
    set.define(m, Shape::COLUMN, |m| cord(m, [12, 10]));
    set.define_far(m, Shape::COLUMN, |m| cord(m, [6, 5]));
    set.define(m, slot(0), |m| ring(m, [110, 16]));
    set.define_far(m, slot(0), |m| ring(m, [64, 9]));
    for (i, parting) in [(1, 0.35), (2, 0.8)] {
        set.define(m, slot(i), |m| skin(m, parting, [44, 16]));
        set.define_far(m, slot(i), |m| skin(m, parting, [24, 10]));
    }
    set.define(m, slot(3), |m| vertebra(m, 22));
    set.define_far(m, slot(3), |m| vertebra(m, 12));
    set.define(m, slot(4), |m| socket(m, [12, 36]));
    set.define_far(m, slot(4), |m| socket(m, [7, 14]));
    set.define(m, slot(5), |m| flow(m, [24, 10]));
    set.define_far(m, slot(5), |m| flow(m, [8, 3]));
    set.define(m, slot(6), |m| tongue(m, 9, 32));
    set.define_far(m, slot(6), |m| tongue(m, 2, 20));
    set.define(m, slot(7), |m| mouth(m, [48, 264]));
    set.define_far(m, slot(7), |m| mouth(m, [26, 132]));
    set.define(m, slot(8), |m| long_bone(m, [20, 14]));
    set.define_far(m, slot(8), |m| long_bone(m, [10, 7]));
    set.define(m, slot(9), |m| tendon(m, [18, 7]));
    set.define_far(m, slot(9), |m| tendon(m, [8, 4]));
    set.define(m, slot(10), |m| pearl(m, [11, 16]));
    set.define_far(m, slot(10), |m| pearl(m, [5, 7]));
    set.define(m, slot(11), |m| pleats(m, [10, 12]));
    set.define_far(m, slot(11), |m| pleats(m, [6, 8]));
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

/// A smooth curve through evenly spaced points, for `x` from 0 to 1.
fn through<const N: usize>(points: &[Vec2; N], x: f32) -> Vec2 {
    let last = N - 1;
    let x = x.clamp(0.0, 1.0) * last as f32;
    let i = (x as usize).min(last - 1);
    let t = x - i as f32;
    let p = |k: usize| points[k.saturating_sub(1).min(last)];
    let (a, b, c, d) = (p(i), p(i + 1), p(i + 2), p(i + 3));
    0.5 * (2.0 * b + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t + (3.0 * b - a - 3.0 * c + d) * t * t * t)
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
    let q = through(&RIB, s);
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
            // It hangs in folds that run down to the hem.
            let fold = (u * 34.0 + 2.0 * (u * 9.0).sin() + if far { 1.5 } else { 0.0 }).sin();
            let belly = (26.0 + 5.0 * fold * (1.0 - u)) * (PI * across / RING_STEP).sin();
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

/// A cup with a fat rounded rim and a skin stretched across it. It faces along Z, narrows towards
/// the top, and flares where it meets the wall, so that the two look like one growth.
fn socket(m: &mut Meshes, n: [usize; 2]) {
    // From the foot of the flare, over the rim, to the middle of the skin: (radius, height).
    const PROFILE: [Vec2; 12] = [
        Vec2::new(1.00, -1.00),
        Vec2::new(0.92, -0.88),
        Vec2::new(0.85, -0.55),
        Vec2::new(0.79, 0.05),
        Vec2::new(0.73, 0.66),
        Vec2::new(0.66, 0.94),
        Vec2::new(0.59, 0.84),
        Vec2::new(0.54, 0.40),
        Vec2::new(0.50, 0.04),
        Vec2::new(0.40, 0.06),
        Vec2::new(0.20, 0.20),
        Vec2::new(0.001, 0.25),
    ];
    let half = Vec3::new(60.0, 84.0, 24.0);
    drape(m, half, n, |u, v| {
        let angle = -v * TAU;
        let (sin, cos) = angle.sin_cos();
        let p = through(&PROFILE, u);
        // The flare is puckered, the rim is thicker on one side, and the skin is nearly round.
        let flare = smooth(0.50, 1.0, p.x);
        let pucker = 1.0 + flare * (0.05 * (angle * 3.0 + 1.0).sin() + 0.035 * (angle * 9.0).sin()) - 0.085 * flare;
        let lean = if p.y > 0.0 { 1.0 - 0.22 * (0.5 + 0.5 * (angle * 2.0 + 0.6).sin()) } else { 1.0 };
        let (x, y) = (p.x * pucker * cos * (1.0 - SOCKET_TAPER * sin), p.x * pucker * sin);
        Vec3::new(x * 0.82, y, p.y * lean) * half
    });
}

/// How much narrower a socket is at the top. `surface.frag` uses it to find the skin.
const SOCKET_TAPER: f32 = 0.20;

/// A wall of bundled columns that swell and run into each other, like something that ran down and
/// set. The grooves between them line up with the grid, so a few vertices are enough.
fn flow(m: &mut Meshes, n: [usize; 2]) {
    // Where each groove is, and how far the bundle after it stands out.
    const GROOVES: [f32; 5] = [-1.0, -0.42, 0.06, 0.56, 1.0];
    const TALL: [f32; 4] = [12.0, 8.0, 13.0, 9.5];
    let wave = |v: f32, times: f32, phase: f32| (v * PI * times + phase).sin();
    drape(m, Vec3::new(TILE_HALF, TILE_HALF, 24.0), n, |u, v| {
        let y = v * 2.0 - 1.0;
        let strand = (u * 4.0).min(3.999);
        let i = strand as usize;
        let t = strand - i as f32;
        let x = GROOVES[i] + (GROOVES[i + 1] - GROOVES[i]) * t;
        let drift = (1.0 - x * x) * (0.10 * wave(y, 1.0, 0.6) + 0.04 * wave(y, 2.0, 2.0));
        let tall = TALL[i] * (1.0 + 0.18 * wave(y, 1.0, i as f32 * 2.1));
        let round = (4.0 * t * (1.0 - t)).max(0.0).powf(0.7);
        // Never behind the plane of the wall, or there would be gaps where two walls meet.
        Vec3::new((x + drift) * TILE_HALF, y * TILE_HALF, -8.5 + tall * round)
    });
}

/// A thick strand along Y that covers the edge where two surfaces meet.
fn cord(m: &mut Meshes, n: [usize; 2]) {
    drape(m, Vec3::new(20.0, TILE_HALF, 20.0), n, |u, v| {
        let (sin, cos) = (-v * TAU).sin_cos();
        let swell = 1.0 + 0.14 * (u * TAU).cos() + 0.06 * (u * TAU * 3.0).sin();
        let (across, out) = (16.0 * swell * sin, 16.0 * swell * cos);
        Vec3::new(across + 1.0 * (u * TAU).sin(), (u * 2.0 - 1.0) * TILE_HALF, out)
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

/// The mouth of the city: one sheet of pearl that starts on the inner face of the wall, narrows to
/// the gate, and opens on the outside like the lip of a great conch.
fn mouth(m: &mut Meshes, n: [usize; 2]) {
    // How far from the opening, and how far out of the wall, on the way from inside to outside.
    const PROFILE: [Vec2; 15] = [
        Vec2::new(150.0, -160.0),
        Vec2::new(140.0, -192.0),
        Vec2::new(92.0, -218.0),
        Vec2::new(40.0, -210.0),
        Vec2::new(8.0, -165.0),
        Vec2::new(0.0, -105.0),
        Vec2::new(10.0, -40.0),
        Vec2::new(38.0, 22.0),
        Vec2::new(86.0, 72.0),
        Vec2::new(150.0, 108.0),
        Vec2::new(228.0, 128.0),
        Vec2::new(312.0, 128.0),
        Vec2::new(392.0, 104.0),
        Vec2::new(452.0, 50.0),
        Vec2::new(480.0, -40.0),
    ];
    const LOBES: f32 = 24.0;
    drape(m, Vec3::new(190.0, 840.0, 840.0), n, |u, v| {
        let angle = -v * TAU;
        let (sin, cos) = angle.sin_cos();
        // The opening is round at the top and level at the bottom.
        let (up, power) = if sin > 0.0 { (255.0, 2.5) } else { (252.0, 7.0) };
        let (a, b) = (cos.abs() / 232.0, sin.abs() / up);
        let r = (a.powf(power) + b.powf(power)).powf(-1.0 / power);
        let away = Vec2::new(
            (a * r).powf(power - 1.0) / 232.0 * cos.signum(),
            (b * r).powf(power - 1.0) / up * sin.signum(),
        );
        let p = through(&PROFILE, u);
        let open = smooth(0.42, 1.0, u);
        // Folds that deepen towards the outer lip, of uneven length.
        let fold = (angle * LOBES + 0.9 * (angle * 5.0).sin()).cos();
        let reach = p.x * (1.0 + open * (0.05 * fold + 0.10 * (angle * 3.0 + 0.7).sin() + 0.06 * (angle * 7.0).sin()));
        let flat = Vec2::new(cos, sin) * r + away.normalize().lerp(Vec2::new(cos, sin), 0.5 * open) * reach;
        Vec3::new(p.y + 40.0 + 17.0 * open * fold * (1.0 - smooth(0.9, 1.0, u)), flat.y, flat.x)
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

/// The outside of the city: long grooved folds, like the throat of a whale. One piece covers many
/// cells. The grid follows the grooves, and all edges match the next piece.
fn pleats(m: &mut Meshes, [per_fold, up]: [usize; 2]) {
    // Where each groove is, over the width of a block. Folds of uneven width look less like cloth.
    const GROOVES: [f32; 7] = [-1.0, -0.74, -0.36, -0.10, 0.34, 0.62, 1.0];
    const FOLDS: usize = GROOVES.len() - 1;
    let half = Vec3::new(464.0 + 26.0, 370.2, 45.0);
    drape(m, half, [per_fold * FOLDS, up], |u, v| {
        let y = v * 2.0 - 1.0;
        let fold = u * FOLDS as f32;
        let i = (fold as usize).min(FOLDS - 1);
        let t = fold - i as f32;
        let width = GROOVES[i + 1] - GROOVES[i];
        let drift = 20.0 * (y * PI + 0.5).sin();
        let round = (4.0 * t * (1.0 - t)).max(0.0).powf(0.6);
        let swell = 1.0 + 0.10 * (y * PI + i as f32 * 1.7).sin();
        Vec3::new((GROOVES[i] + width * t) * 462.7 + drift, y * 370.2, -38.0 + 150.0 * width * round * swell)
    });
}
