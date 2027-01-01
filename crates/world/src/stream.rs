//! Splitting the city into chunks, and deciding which ones to have in memory.

use crate::city::sees;
use crate::edits::Edits;
use crate::measure::{cell_at, cell_origin, CELL, STADION};
use crate::piece::{Piece, Shape};
use crate::styles::Style;
use glam::{DVec3, IVec3, Vec3};
use std::ops::Range;

/// One level of detail.
pub struct Tier {
    /// Chunk edge, in cells.
    pub cells: i32,
    /// Pieces of this tier have shrunk away to nothing by this distance, in metres.
    pub radius: f64,
}

pub const TIERS: [Tier; 3] = [
    Tier { cells: 8, radius: 12_000.0 },
    Tier { cells: 2, radius: 2_600.0 },
    Tier { cells: 1, radius: 650.0 },
];

/// Chunks are kept a little past the distance they load at, so standing on a boundary is calm.
pub const KEEP: f64 = 1.12;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ChunkId {
    pub tier: u8,
    pub coord: IVec3,
}

impl ChunkId {
    pub fn first_cell(self) -> IVec3 {
        self.coord * TIERS[self.tier as usize].cells
    }

    pub fn origin(self) -> DVec3 {
        cell_origin(self.first_cell())
    }

    /// Distance from a point to the nearest part of the chunk.
    pub fn distance(self, from: DVec3) -> f64 {
        let size = TIERS[self.tier as usize].cells as f64 * STADION;
        let local = from - self.origin();
        (local - local.clamp(DVec3::ZERO, DVec3::splat(size))).length()
    }
}

/// Generated geometry, sorted by shape so that each shape is one draw.
#[derive(Default)]
pub struct ChunkGeometry {
    pub pieces: Vec<Piece>,
    pub ranges: [Range<u32>; Shape::COUNT],
    /// Bounds relative to the chunk's origin. Pieces may overhang the chunk itself.
    pub min: Vec3,
    pub max: Vec3,
}

/// What is there, with everything that players have changed.
pub fn generate(style: Style, id: ChunkId, edits: &Edits) -> ChunkGeometry {
    let n = TIERS[id.tier as usize].cells;
    let first = id.first_cell();
    let mut pieces = Vec::new();
    for y in 0..n {
        for z in 0..n {
            for x in 0..n {
                let c = IVec3::new(x, y, z);
                style.build_cell(first + c, id.tier, c.as_vec3() * CELL, edits, &mut pieces);
            }
        }
    }
    pieces.sort_by_key(|p| p.shape);

    let mut g = ChunkGeometry { min: Vec3::MAX, max: Vec3::MIN, ..Default::default() };
    for (i, p) in pieces.iter().enumerate() {
        let e = p.extent();
        g.min = g.min.min(p.pos - e);
        g.max = g.max.max(p.pos + e);
        let r = &mut g.ranges[p.shape.0 as usize];
        if r.start == r.end {
            r.start = i as u32;
        }
        r.end = i as u32 + 1;
    }
    g.pieces = pieces;
    g
}

/// Whether a chunk should be loaded for a viewpoint. `slack` stretches the distance.
pub fn wants(from: DVec3, id: ChunkId, slack: f64) -> bool {
    id.distance(from) <= TIERS[id.tier as usize].radius * slack && sees(cell_at(from), id)
}

/// Every chunk that should be loaded around a viewpoint, nearest first.
pub fn wanted(from: DVec3) -> Vec<ChunkId> {
    let (here, mut out) = (cell_at(from), Vec::new());
    for (t, tier) in TIERS.iter().enumerate() {
        let size = tier.cells as f64 * STADION;
        let shifted = from + DVec3::new(0.0, 0.0, 0.5 * STADION);
        let lo = ((shifted - DVec3::splat(tier.radius)) / size).floor().as_ivec3();
        let hi = ((shifted + DVec3::splat(tier.radius)) / size).floor().as_ivec3();
        for y in lo.y..=hi.y {
            for z in lo.z..=hi.z {
                for x in lo.x..=hi.x {
                    let id = ChunkId { tier: t as u8, coord: IVec3::new(x, y, z) };
                    let d = id.distance(from);
                    if d < tier.radius && sees(here, id) {
                        out.push((d, id));
                    }
                }
            }
        }
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out.into_iter().map(|(_, id)| id).collect()
}
