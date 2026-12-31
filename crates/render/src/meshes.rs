//! The four shapes, as vertices the scene shader stretches to size.

use bytemuck::{Pod, Zeroable};
use cubit_world::Shape;
use glam::Vec3;
use std::ops::Range;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Vertex {
    pub pos: [f32; 3],
    /// Axes along which the vertex is pulled in by the bevel's width.
    pub inset: [f32; 3],
    pub normal: [f32; 3],
}

#[derive(Default)]
pub struct Meshes {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
    /// Index range of each `Shape`.
    pub shapes: [Range<u32>; Shape::COUNT],
    /// `Shape::Block` without its bevel, for blocks too far away to show one.
    pub plain_block: Range<u32>,
}

impl Meshes {
    pub fn build() -> Self {
        let mut m = Meshes::default();
        m.shapes[Shape::Block as usize] = m.record(block);
        m.shapes[Shape::Column as usize] = m.record(column);
        m.shapes[Shape::Arch as usize] = m.record(arch);
        m.shapes[Shape::Crystal as usize] = m.record(crystal);
        m.plain_block = m.record(plain_block);
        m
    }

    fn record(&mut self, f: fn(&mut Meshes)) -> Range<u32> {
        let start = self.indices.len() as u32;
        f(self);
        start..self.indices.len() as u32
    }

    fn vertex(&mut self, pos: Vec3, inset: Vec3, normal: Vec3) -> u32 {
        self.vertices.push(Vertex { pos: pos.into(), inset: inset.into(), normal: normal.into() });
        self.vertices.len() as u32 - 1
    }

    /// Adds a triangle, wound so that it faces the way its vertices' normals do.
    fn tri(&mut self, a: u32, b: u32, c: u32) {
        // Give inset vertices a nominal bevel so that bevel triangles are not degenerate here.
        let p = |i: u32| {
            let v = self.vertices[i as usize];
            Vec3::from(v.pos) - Vec3::from(v.pos).signum() * Vec3::from(v.inset) * 0.1
        };
        let n = |i: u32| Vec3::from(self.vertices[i as usize].normal);
        let facing = (p(b) - p(a)).cross(p(c) - p(a)).dot(n(a) + n(b) + n(c));
        self.indices.extend(if facing >= 0.0 { [a, b, c] } else { [a, c, b] });
    }

    fn quad(&mut self, a: u32, b: u32, c: u32, d: u32) {
        self.tri(a, b, c);
        self.tri(a, c, d);
    }

    /// A flat-shaded polygon.
    fn flat(&mut self, points: &[Vec3], outward: Vec3) {
        let n = (points[1] - points[0]).cross(points[2] - points[0]).normalize();
        let n = if n.dot(outward) < 0.0 { -n } else { n };
        let ids: Vec<u32> = points.iter().map(|&p| self.vertex(p, Vec3::ZERO, n)).collect();
        for i in 1..ids.len() - 1 {
            self.tri(ids[0], ids[i], ids[i + 1]);
        }
    }
}

fn axis(i: usize) -> Vec3 {
    Vec3::AXES[i]
}

#[allow(clippy::needless_range_loop)] // The indices are the corner coordinates.
fn block(m: &mut Meshes) {
    // Three vertices per corner, one on each face that meets there.
    let mut id = [[[[0u32; 3]; 2]; 2]; 2];
    for (x, plane) in id.iter_mut().enumerate() {
        for (y, row) in plane.iter_mut().enumerate() {
            for (z, corner) in row.iter_mut().enumerate() {
                let s = Vec3::new(x as f32, y as f32, z as f32) * 2.0 - 1.0;
                for (face, slot) in corner.iter_mut().enumerate() {
                    let n = axis(face) * s;
                    *slot = m.vertex(s, Vec3::ONE - axis(face), n);
                }
            }
        }
    }
    let at = |c: [usize; 3], face: usize| id[c[0]][c[1]][c[2]][face];
    for f in 0..3 {
        let (u, v) = ((f + 1) % 3, (f + 2) % 3);
        for side in 0..2 {
            let corner = |a: usize, b: usize| {
                let mut c = [0; 3];
                c[f] = side;
                c[u] = a;
                c[v] = b;
                c
            };
            m.quad(at(corner(0, 0), f), at(corner(1, 0), f), at(corner(1, 1), f), at(corner(0, 1), f));
        }
        // The four edges running along axis `f`, each between a `u` face and a `v` face.
        for a in 0..2 {
            for b in 0..2 {
                let mut lo = [0; 3];
                lo[u] = a;
                lo[v] = b;
                let mut hi = lo;
                hi[f] = 1;
                m.quad(at(lo, u), at(hi, u), at(hi, v), at(lo, v));
            }
        }
    }
    for x in 0..2 {
        for y in 0..2 {
            for z in 0..2 {
                m.tri(id[x][y][z][0], id[x][y][z][1], id[x][y][z][2]);
            }
        }
    }
}

