//! From a distance field to a mesh: a fine skin first, then as few triangles as will do, and for every
//! corner that is left the exact slope of the stone, how open it is, and whether it is an edge.
//!
//! This runs while the game is built, so it can take its time.

use glam::{DMat3, DVec3, IVec3, Vec3};
use std::collections::{BinaryHeap, HashMap, HashSet};
use std::io::Write;
use std::thread;

/// Negative inside. Must not grow faster than the way one goes, or parts of it are missed.
pub trait Field: Fn(Vec3) -> f32 + Sync {}
impl<F: Fn(Vec3) -> f32 + Sync> Field for F {}

/// Where the grid is fine and where it is not, along one axis.
pub struct Axis(Vec<f32>);

impl Axis {
    /// From `from` to `to` in steps of `coarse`, but of `fine` between `a` and `b`. The steps before and after
    /// that are for the air around the figure.
    pub fn new(from: f32, to: f32, coarse: f32, [a, b]: [f32; 2], fine: f32) -> Axis {
        let mut at = vec![from - coarse * 2.0, from - coarse, from];
        while *at.last().unwrap() < to {
            let x = *at.last().unwrap();
            // The step changes slowly, so that no triangle is long and thin.
            let away = (a - x).max(x - b).max(0.0);
            at.push(x + (fine + away * 0.25).min(coarse));
        }
        at.push(at.last().unwrap() + coarse);
        Axis(at)
    }
}

#[derive(Clone, Copy)]
pub struct Corner {
    pub at: Vec3,
    pub normal: Vec3,
    /// How much of the sky it sees, 0 to 1.
    pub open: f32,
    /// 0 in a crease, 0.5 where it is flat, 1 on an edge.
    pub edge: f32,
}

#[derive(Clone)]
pub struct Skin {
    /// How big things are, compared with a figure of 8 units.
    scale: f32,
    points: Vec<Vec3>,
    triangles: Vec<[u32; 3]>,
}

const WORKERS: usize = 4;

/// The skin of a field. Whole blocks that are nowhere near it are not looked into.
pub fn quarry(axes: [Axis; 3], field: &impl Field) -> Skin {
    const BLOCK: usize = 6;
    let n = [0, 1, 2].map(|i: usize| axes[i].0.len());
    let corner = |i: usize, j: usize, k: usize| Vec3::new(axes[0].0[i], axes[1].0[j], axes[2].0[k]);
    let mut values = vec![1.0f32; n[0] * n[1] * n[2]];
    let layer = n[0] * n[2];
    thread::scope(|s| {
        let mut slabs: Vec<Vec<(usize, &mut [f32])>> = (0..WORKERS).map(|_| Vec::new()).collect();
        for (i, slab) in values.chunks_mut(layer * BLOCK).enumerate() {
            slabs[i % WORKERS].push((i * BLOCK, slab));
        }
        for mine in slabs {
            s.spawn(move || {
                for (j0, slab) in mine {
                    let tall = slab.len() / layer;
                    for k0 in (0..n[2]).step_by(BLOCK) {
                        for i0 in (0..n[0]).step_by(BLOCK) {
                            let (i1, j1, k1) = ((i0 + BLOCK).min(n[0]), j0 + tall, (k0 + BLOCK).min(n[2]));
                            let (lo, hi) = (corner(i0, j0, k0), corner(i1 - 1, j1 - 1, k1 - 1));
                            let mid = field((lo + hi) / 2.0);
                            let sure = mid.abs() > lo.distance(hi) * 0.62 + 0.02;
                            for j in j0..j1 {
                                for k in k0..k1 {
                                    for i in i0..i1 {
                                        let value = if sure { mid } else { field(corner(i, j, k)) };
                                        // Whatever is too big for the grid ends there, and is closed.
                                        let air = [i, j, k].into_iter().zip([n[0], n[1], n[2]]).any(|(i, n)| i < 2 || i + 1 == n);
                                        slab[((j - j0) * n[2] + k) * n[0] + i] = if air { value.max(0.01) } else { value };
                                    }
                                }
                            }
                        }
                    }
                }
            });
        }
    });
    weave(n, corner, &values, field)
}

