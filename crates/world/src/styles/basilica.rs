//! Basilica: arches, piers and ornament at every scale, in white stone and gold, over a dark
//! underlayer of red jasper and dead machinery.
//!
//! Detail comes in three tiers. Each tier only adds to the one before it, so distant views use
//! tier 0 alone and nothing has to be simplified after the fact:
//!
//! * tier 0: the masses you can read from kilometres away
//! * tier 1: 10 to 50 m elements
//! * tier 2: human scale

use crate::build::*;
use crate::city::{self, Spot};
use crate::measure::CELL;
use crate::piece::{Piece, Shape};
use crate::rng::Rng;
use crate::stops::stop_in;
use crate::styles::cage::{self, Kit};
use crate::styles::Style;
use glam::{IVec3, Quat, Vec3};
use Material::*;

/// Must match the constants in `crates/render/shaders/basilica/surface.frag`.
#[derive(Clone, Copy)]
#[repr(u8)]
enum Material {
    Alabaster = 0,
    Gold = 1,
    /// Light with no lamp behind it.
    Glory = 2,
    Jasper = 3,
    Iron = 4,
    Cable = 5,
    Ember = 6,
    Gem = 7,
    StreetGlass = 8,
    Pearl = 9,
}

impl From<Material> for u8 {
    fn from(m: Material) -> u8 {
        m as u8
    }
}

pub fn build_cell(spot: &Spot, tier: u8, base: Vec3, out: &mut Vec<Piece>) {
    let cell = spot.local;
    for_walls(spot, tier, base, out, |f, side| {
        if city::is_outside(cell) {
            outer_wall(f, tier);
        } else if cell.y >= 0 {
            upper_wall(f, cell, side, tier);
        } else {
            lower_wall(f, cell, tier);
        }
    });
    for_floors(spot, tier, base, out, |f, _| floor(f, cell, stop_in(spot).is_some(), tier));
    if !city::is_outside(cell) {
        nave(&mut free_frame(spot, tier, base, out), cell, tier);
        let kit = Kit { style: Style::Basilica, iron: Iron as u8, timber: Cable as u8, stone: Alabaster as u8, chain: None, wheel: None };
        cage::build(spot, tier, base, out, &kit, 0);
    }
}

// ---------------------------------------------------------------------------------------------
// The upper city: still, white, gold.

fn upper_wall(f: &mut Frame, cell: IVec3, side: u64, tier: u8) {
    // One design per bay and storey-group, so walls have rhythm instead of noise.
    let bay = IVec3::new(cell.x.div_euclid(city::BAY), cell.y.div_euclid(3), cell.z.div_euclid(5));
    let design = if cell.y < 2 { 0 } else { Rng::at(bay, 7 + side).below(5) };

    if tier == 0 {
        // A pier at one edge and a cornice on top: the grid everything else hangs from.
        f.block(Alabaster, [-H, 0.0, 2.0], [9.0, H, 14.0]);
        f.block(Gold, [-H, H - 16.0, 2.0], [10.5, 3.0, 15.5]);
        f.block(Alabaster, [0.0, H - 5.0, 1.0], [H, 5.0, 10.0]);
        f.block(Gold, [0.0, H - 11.5, 1.0], [H, 1.2, 8.5]);
    }
    if tier == 2 {
        // A balustrade along the cornice: the first thing on the wall that is the size of a person.
        for i in 0..24 {
            let u = -H + 12.0 + i as f32 * 7.0;
            f.block(Alabaster, [u, H + 0.6, 10.2], [0.18, 0.6, 0.18]);
        }
        f.block(Gold, [0.0, H + 1.25, 10.2], [H, 0.08, 0.22]);
    }

    match design {
        0 => niche(f, tier),
        1 => fins(f, tier),
        2 => terraces(f, tier),
        3 => blank(f, tier),
        _ => pipes(f, tier),
    }
}

