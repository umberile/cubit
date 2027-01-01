//! Looks for faces that fight: two pieces with a face in the same plane, one over the other, where both can
//! be seen. Which of them wins changes from pixel to pixel, and it flickers when you move.

use crate::meshes::{Meshes, ShapeSet};
use crate::styles::look;
use cubit_world::{Edits, Piece, Shape, Style, TIERS};
use glam::{IVec3, Vec2, Vec3};
use std::collections::{BTreeMap, HashMap};

/// Nearer than this they fight.
const APART: f32 = 0.0045;

struct Face {
    piece: usize,
    normal: Vec3,
    at: f32,
    /// In the plane, in metres.
    triangles: Vec<[Vec2; 3]>,
    low: Vec2,
    high: Vec2,
}

fn axes(n: Vec3) -> (Vec3, Vec3) {
    let a = if n.x.abs() > 0.7 { Vec3::Y } else { Vec3::X };
    let u = n.cross(a).normalize();
    (u, n.cross(u))
}

fn faces(m: &Meshes, set: &ShapeSet, piece: usize, p: &Piece, out: &mut Vec<Face>) {
    let range = &set.near[p.shape.0 as usize];
    let bevel = (0.22 * p.half.min_element()).min(0.45);
    let corner = |i: u32| {
        let v = &m.vertices[i as usize];
        let pos = Vec3::from(v.pos);
        p.pos + p.rot * (pos * p.half - pos.signum() * Vec3::from(v.inset) * bevel)
    };
    let mut planes: HashMap<[i32; 4], usize> = HashMap::new();
    for t in m.indices[range.start as usize..range.end as usize].chunks(3) {
        let [a, b, c] = [corner(t[0]), corner(t[1]), corner(t[2])];
        let n = (b - a).cross(c - a);
        if n.length() < 0.02 {
            continue;
        }
        let n = n.normalize();
        // The world is built at right angles. What is not is never in the same plane as something else.
        let Some(n) = [Vec3::X, Vec3::Y, Vec3::Z].into_iter().flat_map(|a| [a, -a]).find(|a| a.dot(n) > 0.99999) else { continue };
        let (u, v) = axes(n);
        let key = [(n.x * 9.0) as i32, (n.y * 9.0) as i32, (n.z * 9.0) as i32, (a.dot(n) * 100.0).round() as i32];
        let i = *planes.entry(key).or_insert_with(|| {
            out.push(Face { piece, normal: n, at: a.dot(n), triangles: Vec::new(), low: Vec2::MAX, high: Vec2::MIN });
            out.len() - 1
        });
        let flat = [a, b, c].map(|p| Vec2::new(p.dot(u), p.dot(v)));
        let f = &mut out[i];
        f.triangles.push(flat);
        (f.low, f.high) = flat.iter().fold((f.low, f.high), |(l, h), p| (l.min(*p), h.max(*p)));
    }
}

fn covers(f: &Face, p: Vec2) -> bool {
    f.triangles.iter().any(|t| {
        let side = |a: Vec2, b: Vec2| (b - a).perp_dot(p - a);
        let s = [side(t[0], t[1]), side(t[1], t[2]), side(t[2], t[0])];
        s.iter().all(|x| *x > 0.0) || s.iter().all(|x| *x < 0.0)
    })
}

/// Whether a place is inside something solid, or behind what hides it from everywhere.
fn buried(pieces: &[Piece], near: &[usize], p: Vec3) -> bool {
    near.iter().map(|i| &pieces[*i]).any(|b| {
        let q = (b.rot.inverse() * (p - b.pos)) / b.half;
        let inside = q.abs().max_element() < 1.0;
        match b.shape {
            Shape::BLOCK => inside,
            Shape::COLUMN => inside && q.x.hypot(q.z) < 0.98,
            _ => false,
        }
    })
}