/// One point in every cell the surface goes through, where the planes meet that touch it on the edges of
/// the cell. So a crease stays a crease. After Ju, Losasso, Schaefer and Warren.
fn weave(n: [usize; 3], corner: impl Fn(usize, usize, usize) -> Vec3 + Sync, values: &[f32], field: &impl Field) -> Skin {
    let index = |i: usize, j: usize, k: usize| (j * n[2] + k) * n[0] + i;
    const STEPS: [[usize; 3]; 3] = [[1, 0, 0], [0, 1, 0], [0, 0, 1]];
    // Every edge of the grid that the surface crosses: where, and how it lies there.
    struct Crossing {
        cell: [usize; 3],
        axis: usize,
        at: Vec3,
        normal: Vec3,
        outward: bool,
    }
    let rows: Vec<usize> = (1..n[1] - 1).collect();
    let crossings: Vec<Crossing> = thread::scope(|s| {
        let parts: Vec<_> = rows
            .chunks(rows.len().div_ceil(WORKERS * 4))
            .map(|rows| {
                let corner = &corner;
                s.spawn(move || {
                    let mut out = Vec::new();
                    for &j in rows {
                        for k in 1..n[2] - 1 {
                            for i in 1..n[0] - 1 {
                                let a = values[index(i, j, k)];
                                for (axis, [di, dj, dk]) in STEPS.into_iter().enumerate() {
                                    let b = values[index(i + di, j + dj, k + dk)];
                                    if (a < 0.0) == (b < 0.0) {
                                        continue;
                                    }
                                    let (p, q) = (corner(i, j, k), corner(i + di, j + dj, k + dk));
                                    let (mut lo, mut hi, mut fl, mut fh) = (0.0f32, 1.0f32, a, b);
                                    for _ in 0..2 {
                                        let t = (lo + (hi - lo) * fl / (fl - fh)).clamp(0.001, 0.999);
                                        let f = field(p.lerp(q, t));
                                        if (f < 0.0) == (fl < 0.0) { (lo, fl) = (t, f) } else { (hi, fh) = (t, f) }
                                    }
                                    let at = p.lerp(q, lo + (hi - lo) * fl / (fl - fh));
                                    let normal = slope(field, at, 0.003 * p.distance(q) / 0.02).normalize_or(Vec3::Y);
                                    out.push(Crossing { cell: [i, j, k], axis, at, normal, outward: a < 0.0 });
                                }
                            }
                        }
                    }
                    out
                })
            })
            .collect();
        parts.into_iter().flat_map(|p| p.join().unwrap()).collect()
    });
    // The four cells around each of them.
    let beside = |c: &Crossing| {
        let (u, v) = ((c.axis + 1) % 3, (c.axis + 2) % 3);
        [[0, 0], [1, 0], [1, 1], [0, 1]].map(|[a, b]| {
            let mut cell = c.cell;
            cell[u] -= a;
            cell[v] -= b;
            index(cell[0], cell[1], cell[2])
        })
    };
    struct Meeting {
        sum: DVec3,
        count: f64,
        planes: Quadric,
    }
    let mut number: HashMap<usize, u32> = HashMap::with_capacity(crossings.len());
    let mut meetings: Vec<(usize, Meeting)> = Vec::new();
    let mut triangles = Vec::with_capacity(crossings.len() * 2);
    for c in &crossings {
        let q = beside(c).map(|cell| {
            let id = *number.entry(cell).or_insert_with(|| {
                meetings.push((cell, Meeting { sum: DVec3::ZERO, count: 0.0, planes: Quadric::default() }));
                meetings.len() as u32 - 1
            });
            let m = &mut meetings[id as usize].1;
            m.sum += c.at.as_dvec3();
            m.count += 1.0;
            m.planes.add(&Quadric::plane(c.normal.as_dvec3(), c.at.as_dvec3(), 1.0));
            id
        });
        let [a, b, c, d] = if c.outward { q } else { [q[3], q[2], q[1], q[0]] };
        triangles.extend([[a, b, c], [a, c, d]]);
    }
    let points = meetings
        .iter()
        .map(|(cell, m)| {
            let middle = m.sum / m.count;
            let (i, k, j) = (cell % n[0], cell / n[0] % n[2], cell / n[0] / n[2]);
            let (lo, hi) = (corner(i, j, k).as_dvec3(), corner(i + 1, j + 1, k + 1).as_dvec3());
            m.planes.meet(middle).clamp(lo, hi).as_vec3()
        })
        .collect();
    Skin { scale: 1.0, points, triangles }
}

