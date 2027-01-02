//! What can be touched. The body collides with the very triangles that are drawn, in every style, so
//! there are no invisible walls and nothing to keep in step by hand.

use crate::body::{Body, FLAT};
use cubit_render::{solid_shapes, Corner};
use cubit_world::city::is_open;
use cubit_world::measure::{cell_at, cell_origin};
use cubit_world::{Edits, Kind, PartId, Piece, Shape, Style, STADION};
use glam::{DVec3, IVec3, Mat3, Quat, Vec3};
use std::collections::HashMap;
use std::sync::Arc;

/// Pieces are gathered this far around the body, in metres, and again once it has moved half as far.
const REACH: f32 = 12.0;

/// A shape's triangles in a tree of boxes, all inside -1..1.
struct Tree {
    nodes: Vec<Node>,
    triangles: Vec<[Corner; 3]>,
    /// The bevel moves corners by up to this much of the box, so searches look that much wider.
    slack: f32,
}

struct Node {
    min: Vec3,
    max: Vec3,
    /// A leaf holds `count` triangles from `first`. Otherwise its children are the next node and `first`.
    first: u32,
    count: u32,
}

impl Tree {
    fn new(mut triangles: Vec<[Corner; 3]>) -> Tree {
        let slack = if triangles.iter().flatten().any(|c| c.inset != Vec3::ZERO) { 0.23 } else { 0.0 };
        let mut nodes = Vec::new();
        let count = triangles.len();
        if count > 0 {
            split(&mut nodes, &mut triangles, 0, count);
        }
        Tree { nodes, triangles, slack }
    }

    fn search(&self, min: Vec3, max: Vec3, mut found: impl FnMut(&[Corner; 3])) {
        let (min, max) = (min - self.slack, max + self.slack);
        let mut stack = vec![0u32];
        while let Some(i) = stack.pop() {
            let Some(n) = self.nodes.get(i as usize) else { continue };
            if n.min.cmpgt(max).any() || n.max.cmplt(min).any() {
                continue;
            }
            if n.count == 0 {
                stack.extend([i + 1, n.first]);
                continue;
            }
            self.triangles[n.first as usize..(n.first + n.count) as usize].iter().for_each(&mut found);
        }
    }

    /// How many times `way` it takes from `from` to the nearest triangle, if that is less than `most`.
    /// Both are seen from inside a piece of this half-size.
    fn ray(&self, from: Vec3, way: Vec3, half: Vec3, mut most: f32) -> Option<f32> {
        let (start, step) = (from / half, (way / half).recip());
        let mut hit = None;
        let mut stack = vec![0u32];
        while let Some(i) = stack.pop() {
            let Some(n) = self.nodes.get(i as usize) else { continue };
            let (a, b) = ((n.min - self.slack - start) * step, (n.max + self.slack - start) * step);
            // Where the way is level, 0 times infinity is nothing, and `min` and `max` skip it.
            if a.min(b).max_element().max(0.0) > a.max(b).min_element().min(most) {
                continue;
            }
            if n.count == 0 {
                stack.extend([i + 1, n.first]);
                continue;
            }
            for t in &self.triangles[n.first as usize..(n.first + n.count) as usize] {
                if let Some(at) = pierce(from, way, t.map(|k| k.place(half))).filter(|at| *at < most) {
                    (most, hit) = (at, Some(at));
                }
            }
        }
        hit
    }
}

/// Where a line meets a triangle, from either side. After Möller and Trumbore.
fn pierce(from: Vec3, way: Vec3, [a, b, c]: [Vec3; 3]) -> Option<f32> {
    let (ab, ac, to) = (b - a, c - a, from - a);
    let p = way.cross(ac);
    let det = ab.dot(p);
    if det.abs() < 1e-9 {
        return None;
    }
    let u = to.dot(p) / det;
    let q = to.cross(ab);
    let v = way.dot(q) / det;
    let at = ac.dot(q) / det;
    (u >= 0.0 && v >= 0.0 && u + v <= 1.0 && at >= 0.0).then_some(at)
}