/// A deep arched recess with something standing in it.
fn niche(f: &mut Frame, tier: u8) {
    match tier {
        0 => {
            f.block(Alabaster, [0.0, 0.0, -46.0], [LAP, LAP, 4.0]);
            for s in [-1.0, 1.0] {
                f.block(Alabaster, [s * 78.0, 0.0, -22.0], [14.5, H, 24.0]);
            }
            f.block(Alabaster, [0.0, 76.0, -22.0], [64.0, 16.5, 23.5]);
            f.arch(Alabaster, 0.0, -4.0, -20.0, 64.0, 20.0);
            f.arch(Gold, 0.0, -4.0, -8.0, 66.0, 3.0);
            f.block(Glory, [0.0, -20.0, -41.0], [3.0, 62.0, 1.0]);
            // The figure: a monolith, taller than a cathedral, with no face.
            f.block(Alabaster, [0.0, -46.0, -24.0], [13.0, 46.5, 7.0]);
            f.block(Gold, [0.0, 3.0, -24.0], [14.0, 2.0, 8.0]);
        }
        1 => {
            for s in [-1.0, 1.0] {
                for i in 0..3 {
                    let n = -38.0 + i as f32 * 14.0;
                    f.put(Shape::COLUMN, Alabaster, [s * 58.0, -46.0, n], [3.6, 42.0, 3.6]);
                    f.block(Gold, [s * 58.0, -3.0, n], [5.0, 1.6, 5.0]);
                }
                f.block(Glory, [s * 63.2, -60.0, -22.0], [0.5, 0.6, 22.0]);
            }
            for i in 0..5 {
                f.block(Alabaster, [0.0, -H + 1.0 + i as f32 * 2.0, -24.0], [
                    36.0 - i as f32 * 4.0,
                    1.0,
                    20.0 - i as f32 * 2.0,
                ]);
            }
        }
        _ => {
            for s in [-1.0, 1.0] {
                doors(f, s * 78.0, 2.2, 3);
                panels(f, s * 78.0, 12.0, -60.0, 80.0, 2.0, 24);
            }
        }
    }
}

/// Tall vertical blades with light between them.
fn fins(f: &mut Frame, tier: u8) {
    match tier {
        0 => {
            f.block(Alabaster, [0.0, 0.0, -8.0], [LAP, LAP, 6.0]);
            for i in 0..5 {
                let u = -56.0 + i as f32 * 30.0;
                f.block(Alabaster, [u, -6.0, 3.0], [4.0, H - 8.0, 9.0]);
            }
        }
        1 => {
            for i in 0..5 {
                let u = -56.0 + i as f32 * 30.0;
                f.block(Gold, [u, -6.0, 12.2], [0.9, H - 10.0, 0.5]);
                let v = f.rng.range(-20.0, 10.0);
                f.block(Glory, [u + 15.0, v, -1.7], [0.7, 58.0, 0.4]);
            }
            for v in [-60.0, -20.0, 20.0, 60.0] {
                f.block(Alabaster, [0.0, v, -0.5], [H - 10.0, 1.6, 2.5]);
            }
        }
        _ => {
            for i in 0..4 {
                windows(f, -41.0 + i as f32 * 30.0, 9.0, [-76.0, 72.0], -1.8, 5, 14);
            }
        }
    }
}