fn slope(field: &impl Field, p: Vec3, e: f32) -> Vec3 {
    let d = |a: Vec3| field(p + a * e) - field(p - a * e);
    Vec3::new(d(Vec3::X), d(Vec3::Y), d(Vec3::Z)) / (2.0 * e)
}

impl Skin {
    pub fn scaled(self, scale: f32) -> Skin {
        Skin { scale, ..self }
    }

    /// Without the bubbles that are closed off inside, where nobody will ever look.
    pub fn solid(mut self) -> Skin {
        let mut part: Vec<u32> = (0..self.points.len() as u32).collect();
        fn first(part: &mut [u32], mut i: u32) -> u32 {
            while part[i as usize] != i {
                part[i as usize] = part[part[i as usize] as usize];
                i = part[i as usize];
            }
            i
        }
        for t in &self.triangles {
            for v in &t[1..] {
                let (a, b) = (first(&mut part, t[0]), first(&mut part, *v));
                part[b as usize] = a;
            }
        }
        // The skin of a bubble faces inwards, so its volume is less than nothing.
        let mut volume = vec![0.0f64; self.points.len()];
        for t in &self.triangles {
            let [a, b, c] = t.map(|i| self.points[i as usize].as_dvec3());
            volume[first(&mut part, t[0]) as usize] += a.dot(b.cross(c));
        }
        self.triangles.retain(|t| volume[first(&mut part, t[0]) as usize] > 0.0);
        self
    }