/// Everything in a part of the city, and every pair of faces in it that fight: what they are, and where.
fn fights(style: Style, low: IVec3, high: IVec3) -> BTreeMap<String, (f32, usize, Vec3)> {
    let mut m = Meshes::default();
    let mut set = m.common();
    (look(style).shapes)(&mut m, &mut set);
    let (mut pieces, mut tiers) = (Vec::new(), Vec::new());
    for x in low.x..=high.x {
        for y in low.y..=high.y {
            for z in low.z..=high.z {
                let cell = IVec3::new(x, y, z);
                for tier in 0..TIERS.len() as u8 {
                    style.build_cell(cell, tier, (cell - low).as_vec3() * cubit_world::STADION as f32, &Edits::default(), &mut pieces);
                    tiers.resize(pieces.len(), tier);
                }
            }
        }
    }
    let mut all = Vec::new();
    for (i, p) in pieces.iter().enumerate().filter(|(_, p)| !set.is_carved(p.shape.0 as usize)) {
        faces(&m, &set, i, p, &mut all);
    }
    // By plane, to within twice as far as they can fight.
    let mut planes: HashMap<[i32; 4], Vec<usize>> = HashMap::new();
    let key = |f: &Face, step: i32| [f.normal.x as i32, f.normal.y as i32, f.normal.z as i32, (f.at / (2.0 * APART)).floor() as i32 + step];
    all.iter().enumerate().for_each(|(i, f)| planes.entry(key(f, 0)).or_default().push(i));
    let boxes: Vec<Vec3> = pieces.iter().map(Piece::extent).collect();
    let mut found: BTreeMap<String, (f32, usize, Vec3)> = BTreeMap::new();
    for (i, a) in all.iter().enumerate() {
        for j in [0, 1].into_iter().filter_map(|s| planes.get(&key(a, s))).flatten().copied() {
            let b = &all[j];
            if a.piece == b.piece || (key(a, 0) == key(b, 0) && j <= i) || (a.at - b.at).abs() > APART {
                continue;
            }
            let (lo, hi) = (a.low.max(b.low), a.high.min(b.high));
            if (hi - lo).min_element() < 0.02 {
                continue;
            }
            let (u, v) = axes(a.normal);
            let middle = u * (lo + hi).x / 2.0 + v * (lo + hi).y / 2.0 + a.normal * a.at;
            let reach = (hi - lo).length() / 2.0 + 0.5;
            let near: Vec<usize> = (0..pieces.len())
                .filter(|k| ((pieces[*k].pos - middle).abs() - boxes[*k]).max_element() < reach)
                .collect();
            const N: usize = 9;
            let (mut seen, mut place) = (0, Vec3::ZERO);
            for k in 0..N * N {
                let t = (Vec2::new((k % N) as f32, (k / N) as f32) + Vec2::new(0.53, 0.47)) / N as f32;
                let p = lo + (hi - lo) * t;
                let at = u * p.x + v * p.y + a.normal * (a.at.max(b.at) + 0.03);
                if covers(a, p) && covers(b, p) && !buried(&pieces, &near, at) {
                    seen += 1;
                    place = at;
                }
            }
            let area = (hi - lo).element_product() * seen as f32 / (N * N) as f32;
            if area > 0.004 {
                let name = |i: usize| (pieces[i].shape.0, pieces[i].material & 15, tiers[i]);
                let (mut x, mut y) = (name(a.piece), name(b.piece));
                if x > y {
                    std::mem::swap(&mut x, &mut y);
                }
                let e = found.entry(format!("{x:?} {y:?} facing {}", a.normal)).or_insert((0.0, 0, place));
                e.1 += 1;
                if area > e.0 {
                    (e.0, e.2) = (area, place);
                }
            }
        }
    }
    found
}

/// A hall from its gate to behind the first court, from the foundations to above the highest vault.
#[test]
fn no_two_faces_are_in_the_same_place() {
    let east = 5999;
    let found: Vec<String> = std::thread::scope(|s| {
        let ranges = [(0, 9), (10, 19), (20, 29), (30, 39)].into_iter().flat_map(|g| [(-9, -4), (-3, 2), (3, 8), (9, 14)].map(|y| (g, y)));
        let all: Vec<_> = ranges
            .map(|((from, to), (bottom, top))| {
                s.spawn(move || {
                    let (low, high) = (IVec3::new(east - to, bottom, -4), IVec3::new(east - from, top, 4));
                    let place = |at: Vec3| {
                        let inward = (to + 1) as f32 - at.x / 185.0;
                        format!("{inward:.3} stadia inward, {:.2} m up, {:.1} m across", at.y + bottom as f32 * 185.0, at.z - 740.0)
                    };
                    let found = fights(Style::PLAYED, low, high).into_iter();
                    // Less than that is a corner behind something.
                    found.filter(|(_, (area, ..))| *area > 0.5).map(|(k, (area, n, at))| format!("{k}: {n} times, {area:.2} m2, {}", place(at))).collect::<Vec<_>>()
                })
            })
            .collect();
        all.into_iter().flat_map(|t| t.join().unwrap()).collect()
    });
    assert!(found.is_empty(), "(shape, material, tier) of both:\n{}", found.join("\n"));
}

/// What stands under an arch ends under it, and does not stick out of its sides.
#[test]
fn no_column_stands_in_an_arch() {
    let mut m = Meshes::default();
    let mut set = m.common();
    (look(Style::PLAYED).shapes)(&mut m, &mut set);
    let (mut pieces, mut met) = (Vec::new(), 0);
    for cell in (0..32).flat_map(|g| (4..9).flat_map(move |y| (-2..=2).map(move |z| IVec3::new(5999 - g, y, z)))) {
        Style::PLAYED.build_cell(cell, 0, (cell - IVec3::X * 5967).as_vec3() * 185.0, &Edits::default(), &mut pieces);
    }
    // See `tenebrae.rs`: capitals and fluted shafts.
    for (a, arch) in pieces.iter().filter(|p| [18, 21].contains(&p.shape.0)).flat_map(|a| pieces.iter().filter(|p| p.shape == Shape::ARCH).map(move |b| (a, b))) {
        if ((a.pos - arch.pos).abs() - a.extent() - arch.extent()).max_element() > 0.0 {
            continue;
        }
        met += 1;
        let range = &set.near[a.shape.0 as usize];
        for i in &m.indices[range.start as usize..range.end as usize] {
            let p = a.pos + a.rot * (Vec3::from(m.vertices[*i as usize].pos) * a.half);
            let q = (arch.rot.inverse() * (p - arch.pos)) / arch.half;
            let r = q.x.hypot((q.y + 1.0) / 2.0);
            assert!(!(0.86..1.0).contains(&r) || q.y < -1.0 || q.z.abs() > 1.0, "shape {} reaches {r} of an arch at {:?}", a.shape.0, a.pos);
        }
    }
    assert!(met > 20, "only {met} under arches");
}
