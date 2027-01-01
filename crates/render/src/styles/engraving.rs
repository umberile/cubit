//! Ink on warm paper, after the wood engravings of Gustave Doré and the prisons of Piranesi.
//!
//! The shaders turn light into the width of lines; the shapes here are what the lines describe:
//! winged figures, singly and in ranks, and the masonry and machinery they stand on.

use super::{spirv, Look};
use crate::meshes::{Meshes, ShapeSet};
use cubit_world::Shape;
use glam::{Vec2, Vec3};
use std::f32::consts::{PI, TAU};

// Must match the slots in `crates/world/src/styles/engraving.rs`.
const COLOSSUS: Shape = Shape(4);
const WING: Shape = Shape(5);
const ANGEL: Shape = Shape(6);
const CHOIR: Shape = Shape(7);
const ROSE: Shape = Shape(8);
const POINTED: Shape = Shape(9);
const ROUND: Shape = Shape(10);
const STAIR: Shape = Shape(11);
const WEDGE: Shape = Shape(12);
const CHAIN: Shape = Shape(13);
const WHEEL: Shape = Shape(14);
const CAGE: Shape = Shape(15);

pub fn look() -> Look {
    Look {
        surface: spirv!("engraving_surface.frag"),
        air: spirv!("engraving_air.frag"),
        glass: None,
        // High and far down the nave, a little to the south: light rakes along the northern wall.
        sun: Some(Vec3::new(-0.46, 0.82, 0.17)),
        shapes,
    }
}

fn shapes(m: &mut Meshes, set: &mut ShapeSet) {
    set.define(m, COLOSSUS, |m| colossus(m, 72, 30));
    set.define_far(m, COLOSSUS, |m| colossus(m, 20, 12));
    set.define(m, WING, |m| wing(m, 8));
    set.define_far(m, WING, |m| wing(m, 3));
    set.define(m, ANGEL, |m| figure(m, Vec3::ZERO, Vec3::ONE, 24, 9));
    set.define_far(m, ANGEL, |m| distant_figure(m, Vec3::ZERO, Vec3::ONE));
    set.define(m, CHOIR, |m| choir(m, |m, at, size| figure(m, at, size, 8, 5)));
    set.define_far(m, CHOIR, |m| choir(m, distant_figure));
    set.define(m, ROSE, |m| rose(m, 44, 7));
    set.define_far(m, ROSE, |m| rose(m, 44, 0));
    set.define(m, POINTED, |m| opening(m, 10, pointed));
    set.define_far(m, POINTED, |m| opening(m, 3, pointed));
    set.define(m, ROUND, |m| opening(m, 10, round));
    set.define_far(m, ROUND, |m| opening(m, 3, round));
    set.define(m, STAIR, |m| stair(m, 16));
    set.define_far(m, STAIR, |m| stair(m, 1));
    set.define(m, WEDGE, |m| stair(m, 1));
    set.define(m, CHAIN, |m| chain(m, 7));
    set.define_far(m, CHAIN, |m| tube(m, 4, &[(0.5, -1.0), (0.5, 1.0)], |p| p));
    set.define(m, WHEEL, |m| wheel(m, 24, 5));
    set.define_far(m, WHEEL, |m| wheel(m, 10, 3));
    set.define(m, CAGE, |m| cage(m, 12));
    set.define_far(m, CAGE, |m| cage(m, 5));
}

/// A smooth sheet of `nu` by `nv` quads. `outward` says which way each point faces, roughly.
fn sheet(m: &mut Meshes, nu: usize, nv: usize, at: impl Fn(f32, f32) -> Vec3, outward: impl Fn(Vec3) -> Vec3) {
    let normal = |u: f32, v: f32| {
        const E: f32 = 1e-3;
        let du = at(u + E, v) - at(u - E, v);
        let dv = at(u, v + E) - at(u, v - E);
        let out = outward(at(u, v));
        let n = du.cross(dv).try_normalize().unwrap_or(out.normalize_or(Vec3::Y));
        if n.dot(out) < 0.0 {
            -n
        } else {
            n
        }
    };
    let ids: Vec<Vec<u32>> = (0..=nv)
        .map(|j| {
            (0..=nu)
                .map(|i| {
                    let (u, v) = (i as f32 / nu as f32, j as f32 / nv as f32);
                    m.vertex(at(u, v).clamp(Vec3::NEG_ONE, Vec3::ONE), Vec3::ZERO, normal(u, v))
                })
                .collect()
        })
        .collect();
    for j in 0..nv {
        for i in 0..nu {
            m.quad(ids[j][i], ids[j][i + 1], ids[j + 1][i + 1], ids[j + 1][i]);
        }
    }
}