/// Ledges, each with a line of light beneath it.
fn terraces(f: &mut Frame, tier: u8) {
    match tier {
        0 => {
            f.block(Alabaster, [0.0, 0.0, -10.0], [LAP, LAP, 6.0]);
            for i in 0..4 {
                let v = -74.0 + i as f32 * 40.0;
                f.block(Alabaster, [6.0, v, 1.0], [H - 8.0, 9.0, 12.0 - i as f32 * 2.0]);
                f.block(Glory, [6.0, v - 10.4, -3.0], [H - 12.0, 0.9, 1.6]);
            }
        }
        1 => {
            for i in 0..4 {
                let v = -74.0 + i as f32 * 40.0;
                let n = 13.0 - i as f32 * 2.0;
                f.block(Gold, [6.0, v + 9.3, 1.0], [H - 7.5, 0.5, n]);
                for j in 0..6 {
                    f.block(Alabaster, [-66.0 + j as f32 * 28.0, v + 20.0, -4.0], [2.0, 11.0, 3.0]);
                }
            }
        }
        _ => {
            for i in 0..4 {
                let v = -54.0 + i as f32 * 40.0;
                windows(f, 0.0, 78.0, [v - 9.0, v + 7.0], -3.8, 26, 2);
                panels(f, 0.0, 80.0, v - 20.0 - 8.0, v - 20.0 + 8.0, 13.2 - i as f32 * 2.0, 10);
            }
        }
    }
}

/// Almost nothing: a sheer face with one slit of light. The rests in the music.
fn blank(f: &mut Frame, tier: u8) {
    match tier {
        0 => {
            f.block(Alabaster, [-46.0, 0.0, -4.0], [H - 48.5, H, 8.0]);
            f.block(Alabaster, [48.5, 0.0, -4.0], [H - 48.5, H, 8.0]);
            f.block(Alabaster, [0.0, 0.0, -20.0], [8.0, H, 4.0]);
            f.block(Glory, [1.2, -4.0, -14.0], [1.4, H - 12.0, 1.4]);
        }
        1 => {
            for s in [-1.0, 1.0] {
                f.block(Gold, [1.2 + s * 4.2, -4.0, 4.0], [0.6, H - 10.0, 0.7]);
            }
            f.block(Alabaster, [48.0, -30.0, 4.0], [26.0, 34.0, 1.4]);
            f.block(Alabaster, [-46.0, 34.0, 4.0], [26.0, 30.0, 1.4]);
        }
        _ => {
            panels(f, 48.0, 24.0, -60.0, 0.0, 5.5, 26);
            panels(f, -46.0, 24.0, 8.0, 60.0, 5.5, 20);
        }
    }
}

/// Organ pipes. Whether they sound is a question for the audio milestone.
fn pipes(f: &mut Frame, tier: u8) {
    match tier {
        0 => {
            f.block(Alabaster, [0.0, 0.0, -16.0], [LAP, LAP, 5.0]);
            for i in 0..8 {
                let u = -70.0 + i as f32 * 21.0;
                let step = (i as f32 - 3.5).abs();
                let half = 74.0 - step * 9.0;
                f.put(Shape::COLUMN, Alabaster, [u, H - 14.0 - half, -2.0], [8.6, half, 8.6]);
                f.put(Shape::COLUMN, Gold, [u, H - 12.0 - half * 2.0, -2.0], [9.4, 2.4, 9.4]);
            }
        }
        1 => {
            for i in 0..8 {
                let u = -70.0 + i as f32 * 21.0;
                f.block(Glory, [u + 10.5, -8.0, -10.0], [0.5, 60.0, 0.5]);
                f.put(Shape::COLUMN, Gold, [u, 40.0, -2.0], [9.1, 0.7, 9.1]);
            }
        }
        _ => windows(f, 0.0, 80.0, [-76.0, 72.0], -10.8, 9, 16),
    }
}

/// Small lit openings, mostly in tidy columns.
fn windows(f: &mut Frame, u: f32, half_w: f32, v: [f32; 2], n: f32, cols: u32, rows: u32) {
    for c in 0..cols {
        let x = u - half_w + (c as f32 + 0.5) * 2.0 * half_w / cols as f32;
        for r in 0..rows {
            if f.rng.chance(0.3) {
                continue;
            }
            let y = v[0] + (r as f32 + 0.5) * (v[1] - v[0]) / rows as f32;
            f.block(Glory, [x, y, n], [0.35, 1.3, 0.12]);
            f.block(Alabaster, [x, y - 1.6, n + 0.2], [0.6, 0.14, 0.3]);
        }
    }
}

