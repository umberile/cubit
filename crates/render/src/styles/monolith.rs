//! One matte stone under one hard, distant light.

use super::{spirv, Look};
use crate::meshes::{Meshes, ShapeSet};
use cubit_world::Shape;
use glam::Vec3;

pub fn look() -> Look {
    Look {
        surface: spirv!("monolith_surface.frag"),
        air: spirv!("monolith_air.frag"),
        shafts: None,
        glass: None,
        // High in the south-east: it rakes the outer wall, and crosses the nave from left to
        // right for someone walking in. The generator cuts its openings for this direction.
        hand: None,
        gilded: false,
        sun: Some(Vec3::new(0.35, 0.75, 0.55)),
        shapes,
    }
}

fn shapes(m: &mut Meshes, set: &mut ShapeSet) {
    set.define(m, Shape(Shape::OWN), sharp_box);
    set.define(m, Shape(Shape::OWN + 1), wedge);
    set.define(m, Shape(Shape::OWN + 2), |m| sphere(m, 128, 64));
    set.define_far(m, Shape(Shape::OWN + 2), |m| sphere(m, 64, 32));
}

fn sharp_box(m: &mut Meshes) {
    for (out, u, v) in [(Vec3::X, Vec3::Y, Vec3::Z), (Vec3::Y, Vec3::Z, Vec3::X), (Vec3::Z, Vec3::X, Vec3::Y)] {
        for n in [out, -out] {
            m.flat(&[n - u - v, n + u - v, n + u + v, n - u + v], n);
        }
    }
}

/// Nothing at the foot, full depth at the top, flat at the back (-Z).
fn wedge(m: &mut Meshes) {
    let at = |x: f32, i: usize| Vec3::from([[x, -1.0, -1.0], [x, 1.0, -1.0], [x, 1.0, 1.0]][i]);
    for (i, outward) in [(0, Vec3::NEG_Z), (1, Vec3::Y), (2, Vec3::new(0.0, -1.0, 1.0))] {
        let j = (i + 1) % 3;
        m.flat(&[at(-1.0, i), at(1.0, i), at(1.0, j), at(-1.0, j)], outward);
    }
    for x in [-1.0, 1.0] {
        m.flat(&[at(x, 0), at(x, 1), at(x, 2)], Vec3::X * x);
    }
}

pub fn sphere(m: &mut Meshes, around: usize, rows: usize) {
    use std::f32::consts::{PI, TAU};
    let at = |i: usize, j: usize| {
        let (s, c) = (i as f32 / around as f32 * TAU).sin_cos();
        let (r, y) = (j as f32 / rows as f32 * PI).sin_cos();
        Vec3::new(c * r, y, s * r)
    };
    let mut ids = Vec::new();
    for j in 0..=rows {
        for i in 0..=around {
            let p = at(i, j);
            ids.push(m.vertex(p, Vec3::ZERO, p));
        }
    }
    let id = |i: usize, j: usize| ids[j * (around + 1) + i];
    for j in 0..rows {
        for i in 0..around {
            m.quad(id(i, j), id(i + 1, j), id(i + 1, j + 1), id(i, j + 1));
        }
    }
}
