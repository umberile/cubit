//! Shapes, as vertices the scene shader stretches to size: the common ones, and a slot for each that a
//! style adds.

use bytemuck::{Pod, Zeroable};
use crate::styles::look;
use cubit_world::{Shape, Style};
use glam::Vec3;
use std::ops::Range;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Vertex {
    pub pos: [f32; 3],
    /// Axes along which the vertex is pulled in by the bevel's width.
    pub inset: [f32; 3],
    pub normal: [f32; 3],
    /// How open the place is, from 0 deep in a fold to 1, and whether it is a crease (0), even (0.5) or
    /// an edge (1). Only carved stone knows.
    pub worn: [f32; 2],
}

/// One style's shapes: an index range for every slot.
#[derive(Clone, Default)]
pub struct ShapeSet {
    pub near: [Range<u32>; Shape::COUNT],
    /// Used at a distance, where detail would be wasted. The same as `near` unless set.
    pub far: [Range<u32>; Shape::COUNT],
    /// Used for a single piece when you stand in front of it. The same as `near` unless set. The body
    /// still touches `near`.
    pub close: [Range<u32>; Shape::COUNT],
}

impl ShapeSet {
    /// Fills a slot. Keep the shape inside -1..1 on every axis, or it will be culled wrongly.
    pub fn define(&mut self, m: &mut Meshes, shape: Shape, build: impl FnOnce(&mut Meshes)) {
        let range = m.record(build);
        self.near[shape.0 as usize] = range.clone();
        self.close[shape.0 as usize] = range.clone();
        self.far[shape.0 as usize] = range;
    }

    /// Gives a slot a cheaper version for the distance.
    pub fn define_far(&mut self, m: &mut Meshes, shape: Shape, build: impl FnOnce(&mut Meshes)) {
        self.far[shape.0 as usize] = m.record(build);
    }

    /// Fills a slot with something that was carved while the game was built: close, near and far.
    pub fn define_carved(&mut self, m: &mut Meshes, shape: Shape, bytes: &[u8]) {
        let mut rest = bytes;
        let [close, near, far] = [(); 3].map(|_| m.record(|m| m.carving(&mut rest)));
        let i = shape.0 as usize;
        (self.close[i], self.near[i], self.far[i]) = (close, near, far);
    }

    /// Whether each piece of this shape chooses by its own distance how finely it is drawn.
    pub fn is_carved(&self, shape: usize) -> bool {
        self.close[shape] != self.near[shape]
    }
}

#[derive(Default)]
pub struct Meshes {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
}

impl Meshes {
    /// The shapes every style starts with.
    pub fn common(&mut self) -> ShapeSet {
        let mut set = ShapeSet::default();
        set.define(self, Shape::BLOCK, block);
        set.define_far(self, Shape::BLOCK, plain_block);
        set.define(self, Shape::COLUMN, column);
        set.define(self, Shape::ARCH, arch);
        set.define(self, Shape::CRYSTAL, crystal);
        set
    }

    fn record(&mut self, build: impl FnOnce(&mut Meshes)) -> Range<u32> {
        let start = self.indices.len() as u32;
        build(self);
        start..self.indices.len() as u32
    }

    /// `inset` marks the axes along which the vertex is pulled in by the bevel; zero for none.
    /// `normal` is in the shape's own space, before it is stretched.
    pub fn vertex(&mut self, pos: Vec3, inset: Vec3, normal: Vec3) -> u32 {
        self.vertices.push(Vertex { pos: pos.into(), inset: inset.into(), normal: normal.into(), worn: [1.0, 0.5] });
        self.vertices.len() as u32 - 1
    }