fn panels(f: &mut Frame, u: f32, half_w: f32, v0: f32, v1: f32, n: f32, count: u32) {
    for _ in 0..count {
        let (w, h) = (f.rng.range(1.0, 3.6), f.rng.range(0.6, 2.4));
        let x = u + f.rng.range(-half_w + w, half_w - w);
        let y = f.rng.range(v0 + h, v1 - h);
        let m = if f.rng.chance(0.12) { Gold } else { Alabaster };
        f.block(m, [x, y, n], [w, h, 0.25]);
    }
}

/// Doors at the foot of a wall, a little too tall for anyone who lived here.
fn doors(f: &mut Frame, u: f32, n: f32, count: u32) {
    for i in 0..count {
        let x = u + (i as f32 - (count as f32 - 1.0) / 2.0) * 7.0;
        f.block(Gold, [x, -H + 2.6, n], [1.5, 2.6, 0.35]);
        f.block(Glory, [x, -H + 2.4, n + 0.3], [0.05, 2.2, 0.12]);
    }
}

// ---------------------------------------------------------------------------------------------
// The underlayer: jasper, iron, cables, no power.

fn lower_wall(f: &mut Frame, cell: IVec3, tier: u8) {
    let depth = -cell.y as f32;
    match tier {
        0 => {
            f.block(Jasper, [0.0, 0.0, -14.0], [LAP, LAP, 8.0]);
            for _ in 0..7 {
                let (w, h, d) = (f.rng.range(12.0, 42.0), f.rng.range(8.0, 40.0), f.rng.range(5.0, 22.0));
                let u = f.rng.range(-H + w, H - w);
                let v = f.rng.range(-H + h, H - h);
                f.block(Jasper, [u, v, -4.0], [w, h, d]);
            }
            // Mains that run the length of the city.
            for (v, r) in [(-52.0, 7.0), (18.0, 4.5), (31.0, 4.5)] {
                let lie = Quat::from_xyzw(0.0, 0.0, R2, R2);
                f.put_rot(Shape::COLUMN, Iron, [0.0, v, 16.0 + r], [r, H, r], lie);
            }
        }
        1 => {
            for _ in 0..9 {
                let (w, h) = (f.rng.range(3.0, 11.0), f.rng.range(3.0, 14.0));
                let u = f.rng.range(-H + w, H - w);
                let v = f.rng.range(-H + h, H - h);
                let d = f.rng.range(4.0, 13.0);
                f.block(Iron, [u, v, 8.0], [w, h, d]);
            }
            for _ in 0..6 {
                let u = f.rng.range(-H, H);
                let r = f.rng.range(0.8, 2.4);
                f.put(Shape::COLUMN, Iron, [u, 0.0, 19.0 + r], [r, H, r]);
            }
            for _ in 0..4 {
                let a = Vec3::new(f.rng.range(-H, 0.0), f.rng.range(-10.0, H), f.rng.range(16.0, 32.0));
                let b = Vec3::new(f.rng.range(0.0, H), f.rng.range(-10.0, H), f.rng.range(16.0, 32.0));
                let (sag, r) = (f.rng.range(12.0, 60.0), f.rng.range(0.25, 0.8));
                f.cable(Cable, a, b, sag, r, 9);
            }
            // Emergency lighting: a few still answer.
            if f.rng.chance(0.55) {
                let (u, v) = (f.rng.range(-70.0, 70.0), f.rng.range(-70.0, 70.0));
                f.block(Iron, [u, v, 24.0], [2.6, 5.4, 3.0]);
                f.block(Ember, [u, v, 26.6], [1.2, 3.8, 1.0]);
            }
            // The foundation stone, growing back through its cladding.
            if f.rng.chance(0.10 * depth) {
                gems(f);
            }
        }
        _ => {
            for _ in 0..60 {
                let (w, h) = (f.rng.range(0.3, 2.4), f.rng.range(0.3, 1.8));
                let (u, v) = (f.rng.range(-H + w, H - w), f.rng.range(-H + h, H - h));
                let m = if f.rng.chance(0.25) { Jasper } else { Iron };
                let (n, d) = (f.rng.range(6.0, 21.0), f.rng.range(0.4, 3.0));
                f.block(m, [u, v, n], [w, h, d]);
            }
            for _ in 0..12 {
                let a = Vec3::new(f.rng.range(-H, H), f.rng.range(-60.0, H), f.rng.range(18.0, 26.0));
                let b = a + Vec3::new(f.rng.range(-26.0, 26.0), f.rng.range(-14.0, 14.0), 0.5);
                let sag = f.rng.range(2.0, 12.0);
                f.cable(Cable, a, b, sag, 0.09, 7);
            }
            for _ in 0..5 {
                let (u, v) = (f.rng.range(-80.0, 80.0), f.rng.range(-80.0, 80.0));
                f.block(Ember, [u, v, 24.2], [0.12, 0.12, 0.12]);
            }
        }
    }
}

