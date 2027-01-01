//! A walk you can listen to without playing: from the street down into the dark.

use crate::{Cue, Scene, Synth};
use std::io::{self, Write};

const RATE: u32 = 48_000;

/// About a minute and a half, left and right.
pub fn demo() -> Vec<[f32; 2]> {
    let mut synth = Synth::new(RATE as f32);
    let mut out = Vec::new();
    let mut scene = Scene { purity: 0.35, ..Scene::default() };
    let mut steps = 0.0;
    let mut effort = 0.0f32;
    const TURN: f32 = 1.0 / 60.0;
    let mut frame = vec![[0.0; 2]; (RATE as f32 * TURN) as usize];
    for i in 0..(98.0 / TURN) as usize {
        let time = i as f32 * TURN;
        let at = |t: f32| (time - t).abs() < TURN * 0.5;
        // Standing in the street, walking inwards, running, standing, falling, lying there, mended,
        // walking in the dark, and standing still in it.
        let pace = match time {
            t if (8.0..20.0).contains(&t) => 3.2,
            t if (20.0..29.0).contains(&t) => 8.5,
            t if (63.0..80.0).contains(&t) => 3.2,
            _ => 0.0,
        };
        effort += ((pace / 8.5) - effort) * TURN / if pace > 4.0 { 5.0 } else { 7.0 };
        scene.purity = (0.35 + time * 0.03).min(1.0);
        let falls = (time - 41.0).clamp(0.0, 3.2);
        scene.speed = if (41.0..44.2).contains(&time) { falls * 13.0 } else { pace };
        scene.depth = (falls / 3.2).powi(2);
        scene.closed = if (44.2..46.2).contains(&time) { 1.0 } else { (1.0 - (time - 46.2) / 1.2).clamp(0.0, 1.0) * (time > 46.0) as u8 as f32 };
        scene.effort = effort;
        synth.set(scene);
        if pace > 0.0 {
            steps += pace * TURN / (0.45 + 0.24 * pace);
            if steps >= 1.0 {
                steps -= 1.0;
                synth.cue(Cue::Step(pace));
            }
        }
        if at(44.2) {
            synth.cue(Cue::Break);
        } else if at(46.3) {
            synth.cue(Cue::Wake);
        } else if at(53.0) {
            synth.cue(Cue::Mend);
        }
        synth.play(&mut frame);
        out.extend_from_slice(&frame);
    }
    out
}

pub fn write_wav(out: &mut impl Write, sound: &[[f32; 2]]) -> io::Result<()> {
    let bytes = sound.len() as u32 * 4;
    out.write_all(b"RIFF")?;
    out.write_all(&(36 + bytes).to_le_bytes())?;
    out.write_all(b"WAVEfmt ")?;
    out.write_all(&16u32.to_le_bytes())?;
    for v in [1u16, 2] {
        out.write_all(&v.to_le_bytes())?;
    }
    for v in [RATE, RATE * 4] {
        out.write_all(&v.to_le_bytes())?;
    }
    for v in [4u16, 16] {
        out.write_all(&v.to_le_bytes())?;
    }
    out.write_all(b"data")?;
    out.write_all(&bytes.to_le_bytes())?;
    for v in sound.iter().flatten() {
        out.write_all(&((v * 32767.0) as i16).to_le_bytes())?;
    }
    Ok(())
}