    /// Reads one mesh written by `Carving::write` in `carve/stone.rs`, and leaves what comes after it.
    fn carving(&mut self, bytes: &mut &[u8]) {
        let mut take = |n: usize| {
            let (now, rest) = bytes.split_at(n);
            *bytes = rest;
            now
        };
        let count = |b: &[u8]| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize;
        let (corners, triangles) = (count(take(4)), count(take(4)));
        let first = self.vertices.len() as u32;
        for c in take(corners * 14).chunks_exact(14) {
            let n = |i: usize| i16::from_le_bytes([c[i * 2], c[i * 2 + 1]]) as f32 / 32767.0;
            self.vertices.push(Vertex {
                pos: [n(0), n(1), n(2)],
                inset: [0.0; 3],
                normal: [n(3), n(4), n(5)],
                worn: [c[12] as f32 / 255.0, c[13] as f32 / 255.0],
            });
        }
        self.indices.extend(take(triangles * 12).chunks_exact(4).map(|b| first + count(b) as u32));
    }

    /// Adds a triangle, wound so that it faces the way its vertices' normals do.
    pub fn tri(&mut self, a: u32, b: u32, c: u32) {
        // Give inset vertices a nominal bevel so that bevel triangles are not degenerate here.
        let p = |i: u32| {
            let v = self.vertices[i as usize];
            Vec3::from(v.pos) - Vec3::from(v.pos).signum() * Vec3::from(v.inset) * 0.1
        };
        let n = |i: u32| Vec3::from(self.vertices[i as usize].normal);
        let facing = (p(b) - p(a)).cross(p(c) - p(a)).dot(n(a) + n(b) + n(c));
        self.indices.extend(if facing >= 0.0 { [a, b, c] } else { [a, c, b] });
    }

    pub fn quad(&mut self, a: u32, b: u32, c: u32, d: u32) {
        self.tri(a, b, c);
        self.tri(a, c, d);
    }

    /// A flat-shaded polygon.
    pub fn flat(&mut self, points: &[Vec3], outward: Vec3) {
        let n = (points[1] - points[0]).cross(points[2] - points[0]).normalize();
        let n = if n.dot(outward) < 0.0 { -n } else { n };
        let ids: Vec<u32> = points.iter().map(|&p| self.vertex(p, Vec3::ZERO, n)).collect();
        for i in 1..ids.len() - 1 {
            self.tri(ids[0], ids[i], ids[i + 1]);
        }
    }
}

/// One corner of a shape's triangle, for anything that needs to touch what is drawn.
#[derive(Clone, Copy, Debug)]
pub struct Corner {
    /// Inside the box from -1 to 1.
    pub pos: Vec3,
    /// Axes along which it is pulled in by the bevel.
    pub inset: Vec3,
}

impl Corner {
    /// Where the corner of a piece of this half-size is, before it is turned. Must match `scene.vert`.
    pub fn place(&self, half: Vec3) -> Vec3 {
        let bevel = (0.22 * half.min_element()).min(0.45);
        self.pos * half - self.pos.signum() * self.inset * bevel
    }
}

