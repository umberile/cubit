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
    set.define_far(m, Shape::COLUMN, |m| tube(m, 9, &[(1.0, -1.0), (1.0, 1.0)], |p| p));
    set.define(m, COLOSSUS, |m| colossus(m, [29, 68, 22], 5));
    set.define_far(m, COLOSSUS, |m| colossus(m, [11, 24, 8], 1));
    set.define(m, WING, |m| wing(m, 5));
    set.define_far(m, WING, |m| wing(m, 2));
    set.define(m, ANGEL, angel);
    set.define_far(m, ANGEL, |m| distant_figure(m, Vec3::ZERO, Vec3::ONE));
    set.define(m, CHOIR, |m| choir(m, |m, at, size| chorister(m, at, size, 9)));
    set.define_far(m, CHOIR, |m| choir(m, distant_figure));
    set.define(m, ROSE, |m| rose(m, 36, 5));
    set.define_far(m, ROSE, |m| rose(m, 36, 0));
    set.define(m, POINTED, |m| opening(m, 10, pointed, &[1.0]));
    set.define_far(m, POINTED, |m| opening(m, 3, pointed, &[1.0]));
    set.define(m, ROUND, |m| opening(m, 10, round, &[-1.0, 1.0]));
    set.define_far(m, ROUND, |m| opening(m, 3, round, &[-1.0, 1.0]));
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