fn split(nodes: &mut Vec<Node>, triangles: &mut [[Corner; 3]], start: usize, end: usize) {
    let (mut min, mut max) = (Vec3::MAX, Vec3::MIN);
    for c in triangles[start..end].iter().flatten() {
        (min, max) = (min.min(c.pos), max.max(c.pos));
    }
    let at = nodes.len();
    nodes.push(Node { min, max, first: start as u32, count: (end - start) as u32 });
    if end - start <= 6 {
        return;
    }
    let axis = (0..3).max_by(|&a, &b| (max - min)[a].total_cmp(&(max - min)[b])).unwrap();
    let middle = |t: &[Corner; 3]| t[0].pos[axis] + t[1].pos[axis] + t[2].pos[axis];
    let half = (end - start) / 2;
    triangles[start..end].select_nth_unstable_by(half, |a, b| middle(a).total_cmp(&middle(b)));
    split(nodes, triangles, start, start + half);
    nodes[at].first = nodes.len() as u32;
    nodes[at].count = 0;
    split(nodes, triangles, start + half, end);
}

/// An upright capsule: the shape of a body.
#[derive(Clone, Copy, Debug)]
pub struct Capsule {
    /// Its lowest point.
    pub feet: DVec3,
    pub height: f32,
    pub radius: f32,
}

/// Where a capsule is pressed into something.
#[derive(Clone, Copy, Debug)]
pub struct Contact {
    /// Pointing out of the thing, towards the body.
    pub normal: Vec3,
    pub depth: f32,
}

struct Placed {
    /// Relative to `Solids::base`.
    pos: Vec3,
    extent: Vec3,
    half: Vec3,
    rot: Quat,
    shape: u8,
}

impl Placed {
    /// `origin` is the corner of the piece's cell.
    fn new(p: &Piece, origin: Vec3) -> Placed {
        Placed { pos: origin + p.pos, extent: p.extent(), half: p.half, rot: p.rot, shape: p.shape.0 }
    }

    /// Whether a place is at least this deep inside the box around it.
    fn holds(&self, at: Vec3, deep: f32) -> bool {
        (self.rot.conjugate() * (at - self.pos)).abs().cmple(self.half - deep).all()
    }
}

/// Why something cannot be changed just now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hindrance {
    /// You would lose the ground under your feet, or your hold.
    Standing,
    /// It would end up inside you.
    Between,
}

pub struct Solids {
    pub style: Style,
    pub edits: Arc<Edits>,
    shapes: Vec<Tree>,
    /// Pieces by the cell that owns them, relative to its corner. They can reach into other cells.
    cells: HashMap<(IVec3, u8), Vec<Piece>>,
    centre: Option<IVec3>,
    near: Vec<Placed>,
    base: DVec3,
    /// How often the body got behind the walls, which it never should.
    pub leaks: u32,
}

/// What is near somebody who is not you. Only what is loaded around you can be in it.
pub struct Surroundings {
    base: DVec3,
    near: Vec<Placed>,
}

impl Default for Surroundings {
    fn default() -> Surroundings {
        Surroundings { base: DVec3::INFINITY, near: Vec::new() }
    }
}

/// How far into solid cells styles carve their arches and steps, across and down, in metres. Past
/// this the plan itself pushes back, so that a crack in the walls is never a way out of the city.
const CARVED: DVec3 = DVec3::new(100.0, 20.0, 100.0);

/// The way back from behind the walls, or `None` where a body may be.
fn way_back(at: DVec3) -> Option<DVec3> {
    let cell = cell_at(at);
    if is_open(cell) {
        return None;
    }
    let mut best: Option<DVec3> = None;
    for i in 0..27 {
        let c = cell + IVec3::new(i % 3, i / 3 % 3, i / 9) - 1;
        if !is_open(c) {
            continue;
        }
        let low = cell_origin(c);
        let to = at.clamp(low, low + STADION) - at;
        let over = to - to.clamp(-CARVED, CARVED);
        if over == DVec3::ZERO {
            return None;
        }
        if best.is_none_or(|b| over.length_squared() < b.length_squared()) {
            best = Some(over);
        }
    }
    best
}