/// A turned body around Y: `profile` lists radius and height from the foot up.
fn tube(m: &mut Meshes, sides: usize, profile: &[(f32, f32)], shape: impl Fn(Vec3) -> Vec3) {
    let rings = profile.len() - 1;
    let at = |u: f32, v: f32| {
        let x = (v * rings as f32).clamp(0.0, rings as f32);
        let i = (x as usize).min(rings - 1);
        let t = x - i as f32;
        let (r0, y0) = profile[i];
        let (r1, y1) = profile[i + 1];
        let (r, y) = (r0 + (r1 - r0) * t, y0 + (y1 - y0) * t);
        let a = u * TAU;
        shape(Vec3::new(a.cos() * r, y, a.sin() * r))
    };
    let middle = |p: Vec3| {
        let c = shape(Vec3::new(0.0, p.y, 0.0));
        let d = p - c;
        Vec3::new(d.x, 0.05 * d.y, d.z)
    };
    sheet(m, sides, rings, at, middle);
}

/// A thin plate with a front and a back, `thick` apart, both following `at`.
fn plate(m: &mut Meshes, nu: usize, nv: usize, thick: f32, at: impl Fn(f32, f32) -> Vec3) {
    for side in [-1.0, 1.0] {
        sheet(m, nu, nv, |u, v| at(u, v) + Vec3::Z * side * thick, |_| Vec3::Z * side);
    }
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

// ---------------------------------------------------------------------------------------------
// Figures. They face +Z, have no faces, and stand with their wings folded up behind them.

fn figure(m: &mut Meshes, at: Vec3, size: Vec3, sides: usize, cuts: usize) {
    let place = |p: Vec3| at + p * size;
    let robe = [(0.50, -1.0), (0.40, -0.7), (0.30, -0.25), (0.25, 0.05), (0.33, 0.28), (0.24, 0.42), (0.09, 0.48)];
    tube(m, sides, &robe, |p| {
        let fold = 1.0 + 0.13 * (p.z.atan2(p.x) * 5.0).cos() * smooth(0.3, -0.6, p.y);
        place(Vec3::new(p.x * fold, p.y, p.z * fold * 0.8))
    });
    let head = [(0.07, 0.44), (0.12, 0.51), (0.125, 0.59), (0.09, 0.66), (0.0, 0.69)];
    tube(m, sides.min(8), &head, |p| place(Vec3::new(p.x, p.y, p.z + 0.05)));
    // Hands together.
    tube(m, 4, &[(0.10, -0.05), (0.13, 0.12), (0.03, 0.34)], |p| place(Vec3::new(p.x, p.y, p.z + 0.27)));
    for s in [-1.0, 1.0] {
        // Folded wings: over the shoulder, then down to a point behind the knee.
        plate(m, 1 + cuts / 8, cuts, 0.012, |u, v| {
            let inner = bezier([(0.20, 0.94), (0.00, 0.50), (0.12, 0.00), (0.50, -0.86)], v);
            let outer = bezier([(0.24, 1.00), (0.98, 1.06), (1.04, 0.00), (0.54, -0.92)], v);
            let p = inner.lerp(outer, u);
            place(Vec3::new(s * p.x, p.y.min(0.99), -0.42 - 0.22 * (u * PI).sin() * (1.0 - v) - 0.15 * u))
        });
    }
}

fn bezier(p: [(f32, f32); 4], t: f32) -> Vec2 {
    let [a, b, c, d] = p.map(Vec2::from);
    let (ab, bc, cd) = (a.lerp(b, t), b.lerp(c, t), c.lerp(d, t));
    ab.lerp(bc, t).lerp(bc.lerp(cd, t), t)
}

/// The same outline in a dozen triangles. Only good from the front.
fn distant_figure(m: &mut Meshes, at: Vec3, size: Vec3) {
    let place = |x: f32, y: f32, z: f32| at + Vec3::new(x, y, z) * size;
    for s in [-1.0, 1.0] {
        let out = Vec3::new(s * 0.6, 0.0, 1.0);
        m.flat(
            &[place(0.0, -1.0, 0.4), place(s * 0.5, -1.0, 0.0), place(s * 0.28, 0.35, 0.0), place(0.0, 0.4, 0.3)],
            out,
        );
        m.flat(&[place(0.0, 0.4, 0.3), place(s * 0.13, 0.5, 0.0), place(0.0, 0.7, 0.1)], out);
        let wing = [(0.18, 0.3), (0.52, -0.9), (0.84, 0.0), (0.66, 0.8), (0.24, 1.0)];
        m.flat(&wing.map(|(x, y)| place(s * x, y, -0.45)), Vec3::Z);
    }
}

/// A rank of figures shoulder to shoulder, seen from the front.
fn choir(m: &mut Meshes, one: impl Fn(&mut Meshes, Vec3, Vec3)) {
    const N: usize = 6;
    for i in 0..N {
        let x = (i as f32 + 0.5) / N as f32 * 2.0 - 1.0;
        // No two stand quite the same.
        let tall = 1.0 - 0.05 * ((i * 5) % 3) as f32;
        one(m, Vec3::new(x, tall - 1.0, 0.0), Vec3::new(1.0 / N as f32, tall, 1.0));
    }
}

/// Half of a great wheel of figures: three ranks on a stepped ring, all leaning towards its
/// middle. Spans the same half circle as the shared arch.
fn rose(m: &mut Meshes, count: usize, sides: usize) {
    let near = sides > 0;
    let polar = |a: f32, r: f32, z: f32| Vec3::new(a.cos() * r, a.sin() * r * 2.0 - 1.0, z);
    // (inner, outer, half depth) of each step. The figures stand out a little further.
    const STEPS: [(f32, f32, f32); 3] = [(0.94, 1.0, 0.86), (0.87, 0.94, 0.62), (0.80, 0.87, 0.38)];
    let arcs = if near { 44 } else { 22 };
    for (inner, outer, deep) in STEPS {
        for side in [-1.0, 1.0] {
            sheet(m, arcs, 1, |u, v| polar(u * PI, inner + (outer - inner) * v, side * deep), |_| Vec3::Z * side);
        }
        sheet(m, arcs, 1, |u, v| polar(u * PI, inner, deep * (2.0 * v - 1.0)), |p| Vec3::new(-p.x, -p.y - 1.0, 0.0));
    }
    sheet(m, arcs, 1, |u, v| polar(u * PI, 1.0, STEPS[0].2 * (2.0 * v - 1.0)), |p| Vec3::new(p.x, p.y + 1.0, 0.0));
    for (rank, (inner, outer, deep)) in STEPS.into_iter().enumerate() {
        let (lo, hi) = (inner - 0.055, outer - 0.01);
        for i in 0..count {
            let a = (i as f32 + 0.5 + 0.5 * (rank % 2) as f32) / (count as f32 + 0.5) * PI;
            for side in [-1.0, 1.0] {
                let wide = 0.40 * PI * inner / count as f32;
                // Head towards the middle of the wheel, body against the ring.
                let at = |x: f32, y: f32, z: f32| {
                    let r = hi + (lo - hi) * (y * 0.5 + 0.5);
                    let base = polar(a, r, side * (deep - 0.02 + 0.16 * z));
                    base + Vec3::new(-a.sin() * x * wide, a.cos() * x * wide * 2.0, 0.0)
                };
                if near {
                    tube(m, 5, &[(0.9, -1.0), (0.5, 0.1), (0.55, 0.45), (0.1, 0.62)], |p| {
                        at(p.x, p.y, 0.5 + p.z * 0.5)
                    });
                    tube(m, 5, &[(0.26, 0.55), (0.26, 0.85), (0.05, 1.0)], |p| at(p.x, p.y, 0.5 + p.z));
                }
                let n = Vec3::Z * side;
                m.flat(
                    &[
                        at(-1.0, -1.0, 0.6),
                        at(1.0, -1.0, 0.6),
                        at(0.9, 0.5, 0.3),
                        at(0.0, 1.0, 0.5),
                        at(-0.9, 0.5, 0.3),
                    ],
                    n,
                );
            }
        }
    }
}

/// A veiled giant in a long robe and a longer cloak, hands folded on a measuring rod. Wings are
/// separate pieces.
fn colossus(m: &mut Meshes, sides: usize, rings: usize) {
    let out = |p: Vec3| Vec3::new(p.x, 0.0, p.z);
    // The robe, in narrow creases between broad rolls of cloth that gather at the waist.
    sheet(
        m,
        sides,
        rings,
        |u, v| {
            let y = -1.0 + v * 1.76;
            let a = u * TAU;
            let low = smooth(0.25, -0.9, y);
            let fold =
                (a * 5.5 + 0.7 * (y * 2.6).sin()).sin().abs().powf(0.6) * (0.55 + 0.45 * (a * 3.0 + 0.5).sin().abs());
            let body = 0.58 + 0.22 * smooth(-0.1, -1.0, y) + 0.08 * smooth(0.0, 0.4, y) - 0.46 * smooth(0.52, 0.76, y);
            let r = body * (1.0 + 0.30 * (fold - 0.45) * (0.15 + low));
            Vec3::new(a.cos() * r, y, a.sin() * r * 0.85 + 0.06)
        },
        out,
    );
    // The cloak hangs from the shoulders to the ground and stands open in front.
    sheet(
        m,
        sides,
        rings / 2,
        |u, v| {
            let y = 0.74 - 1.74 * v;
            let open = 0.30 + 0.42 * v;
            let a = PI * 0.5 + open + u * (TAU - 2.0 * open);
            let shoulder = 0.24 + 0.58 * smooth(0.74, 0.50, y).sqrt();
            let r = (shoulder - 0.06 * smooth(0.40, 0.0, y) + 0.17 * smooth(0.0, -1.0, y))
                * (1.0 + 0.085 * (a * 10.0).sin() * v.sqrt());
            Vec3::new(a.cos() * r, y, a.sin() * r * 0.78)
        },
        out,
    );
    // The head is bowed a little. The shader leaves the face in shadow.
    let head = [(0.16, 0.62), (0.22, 0.69), (0.32, 0.75), (0.36, 0.83), (0.32, 0.90), (0.20, 0.95), (0.0, 0.97)];
    tube(m, (sides / 3).max(8), &head, |p| Vec3::new(p.x, p.y, p.z * 1.1 + 0.10 - 0.08 * smooth(0.95, 0.7, p.y)));
    // The veil falls from it onto the shoulders.
    sheet(
        m,
        (sides / 3).max(8),
        6,
        |u, v| {
            let a = PI * (0.88 + 1.24 * u);
            let r = 0.385 + 0.36 * v.powi(3);
            Vec3::new(a.cos() * r, 0.90 - 0.34 * v, a.sin() * r * 0.85 + 0.05)
        },
        out,
    );
    // Folded arms: wide sleeves that run into each other behind the rod, and hang at the elbows.
    sheet(
        m,
        (sides / 4).max(6),
        (sides / 4).max(6),
        |u, v| {
            let (x, a) = (v * 2.0 - 1.0, u * TAU);
            let elbow = smooth(0.35, 0.95, x.abs());
            let high = 0.055 + 0.045 * elbow;
            let y = 0.30 - 0.10 * elbow + 0.02 * (x * PI).cos() + a.sin() * high;
            let z = 0.14 + 0.40 * (1.0 - 0.9 * x * x).sqrt() + a.cos() * 0.13;
            Vec3::new(x * 0.72, y, z)
        },
        |p| Vec3::new(0.0, p.y - 0.28 + 0.10 * smooth(0.25, 0.68, p.x.abs()), (p.z - 0.45) * 0.3),
    );
    tube(m, 8, &[(0.035, -0.98), (0.035, 0.42), (0.0, 0.44)], |p| Vec3::new(p.x, p.y, p.z + 0.76));
}

/// One raised wing in the XY plane. The shoulder is at the lower left; the tip is at the upper
/// right. Built from real feathers, so that its edge is ragged against the light.
fn wing(m: &mut Meshes, cuts: usize) {
    // Metres, in the proportions it is used at, scaled to the box at the end.
    const SIZE: Vec2 = Vec2::new(150.0, 480.0);
    let scale = |p: Vec2, z: f32| (Vec3::new(p.x / SIZE.x, p.y / SIZE.y, 0.5) * 2.0 - 1.0).with_z(z);
    // The bone of the wing: up from the shoulder, over, and out.
    let bone = |t: f32| bezier([(4.0, 70.0), (-6.0, 300.0), (26.0, 410.0), (92.0, 436.0)], t).max(Vec2::ZERO);
    // (feathers, shortening, depth) of each layer, back to front.
    for (layer, (count, length, width)) in [(22, 1.0, 13.0), (19, 0.62, 13.0), (16, 0.34, 14.0)].into_iter().enumerate()
    {
        for i in 0..count {
            let t = i as f32 / (count - 1) as f32;
            let root = bone(t);
            // Near the body they hang; towards the tip they swing out and up.
            let turn = -1.45 + 2.15 * t * t;
            let way = Vec2::new(turn.cos(), turn.sin());
            let reach = (80.0 + 190.0 * (t * PI * 0.9).sin().max(0.0) * (1.0 - 0.45 * t)).min(260.0) * length;
            let side = way.perp();
            let z = -0.75 + layer as f32 * 0.55 + 0.35 * (i % 2) as f32;
            plate(m, 1, cuts, 0.05, |u, v| {
                let taper = (1.0 - v.powi(4)).max(0.02) * (0.7 + 0.5 * v).min(1.0);
                let bend = Vec2::new(0.0, 26.0 * v * v * t);
                let p = root + way * (v * reach) + bend + side * ((u - 0.5) * 2.0 * width * taper);
                let p = p.clamp(Vec2::ZERO, SIZE);
                scale(p, (z + 0.12 * (u - 0.5)).clamp(-0.95, 0.95))
            });
        }
    }
    // The arm itself.
    sheet(
        m,
        6,
        16,
        |u, v| {
            let (p, d) = (bone(v), (bone(v + 0.01) - bone(v - 0.01)).normalize_or(Vec2::Y));
            let r = 15.0 * (1.0 - 0.6 * v);
            let a = u * TAU;
            scale((p + d.perp() * (a.cos() * r)).clamp(Vec2::ZERO, SIZE), a.sin() * (0.95 - 0.3 * v))
        },
        |_| Vec3::Z,
    );
}

// ---------------------------------------------------------------------------------------------
// Masonry.

fn pointed(t: f32) -> Vec2 {
    // Two arcs that meet in a point. `t` runs from the left foot to the right one.
    let s = (t * 2.0 - 1.0).abs();
    let y = (1.0 - s * s).max(0.0).sqrt() * 0.82 + (1.0 - s) * 0.18;
    Vec2::new((t * 2.0 - 1.0).signum() * s * 0.72, -0.05 + 0.95 * y)
}

fn round(t: f32) -> Vec2 {
    let a = PI * (1.0 - t);
    Vec2::new(a.cos() * 0.74, 0.10 + 0.74 * a.sin())
}

/// A wall one bay wide with an arch cut through it, down to the floor.
fn opening(m: &mut Meshes, cuts: usize, curve: fn(f32) -> Vec2) {
    let n = cuts * 2;
    let edge: Vec<Vec2> = (0..=n).map(|i| curve(i as f32 / n as f32)).collect();
    let (left, right) = (edge[0], edge[n]);
    for z in [-1.0, 1.0] {
        let at = |x: f32, y: f32| Vec3::new(x, y, z);
        m.flat(&[at(-1.0, -1.0), at(left.x, -1.0), at(left.x, left.y), at(-1.0, left.y)], Vec3::Z * z);
        m.flat(&[at(1.0, -1.0), at(right.x, -1.0), at(right.x, right.y), at(1.0, right.y)], Vec3::Z * z);
        m.flat(&[at(-1.0, left.y), at(left.x, left.y), at(-1.0, 1.0)], Vec3::Z * z);
        m.flat(&[at(1.0, right.y), at(right.x, right.y), at(1.0, 1.0)], Vec3::Z * z);
        for (i, e) in edge.windows(2).enumerate() {
            let top = |i: usize| i as f32 / n as f32 * 2.0 - 1.0;
            m.flat(&[at(e[0].x, e[0].y), at(e[1].x, e[1].y), at(top(i + 1), 1.0), at(top(i), 1.0)], Vec3::Z * z);
        }
        let (x, inner) = (z, if z < 0.0 { left } else { right });
        m.flat(
            &[
                Vec3::new(inner.x, -1.0, -1.0),
                Vec3::new(inner.x, -1.0, 1.0),
                Vec3::new(inner.x, inner.y, 1.0),
                Vec3::new(inner.x, inner.y, -1.0),
            ],
            Vec3::X * -x,
        );
        m.flat(
            &[Vec3::new(x, -1.0, -1.0), Vec3::new(x, -1.0, 1.0), Vec3::new(x, 1.0, 1.0), Vec3::new(x, 1.0, -1.0)],
            Vec3::X * x,
        );
    }
    for e in edge.windows(2) {
        let (a, b) = (e[0], e[1]);
        let inward = Vec3::new(-(a.x + b.x), -0.2 - (a.y + b.y).max(0.0), 0.0);
        m.flat(
            &[Vec3::new(a.x, a.y, -1.0), Vec3::new(a.x, a.y, 1.0), Vec3::new(b.x, b.y, 1.0), Vec3::new(b.x, b.y, -1.0)],
            inward,
        );
    }
    m.flat(
        &[Vec3::new(-1.0, 1.0, -1.0), Vec3::new(-1.0, 1.0, 1.0), Vec3::new(1.0, 1.0, 1.0), Vec3::new(1.0, 1.0, -1.0)],
        Vec3::Y,
    );
}

/// Steps rising towards +X over a solid underside. With a single step, a ramp.
fn stair(m: &mut Meshes, steps: usize) {
    let mut line = vec![Vec2::new(-1.0, -1.0)];
    if steps > 1 {
        for i in 0..steps {
            let (x0, x1) = (i as f32 / steps as f32 * 2.0 - 1.0, (i + 1) as f32 / steps as f32 * 2.0 - 1.0);
            line.extend([Vec2::new(x0, x1), Vec2::new(x1, x1)]);
        }
    } else {
        line.push(Vec2::ONE);
    }
    for p in line.windows(2) {
        let d = p[1] - p[0];
        let out = Vec3::new(-d.y, d.x, 0.0);
        m.flat(&[p[0].extend(-1.0), p[0].extend(1.0), p[1].extend(1.0), p[1].extend(-1.0)], out);
        for z in [-1.0, 1.0] {
            let foot = |x: f32| Vec3::new(x, -1.0, z);
            if d.x > 0.0 {
                m.flat(&[foot(p[0].x), foot(p[1].x), p[1].extend(z), p[0].extend(z)], Vec3::Z * z);
            }
        }
    }
    m.flat(
        &[Vec3::new(1.0, -1.0, -1.0), Vec3::new(1.0, -1.0, 1.0), Vec3::new(1.0, 1.0, 1.0), Vec3::new(1.0, 1.0, -1.0)],
        Vec3::X,
    );
    m.flat(
        &[
            Vec3::new(-1.0, -1.0, -1.0),
            Vec3::new(-1.0, -1.0, 1.0),
            Vec3::new(1.0, -1.0, 1.0),
            Vec3::new(1.0, -1.0, -1.0),
        ],
        Vec3::NEG_Y,
    );
}

// ---------------------------------------------------------------------------------------------
// Machinery.

/// A closed loop of round bar. `path` gives the middle line, `across` the way out of its plane.
fn loop_bar(m: &mut Meshes, parts: usize, sides: usize, thick: Vec2, across: Vec3, path: impl Fn(f32) -> Vec3) {
    let at = |u: f32, v: f32| {
        let (c, ahead) = (path(u), path(u + 0.01) - path(u - 0.01));
        let out = ahead.cross(across).normalize();
        let a = v * TAU;
        c + out * (a.cos() * thick.x) + across * (a.sin() * thick.y)
    };
    let ids: Vec<Vec<u32>> = (0..parts)
        .map(|i| {
            (0..sides)
                .map(|j| {
                    let (u, v) = (i as f32 / parts as f32, j as f32 / sides as f32);
                    let p = at(u, v);
                    m.vertex(p.clamp(Vec3::NEG_ONE, Vec3::ONE), Vec3::ZERO, (p - path(u)).normalize())
                })
                .collect()
        })
        .collect();
    for i in 0..parts {
        for j in 0..sides {
            let (i1, j1) = ((i + 1) % parts, (j + 1) % sides);
            m.quad(ids[i][j], ids[i1][j], ids[i1][j1], ids[i][j1]);
        }
    }
}

/// Links along Y, each turned a quarter from the last.
fn chain(m: &mut Meshes, links: usize) {
    for i in 0..links {
        let y = (i as f32 + 0.5) / links as f32 * 2.0 - 1.0;
        let tall = 1.28 / links as f32;
        let (wide, across) = if i % 2 == 0 { (Vec3::X, Vec3::Z) } else { (Vec3::Z, Vec3::X) };
        loop_bar(m, 10, 5, Vec2::new(0.2, 0.2), across, |u| {
            let (s, c) = (u * TAU).sin_cos();
            let y = (y + s * (tall - 0.2 / links as f32)).clamp(-0.99, 0.99);
            wide * (c * 0.72) + Vec3::Y * y
        });
    }
}

/// A treadwheel on a hub, with pegs around its rim, facing Z.
fn wheel(m: &mut Meshes, parts: usize, spokes: usize) {
    for z in [-0.72, 0.72] {
        loop_bar(m, parts, 4, Vec2::new(0.07, 0.26), Vec3::Z, |u| {
            let (s, c) = (u * TAU).sin_cos();
            Vec3::new(c * 0.84, s * 0.84, z)
        });
        for i in 0..spokes {
            let (s, c) = (i as f32 / spokes as f32 * PI).sin_cos();
            let (d, w) = (Vec3::new(c, s, 0.0) * 0.84, Vec3::new(-s, c, 0.0) * 0.035);
            for side in [-1.0, 1.0] {
                let o = Vec3::Z * (z + 0.1 * side);
                m.flat(&[-d - w + o, d - w + o, d + w + o, -d + w + o], Vec3::Z * side);
                m.flat(
                    &[
                        -d + w * side - Vec3::Z * 0.1 + Vec3::Z * z,
                        d + w * side - Vec3::Z * 0.1 + Vec3::Z * z,
                        d + w * side + Vec3::Z * 0.1 + Vec3::Z * z,
                        -d + w * side + Vec3::Z * 0.1 + Vec3::Z * z,
                    ],
                    w * side,
                );
            }
        }
    }
    for i in 0..parts / 2 {
        let (s, c) = ((i as f32 + 0.5) / (parts / 2) as f32 * TAU).sin_cos();
        let out = Vec3::new(c, s, 0.0);
        tube(m, 3, &[(0.035, -1.0), (0.035, 1.0)], |p| out * 0.94 + Vec3::new(p.x, p.z, p.y));
    }
    tube(m, 10, &[(0.16, -1.0), (0.16, 1.0)], |p| Vec3::new(p.x, p.z, p.y));
}

/// A hanging cage: bars between hoops, gathered to a ring at the top.
fn cage(m: &mut Meshes, bars: usize) {
    for y in [-0.9, -0.25, 0.35] {
        loop_bar(m, bars.max(6), 4, Vec2::new(0.05, 0.03), Vec3::Y, |u| {
            let (s, c) = (u * TAU).sin_cos();
            Vec3::new(c * 0.9, y, s * 0.9)
        });
    }
    for i in 0..bars {
        let (s, c) = (i as f32 / bars as f32 * TAU).sin_cos();
        tube(m, 3, &[(0.035, 0.0), (0.035, 0.7), (0.035, 0.88), (0.035, 1.0)], |p| {
            let r = 0.9 * (1.0 - smooth(0.7, 1.0, p.y) * 0.95);
            Vec3::new(c * r + p.x, p.y * 1.95 - 0.95, s * r + p.z)
        });
    }
    tube(m, bars.max(6), &[(0.0, -0.96), (0.9, -0.95), (0.9, -0.88), (0.0, -0.87)], |p| p);
}