    /// Down to about `count` triangles, by giving up the edge that changes the least, again and again.
    /// After Garland and Heckbert.
    pub fn cut_down(&self, count: usize) -> Skin {
        let mut points: Vec<DVec3> = self.points.iter().map(|p| p.as_dvec3()).collect();
        let mut triangles = self.triangles.clone();
        let mut errors = vec![Quadric::default(); points.len()];
        let mut around: Vec<Vec<u32>> = vec![Vec::new(); points.len()];
        for (i, t) in triangles.iter().enumerate() {
            let [a, b, c] = t.map(|i| points[i as usize]);
            let n = (b - a).cross(c - a);
            let area = n.length();
            let plane = Quadric::plane(n / area.max(1e-18), a, area);
            for v in t {
                errors[*v as usize].add(&plane);
                around[*v as usize].push(i as u32);
            }
        }
        let mut version = vec![0u32; points.len()];
        let mut heap = BinaryHeap::new();
        let offer = |heap: &mut BinaryHeap<Offer>, points: &[DVec3], errors: &[Quadric], version: &[u32], a: u32, b: u32| {
            let (pa, pb) = (points[a as usize], points[b as usize]);
            let mut q = errors[a as usize];
            q.add(&errors[b as usize]);
            let middle = (pa + pb) / 2.0;
            let best = q.best(middle).filter(|p| p.distance(middle) < pa.distance(pb) * 2.0);
            let choices = [best, Some(middle), Some(pa), Some(pb)];
            let (cost, to) = choices.into_iter().flatten().map(|p| (q.at(p), p)).min_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
            // Of two edges that cost nothing, the shorter.
            let cost = cost.max(0.0) + 1e-9 * pa.distance_squared(pb);
            heap.push(Offer { cost, a, b, to, versions: [version[a as usize], version[b as usize]] });
        };
        let mut seen = HashSet::new();
        for t in &triangles {
            for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                if seen.insert((a.min(b), a.max(b))) {
                    offer(&mut heap, &points, &errors, &version, a.min(b), a.max(b));
                }
            }
        }
        drop(seen);
        let mut left = triangles.len();
        // How far a triangle may turn. What is refused is asked for again when nothing else is left, and
        // only then may they turn further.
        let mut limits = [0.35, 0.1, 0.1, -0.3, -0.3].into_iter();
        let mut limit = 0.35;
        let mut refused: Vec<(u32, u32)> = Vec::new();
        while left > count {
            let Some(Offer { a, b, to, versions, .. }) = heap.pop() else {
                let Some(next) = limits.next() else { break };
                limit = next;
                for (a, b) in std::mem::take(&mut refused) {
                    if version[a as usize] != u32::MAX && version[b as usize] != u32::MAX {
                        offer(&mut heap, &points, &errors, &version, a, b);
                    }
                }
                continue;
            };
            if versions != [version[a as usize], version[b as usize]] {
                continue;
            }
            let beside = |v: u32| -> HashSet<u32> {
                around[v as usize].iter().flat_map(|t| triangles[*t as usize]).filter(|w| *w != v).collect()
            };
            let (near_a, near_b) = (beside(a), beside(b));
            // More than two in common, and the skin would touch itself.
            if near_a.intersection(&near_b).count() != 2 {
                refused.push((a, b));
                continue;
            }
            let turns = |v: u32, other: u32| {
                around[v as usize].iter().map(|t| triangles[*t as usize]).filter(|t| !t.contains(&other)).any(|t| {
                    let old = t.map(|i| points[i as usize]);
                    let new = t.map(|i| if i == v { to } else { points[i as usize] });
                    let n = |p: [DVec3; 3]| (p[1] - p[0]).cross(p[2] - p[0]);
                    let (m, n) = (n(old), n(new));
                    let long = (new[1] - new[0]).length_squared().max((new[2] - new[0]).length_squared());
                    m.dot(n) < limit * m.length() * n.length() || n.length() < 0.02 * long
                })
            };
            if turns(a, b) || turns(b, a) {
                refused.push((a, b));
                continue;
            }
            points[a as usize] = to;
            let gone = errors[b as usize];
            errors[a as usize].add(&gone);
            for t in std::mem::take(&mut around[b as usize]) {
                let tri = &mut triangles[t as usize];
                if tri.contains(&a) {
                    let tri = *tri;
                    for v in tri {
                        around[v as usize].retain(|x| *x != t);
                    }
                    triangles[t as usize] = [u32::MAX; 3];
                    left -= 1;
                } else {
                    for v in tri.iter_mut().filter(|v| **v == b) {
                        *v = a;
                    }
                    around[a as usize].push(t);
                }
            }
            version[a as usize] += 1;
            version[b as usize] = u32::MAX;
            let near: HashSet<u32> = around[a as usize].iter().flat_map(|t| triangles[*t as usize]).filter(|w| *w != a).collect();
            let mut near: Vec<u32> = near.into_iter().collect();
            near.sort();
            for w in near {
                offer(&mut heap, &points, &errors, &version, a.min(w), a.max(w));
            }
        }
        let mut new = HashMap::new();
        let mut out = Skin { scale: self.scale, points: Vec::new(), triangles: Vec::new() };
        for t in triangles.iter().filter(|t| t[0] != u32::MAX) {
            out.triangles.push(t.map(|i| {
                *new.entry(i).or_insert_with(|| {
                    out.points.push(points[i as usize].as_vec3());
                    out.points.len() as u32 - 1
                })
            }));
        }
        out
    }

    /// Looks around from every corner. `far` is how far stone can take light away.
    pub fn finish(&self, field: &impl Field, far: f32) -> Carving {
        const RAYS: usize = 28;
        let look = |p: Vec3| {
            let normal = slope(field, p, 0.007 * self.scale).normalize_or(Vec3::Y);
            let t = normal.any_orthonormal_vector();
            let b = normal.cross(t);
            let mut open = 0.0;
            for i in 0..RAYS {
                let r = ((i as f32 + 0.5) / RAYS as f32).sqrt();
                let (s, c) = (i as f32 * 2.399_963).sin_cos();
                let way = (t * c + b * s) * r + normal * (1.0 - r * r).sqrt();
                let (mut at, mut light) = (0.03 * self.scale, 1.0f32);
                for _ in 0..24 {
                    let d = field(p + normal * 0.012 * self.scale + way * at);
                    if d < 0.002 * self.scale {
                        // What is far away takes less.
                        light = (at / far).min(1.0).powi(2) * 0.8;
                        break;
                    }
                    at += d.max(0.015 * self.scale);
                    if at > far {
                        break;
                    }
                }
                open += light;
            }
            let e = 0.022 * self.scale;
            let sum: f32 = Vec3::AXES.iter().map(|a| field(p + *a * e) + field(p - *a * e)).sum();
            let bend = (sum - 6.0 * field(p)) / (e * e) * self.scale;
            Corner { at: p, normal, open: open / RAYS as f32, edge: (0.5 + bend * 0.022).clamp(0.0, 1.0) }
        };
        let size = self.points.len().div_ceil(WORKERS * 4).max(1);
        let corners = thread::scope(|s| {
            let parts: Vec<_> = self.points.chunks(size).map(|part| s.spawn(|| part.iter().map(|p| look(*p)).collect::<Vec<_>>())).collect();
            parts.into_iter().flat_map(|p| p.join().unwrap()).collect()
        });
        self.crease(field, corners)
    }

    /// Where stone has an edge or a crease, each side of it gets a slope of its own.
    fn crease(&self, field: &impl Field, flat: Vec<Corner>) -> Carving {
        let size = self.triangles.len().div_ceil(WORKERS * 4).max(1);
        let slopes: Vec<[Vec3; 3]> = thread::scope(|s| {
            let one = |t: &[u32; 3]| {
                let p = t.map(|i| self.points[i as usize]);
                let middle = (p[0] + p[1] + p[2]) / 3.0;
                // Seen from a little way into the triangle.
                p.map(|p| slope(field, p.lerp(middle, 0.22), 0.005 * self.scale).normalize_or(Vec3::Y))
            };
            let parts: Vec<_> = self.triangles.chunks(size).map(|part| s.spawn(move || part.iter().map(one).collect::<Vec<_>>())).collect();
            parts.into_iter().flat_map(|p| p.join().unwrap()).collect()
        });
        let mut around: Vec<Vec<(usize, usize)>> = vec![Vec::new(); self.points.len()];
        for (i, t) in self.triangles.iter().enumerate() {
            (0..3).for_each(|k| around[t[k] as usize].push((i, k)));
        }
        let (mut corners, mut triangles) = (Vec::new(), self.triangles.clone());
        for (v, users) in around.iter().enumerate() {
            // Sides that lie nearly the same way are one.
            let mut sides: Vec<(Vec3, Vec3, u32)> = Vec::new();
            for (i, k) in users {
                let n = slopes[*i][*k];
                let side = sides.iter_mut().find(|s| s.0.dot(n) > 0.80);
                let id = match side {
                    Some(s) => {
                        s.1 += n;
                        s.2
                    }
                    None => {
                        corners.push(flat[v]);
                        sides.push((n, n, corners.len() as u32 - 1));
                        corners.len() as u32 - 1
                    }
                };
                triangles[*i][*k] = id;
            }
            for (_, sum, id) in sides {
                corners[id as usize].normal = sum.normalize_or(Vec3::Y);
            }
        }
        Carving { corners, triangles }
    }
}