/// How far from its own cell a piece of each tier can reach: cells below, above and to the sides.
/// The tallest are the giants' wings, which belong to the cell at their feet.
const OVERHANG: [[i32; 3]; 3] = [[5, 2, 3], [2, 2, 1], [1, 1, 1]];

impl Solids {
    pub fn new(style: Style, edits: Arc<Edits>) -> Solids {
        let shapes = solid_shapes(style).into_iter().map(Tree::new).collect();
        Solids { style, edits, shapes, cells: HashMap::new(), centre: None, near: Vec::new(), base: DVec3::INFINITY, leaks: 0 }
    }

    fn gather(&mut self, at: DVec3) {
        if (at - self.base).abs().max_element() < REACH as f64 * 0.5 {
            return;
        }
        let cell = cell_at(at);
        if self.centre != Some(cell) {
            self.centre = Some(cell);
            let inside = |(c, tier): &(IVec3, u8)| {
                let [below, above, side] = OVERHANG[*tier as usize];
                let d = *c - cell;
                (-below..=above).contains(&d.y) && d.x.abs() <= side && d.z.abs() <= side
            };
            self.cells.retain(|k, _| inside(k));
            for (tier, [below, above, side]) in OVERHANG.into_iter().enumerate() {
                for y in -below..=above {
                    for z in -side..=side {
                        for x in -side..=side {
                            let key = (cell + IVec3::new(x, y, z), tier as u8);
                            self.cells.entry(key).or_insert_with(|| {
                                let mut pieces = Vec::new();
                                self.style.build_cell(key.0, key.1, Vec3::ZERO, &self.edits, &mut pieces);
                                pieces
                            });
                        }
                    }
                }
            }
        }
        self.base = at;
        let mut near = std::mem::take(&mut self.near);
        self.fill(at, &mut near);
        self.near = near;
    }

    /// Gathers every piece that is within reach of a place.
    fn fill(&self, at: DVec3, near: &mut Vec<Placed>) {
        near.clear();
        for ((c, _), pieces) in &self.cells {
            let origin = (cell_origin(*c) - at).as_vec3();
            for p in pieces {
                let pos = origin + p.pos;
                // A cheap test first: most pieces are nowhere near.
                if (pos.abs() - p.half.length()).max_element() > REACH {
                    continue;
                }
                let placed = Placed::new(p, origin);
                if (pos.abs() - placed.extent).max_element() <= REACH {
                    near.push(placed);
                }
            }
        }
    }

    /// The deepest place where somebody else overlaps something, and keeps their surroundings up to date.
    pub fn touch_other(&self, around: &mut Surroundings, body: &Capsule) -> Option<Contact> {
        if (body.feet - around.base).abs().max_element() > REACH as f64 * 0.4 {
            around.base = body.feet;
            self.fill(body.feet, &mut around.near);
        }
        self.press_from(around.base, &around.near, body, |_| true)
    }

    /// Whether nothing stands between two places.
    pub fn is_clear(&self, from: DVec3, to: DVec3) -> bool {
        let way = (to - from).as_vec3();
        let far = way.length();
        far < 0.01 || self.cast(from, way / far, far - 0.05).is_none()
    }

    /// The top of whatever is under a place, if that is no further down than `deep`.
    pub fn floor_under(&self, at: DVec3, deep: f32) -> Option<f64> {
        self.cast(at, Vec3::NEG_Y, deep).map(|(down, _)| at.y - down as f64)
    }

    /// The deepest place where the capsule overlaps something.
    pub fn touch(&mut self, body: &Capsule) -> Option<Contact> {
        self.touch_where(body, |_| true)
    }

    /// The same, counting only surfaces that push in certain directions.
    pub fn touch_where(&mut self, body: &Capsule, counts: impl Fn(Vec3) -> bool) -> Option<Contact> {
        self.gather(body.feet);
        if let Some(way) = way_back(body.feet) {
            self.leaks += 1;
            let depth = way.length() as f32;
            return Some(Contact { normal: way.as_vec3() / depth, depth });
        }
        self.press(&self.near, body, counts)
    }

