//! Carves the statues while the game is built. See `stone.rs` for how, and `figures.rs` for what.

pub mod figures;
pub mod stone;

use figures::{Pose, Wing};
use glam::Vec3;
use std::{fs, path::Path, thread};
use stone::{quarry, Axis, Carving, Field};

/// Half the box an angel fills, with its feet on the bottom. Twice as tall as `5.5, 11.5, 4.5`.
pub const ANGEL: Vec3 = Vec3::new(2.2, 4.6, 1.8);
pub const GIANT: Vec3 = Vec3::new(1.27, 4.0, 0.76);
pub const RAISED: Vec3 = Vec3::new(76.0, 240.0, 10.0);

/// Triangles of a figure: right in front of you, near, and far.
pub type Levels = [usize; 3];

/// What a figure is cut from, and how.
struct Block<A: Fn(f32) -> [Axis; 3]> {
    /// Makes a grid out of the size of its smallest step.
    axes: A,
    step: f32,
    /// How much the version for the distance is swollen.
    swell: f32,
    /// How far stone can take light away.
    reach: f32,
    scale: f32,
}

/// The three meshes of one figure. Where folds and feathers meet there are hundreds of tiny tunnels, and a
/// triangle that holds one open can never go. Nobody sees them from afar, so the last mesh is carved by
/// itself, from stone that is swollen shut, on a grid too rough for what is left of them.
fn levels<A: Fn(f32) -> [Axis; 3]>(b: Block<A>, count: Levels, field: &impl Field) -> [Carving; 3] {
    let close = quarry((b.axes)(b.step), field).solid().scaled(b.scale).cut_down(count[0]);
    let near = close.cut_down(count[1]);
    let swollen = quarry((b.axes)(b.step * 3.0), &|p| field(p) - b.swell);
    let away = swollen.solid().scaled(b.scale).cut_down(count[2]);
    [close, near, away].map(|s| s.finish(field, b.reach))
}

pub fn angel(pose: Pose, step: f32, count: Levels) -> [Carving; 3] {
    let wings = Wing::of_angel();
    let axes = |step: f32| [
        Axis::new(-2.25, 2.25, step * 1.5, [-0.45, 0.45], step),
        Axis::new(-0.06, 9.25, step * 1.6, [5.3, 7.75], step),
        Axis::new(-1.35, 1.45, step * 1.5, [0.25, 1.15], step),
    ];
    let block = Block { axes, step, swell: 0.025, reach: 1.6, scale: 1.0 };
    levels(block, count, &|p| ground(figures::angel(p, pose, &wings), p))
}

pub fn giant(step: f32, count: Levels) -> [Carving; 3] {
    let wings = Wing::of_giant();
    let axes = |step: f32| [
        Axis::new(-1.3, 1.3, step * 1.8, [-0.4, 0.4], step),
        Axis::new(-0.06, 8.05, step * 1.8, [4.9, 7.7], step),
        Axis::new(-0.80, 0.86, step * 1.5, [0.2, 0.8], step),
    ];
    let block = Block { axes, step, swell: 0.015, reach: 1.6, scale: 1.0 };
    levels(block, count, &|p| ground(figures::giant(p, &wings), p))
}

pub fn raised(step: f32, count: Levels) -> [Carving; 3] {
    let wing = Wing::raised();
    let axes = |step: f32| [
        Axis::new(-4.0, 152.0, step, [0.0, 0.0], step),
        Axis::new(-4.0, 484.0, step * 1.3, [0.0, 0.0], step * 1.3),
        Axis::new(-11.0, 11.0, step * 0.5, [0.0, 0.0], step * 0.5),
    ];
    // The root is inside the giant's back. It ends flat there, and so does the tip at the end of the block.
    levels(Block { axes, step, swell: 0.8, reach: 30.0, scale: 25.0 }, count, &|p| (wing.field(p) * 0.5).max(-0.9 - p.x).max(p.y - 479.8))
}

/// Nothing is under the feet, and they end flat.
fn ground(d: f32, p: Vec3) -> f32 {
    d.max(-p.y)
}

/// Writes every statue to `out`, three meshes one after the other.
pub fn all(out: &Path) {
    let save = |name: &str, meshes: [Carving; 3], middle: Vec3, half: Vec3| {
        let mut bytes = Vec::new();
        meshes.iter().for_each(|m| m.write(&mut bytes, middle, half).unwrap());
        fs::write(out.join(name), bytes).unwrap();
    };
    thread::scope(|s| {
        for (name, pose) in [("praying.stone", Pose::Praying), ("veiled.stone", Pose::Veiled), ("weeping.stone", Pose::Weeping)] {
            s.spawn(move || save(name, angel(pose, 0.016, [44_000, 9_000, 900]), Vec3::Y * ANGEL.y, ANGEL));
        }
        s.spawn(|| save("giant.stone", giant(0.013, [70_000, 16_000, 2_600]), Vec3::Y * GIANT.y, GIANT));
        s.spawn(|| save("wing.stone", raised(1.3, [30_000, 7_000, 2_400]), Vec3::new(75.0, 240.0, 0.0), RAISED));
    });
}
