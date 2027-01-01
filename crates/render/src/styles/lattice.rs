//! Faceted crystal, lit from within, that you can see through.

use super::{spirv, Glass, Look};
use crate::meshes::{Meshes, ShapeSet};
use cubit_world::Shape;
use glam::{Vec2, Vec3};

/// Must match the constants in crates/world/src/styles/lattice.rs.
mod shape {
    use super::Shape;
    pub const PRISM: Shape = Shape(Shape::OWN);
    pub const SPIRE: Shape = Shape(Shape::OWN + 1);
    pub const OCTA: Shape = Shape(Shape::OWN + 2);
    pub const RELIEF: Shape = Shape(Shape::OWN + 3);
    pub const HOLLOW: Shape = Shape(Shape::OWN + 4);
    pub const LEDGE: Shape = Shape(Shape::OWN + 5);
    pub const KEEL: Shape = Shape(Shape::OWN + 6);
    pub const CLEAR_PRISM: Shape = Shape(Shape::OWN + 7);
    pub const CLEAR_SPIRE: Shape = Shape(Shape::OWN + 8);
    pub const CLEAR_OCTA: Shape = Shape(Shape::OWN + 9);
    pub const CLEAR_SLAB: Shape = Shape(Shape::OWN + 10);
}

pub fn look() -> Look {
    Look {
        surface: spirv!("lattice_surface.frag"),
        air: spirv!("lattice_air.frag"),
        shafts: None,
        glass: Some(Glass {
            shader: spirv!("lattice_glass.frag"),
            shapes: &[shape::CLEAR_PRISM, shape::CLEAR_SPIRE, shape::CLEAR_OCTA, shape::CLEAR_SLAB],
        }),
        hand: None,
        gilded: false,
        sun: None,
        shapes,
    }
}

/// Where a spire stops being a prism and starts to taper. The shaders trace rays through the same
/// outline, so this must match `SHOULDER` in crates/render/shaders/lattice/crystal.glsl.
const SHOULDER: f32 = 0.76;
/// Steps of the terraced hollow, and its rim. Must match `HOLLOW_STEPS` and `HOLLOW_RIM` there.
const HOLLOW_STEPS: usize = 7;
const HOLLOW_RIM: f32 = 0.94;

fn shapes(m: &mut Meshes, set: &mut ShapeSet) {
    for s in [shape::PRISM, shape::CLEAR_PRISM] {
        set.define(m, s, prism);
    }
    for s in [shape::SPIRE, shape::CLEAR_SPIRE] {
        set.define(m, s, spire);
    }
    for s in [shape::OCTA, shape::CLEAR_OCTA] {
        set.define(m, s, octahedron);
    }
    set.define(m, shape::RELIEF, relief);
    set.define(m, shape::HOLLOW, hollow);
    // Flat on top and undercut at a crystal's angle, so that no shelf ends in a plain box.
    set.define(m, shape::LEDGE, |m| extrude(m, &[[-1.0, 1.0], [1.0, 1.0], [1.0, 0.72], [-1.0, -1.0]]));
    set.define(m, shape::KEEL, |m| extrude(m, &[[-1.0, 1.0], [1.0, 1.0], [1.0, 0.7], [0.0, -1.0], [-1.0, 0.7]]));
    set.define(m, shape::CLEAR_SLAB, |m| extrude(m, &[[-1.0, 1.0], [1.0, 1.0], [0.96, -1.0], [-0.96, -1.0]]));
}

/// Corners of a hexagon in the XZ plane.
fn hex(i: usize, r: f32, y: f32) -> Vec3 {
    let a = (i % 6) as f32 * std::f32::consts::FRAC_PI_3;
    Vec3::new(a.cos() * r, y, a.sin() * r)
}

fn prism(m: &mut Meshes) {
    for i in 0..6 {
        let out = hex(i, 1.0, 0.0) + hex(i + 1, 1.0, 0.0);
        m.flat(&[hex(i, 1.0, -1.0), hex(i, 1.0, 1.0), hex(i + 1, 1.0, 1.0), hex(i + 1, 1.0, -1.0)], out);
    }
    for y in [-1.0, 1.0] {
        let cap: Vec<Vec3> = (0..6).map(|i| hex(i, 1.0, y)).collect();
        m.flat(&cap, Vec3::Y * y);
    }
}

fn spire(m: &mut Meshes) {
    for i in 0..6 {
        let out = hex(i, 1.0, 0.0) + hex(i + 1, 1.0, 0.0);
        let (a, b) = (hex(i, 1.0, SHOULDER), hex(i + 1, 1.0, SHOULDER));
        m.flat(&[hex(i, 1.0, -1.0), a, b, hex(i + 1, 1.0, -1.0)], out);
        m.flat(&[a, b, Vec3::Y], out + Vec3::Y);
    }
    let foot: Vec<Vec3> = (0..6).map(|i| hex(i, 1.0, -1.0)).collect();
    m.flat(&foot, Vec3::NEG_Y);
}

fn octahedron(m: &mut Meshes) {
    for s in 0..8 {
        let sign = |bit: usize| if s >> bit & 1 == 0 { 1.0 } else { -1.0 };
        let (x, y, z) = (Vec3::X * sign(0), Vec3::Y * sign(1), Vec3::Z * sign(2));
        m.flat(&[x, y, z], x + y + z);
    }
}