    /// The deepest place where the capsule overlaps one of these pieces.
    fn press(&self, pieces: &[Placed], body: &Capsule, counts: impl Fn(Vec3) -> bool) -> Option<Contact> {
        self.press_from(self.base, pieces, body, counts)
    }

    /// The same for pieces that were gathered around another place.
    fn press_from(&self, base: DVec3, pieces: &[Placed], body: &Capsule, counts: impl Fn(Vec3) -> bool) -> Option<Contact> {
        let low = (body.feet - base).as_vec3() + Vec3::Y * body.radius;
        let high = low + Vec3::Y * (body.height - 2.0 * body.radius);
        let middle = (low + high) * 0.5;
        let size = Vec3::new(body.radius, body.height * 0.5, body.radius);
        let mut best: Option<Contact> = None;
        for p in pieces {
            if ((p.pos - middle).abs() - p.extent - size).max_element() > 0.0 {
                continue;
            }
            // The body's box, as seen from inside the piece.
            let turn = Mat3::from_quat(p.rot).transpose();
            let at = turn * (middle - p.pos);
            let wide = turn.x_axis.abs() * size.x + turn.y_axis.abs() * size.y + turn.z_axis.abs() * size.z;
            self.shapes[p.shape as usize].search((at - wide) / p.half, (at + wide) / p.half, |t| {
                let [a, b, c] = t.map(|k| p.pos + p.rot * k.place(p.half));
                let (on, of) = nearest(low, high, a, b, c);
                let apart = of - on;
                let distance = apart.length();
                if distance >= body.radius {
                    return;
                }
                let depth = body.radius - distance;
                if best.is_some_and(|k| k.depth >= depth) {
                    return;
                }
                let normal = if distance > 1e-5 { apart / distance } else { (b - a).cross(c - a).normalize_or(Vec3::Y) };
                if counts(normal) {
                    best = Some(Contact { normal, depth });
                }
            });
        }
        best
    }

    /// Whether a body stands on one of these pieces, or just above.
    fn carry(&self, pieces: &[Placed], body: &Capsule, flat: f32) -> bool {
        // Seen from much lower, an edge you stand on is beside you, and no longer under you.
        [0.05, 0.3].into_iter().any(|down| {
            let under = Capsule { feet: body.feet - DVec3::Y * down, ..*body };
            self.press(pieces, &under, |n| n.y > flat).is_some()
        })
    }

    /// What a look from `eye` along `way` falls on, if it is something that can be changed.
    pub fn aim(&self, eye: DVec3, way: Vec3, reach: f32) -> Option<PartId> {
        self.cast(eye, way, reach).map(|(_, id)| id).filter(|id| id.part != 0)
    }

    /// The first thing on the way, and how far it is.
    pub fn cast(&self, eye: DVec3, way: Vec3, reach: f32) -> Option<(f32, PartId)> {
        let (mut nearest, mut found) = (reach, None);
        for ((cell, _), pieces) in &self.cells {
            let origin = (cell_origin(*cell) - eye).as_vec3();
            for p in pieces {
                let to = origin + p.pos;
                let (along, size) = (to.dot(way), p.half.length());
                if along < -size || along > nearest + size || to.length_squared() - along * along > size * size {
                    continue;
                }
                let turn = p.rot.conjugate();
                let (from, way) = (turn * -to, turn * way);
                let mut hit = self.shapes[p.shape.0 as usize].ray(from, way, p.half, nearest);
                if hit.is_none() && Kind::of(p.part) == Some(Kind::Gatehouse) {
                    // You aim at a hole as if it were filled.
                    let at = -from.z / way.z;
                    let on = (from + way * at).abs();
                    hit = (at > 0.0 && at < nearest && on.x < p.half.x && on.y < p.half.y).then_some(at);
                }
                if let Some(at) = hit {
                    nearest = at;
                    found = Some((at, PartId { cell: *cell, part: p.part }));
                }
            }
        }
        found
    }