fn gems(f: &mut Frame) {
    let (u, v) = (f.rng.range(-50.0, 50.0), f.rng.range(-50.0, 50.0));
    for _ in 0..9 {
        // Leaning out of the wall, each a different way.
        let lean = Vec3::new(f.rng.range(-0.9, 0.9), f.rng.range(-0.5, 0.9), 1.0).normalize();
        let len = f.rng.range(7.0, 24.0);
        let r = len * f.rng.range(0.12, 0.22);
        let foot = Vec3::new(u + f.rng.range(-12.0, 12.0), v + f.rng.range(-12.0, 12.0), 6.0);
        let rot = Quat::from_rotation_arc(Vec3::Y, lean);
        f.put_rot(Shape::CRYSTAL, Gem, (foot + lean * len).into(), [r, len, r], rot);
    }
}

// ---------------------------------------------------------------------------------------------
// Outside: the wall of jasper, seen by nobody.

fn outer_wall(f: &mut Frame, tier: u8) {
    if tier == 0 {
        f.block(Jasper, [0.0, 0.0, -4.0], [LAP, LAP, 6.0]);
        f.block(Jasper, [-H, 0.0, 4.0], [12.0, H, 12.0]);
        f.block(Jasper, [0.0, -H, 4.0], [H, 6.0, 8.0]);
    } else if tier == 1 {
        for _ in 0..6 {
            let (w, h) = (f.rng.range(8.0, 24.0), f.rng.range(8.0, 24.0));
            let (u, v) = (f.rng.range(-50.0, 50.0), f.rng.range(-50.0, 50.0));
            let d = f.rng.range(1.0, 5.0);
            f.block(Jasper, [u, v, 2.0], [w, h, d]);
        }
    }
}