/// The triangles of every shape slot of a style, exactly as they are drawn up close.
pub fn solid_shapes(style: Style) -> Vec<Vec<[Corner; 3]>> {
    let mut m = Meshes::default();
    let mut set = m.common();
    (look(style).shapes)(&mut m, &mut set);
    let corner = |i: u32| {
        let v = &m.vertices[i as usize];
        Corner { pos: v.pos.into(), inset: v.inset.into() }
    };
    let triangles = |r: &Range<u32>| -> Vec<[Corner; 3]> {
        m.indices[r.start as usize..r.end as usize].chunks(3).map(|t| [corner(t[0]), corner(t[1]), corner(t[2])]).collect()
    };
    set.near.iter().map(triangles).collect()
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

    fn place(v: &Vertex) -> Vec3 {
        Vec3::from(v.pos) - Vec3::from(v.pos).signum() * Vec3::from(v.inset) * 0.1
    }

    /// Every edge of a closed surface is crossed once in each direction. This catches holes and
    /// inside-out faces, which back-face culling would turn into missing walls.
    #[test]
    fn common_shapes_are_closed_and_face_outwards() {
        let mut m = Meshes::default();
        let set = m.common();
        let common = [Shape::BLOCK, Shape::COLUMN, Shape::ARCH, Shape::CRYSTAL].map(|s| s.0 as usize);
        for (i, r) in common.iter().flat_map(|&s| [(s, &set.near[s]), (s, &set.far[s])]) {
            // The crystal is open at the foot, which is always buried.
            check(&m, r, 1000.0, i != Shape::CRYSTAL.0 as usize, &format!("shape {i}"));
        }
    }

    fn check(m: &Meshes, r: &Range<u32>, fine: f32, closed: bool, name: &str) {
        let key = |i: u32| (place(&m.vertices[i as usize]) * fine).round().as_ivec3();
        let mut edges = std::collections::HashMap::new();
        let mut volume = 0.0;
        for t in m.indices[r.start as usize..r.end as usize].chunks(3) {
            let k = [key(t[0]), key(t[1]), key(t[2])];
            volume += k[0].as_dvec3().dot(k[1].as_dvec3().cross(k[2].as_dvec3()));
            for e in (0..3).filter(|&e| k[e] != k[(e + 1) % 3]) {
                *edges.entry((k[e], k[(e + 1) % 3])).or_insert(0) += 1;
            }
        }
        assert!(volume > 0.0, "{name} is inside out");
        for (&(a, b), n) in edges.iter().filter(|_| closed) {
            assert_eq!(edges.get(&(b, a)), Some(n), "{name} has a hole at {a} {b}");
        }
    }

    /// Statues are seen from all around, and from as near as you like.
    #[test]
    fn carved_figures_are_closed_and_come_in_three_sizes() {
        let mut m = Meshes::default();
        let mut set = m.common();
        (look(Style::PLAYED).shapes)(&mut m, &mut set);
        let carved: Vec<usize> = (0..Shape::COUNT).filter(|&s| set.is_carved(s)).collect();
        assert_eq!(carved.len(), 5, "three angels, a giant and a wing");
        for s in carved {
            let versions = [&set.close[s], &set.near[s], &set.far[s]];
            for (i, r) in versions.into_iter().enumerate() {
                check(&m, r, 32767.0, true, &format!("carved shape {s}, version {i}"));
            }
            assert!(versions.windows(2).all(|v| v[0].len() > v[1].len() * 2), "shape {s} does not get simpler far away");
        }
    }

    #[test]
    fn every_style_keeps_its_shapes_in_bounds_and_well_formed() {
        for style in Style::ALL {
            let mut m = Meshes::default();
            let mut set = m.common();
            (look(style).shapes)(&mut m, &mut set);
            for (slot, r) in set.near.iter().chain(&set.far).chain(&set.close).enumerate() {
                assert_eq!(r.len() % 3, 0);
                for &i in &m.indices[r.start as usize..r.end as usize] {
                    let v = &m.vertices[i as usize];
                    let size = Vec3::from(v.pos).abs().max_element();
                    assert!(size <= 1.001, "{style:?} slot {slot} reaches {size}");
                    let n = Vec3::from(v.normal).length();
                    assert!(n > 0.1 && n.is_finite(), "{style:?} slot {slot} has a bad normal");
                }
            }
        }
    }

    /// The generator and the renderer are separate crates, so check that they agree.
    #[test]
    fn every_shape_a_style_places_has_a_mesh() {
        use cubit_world::{generate, wanted, Edits, STADION};
        let spawn = glam::DVec3::new(5994.0 * STADION, 2.0, 0.0);
        for style in Style::ALL {
            let mut m = Meshes::default();
            let mut set = m.common();
            (look(style).shapes)(&mut m, &mut set);
            for id in wanted(spawn) {
                for (slot, r) in generate(style, id, &Edits::default()).ranges.iter().enumerate() {
                    assert!(r.is_empty() || !set.near[slot].is_empty(), "{style:?} has no mesh for slot {slot}");
                }
            }
        }
    }
}