    /// Whether the body would suffer from a change in this cell.
    pub fn hindrance(&mut self, body: &Capsule, climbing: bool, edits: &Edits, cell: IVec3) -> Option<Hindrance> {
        self.gather(body.feet);
        let origin = (cell_origin(cell) - self.base).as_vec3();
        let build = |edits: &Edits| {
            let mut pieces = Vec::new();
            (0..3).for_each(|tier| self.style.build_cell(cell, tier, Vec3::ZERO, edits, &mut pieces));
            pieces.retain(|p| p.part != 0);
            pieces
        };
        let (old, new) = (build(&self.edits), build(edits));
        // What is there before and after does no harm.
        let only = |these: &[Piece], those: &[Piece]| -> Vec<Placed> {
            let same = |a: &Piece, b: &Piece| (a.pos, a.half, a.rot, a.shape) == (b.pos, b.half, b.rot, b.shape);
            these.iter().filter(|p| !those.iter().any(|q| same(p, q))).map(|p| Placed::new(p, origin)).collect()
        };
        let held = Capsule { radius: body.radius + 0.25, ..*body };
        let gone = only(&old, &new);
        if self.carry(&gone, body, 0.3) || climbing && self.press(&gone, &held, |_| true).is_some() {
            return Some(Hindrance::Standing);
        }
        let wide = Capsule { radius: body.radius + 0.5, ..*body };
        let come = only(&new, &old);
        // Inside of something large no side of it is near.
        let middle = (body.feet - self.base).as_vec3() + Vec3::Y * (body.height * 0.5);
        let inside = come.iter().any(|p| p.holds(middle, 0.0));
        (inside || self.press(&come, &wide, |_| true).is_some()).then_some(Hindrance::Between)
    }

    /// Whether a body may stay here: on something, not inside anything, and not deep in the stone
    /// between the halls.
    pub fn has_room(&mut self, body: &Capsule) -> bool {
        self.is_free(body) && self.carry(&self.near, body, 0.3)
    }

    /// The same for somebody who is in the air.
    pub fn is_free(&mut self, body: &Capsule) -> bool {
        let cell = cell_at(body.feet);
        let near = (0..27).any(|i| is_open(cell + IVec3::new(i % 3, i / 3 % 3, i / 9) - 1));
        // Ground that was written down in tenths of a millimetre may be a hair higher.
        let leaks = self.leaks;
        let fits = near && self.touch(body).is_none_or(|c| c.depth < 0.01);
        // Inside of a large stone no side of it is near. Near its bevel you may still be outside.
        let middle = (body.feet - self.base).as_vec3() + Vec3::Y * (body.height * 0.5);
        let inside = self.near.iter().any(|p| p.shape == Shape::BLOCK.0 && p.holds(middle, 0.25));
        // Asking is no leak.
        self.leaks = leaks;
        fits && !inside
    }

    /// The nearest height at which a body may stay, because no two styles have quite the same ground. It
    /// is only looked for close by, and as far down as is asked for. What is higher up is another place,
    /// like the top of a bridge.
    pub fn room_near(&mut self, feet: DVec3, down: f64) -> Option<DVec3> {
        // A hair higher, or the ground itself would be in the way.
        let body = |h: f64| Body::standing(feet + DVec3::Y * (h + 0.005)).capsule();
        if self.has_room(&body(0.0)) {
            return Some(body(0.0).feet);
        }
        let near = (1..=15).flat_map(|i| [0.1, -0.1].map(|step| step * i as f64));
        let heights = near.chain((16..).map(|i| -0.1 * i as f64).take_while(|h| *h >= -down));
        // Where you did not stand before, it has to be flat enough to stand on.
        heights.map(body).find(|b| self.is_free(b) && self.carry(&self.near, b, FLAT)).map(|b| b.feet)
    }

    /// Makes changes in these cells solid.
    pub fn change(&mut self, edits: &Arc<Edits>, cells: &[IVec3]) {
        self.edits = edits.clone();
        for ((cell, tier), pieces) in &mut self.cells {
            if cells.contains(cell) {
                pieces.clear();
                self.style.build_cell(*cell, *tier, Vec3::ZERO, edits, pieces);
            }
        }
        // Look around again before the next step.
        self.base = DVec3::INFINITY;
    }

    #[cfg(test)]
    pub fn counts(&self) -> (usize, usize) {
        (self.cells.values().map(Vec::len).sum(), self.near.len())
    }
}