/// A slab whose face has cleaved into big triangles. The rim is level, so neighbours meet.
fn relief(m: &mut Meshes) {
    const N: usize = 4;
    const RIM: f32 = -0.3;
    // Heights of the inner points, chosen by hand: two ridges, one hollow, and room between them.
    const HEIGHT: [[f32; N - 1]; N - 1] = [[0.2, 1.0, -0.75], [-0.9, 0.35, 0.8], [0.9, -0.5, 0.1]];
    let at = |i: usize, j: usize| {
        let inner = (1..N).contains(&i) && (1..N).contains(&j);
        // Every other row is shifted by half a step, which turns squares into triangles.
        let shift = if inner && j % 2 == 1 { 0.25 } else { 0.0 };
        let z = if inner { HEIGHT[j - 1][i - 1] } else { RIM };
        Vec3::new(i as f32 * 2.0 / N as f32 - 1.0 + shift, j as f32 * 2.0 / N as f32 - 1.0, z)
    };
    for j in 0..N {
        for i in 0..N {
            let (a, b, c, d) = (at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1));
            if j % 2 == 0 {
                m.flat(&[a, b, d], Vec3::Z);
                m.flat(&[b, c, d], Vec3::Z);
            } else {
                m.flat(&[a, b, c], Vec3::Z);
                m.flat(&[a, c, d], Vec3::Z);
            }
        }
    }
    for (a, b) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].into_iter().zip([
        (1.0, -1.0),
        (1.0, 1.0),
        (-1.0, 1.0),
        (-1.0, -1.0),
    ]) {
        let (a, b): (Vec2, Vec2) = (a.into(), b.into());
        m.flat(&[a.extend(-1.0), b.extend(-1.0), b.extend(RIM), a.extend(RIM)], (a + b).extend(0.0));
    }
    m.flat(
        &[Vec3::new(-1.0, -1.0, -1.0), Vec3::new(1.0, -1.0, -1.0), Vec3::new(1.0, 1.0, -1.0), Vec3::new(-1.0, 1.0, -1.0)],
        Vec3::NEG_Z,
    );
}

/// A square slab with a hexagonal hollow that goes down in terraces, as bismuth grows.
fn hollow(m: &mut Meshes) {
    // Every corner of the hexagon or the square is a break in the fan that joins them.
    let breaks: Vec<f32> = [0, 30, 45, 90, 135, 150, 180, 210, 225, 270, 315, 330].map(|d| (d as f32).to_radians()).into();
    let on_hexagon = |a: f32, r: f32, z: f32| {
        // Distance to the side this direction crosses: sides face every 60 degrees, from 0.
        let third = std::f32::consts::FRAC_PI_3;
        let off = a - (a / third).round() * third;
        let reach = r * third.sin() / off.cos();
        Vec3::new(a.cos() * reach, a.sin() * reach, z)
    };
    let on_square = |a: f32, z: f32| {
        let d = Vec2::new(a.cos(), a.sin());
        (d / d.abs().max_element()).extend(z)
    };
    let radius = |i: usize| HOLLOW_RIM * (1.0 - i as f32 / (HOLLOW_STEPS as f32 + 1.5));
    let depth = |i: usize| 1.0 - 2.0 * i as f32 / HOLLOW_STEPS as f32;
    for (i, &a) in breaks.iter().enumerate() {
        let b = breaks[(i + 1) % breaks.len()];
        m.flat(&[on_hexagon(a, radius(0), 1.0), on_square(a, 1.0), on_square(b, 1.0), on_hexagon(b, radius(0), 1.0)], Vec3::Z);
        let out = on_square(a, 0.0) + on_square(b, 0.0);
        // Two breaks on one side of the square share its outward direction; corners are breaks.
        let out = if out.x.abs() > out.y.abs() { Vec3::X * out.x } else { Vec3::Y * out.y };
        m.flat(&[on_square(a, -1.0), on_square(b, -1.0), on_square(b, 1.0), on_square(a, 1.0)], out);
    }
    let corner = |i: usize, r: f32, z: f32| {
        let a = (i % 6) as f32 * std::f32::consts::FRAC_PI_3 + std::f32::consts::FRAC_PI_6;
        Vec3::new(a.cos() * r, a.sin() * r, z)
    };
    for s in 0..HOLLOW_STEPS {
        for i in 0..6 {
            let inward = -(corner(i, 1.0, 0.0) + corner(i + 1, 1.0, 0.0));
            let (r, z0, z1) = (radius(s), depth(s), depth(s + 1));
            m.flat(&[corner(i, r, z0), corner(i + 1, r, z0), corner(i + 1, r, z1), corner(i, r, z1)], inward);
            let next = radius(s + 1);
            m.flat(&[corner(i, r, z1), corner(i + 1, r, z1), corner(i + 1, next, z1), corner(i, next, z1)], Vec3::Z);
        }
    }
    let floor: Vec<Vec3> = (0..6).map(|i| corner(i, radius(HOLLOW_STEPS), -1.0)).collect();
    m.flat(&floor, Vec3::Z);
}

/// Sweeps a convex outline, given as (z, y), along X.
fn extrude(m: &mut Meshes, outline: &[[f32; 2]]) {
    let at = |p: [f32; 2], x: f32| Vec3::new(x, p[1], p[0]);
    let middle: Vec3 = outline.iter().map(|&p| at(p, 0.0)).sum::<Vec3>() / outline.len() as f32;
    for (i, &a) in outline.iter().enumerate() {
        let b = outline[(i + 1) % outline.len()];
        let out = (at(a, 0.0) + at(b, 0.0)) / 2.0 - middle;
        m.flat(&[at(a, -1.0), at(b, -1.0), at(b, 1.0), at(a, 1.0)], out);
    }
    for x in [-1.0, 1.0] {
        let end: Vec<Vec3> = outline.iter().map(|&p| at(p, x)).collect();
        m.flat(&end, Vec3::X * x);
    }
}
