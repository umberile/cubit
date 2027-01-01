//! Sculpture: solids described as distance fields, negative inside, and skinned with triangles. Parts
//! of a body grow out of one another that way, instead of being stuck together.

use glam::Vec3;

pub fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The union of two bodies, with the seam filled over a width `k`.
pub fn join(a: f32, b: f32, k: f32) -> f32 {
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.min(b) - h * h * k * 0.25
}

/// A limb: a round bar from `a` to `b` whose radius goes from `ra` to `rb`.
pub fn limb(p: Vec3, a: Vec3, b: Vec3, ra: f32, rb: f32) -> f32 {
    let d = b - a;
    let t = ((p - a).dot(d) / d.length_squared()).clamp(0.0, 1.0);
    p.distance(a + d * t) - (ra + (rb - ra) * t)
}

/// Skins `field` with quads. `corner` places the corners of a grid of `cuts` cells, and the field has to
/// be at least zero around the outside of it. `fine` is the distance over which slopes are measured.
/// `vertex` is given a position and the direction outwards, and returns a number for `quad` to use. The
/// corners of a quad run counter-clockwise, seen from outside.
pub fn skin(
    cuts: [usize; 3],
    corner: impl Fn(usize, usize, usize) -> Vec3,
    field: impl Fn(Vec3) -> f32,
    fine: f32,
    vertex: &mut dyn FnMut(Vec3, Vec3) -> u32,
    mut quad: impl FnMut([u32; 4]),
) {
    let [nx, ny, nz] = cuts.map(|n| n + 1);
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
        let d = |e: Vec3| field(p + e) - field(p - e);
        Vec3::new(d(Vec3::X * fine), d(Vec3::Y * fine), d(Vec3::Z * fine)).normalize_or(Vec3::Y)
    };
    // One vertex in every cell the surface passes through, in the middle of where it crosses the
    // cell's edges.
    let mut made = vec![u32::MAX; nx * ny * nz];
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
                    made[index(i, j, k)] = vertex(p, normal(p));
                }
            }
        }
    }
    // One quad around every edge of the grid that the surface crosses.
    let mut put = |[a, b, c, d]: [u32; 4], forward: bool| quad(if forward { [a, b, c, d] } else { [d, c, b, a] });
    for j in 1..ny - 1 {
        for k in 1..nz - 1 {
            for i in 1..nx - 1 {
                let here = values[index(i, j, k)] < 0.0;
                let v = |dx: usize, dy: usize, dz: usize| made[index(i - dx, j - dy, k - dz)];
                if here != (values[index(i + 1, j, k)] < 0.0) {
                    put([v(0, 0, 0), v(0, 1, 0), v(0, 1, 1), v(0, 0, 1)], here);
                }
                if here != (values[index(i, j + 1, k)] < 0.0) {
                    put([v(0, 0, 0), v(1, 0, 0), v(1, 0, 1), v(0, 0, 1)], !here);
                }
                if here != (values[index(i, j, k + 1)] < 0.0) {
                    put([v(0, 0, 0), v(1, 0, 0), v(1, 1, 0), v(0, 1, 0)], here);
                }
            }
        }
    }
}