/// The closest points of a triangle and a line from `p` to `q`, in that order.
fn nearest(p: Vec3, q: Vec3, a: Vec3, b: Vec3, c: Vec3) -> (Vec3, Vec3) {
    let normal = (b - a).cross(c - a);
    let (dp, dq) = ((p - a).dot(normal), (q - a).dot(normal));
    if dp * dq < 0.0 {
        // The line crosses the plane. If it does so inside the triangle, they meet.
        let x = p.lerp(q, dp / (dp - dq));
        let inside = [(a, b), (b, c), (c, a)].iter().all(|(s, e)| (*e - *s).cross(x - *s).dot(normal) >= 0.0);
        if inside {
            return (x, x);
        }
    }
    let ends = [p, q].map(|e| (on_triangle(e, a, b, c), e));
    let sides = [(a, b), (b, c), (c, a)].map(|(s, e)| between(s, e, p, q));
    ends.into_iter().chain(sides).min_by(|x, y| x.0.distance_squared(x.1).total_cmp(&y.0.distance_squared(y.1))).unwrap()
}

/// After Ericson, "Real-Time Collision Detection", 5.1.5.
fn on_triangle(p: Vec3, a: Vec3, b: Vec3, c: Vec3) -> Vec3 {
    let (ab, ac, ap) = (b - a, c - a, p - a);
    let (d1, d2) = (ab.dot(ap), ac.dot(ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return a;
    }
    let bp = p - b;
    let (d3, d4) = (ab.dot(bp), ac.dot(bp));
    if d3 >= 0.0 && d4 <= d3 {
        return b;
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        return a + ab * (d1 / (d1 - d3));
    }
    let cp = p - c;
    let (d5, d6) = (ab.dot(cp), ac.dot(cp));
    if d6 >= 0.0 && d5 <= d6 {
        return c;
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        return a + ac * (d2 / (d2 - d6));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && d4 - d3 >= 0.0 && d5 - d6 >= 0.0 {
        return b + (c - b) * ((d4 - d3) / ((d4 - d3) + (d5 - d6)));
    }
    let k = va + vb + vc;
    if k.abs() < 1e-20 {
        return a;
    }
    a + ab * (vb / k) + ac * (vc / k)
}

/// The closest points of two lines.
fn between(a: Vec3, b: Vec3, p: Vec3, q: Vec3) -> (Vec3, Vec3) {
    let (d1, d2, r) = (b - a, q - p, a - p);
    let (l1, l2, f) = (d1.length_squared().max(1e-12), d2.length_squared().max(1e-12), d2.dot(r));
    let (c, k) = (d1.dot(r), d1.dot(d2));
    let crossing = l1 * l2 - k * k;
    let mut s = if crossing > 1e-9 * l1 * l2 { ((k * f - c * l2) / crossing).clamp(0.0, 1.0) } else { 0.0 };
    let mut t = (k * s + f) / l2;
    if !(0.0..=1.0).contains(&t) {
        t = t.clamp(0.0, 1.0);
        s = ((k * t - c) / l1).clamp(0.0, 1.0);
    }
    (a + d1 * s, p + d2 * t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nearest_points_agree_with_brute_force() {
        let mut n = 7u32;
        let mut random = || {
            n = n.wrapping_mul(1664525).wrapping_add(1013904223);
            (n >> 8) as f32 / (1 << 24) as f32 * 2.0 - 1.0
        };
        let mut point = || Vec3::new(random(), random(), random());
        for _ in 0..200 {
            let [p, q, a, b, c] = std::array::from_fn(|_| point());
            let (on, of) = nearest(p, q, a, b, c);
            let found = on.distance(of);
            let mut best = f32::MAX;
            for i in 0..=40 {
                let x = p.lerp(q, i as f32 / 40.0);
                for j in 0..=40 {
                    for k in 0..=40 - j {
                        let y = a + (b - a) * (j as f32 / 40.0) + (c - a) * (k as f32 / 40.0);
                        best = best.min(x.distance(y));
                    }
                }
            }
            assert!(found <= best + 1e-4 && best - found < 0.06, "{found} against {best}");
        }
    }
}