pub struct Carving {
    pub corners: Vec<Corner>,
    pub triangles: Vec<[u32; 3]>,
}

impl Carving {
    /// As `Meshes::carving` in src/meshes.rs reads it. `middle` and `half` are the box it fills.
    pub fn write(&self, out: &mut impl Write, middle: Vec3, half: Vec3) -> std::io::Result<()> {
        out.write_all(&(self.corners.len() as u32).to_le_bytes())?;
        out.write_all(&(self.triangles.len() as u32).to_le_bytes())?;
        for c in &self.corners {
            let p = ((c.at - middle) / half).clamp(Vec3::NEG_ONE, Vec3::ONE);
            // In the space of the box, so that it comes out right at the size it was carved for.
            let n = (c.normal * half).normalize();
            for v in p.to_array().into_iter().chain(n.to_array()) {
                out.write_all(&((v * 32767.0).round() as i16).to_le_bytes())?;
            }
            out.write_all(&[(c.open * 255.0).round() as u8, (c.edge * 255.0).round() as u8])?;
        }
        for i in self.triangles.iter().flatten() {
            out.write_all(&i.to_le_bytes())?;
        }
        Ok(())
    }
}

/// The sum of squared distances to some planes.
#[derive(Clone, Copy, Default)]
struct Quadric {
    a: [f64; 6],
    b: DVec3,
    c: f64,
}