fn plain_block(m: &mut Meshes) {
    for f in 0..3 {
        let (u, v) = (axis((f + 1) % 3), axis((f + 2) % 3));
        for s in [-1.0, 1.0] {
            let n = axis(f) * s;
            m.flat(&[n - u - v, n + u - v, n + u + v, n - u + v], n);
        }
    }
}

fn ring(i: usize, n: usize) -> (f32, f32) {
    let a = i as f32 / n as f32 * std::f32::consts::TAU;
    (a.cos(), a.sin())
}

fn column(m: &mut Meshes) {
    const N: usize = 28;
    let mut sides = Vec::new();
    for i in 0..N {
        let (c, s) = ring(i, N);
        let n = Vec3::new(c, 0.0, s);
        sides.push([m.vertex(n - Vec3::Y, Vec3::ZERO, n), m.vertex(n + Vec3::Y, Vec3::ZERO, n)]);
    }
    for i in 0..N {
        let (a, b) = (sides[i], sides[(i + 1) % N]);
        m.quad(a[0], a[1], b[1], b[0]);
    }
    for y in [-1.0, 1.0] {
        let cap: Vec<Vec3> = (0..N).map(|i| ring(i, N)).map(|(c, s)| Vec3::new(c, y, s)).collect();
        m.flat(&cap, Vec3::Y * y);
    }
}

fn arch(m: &mut Meshes) {
    const N: usize = 48;
    const INNER: f32 = 0.86;
    // The piece is half as tall as it is wide, so heights are doubled here and halved again when
    // it is stretched. Normals carry the inverse.
    let at = |i: usize, r: f32, z: f32| {
        let (c, s) = ring(i, N * 2);
        Vec3::new(c * r, s * r * 2.0 - 1.0, z)
    };
    let normal = |i: usize, sign: f32| {
        let (c, s) = ring(i, N * 2);
        Vec3::new(c, s * 0.5, 0.0) * sign
    };
    for (r, sign) in [(1.0, 1.0), (INNER, -1.0)] {
        for i in 0..N {
            let v = [(i, -1.0), (i, 1.0), (i + 1, 1.0), (i + 1, -1.0)]
                .map(|(j, z)| m.vertex(at(j, r, z), Vec3::ZERO, normal(j, sign)));
            m.quad(v[0], v[1], v[2], v[3]);
        }
    }
    for z in [-1.0, 1.0] {
        for i in 0..N {
            m.flat(&[at(i, INNER, z), at(i, 1.0, z), at(i + 1, 1.0, z), at(i + 1, INNER, z)], Vec3::Z * z);
        }
    }
    for i in [0, N] {
        m.flat(&[at(i, INNER, -1.0), at(i, 1.0, -1.0), at(i, 1.0, 1.0), at(i, INNER, 1.0)], Vec3::NEG_Y);
    }
}

fn crystal(m: &mut Meshes) {
    let at = |i: usize, r: f32, y: f32| {
        let (c, s) = ring(i % 6, 6);
        Vec3::new(c * r, y, s * r)
    };
    for i in 0..6 {
        let out = at(i, 1.0, 0.0) + at(i + 1, 1.0, 0.0);
        m.flat(&[at(i, 0.8, -1.0), at(i, 1.0, 0.45), at(i + 1, 1.0, 0.45), at(i + 1, 0.8, -1.0)], out);
        m.flat(&[at(i, 1.0, 0.45), at(i + 1, 1.0, 0.45), Vec3::Y], out + Vec3::Y);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every edge of a closed surface is crossed once in each direction. This catches holes and
    /// inside-out faces, which back-face culling would turn into missing walls.
    #[test]
    fn shapes_are_closed_and_face_outwards() {
        let m = Meshes::build();
        for (i, r) in m.shapes.iter().chain([&m.plain_block]).enumerate() {
            let key = |i: u32| {
                let v = m.vertices[i as usize];
                let p = Vec3::from(v.pos) - Vec3::from(v.pos).signum() * Vec3::from(v.inset) * 0.1;
                (p * 1000.0).round().as_ivec3()
            };
            let mut edges = std::collections::HashMap::new();
            let mut volume = 0.0;
            for t in m.indices[r.start as usize..r.end as usize].chunks(3) {
                let k = [key(t[0]), key(t[1]), key(t[2])];
                volume += k[0].as_dvec3().dot(k[1].as_dvec3().cross(k[2].as_dvec3()));
                for e in 0..3 {
                    *edges.entry((k[e], k[(e + 1) % 3])).or_insert(0) += 1;
                }
            }
            assert!(volume > 0.0, "shape {i} is inside out");
            if i == Shape::Crystal as usize {
                continue; // Open at the foot, which is always buried.
            }
            for (&(a, b), n) in &edges {
                assert_eq!(edges.get(&(b, a)), Some(n), "shape {i} has a hole at {a} {b}");
            }
        }
    }
}