/// One feather, with a front and a back that both follow `at`. It is flat, but its normals are those
/// of a rounded one, so that each feather in a wing can be told from the next. `half` is the size
/// its box is used at, or anything in proportion to it, and `bend` how round it looks.
fn feather(m: &mut Meshes, cuts: usize, half: Vec3, bend: f32, at: impl Fn(f32, f32) -> Vec3) {
    let across = ((at(1.0, 0.5) - at(0.0, 0.5)) * half).normalize();
    for facing in [-1.0, 1.0] {
        let edge = |m: &mut Meshes, v: f32, side: f32| {
            let n = Vec3::Z * facing + across * (side * 2.0 - 1.0) * bend;
            m.vertex(at(side, v), Vec3::ZERO, n * half)
        };
        let mut last = [edge(m, 0.0, 0.0), edge(m, 0.0, 1.0)];
        for i in 1..=cuts {
            let v = i as f32 / cuts as f32;
            let next = [edge(m, v, 0.0), edge(m, v, 1.0)];
            m.quad(last[0], last[1], next[1], next[0]);
            last = next;
        }
    }
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

// ---------------------------------------------------------------------------------------------
// Sculpture. Bodies and cloth are described as distance fields, in units of one head, with the feet
// at y = 0 and the crown at y = 8, and then skinned with triangles. That way sleeves grow out of
// shoulders and folds run into each other, as they do in carved stone.

/// Skins `field`, which is negative inside and at least zero beyond `wide` from the middle. `size`
/// is half the box that becomes -1..1, standing on y = 0. `cuts` is the number of cells along each
/// axis.
fn sculpt(m: &mut Meshes, size: Vec3, wide: f32, cuts: [usize; 3], field: impl Fn(Vec3) -> f32) {
    let [nx, ny, nz] = cuts.map(|n| n + 1);
    let corner = |i: usize, j: usize, k: usize| {
        let t = Vec3::new(i as f32 / cuts[0] as f32, j as f32 / cuts[1] as f32, k as f32 / cuts[2] as f32);
        // Cells are three times taller at the feet than at the head, where the detail is.
        Vec3::new(wide, size.y, size.z) * Vec3::new(t.x * 2.0 - 1.0, t.y * (3.0 - t.y), t.z * 2.0 - 1.0)
    };
    let index = |i: usize, j: usize, k: usize| (j * nz + k) * nx + i;
    let mut values = vec![1.0; nx * ny * nz];
    // The outermost layer stays empty, which closes the skin.
    for j in 1..ny - 1 {
        for k in 1..nz - 1 {
            for i in 1..nx - 1 {
                values[index(i, j, k)] = field(corner(i, j, k));
            }
        }
    }
    let normal = |p: Vec3| {
        const E: f32 = 0.02;
        let d = |e: Vec3| field(p + e) - field(p - e);
        Vec3::new(d(Vec3::X * E), d(Vec3::Y * E), d(Vec3::Z * E)).normalize_or(Vec3::Y)
    };
    // One vertex in every cell the surface passes through, in the middle of where it crosses the
    // cell's edges.
    let mut vertex = vec![u32::MAX; nx * ny * nz];
    for j in 0..ny - 1 {
        for k in 0..nz - 1 {
            for i in 0..nx - 1 {
                let at = |c: usize| (i + (c & 1), j + (c >> 1 & 1), k + (c >> 2));
                let (mut sum, mut count) = (Vec3::ZERO, 0.0);
                for c in 0..8 {
                    for bit in [1, 2, 4] {
                        if c & bit != 0 {
                            continue;
                        }
                        let ((i0, j0, k0), (i1, j1, k1)) = (at(c), at(c | bit));
                        let (a, b) = (values[index(i0, j0, k0)], values[index(i1, j1, k1)]);
                        if (a < 0.0) != (b < 0.0) {
                            sum += corner(i0, j0, k0).lerp(corner(i1, j1, k1), a / (a - b));
                            count += 1.0;
                        }
                    }
                }
                if count > 0.0 {
                    let p = sum / count;
                    vertex[index(i, j, k)] = m.vertex(p / size - Vec3::Y, Vec3::ZERO, normal(p) * size);
                }
            }
        }
    }
    // One quad around every edge of the grid that the surface crosses.
    for j in 1..ny - 1 {
        for k in 1..nz - 1 {
            for i in 1..nx - 1 {
                let here = values[index(i, j, k)] < 0.0;
                let v = |dx: usize, dy: usize, dz: usize| vertex[index(i - dx, j - dy, k - dz)];
                if here != (values[index(i + 1, j, k)] < 0.0) {
                    m.quad(v(0, 0, 0), v(0, 1, 0), v(0, 1, 1), v(0, 0, 1));
                }
                if here != (values[index(i, j + 1, k)] < 0.0) {
                    m.quad(v(0, 0, 0), v(1, 0, 0), v(1, 0, 1), v(0, 0, 1));
                }
                if here != (values[index(i, j, k + 1)] < 0.0) {
                    m.quad(v(0, 0, 0), v(1, 0, 0), v(1, 1, 0), v(0, 1, 0));
                }
            }
        }
    }
}

/// The union of two bodies, with the seam filled over a width `k`.
fn join(a: f32, b: f32, k: f32) -> f32 {
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.min(b) - h * h * k * 0.25
}

/// A limb: a round bar from `a` to `b` whose radius goes from `ra` to `rb`.
fn limb(p: Vec3, a: Vec3, b: Vec3, ra: f32, rb: f32) -> f32 {
    let d = b - a;
    let t = ((p - a).dot(d) / d.length_squared()).clamp(0.0, 1.0);
    p.distance(a + d * t) - (ra + (rb - ra) * t)
}

fn ellipsoid(p: Vec3, centre: Vec3, radii: Vec3) -> f32 {
    let q = (p - centre) / radii;
    let k = q.length();
    k * (k - 1.0) / (q / radii).length().max(1e-6)
}

fn slab(p: Vec3, centre: Vec3, half: Vec3) -> f32 {
    ((p - centre).abs() - half).max_element()
}

/// How flat bodies are: depth over width.
const FLAT: f32 = 0.76;

/// A long gown with a belt, shoulders and sleeves. Hands meet at `hands`, in front of the chest.
fn gowned(p: Vec3, elbow: Vec3, hands: Vec3) -> f32 {
    let q = Vec3::new(p.x, p.y, p.z / FLAT);
    let (r, angle) = (q.x.hypot(q.z), q.x.atan2(q.z));
    // Folds start at the belt and deepen on the way down: narrow creases between broad rolls.
    let low = smooth(4.5, 0.5, p.y);
    let roll = (angle * 4.5 + 0.5 * (p.y * 1.3).sin()).sin().abs().sqrt();
    let fine = (angle * 13.0 + p.y * 0.5).sin();
    let radius = 0.40 + 0.44 * low + (0.20 * (roll - 0.7) + 0.030 * fine) * (0.12 + low);
    let skirt = ((r - radius) * 0.7).max(p.y - 4.62);
    // The chest, with cloth pulled from the shoulders to the belt.
    let pull = 0.05 * ((p.y * 5.0 - p.x.abs() * 6.0).sin() * smooth(4.4, 5.0, p.y));
    let chest = limb(q, Vec3::Y * 4.5, Vec3::Y * 5.85, 0.37, 0.50) + pull;
    let mut d = join(skirt, chest, 0.12);
    let s = Vec3::new(p.x.abs(), p.y, p.z);
    let shoulder = Vec3::new(0.60, 6.05, 0.0);
    d = join(d, limb(s, Vec3::new(0.0, 6.22, 0.0), shoulder, 0.30, 0.27), 0.25);
    d = join(d, limb(s, shoulder, elbow, 0.27, 0.24), 0.10);
    let arm = limb(s, elbow, hands, 0.25, 0.15);
    // Wide sleeves hang from the forearm.
    let middle = elbow.lerp(hands, 0.35);
    let hang = limb(s, middle, middle - Vec3::Y * 1.25, 0.24, 0.10) + 0.025 * (p.y * 7.0 + s.x * 9.0).sin();
    d = join(d, join(arm, hang, 0.30), 0.06);
    // The belt.
    d.min(join((r - 0.42).max((p.y - 4.6).abs() - 0.07), d, 0.02))
}

/// A veiled giant in a cloak, hands folded on the hilt of a sword that stands between the feet.
fn giant(p: Vec3) -> f32 {
    let mut d = gowned(p, Vec3::new(0.74, 4.95, 0.10), Vec3::new(0.06, 5.12, 0.52));
    // The cloak hangs from the shoulders and stands open in front.
    let q = Vec3::new(p.x, p.y, p.z / FLAT);
    let angle = q.x.atan2(q.z);
    let low = smooth(6.0, 0.0, p.y);
    let slope = 0.52 * smooth(5.85, 6.75, p.y);
    let fold = (angle * 9.0 + (p.y * 0.8).sin()).sin() * low.sqrt();
    let radius = 0.76 + 0.10 * low - slope + 0.075 * fold;
    let open = 0.75 + 0.40 * low;
    let around = q.x.hypot(q.z);
    let cloak = ((around - radius).abs() - 0.08).max((open - angle.abs()) * around).max(p.y - 6.7);
    d = join(d, cloak * 0.7, 0.10);
    // The veil over the head, falling onto the shoulders, and the hollow the face is in.
    let veil = join(
        ellipsoid(p, Vec3::new(0.0, 7.24, 0.02), Vec3::new(0.52, 0.68, 0.56)),
        limb(q, Vec3::new(0.0, 6.9, -0.10), Vec3::new(0.0, 6.1, 0.0), 0.46, 0.62),
        0.25,
    );
    let hollow = ellipsoid(p, Vec3::new(0.0, 7.14, 0.54), Vec3::new(0.34, 0.50, 0.38));
    d = join(d, veil.max(-hollow), 0.10);
    d = d.min(face((p - Vec3::new(0.0, 7.16, 0.10)) / 1.12) * 1.12);
    // The sword.
    let blade = slab(p, Vec3::new(0.0, 2.3, 0.66), Vec3::new(0.10 + 0.015 * p.y, 2.3, 0.05));
    let guard = slab(p, Vec3::new(0.0, 4.62, 0.66), Vec3::new(0.55, 0.09, 0.07));
    let pommel = ellipsoid(p, Vec3::new(0.0, 5.46, 0.62), Vec3::splat(0.13));
    d.min(blade).min(guard).min(pommel)
}

/// Brow, nose and chin, no more.
fn face(p: Vec3) -> f32 {
    let mut d = ellipsoid(p, Vec3::ZERO, Vec3::new(0.27, 0.40, 0.30));
    d = join(d, limb(p, Vec3::new(0.0, 0.08, 0.28), Vec3::new(0.0, -0.08, 0.34), 0.03, 0.05), 0.06);
    let eye = ellipsoid(Vec3::new(p.x.abs(), p.y, p.z), Vec3::new(0.12, 0.06, 0.30), Vec3::new(0.09, 0.05, 0.08));
    d.max(-eye)
}

/// A figure with its hands together. Faces +Z.
fn praying(p: Vec3) -> f32 {
    let d = gowned(p, Vec3::new(0.80, 4.95, 0.22), Vec3::new(0.05, 5.75, 0.66));
    let head = Vec3::new(0.0, 7.22, 0.10);
    let d = join(d, limb(p, Vec3::new(0.0, 6.2, 0.0), head, 0.20, 0.17), 0.15);
    let hair = ellipsoid(p, head + Vec3::new(0.0, 0.08, -0.10), Vec3::new(0.38, 0.47, 0.40));
    join(d, join(face(p - head), hair, 0.05), 0.05)
}

/// How a pair of wings is held, in the units of the body: the bone from the shoulder to the tip,
/// and where the tips of the feathers that hang from it lie.
struct Pinions {
    bone: [(f32, f32); 4],
    tips: [(f32, f32); 4],
    feathers: usize,
    /// How far behind the body they are, and how much further the middle is swept back.
    back: f32,
    sweep: f32,
}

const FOLDED: Pinions = Pinions {
    bone: [(0.25, 5.4), (0.35, 8.9), (1.30, 9.4), (1.85, 7.6)],
    tips: [(0.45, 2.6), (0.9, 0.2), (1.7, 1.4), (1.96, 5.4)],
    feathers: 11,
    back: 0.55,
    sweep: 0.45,
};

/// The lower wings of a giant, drawn close around it.
const MANTLED: Pinions = Pinions {
    bone: [(0.30, 5.3), (0.45, 7.3), (0.98, 7.5), (1.20, 5.9)],
    tips: [(0.34, 2.6), (0.50, 0.6), (1.06, 0.9), (1.25, 3.4)],
    feathers: 13,
    back: 0.42,
    sweep: 0.18,
};

fn pinions(m: &mut Meshes, size: Vec3, wings: &Pinions, cuts: usize) {
    for s in [-1.0, 1.0] {
        // Long feathers behind, short ones over their roots.
        for (layer, length) in [(0.0, 1.0), (1.0, 0.48)] {
            for i in 0..wings.feathers {
                let t = (i as f32 + 0.3) / wings.feathers as f32;
                let (root, tip) = (bezier(wings.bone, t), bezier(wings.tips, t));
                let tip = root.lerp(tip, length * (1.0 - 0.07 * (i % 2) as f32));
                let side = (tip - root).perp().normalize_or(Vec2::X);
                let wide = 2.0 / wings.feathers as f32;
                feather(m, cuts, size, 1.0, |u, v| {
                    let taper = (1.0 - v.powi(4)) * (0.55 + 0.45 * v.sqrt());
                    let p = root.lerp(tip, v) + side * ((u - 0.5) * 2.0 * wide * taper);
                    let z = -wings.back - wings.sweep * (t * PI).sin() + 0.12 * layer - 0.06 * t;
                    (Vec3::new(s * p.x, p.y, z) / size - Vec3::Y).clamp(Vec3::NEG_ONE, Vec3::ONE)
                });
            }
        }
    }
}

/// An angel at rest with its wings folded behind it.
fn angel(m: &mut Meshes) {
    const SIZE: Vec3 = Vec3::new(2.0, 4.6, 1.2);
    sculpt(m, SIZE, 1.15, [17, 33, 13], praying);
    pinions(m, SIZE, &FOLDED, 5);
}

fn bezier(p: [(f32, f32); 4], t: f32) -> Vec2 {
    let [a, b, c, d] = p.map(Vec2::from);
    let (ab, bc, cd) = (a.lerp(b, t), b.lerp(c, t), c.lerp(d, t));
    ab.lerp(bc, t).lerp(bc.lerp(cd, t), t)
}

/// One of a crowd: few triangles, but still a body, a head and two wings.
fn chorister(m: &mut Meshes, at: Vec3, size: Vec3, sides: usize) {
    let place = |p: Vec3| at + p * size;
    let robe = [(0.46, -1.0), (0.34, -0.45), (0.24, 0.10), (0.38, 0.38), (0.30, 0.47), (0.09, 0.53)];
    tube(m, sides, &robe, |p| {
        let fold = 1.0 + 0.16 * (p.z.atan2(p.x) * 4.0).cos() * smooth(0.3, -0.6, p.y);
        place(Vec3::new(p.x * fold, p.y, p.z * fold * 0.8))
    });
    tube(m, 6, &[(0.08, 0.50), (0.15, 0.62), (0.13, 0.75), (0.0, 0.82)], |p| place(Vec3::new(p.x, p.y, p.z + 0.05)));
    for s in [-1.0, 1.0] {
        m.flat(&WING_OUTLINE.map(|(x, y)| place(Vec3::new(s * x, y, -0.45))), Vec3::Z);
    }
}

/// A folded wing, seen from the front.
const WING_OUTLINE: [(f32, f32); 7] =
    [(0.12, 0.30), (0.36, -0.75), (0.62, -0.86), (0.80, -0.30), (0.90, 0.45), (0.72, 0.90), (0.34, 0.98)];

/// The same outline in a dozen triangles. Only good from the front.
fn distant_figure(m: &mut Meshes, at: Vec3, size: Vec3) {
    let place = |x: f32, y: f32, z: f32| at + Vec3::new(x, y, z) * size;
    for s in [-1.0, 1.0] {
        let out = Vec3::new(s * 0.6, 0.0, 1.0);
        m.flat(
            &[place(0.0, -1.0, 0.4), place(s * 0.46, -1.0, 0.0), place(s * 0.34, 0.42, 0.0), place(0.0, 0.5, 0.3)],
            out,
        );
        m.flat(&[place(0.0, 0.48, 0.3), place(s * 0.16, 0.62, 0.0), place(0.0, 0.82, 0.1)], out);
        let wing = [(0.14, 0.30), (0.52, -0.84), (0.86, 0.10), (0.72, 0.90), (0.34, 0.98)];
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

/// A giant with its lower wings. The raised ones are pieces of their own.
fn colossus(m: &mut Meshes, cuts: [usize; 3], feather: usize) {
    const SIZE: Vec3 = Vec3::new(1.28, 4.0, 0.77);
    sculpt(m, SIZE, 1.0, cuts, giant);
    pinions(m, SIZE, &MANTLED, feather);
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
            let z = -0.75 + layer as f32 * 0.55 + 0.40 * t;
            feather(m, cuts, Vec3::new(75.0, 240.0, 10.0), 0.25, |u, v| {
                let taper = (1.0 - v.powi(4)).max(0.02) * (0.7 + 0.5 * v).min(1.0);
                let bend = Vec2::new(0.0, 26.0 * v * v * t);
                let p = root + way * (v * reach) + bend + side * ((u - 0.5) * 2.0 * width * taper);
                let p = p.clamp(Vec2::ZERO, SIZE);
                scale(p, z)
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

/// A wall one bay wide with an arch cut through it, down to the floor. Something always stands on
/// it, so it has no top. `faces` says which sides can ever be seen: 1 for the front, -1 for the back.
fn opening(m: &mut Meshes, cuts: usize, curve: fn(f32) -> Vec2, faces: &[f32]) {
    let n = cuts * 2;
    let edge: Vec<Vec2> = (0..=n).map(|i| curve(i as f32 / n as f32)).collect();
    let (left, right) = (edge[0], edge[n]);
    for &z in faces {
        let at = |x: f32, y: f32| Vec3::new(x, y, z);
        m.flat(&[at(-1.0, -1.0), at(left.x, -1.0), at(left.x, left.y), at(-1.0, left.y)], Vec3::Z * z);
        m.flat(&[at(1.0, -1.0), at(right.x, -1.0), at(right.x, right.y), at(1.0, right.y)], Vec3::Z * z);
        m.flat(&[at(-1.0, left.y), at(left.x, left.y), at(-1.0, 1.0)], Vec3::Z * z);
        m.flat(&[at(1.0, right.y), at(right.x, right.y), at(1.0, 1.0)], Vec3::Z * z);
        for (i, e) in edge.windows(2).enumerate() {
            let top = |i: usize| i as f32 / n as f32 * 2.0 - 1.0;
            m.flat(&[at(e[0].x, e[0].y), at(e[1].x, e[1].y), at(top(i + 1), 1.0), at(top(i), 1.0)], Vec3::Z * z);
        }
    }
    for (x, inner) in [(-1.0, left), (1.0, right)] {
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