fn floor(f: &mut Frame, cell: IVec3, clear: bool, tier: u8) {
    if tier != 0 {
        return;
    }
    if cell.y >= 0 {
        f.block(Alabaster, [0.0, 0.0, -5.0], [LAP, LAP, 5.0]);
        f.block(Gold, [0.0, 0.0, -4.9], [2.0, H, 5.0]);
    } else {
        f.block(Jasper, [0.0, 0.0, -10.0], [LAP, LAP, 8.0]);
        for _ in 0..if clear { 0 } else { 5 } {
            let w = f.rng.range(10.0, 34.0);
            let (u, v) = (f.rng.range(-H + w, H - w), f.rng.range(-H + w, H - w));
            let h = f.rng.range(6.0, 26.0);
            f.block(Jasper, [u, v, 0.0], [w, w * 0.7, h]);
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Structures standing free in the nave. The frame's origin is the centre of the cell.

fn nave(f: &mut Frame, cell: IVec3, tier: u8) {
    if city::inward(cell) == 0 {
        if cell.y == 0 && cell.z == 0 {
            gate(f, tier);
        }
        return;
    }
    if cell.z == 0 && cell.y == -1 {
        street(f, tier);
    }
    if cell.z.abs() == 1 && cell.y == -1 {
        walkway(f, cell.z as f32, city::is_crossing(cell), tier);
    }
    if cell.z.abs() == 1 && cell.y == -2 && tier == 1 {
        slack_cables(f, cell.z as f32);
    }
    if city::is_rib(cell) {
        if cell.z.abs() == 1 && cell.y <= city::LOWER_VAULT {
            column(f, cell, tier);
        }
        if cell.z == 0 {
            ribs(f, cell, tier);
        }
    }
}

/// Pure gold, like transparent glass. The top surface is at street level.
fn street(f: &mut Frame, tier: u8) {
    let top = H;
    match tier {
        0 => {
            f.block(StreetGlass, [0.0, top - 2.0, 0.0], [H, 2.0, STREET_HALF]);
            for s in [-1.0, 1.0] {
                f.block(Alabaster, [0.0, top - 3.0, s * (STREET_HALF + 3.0)], [H, 5.0, 3.2]);
                f.block(Glory, [0.0, top + 0.5, s * (STREET_HALF - 0.6)], [H, 0.35, 0.25]);
            }
            f.block(Iron, [0.0, top - 13.0, 0.0], [H, 6.0, 9.0]);
        }
        1 => {
            for i in 0..6 {
                let x = -H + (i as f32 + 0.5) * CELL / 6.0;
                f.block(Iron, [x, top - 9.0, 0.0], [1.5, 5.0, STREET_HALF]);
                for s in [-1.0, 1.0] {
                    f.block(Alabaster, [x, top + 4.2, s * (STREET_HALF + 3.0)], [1.1, 3.0, 1.1]);
                    f.block(Gold, [x, top + 7.6, s * (STREET_HALF + 3.0)], [1.4, 0.4, 1.4]);
                }
            }
            f.block(Gold, [0.0, top - 0.9, 0.0], [H, 1.0, 0.8]);
        }
        _ => {
            for s in [-1.0, 1.0] {
                for i in 0..60 {
                    let x = -H + (i as f32 + 0.5) * CELL / 60.0;
                    f.block(Gold, [x, top + 2.6, s * (STREET_HALF + 3.0)], [0.07, 0.6, 0.07]);
                }
                f.block(Gold, [0.0, top + 3.25, s * (STREET_HALF + 3.0)], [H, 0.07, 0.16]);
            }
            for i in 0..12 {
                let x = -H + (i as f32 + 0.5) * CELL / 12.0;
                f.block(Gold, [x, top - 0.94, 0.0], [0.12, 1.0, STREET_HALF]);
            }
        }
    }
}

fn walkway(f: &mut Frame, side: f32, open_behind: bool, tier: u8) {
    let edge = side * (H - WALKWAY);
    let mid = side * (H - WALKWAY / 2.0);
    match tier {
        0 => {
            f.block(Alabaster, [0.0, H - 3.0, mid], [H, 3.0, WALKWAY / 2.0]);
            f.block(Gold, [0.0, H - 1.0, edge], [H, 1.2, 0.8]);
            if open_behind {
                // Carry the crossing street over the drop.
                f.block(Alabaster, [0.0, H - 4.0, -side * 20.0], [22.0, 3.8, H + 6.0]);
            }
        }
        1 => {
            for i in 0..4 {
                let x = -H + (i as f32 + 0.5) * CELL / 4.0;
                f.block(Iron, [x, H - 16.0, side * (H - 10.0)], [2.0, 12.0, 11.0]);
            }
        }
        _ => {
            for i in 0..50 {
                let x = -H + (i as f32 + 0.5) * CELL / 50.0;
                f.block(Gold, [x, H + 0.55, edge], [0.05, 0.55, 0.05]);
            }
            f.block(Gold, [0.0, H + 1.12, edge], [H, 0.05, 0.09]);
        }
    }
}

/// Lines hanging from under the street to the walls, holding up nothing.
fn slack_cables(f: &mut Frame, side: f32) {
    for _ in 0..5 {
        let a = Vec3::new(f.rng.range(-H, H), H + 160.0, -side * (H + 40.0));
        let b = Vec3::new(f.rng.range(-H, H), f.rng.range(-40.0, 120.0), side * (H - 8.0));
        let (sag, r) = (f.rng.range(30.0, 130.0), f.rng.range(0.4, 1.3));
        f.cable(Cable, a, b, sag, r, 14);
    }
}

fn column(f: &mut Frame, cell: IVec3, tier: u8) {
    let z = cell.z as f32 * (COLUMN_Z - CELL);
    let stone = if cell.y >= 0 { Alabaster } else { Jasper };
    match tier {
        0 => {
            f.put(Shape::COLUMN, stone, [0.0, 0.0, z], [17.0, H, 17.0]);
            f.block(if cell.y >= 0 { Gold } else { Iron }, [0.0, H, z], [21.0, 3.0, 21.0]);
        }
        1 => {
            for (dx, dz) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                let m = if cell.y >= 0 { stone } else { Iron };
                f.put(Shape::COLUMN, m, [dx * 14.5, 0.0, z + dz * 14.5], [3.4, H, 3.4]);
            }
            if cell.y >= 0 {
                f.block(Glory, [0.0, 0.0, z + 17.0], [0.45, H - 8.0, 0.5]);
                f.block(Glory, [0.0, 0.0, z - 17.0], [0.45, H - 8.0, 0.5]);
            }
        }
        _ => {}
    }
}

/// Transverse arches: rings across the nave, facing along it.
fn ribs(f: &mut Frame, cell: IVec3, tier: u8) {
    let along = Quat::from_xyzw(0.0, R2, 0.0, R2);
    let (radius, depth) = if cell.y == city::LOWER_VAULT {
        (1.5 * CELL, 20.0)
    } else if cell.y == city::UPPER_VAULT {
        (2.5 * CELL, 30.0)
    } else {
        return;
    };
    let ring = |f: &mut Frame, m, r: f32, d: f32| {
        f.put_rot(Shape::ARCH, m, [0.0, -H + r / 2.0, 0.0], [r, r / 2.0, d], along);
    };
    match tier {
        0 => {
            ring(f, Alabaster, radius, depth);
            ring(f, Gold, radius * 0.875, depth * 0.35);
        }
        1 => ring(f, Glory, radius * 0.862, depth * 0.05),
        _ => {}
    }
}

/// Every gate is a single pearl. This one is five hundred metres wide and has never closed.
fn gate(f: &mut Frame, tier: u8) {
    if tier != 0 {
        return;
    }
    let along = Quat::from_xyzw(0.0, R2, 0.0, R2);
    let r = 1.5 * CELL;
    let spring = CELL * city::GATE_HEIGHT as f32 - H - r;
    f.put_rot(Shape::ARCH, Pearl, [0.0, spring + r / 2.0, 0.0], [r + 4.0, r / 2.0 + 2.0, 60.0], along);
    f.put_rot(Shape::ARCH, Gold, [-58.0, spring + r / 2.0, 0.0], [r * 0.9, r * 0.45, 5.0], along);
    // Fill between the round arch and the square opening, following the curve.
    for i in 0..8 {
        let z0 = r * i as f32 / 8.0;
        let bottom = (r * r - z0 * z0).sqrt() * 0.97;
        let half = (r - bottom) / 2.0 + 1.0;
        for s in [-1.0, 1.0] {
            f.block(Pearl, [0.0, spring + bottom + half, s * (z0 + r / 16.0)], [50.0, half, r / 16.0]);
        }
    }
    for s in [-1.0, 1.0] {
        f.block(Pearl, [0.0, (spring - H) / 2.0, s * (r - 18.0)], [60.0, (spring + H) / 2.0, 20.0]);
    }
    f.block(StreetGlass, [0.0, -H - 2.0, 0.0], [H, 2.0, r]);
}