impl Quadric {
    fn plane(n: DVec3, p: DVec3, weight: f64) -> Quadric {
        let d = -n.dot(p);
        let w = weight;
        Quadric { a: [n.x * n.x * w, n.x * n.y * w, n.x * n.z * w, n.y * n.y * w, n.y * n.z * w, n.z * n.z * w], b: n * d * w, c: d * d * w }
    }

    fn add(&mut self, o: &Quadric) {
        self.a.iter_mut().zip(o.a).for_each(|(a, b)| *a += b);
        self.b += o.b;
        self.c += o.c;
    }

    fn matrix(&self) -> DMat3 {
        let [xx, xy, xz, yy, yz, zz] = self.a;
        DMat3::from_cols(DVec3::new(xx, xy, xz), DVec3::new(xy, yy, yz), DVec3::new(xz, yz, zz))
    }

    fn at(&self, p: DVec3) -> f64 {
        p.dot(self.matrix() * p) + 2.0 * self.b.dot(p) + self.c
    }

    /// The place nearest to all planes, and of those that are equally good the one closest to `near`.
    fn meet(&self, near: DVec3) -> DVec3 {
        let pull = 0.05 * (self.a[0] + self.a[3] + self.a[5]);
        let m = self.matrix() + DMat3::from_diagonal(DVec3::splat(pull));
        let p = m.inverse() * (near * pull - self.b);
        if p.is_finite() { p } else { near }
    }

    fn best(&self, near: DVec3) -> Option<DVec3> {
        let m = self.matrix();
        let size = (self.a[0] + self.a[3] + self.a[5]) / 3.0;
        // Where the stone is flat, any place on it would do. A little pull keeps it where it was.
        let pull = size * 1e-3 + 1e-12;
        let m = m + DMat3::from_diagonal(DVec3::splat(pull));
        let p = m.inverse() * (near * pull - self.b);
        p.is_finite().then_some(p)
    }
}

struct Offer {
    cost: f64,
    a: u32,
    b: u32,
    to: DVec3,
    versions: [u32; 2],
}

impl PartialEq for Offer {
    fn eq(&self, o: &Offer) -> bool {
        self.cmp(o).is_eq()
    }
}
impl Eq for Offer {}
impl PartialOrd for Offer {
    fn partial_cmp(&self, o: &Offer) -> Option<std::cmp::Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for Offer {
    fn cmp(&self, o: &Offer) -> std::cmp::Ordering {
        o.cost.total_cmp(&self.cost).then_with(|| (o.a, o.b).cmp(&(self.a, self.b)))
    }
}

/// A random number from 0 to 1 that belongs to a place.
pub fn hash(p: IVec3) -> f32 {
    let mut h = (p.x as u32).wrapping_mul(0x8da6_b343) ^ (p.y as u32).wrapping_mul(0xd816_3841) ^ (p.z as u32).wrapping_mul(0xcb1a_b31f);
    h = (h ^ h >> 15).wrapping_mul(0x2c1b_3c6d);
    h = (h ^ h >> 12).wrapping_mul(0x297a_2d39);
    (h ^ h >> 15) as f32 / u32::MAX as f32
}
