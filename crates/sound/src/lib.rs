//! Everything you hear, calculated as it plays. There are no recordings.
//!
//! The upper city is nearly silent: one very low chord, which gets purer the closer you are to its
//! heart. Your own breath is the loudest thing in it. Below, it drips, ticks and groans.
//!
//! `Synth` turns a `Scene` and some `Cue`s into samples, and knows nothing about sound cards.
//! `Speaker` plays it. `demo` writes down a walk without one.

mod demo;
mod parts;
mod speaker;
mod synth;

pub use demo::{demo, write_wav};
pub use speaker::Speaker;
pub use synth::Synth;

/// What the place and the body are like right now. All but `speed` go from 0 to 1.
#[derive(Clone, Copy, Debug)]
pub struct Scene {
    /// How loud everything is.
    pub volume: f32,
    /// 0 in the void outside the gate, where there is nothing to carry a sound but yourself.
    pub inside: f32,
    /// 0 where the city has power, 1 deep below it.
    pub depth: f32,
    /// How perfect the district is.
    pub purity: f32,
    /// Whether there is a body to hear, and how hard it has been working.
    pub body: f32,
    pub effort: f32,
    /// How fast the air goes by, in metres per second.
    pub speed: f32,
    /// How shut the eyes are.
    pub closed: f32,
    /// How near something is that looks for you, and something that has found you.
    pub watched: f32,
    pub hunted: f32,
}

impl Default for Scene {
    fn default() -> Scene {
        Scene { volume: 1.0, inside: 1.0, depth: 0.0, purity: 0.5, body: 1.0, effort: 0.0, speed: 0.0, closed: 0.0, watched: 0.0, hunted: 0.0 }
    }
}

/// Something that happens at one moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cue {
    /// A foot comes down, at this pace in metres per second.
    Step(f32),
    /// A hand takes hold of a wall.
    Hand,
    /// Both feet, at this speed in metres per second.
    Land(f32),
    /// Landing too hard.
    Break,
    /// Opening your eyes again.
    Wake,
    /// Gold runs into a wound.
    Mend,
    /// Stone breaks.
    Smash,
    /// Something heavy runs on a chain.
    Chain,
    /// Stones are put on top of each other.
    Stones,
    /// The cage is pulled up.
    Cage,
    /// A district goes out, one light after the other.
    Dark,
    /// An orb is empty.
    Orb,
    /// Something small goes into a pocket.
    Take,
    Eat,
    /// What was left in a cell, all at once.
    Warm,
    /// A strip of cloth is torn off.
    Tear,
    /// A page is turned.
    Page,
    /// Something has measured you, and calls.
    Found,
    /// Something that wants to help you gathers itself.
    Gather,
    /// A brand catches fire.
    Fire,
}
