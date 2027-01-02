//! Turns what happens into sound.

use crate::parts::{pan, Burst, Dice, Filter, Hall, Place, Ring, WITHIN};
use crate::{Cue, Scene};
use std::f32::consts::TAU;

/// The chord: pitch relative to the lowest note, and loudness. Every interval is a ratio of small
/// whole numbers, which is as pure as a chord can be.
const ROOT: f32 = 55.0;
const CHORD: [(f32, f32); 8] =
    [(1.0, 1.0), (1.5, 0.55), (2.0, 0.60), (3.0, 0.34), (4.0, 0.22), (5.0, 0.15), (6.0, 0.08), (8.0, 0.04)];
/// What is left of it below: two notes that do not belong together.
const WRONG: [(f32, f32); 2] = [(1.06, 0.8), (1.414, 0.35)];
const NOTES: usize = CHORD.len() + WRONG.len();

/// Samples between two looks at what has changed.
const BLOCK: usize = 32;
const MOST: usize = 160;

#[derive(Clone, Copy, Default)]
struct Note {
    phases: [f32; 2],
    /// How far each half is out of tune where nothing is pure.
    off: [f32; 2],
    swell: f32,
}

struct Breath {
    /// Seconds into this breath, and how long it is.
    time: f32,
    length: f32,
    strength: f32,
    filters: [Filter; 3],
    soft: Filter,
}

struct Groan {
    time: f32,
    length: f32,
    from: f32,
    to: f32,
    pan: f32,
    phase: f32,
    filters: [Filter; 3],
}

pub struct Synth {
    rate: f32,
    scene: Scene,
    /// Follows `scene` without steps.
    now: Scene,
    dice: Dice,
    rings: Vec<Ring>,
    bursts: Vec<Burst>,
    notes: [Note; NOTES],
    breath: Breath,
    groan: Option<Groan>,
    /// Seconds until the next of each.
    drip: f32,
    tick: f32,
    moan: f32,
    knock: f32,
    beat: f32,
    /// Steps in a row, and seconds since the last one.
    steps: u32,
    stood: f32,
    left: bool,
    hum: [Filter; 2],
    wind: [Filter; 2],
    muffle: [Filter; 2],
    hall: Hall,
    time: f32,
    /// Of what follows you: three notes for one kind, and four for the other.
    voices: [f32; 7],
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

impl Synth {
    pub fn new(rate: f32) -> Synth {
        let mut dice = Dice::new(0x0c0b_1715);
        let notes = std::array::from_fn(|_| Note {
            phases: [dice.roll(), dice.roll()],
            off: [dice.range(-1.0, -0.3), dice.range(0.3, 1.0)],
            swell: dice.roll() * TAU,
        });
        Synth {
            rate,
            scene: Scene::default(),
            now: Scene { volume: 0.0, ..Scene::default() },
            dice,
            rings: Vec::with_capacity(MOST),
            bursts: Vec::with_capacity(MOST),
            notes,
            breath: Breath { time: 0.0, length: 4.4, strength: 1.0, filters: Default::default(), soft: Filter::default() },
            groan: None,
            drip: 1.0,
            tick: 0.5,
            moan: 6.0,
            knock: 25.0,
            beat: 0.0,
            steps: 0,
            stood: 0.0,
            left: false,
            hum: Default::default(),
            wind: Default::default(),
            muffle: Default::default(),
            hall: Hall::new(rate),
            time: 0.0,
            voices: [0.0; 7],
        }
    }

    pub fn set(&mut self, scene: Scene) {
        self.scene = scene;
    }

    fn ring(&mut self, pitch: f32, loud: f32, fades: f32, rises: f32, at: Place) {
        // Never grows, because it must not allocate while playing.
        if self.rings.len() < MOST {
            self.rings.push(Ring::new(self.rate, pitch, loud, fades, rises, at));
        }
    }

    fn burst(&mut self, pitch: f32, q: f32, loud: f32, fades: f32, rises: f32, at: Place) {
        if self.bursts.len() < MOST {
            self.bursts.push(Burst::new(self.rate, pitch, q, loud, fades, rises, at));
        }
    }

    pub fn cue(&mut self, cue: Cue) {
        match cue {
            Cue::Step(pace) => {
                self.left = !self.left;
                let side = if self.left { -0.16 } else { 0.16 };
                let loud = mix(0.45, 1.0, (pace / 8.5).clamp(0.0, 1.0));
                self.step(loud, mix(0.25, 0.4, self.now.depth), side, 0.0);
                self.steps += 1;
                self.stood = 0.0;
            }
            Cue::Hand => {
                let at = Place { pan: self.dice.range(-0.4, 0.4), far: 0.18, after: 0.0 };
                let pitch = self.dice.range(0.9, 1.1);
                self.burst(900.0 * pitch, 0.9, 0.28, 0.022, 0.001, at);
                self.ring(142.0 * pitch, 0.10, 0.05, 0.001, at);
                let drag = Place { after: 0.05, ..at };
                self.burst(2600.0 * pitch, 0.8, 0.05, 0.11, 0.03, drag);
            }
            Cue::Land(speed) => {
                let hard = smooth(1.0, 14.0, speed);
                let at = Place { pan: 0.0, far: 0.3, after: 0.0 };
                self.ring(62.0, 0.65 * hard, mix(0.07, 0.2, hard), 0.002, at);
                self.ring(97.0, 0.35 * hard, 0.09, 0.001, at);
                self.step(0.5 + 0.7 * hard, 0.35, -0.2, 0.0);
                self.step(0.4 + 0.6 * hard, 0.35, 0.2, 0.018);
            }
            Cue::Break => {
                let at = Place { pan: 0.0, far: 0.2, after: 0.0 };
                self.ring(41.0, 0.9, 0.75, 0.002, at);
                self.ring(58.0, 0.5, 0.3, 0.001, at);
                // Something that should not have cracked. You hear it through your own bones.
                let bone = Place { far: WITHIN, ..at };
                self.ring(183.0, 0.30, 0.10, 0.001, bone);
                for (after, pitch, loud) in [(0.0, 760.0, 0.9), (0.013, 1250.0, 0.7), (0.034, 940.0, 0.5)] {
                    self.burst(pitch, 1.6, loud, 0.014, 0.0005, Place { after, ..bone });
                }
                self.ring(3130.0, 0.022, 1.5, 0.25, Place { pan: 0.3, after: 0.05, ..bone });
                self.ring(3170.0, 0.016, 1.3, 0.25, Place { pan: -0.3, after: 0.05, ..bone });
                self.beat = 0.75;
                self.steps = 0;
            }
            Cue::Wake => {
                self.breath.time = 0.0;
                self.breath.length = 2.3;
                self.breath.strength = 2.3;
            }
            Cue::Mend => {
                // Six notes climb as the gold does, and stay until they are one chord.
                for (i, ratio) in [2.0, 3.0, 4.0, 5.0, 6.0, 8.0, 10.0, 12.0].into_iter().enumerate() {
                    let at = Place { pan: (i as f32 * 2.4).sin() * 0.6, far: 0.65, after: i as f32 * 0.31 };
                    let loud = 0.105 / (1.0 + 0.24 * i as f32);
                    self.ring(ROOT * 2.0 * ratio, loud, 2.6, 0.32, at);
                    self.ring(ROOT * 2.0 * ratio * 1.0015, loud * 0.6, 2.2, 0.4, at);
                }
            }
            Cue::Smash => {
                let at = Place { pan: 0.0, far: 0.4, after: 0.0 };
                self.ring(71.0, 0.6, 0.16, 0.001, at);
                self.burst(640.0, 0.8, 0.9, 0.05, 0.001, at);
                // The pieces come down one by one.
                for i in 0..14 {
                    let after = 0.12 + 0.9 * self.dice.roll() * self.dice.roll() + 0.02 * i as f32;
                    let at = Place { pan: self.dice.range(-0.7, 0.7), far: 0.5, after };
                    let pitch = self.dice.range(300.0, 1900.0);
                    self.burst(pitch, 1.5, 0.30 * (1.3 - after).max(0.15), 0.018, 0.001, at);
                }
            }
            Cue::Chain => {
                for i in 0..26 {
                    let after = i as f32 * 0.062 + self.dice.range(0.0, 0.02);
                    let at = Place { pan: 0.15 * (i % 2) as f32 - 0.07, far: 0.45, after };
                    let pitch = self.dice.range(0.92, 1.08);
                    self.ring(1180.0 * pitch, 0.050, 0.07, 0.0005, at);
                    self.ring(2710.0 * pitch, 0.026, 0.04, 0.0005, at);
                    self.burst(1500.0 * pitch, 1.2, 0.10, 0.012, 0.0005, at);
                }
                let end = Place { pan: 0.0, far: 0.5, after: 1.68 };
                self.ring(58.0, 0.7, 0.3, 0.002, end);
                self.burst(420.0, 0.8, 0.6, 0.05, 0.001, end);
            }
            Cue::Stones => {
                for i in 0..4 {
                    let at = Place { pan: self.dice.range(-0.3, 0.3), far: 0.35, after: i as f32 * 0.27 };
                    let pitch = self.dice.range(0.9, 1.1);
                    self.burst(1300.0 * pitch, 0.7, 0.09, 0.10, 0.05, at);
                    let down = Place { after: at.after + 0.15, ..at };
                    self.ring(104.0 * pitch, 0.35, 0.06, 0.001, down);
                    self.burst(560.0 * pitch, 1.1, 0.35, 0.02, 0.001, down);
                }
            }
            Cue::Cage => {
                let at = Place { pan: 0.0, far: 0.3, after: 0.0 };
                // The door, and then the chain takes the weight.
                self.ring(640.0, 0.14, 0.5, 0.001, at);
                self.ring(1013.0, 0.09, 0.35, 0.001, at);
                self.burst(1800.0, 1.0, 0.4, 0.015, 0.0005, at);
                for i in 0..12 {
                    let at = Place { far: 0.3 + 0.04 * i as f32, after: 0.55 + i as f32 * 0.14, ..at };
                    let pitch = self.dice.range(0.95, 1.05);
                    self.ring(470.0 * pitch, 0.07, 0.10, 0.001, at);
                    self.burst(1250.0 * pitch, 1.2, 0.12, 0.014, 0.0005, at);
                }
            }
            Cue::Dark => {
                // Great switches, further and further away, and a tone that runs down.
                for i in 0..8 {
                    let at = Place { pan: if i % 2 == 0 { -0.4 } else { 0.4 }, far: 0.55 + 0.05 * i as f32, after: 0.3 + i as f32 * (0.55 + 0.06 * i as f32) };
                    let loud = 1.0 - 0.09 * i as f32;
                    self.ring(49.0, 0.55 * loud, 0.5, 0.002, at);
                    self.ring(98.0, 0.22 * loud, 0.25, 0.002, at);
                    self.burst(340.0, 0.9, 0.40 * loud, 0.05, 0.001, at);
                }
            }
            Cue::Take | Cue::Tear | Cue::Page => {
                let (pitch, lasts) = match cue {
                    Cue::Take => (900.0, 0.05),
                    Cue::Tear => (2100.0, 0.16),
                    _ => (3200.0, 0.09),
                };
                for i in 0..3 {
                    let at = Place { pan: self.dice.range(-0.2, 0.3), far: 0.1, after: i as f32 * 0.07 };
                    let pitch = pitch * self.dice.range(0.85, 1.2);
                    self.burst(pitch, 0.7, 0.13, lasts, 0.012, at);
                }
            }
            Cue::Eat => {
                for i in 0..4 {
                    let at = Place { pan: 0.0, far: WITHIN, after: i as f32 * 0.33 };
                    let pitch = self.dice.range(520.0, 900.0);
                    self.burst(pitch, 1.1, 0.26, 0.030, 0.004, at);
                    self.burst(pitch * 2.6, 0.9, 0.10, 0.018, 0.002, Place { after: at.after + 0.05, ..at });
                }
            }
            Cue::Warm | Cue::Fire => {
                let at = Place { pan: 0.15, far: 0.15, after: 0.0 };
                self.burst(480.0, 0.6, 0.45, 0.45, 0.10, at);
                self.ring(164.8, 0.10, 0.9, 0.12, at);
                self.ring(247.0, 0.07, 0.8, 0.16, at);
                if cue == Cue::Fire {
                    for i in 0..9 {
                        let at = Place { after: 0.2 + i as f32 * 0.11 * self.dice.range(0.6, 1.5), ..at };
                        let pitch = self.dice.range(1300.0, 3600.0);
                        self.burst(pitch, 1.4, 0.16, 0.007, 0.0004, at);
                    }
                }
            }
            Cue::Found => {
                // A great bell, and one that answers from high above.
                let at = Place { pan: 0.0, far: 0.55, after: 0.0 };
                for (ratio, loud, lasts) in [(0.5, 0.30, 2.3), (1.0, 0.34, 2.2), (1.2, 0.20, 2.0), (1.5, 0.14, 1.9), (2.0, 0.20, 1.7), (2.67, 0.10, 1.2)] {
                    self.ring(196.0 * ratio, loud, lasts, 0.003, at);
                    self.ring(392.0 * ratio, loud * 0.3, lasts * 0.7, 0.02, Place { far: 0.9, after: 1.1, ..at });
                }
            }
            Cue::Gather => {
                for i in 0..7 {
                    let at = Place { pan: 0.0, far: 0.35, after: i as f32 * 0.11 };
                    self.ring(330.0 * 1.122f32.powi(i), 0.09, 0.30, 0.05, at);
                }
            }
            Cue::Orb => {
                // The lowest notes of the chord, each let go a little lower than it was.
                for (i, pitch) in [110.0, 103.8, 82.5, 77.0, 55.0, 41.2].into_iter().enumerate() {
                    let at = Place { pan: (i as f32 * 1.9).sin() * 0.5, far: 0.75, after: i as f32 * 0.8 };
                    self.ring(pitch, 0.34, 2.0, 0.25, at);
                    self.ring(pitch * 1.006, 0.22, 1.8, 0.3, at);
                }
            }
        }
    }

    /// A shoe on stone: the heel, then the ball of the foot. Below, the floor rings back.
    fn step(&mut self, loud: f32, far: f32, side: f32, after: f32) {
        let pitch = self.dice.range(0.93, 1.07);
        let at = Place { pan: side, far, after };
        self.ring(88.0 * pitch, 0.30 * loud, 0.045, 0.001, at);
        self.ring(176.0 * pitch, 0.11 * loud, 0.03, 0.001, at);
        self.burst(720.0 * pitch, 1.3, 0.34 * loud, 0.014, 0.0006, at);
        self.burst(3100.0 * pitch, 0.9, 0.10 * loud, 0.006, 0.0003, at);
        let ball = Place { after: after + 0.085 - 0.03 * loud, ..at };
        self.burst(540.0 * pitch, 1.1, 0.16 * loud, 0.018, 0.002, ball);
        self.burst(2500.0 * pitch, 0.7, 0.035 * loud, 0.05, 0.012, ball);
        let depth = self.now.depth;
        if depth > 0.02 {
            for (note, much, fades) in [(213.0, 0.05, 0.5), (377.0, 0.035, 0.38), (611.0, 0.022, 0.3), (987.0, 0.012, 0.22)] {
                self.ring(note * pitch, much * loud * depth, fades, 0.002, Place { far: 0.55, ..at });
            }
        }
    }

    /// Starts whatever is due. `dt` is in seconds.
    fn happen(&mut self, dt: f32) {
        let depth = self.now.depth * self.now.inside;
        self.time += dt;
        self.drip -= dt * depth;
        self.tick -= dt * depth;
        self.moan -= dt * depth;
        self.knock -= dt * smooth(0.6, 1.0, depth);
        if self.drip < 0.0 {
            self.drip = self.dice.range(0.7, 5.5);
            let at = Place { pan: self.dice.range(-0.9, 0.9), far: self.dice.range(0.6, 0.95), after: 0.0 };
            let (pitch, loud) = (self.dice.range(0.75, 1.5), self.dice.range(0.02, 0.085));
            self.ring(980.0 * pitch, loud, 0.018, 0.001, at);
            self.ring(1720.0 * pitch, loud * 0.9, 0.055, 0.004, Place { after: 0.021, ..at });
        }
        if self.tick < 0.0 {
            // Metal cooling down: a few at once, then nothing for a while.
            self.tick = if self.dice.roll() < 0.6 { self.dice.range(0.06, 0.4) } else { self.dice.range(1.5, 6.0) };
            let at = Place { pan: self.dice.range(-1.0, 1.0), far: self.dice.range(0.4, 0.9), after: 0.0 };
            let (pitch, loud) = (self.dice.range(2400.0, 5200.0), self.dice.range(0.008, 0.04));
            self.ring(pitch, loud, 0.012, 0.0003, at);
            self.ring(pitch * 1.53, loud * 0.5, 0.008, 0.0003, at);
        }
        if self.moan < 0.0 && self.groan.is_none() {
            self.moan = self.dice.range(9.0, 24.0);
            let from = self.dice.range(44.0, 84.0);
            self.groan = Some(Groan {
                time: 0.0,
                length: self.dice.range(3.0, 6.5),
                from,
                to: from * self.dice.range(0.72, 1.22),
                pan: self.dice.range(-0.8, 0.8),
                phase: 0.0,
                filters: Default::default(),
            });
        }
        if self.knock < 0.0 {
            // Far away, and never closer.
            self.knock = self.dice.range(35.0, 90.0);
            let at = Place { pan: self.dice.range(-0.9, 0.9), far: 1.0, after: 0.0 };
            let gap = self.dice.range(0.5, 0.8);
            for i in 0..3 {
                let at = Place { after: i as f32 * gap, ..at };
                self.ring(66.0, 0.30, 0.13, 0.004, at);
                self.ring(131.0, 0.10, 0.09, 0.003, at);
            }
        }
        // You stop. Sometimes, in the dark, there is one step more.
        self.stood += dt;
        if self.stood > 0.62 {
            if self.steps > 7 && depth > 0.5 && self.dice.roll() < 0.3 {
                let side = if self.dice.roll() < 0.5 { -0.85 } else { 0.85 };
                self.step(0.34, 0.9, side, 0.0);
            }
            self.steps = 0;
        }
        // With your eyes shut there is a heart.
        if self.now.closed > 0.5 && self.now.body > 0.5 {
            self.beat -= dt;
            if self.beat < 0.0 {
                self.beat = 0.92;
                let at = Place { pan: 0.0, far: WITHIN, after: 0.0 };
                // The higher note is for speakers that cannot play the lower one.
                for (pitch, loud, after) in [(49.0, 0.42, 0.0), (147.0, 0.13, 0.0), (61.0, 0.30, 0.27), (178.0, 0.09, 0.27)] {
                    self.ring(pitch, loud, 0.06, 0.008, Place { after, ..at });
                }
            }
        }
    }

    fn breathe(&mut self, dt: f32) -> f32 {
        let (effort, rate) = (self.now.effort, self.rate);
        let b = &mut self.breath;
        b.time += dt;
        if b.time > b.length {
            b.time -= b.length;
            b.length = mix(4.5, 1.35, effort.sqrt()) * self.dice.range(0.9, 1.12);
            b.strength = self.dice.range(0.85, 1.15);
        }
        let at = b.time / b.length;
        // In through the nose and mouth, a moment, and out. Then a rest, which hard work does away with.
        let rest = mix(0.74, 0.97, effort);
        let (inhale, exhale) = (at / (rest * 0.44), (at - rest * 0.48) / (rest * 0.52));
        // Air in a throat hisses far less than plain noise does.
        let noise = b.soft.run(self.dice.noise(), 2100.0 / rate, 0.6).0;
        let (loud, pitches, shares) = if inhale < 1.0 {
            let swell = (inhale * std::f32::consts::PI).sin().powf(1.3);
            (swell * 0.75, [820.0 + 420.0 * inhale, 1900.0 + 700.0 * inhale, 4300.0], [0.5, 0.8, 0.42])
        } else if (0.0..1.0).contains(&exhale) {
            let fall = smooth(0.0, 0.14, exhale) * (1.0 - exhale).powf(1.4);
            (fall * 1.1, [620.0 - 190.0 * exhale, 1350.0 - 350.0 * exhale, 3000.0], [1.0, 0.5, 0.2])
        } else {
            (0.0, [500.0, 1200.0, 3000.0], [0.0; 3])
        };
        // It is hard to breathe evenly in the dark.
        let shake = 1.0 - 0.34 * self.now.depth * (0.5 + 0.5 * (self.time * TAU * 6.3).sin());
        let mut sum = 0.0;
        for ((f, pitch), share) in b.filters.iter_mut().zip(pitches).zip(shares) {
            sum += f.run(noise, pitch / rate, 1.7).1 * share;
        }
        let out_cold = smooth(0.75, 1.0, self.now.closed);
        sum * loud * shake * b.strength * mix(0.16, 0.46, effort) * self.now.body * (1.0 - 0.85 * out_cold)
    }

    fn chord(&mut self) -> [f32; 2] {
        let now = self.now;
        let mut out = [0.0; 2];
        let all = CHORD.iter().chain(&WRONG).enumerate();
        for (i, (ratio, loud)) in all {
            let wrong = i >= CHORD.len();
            // Going down, the high notes are lost first, and then only the wrong ones keep the lowest company.
            let share = if wrong { now.depth * 0.5 } else { (1.0 - now.depth).powf(0.5 * ratio) + if i == 0 { now.depth * 0.5 } else { 0.0 } };
            let pure = if wrong { 0.0 } else { now.purity };
            let note = &mut self.notes[i];
            let swell = 0.78 + 0.22 * (self.time * (0.11 + 0.017 * i as f32) * TAU + note.swell).sin();
            for (side, phase) in note.phases.iter_mut().enumerate() {
                let pitch = ROOT * ratio * (1.0 + 0.011 * note.off[side] * (1.0 - pure));
                *phase = (*phase + pitch / self.rate).fract();
                let v = (*phase * TAU).sin() * loud * share * swell;
                out[side] += v * 0.75;
                out[1 - side] += v * 0.35;
            }
        }
        out.map(|v| v * 0.035 * now.inside)
    }

    /// What a Measurer sounds like is a wet finger on glass, never quite in tune with itself. A Mender is a
    /// choir, and it is beautiful.
    fn voices(&mut self) -> [f32; 2] {
        let now = self.now;
        if now.watched + now.hunted < 1e-4 {
            return [0.0; 2];
        }
        let mut out = [0.0; 2];
        let pulse = 0.62 + 0.38 * (self.time * TAU * mix(0.9, 2.6, now.hunted)).sin();
        let notes = [(1318.5, 0.5), (1324.3, 0.5), (1975.5, 0.16), (220.0, 1.0), (277.2, 0.7), (329.6, 0.7), (659.3, 0.35)];
        for (i, (phase, (pitch, loud))) in self.voices.iter_mut().zip(notes).enumerate() {
            let sings = 1.0 + 0.004 * (self.time * (4.6 + 0.3 * i as f32)).sin();
            *phase = (*phase + pitch * sings / self.rate).fract();
            let wave = (*phase * TAU).sin();
            let much = if i < 3 { 0.030 * now.watched * (0.7 + 0.3 * (self.time * 0.8).sin()) } else { 0.075 * now.hunted * pulse };
            let v = (wave + 0.3 * (*phase * 2.0 * TAU).sin()) * loud * much;
            let side = if i % 2 == 0 { 0.62 } else { 0.38 };
            out[0] += v * side;
            out[1] += v * (1.0 - side);
        }
        out
    }

    fn groans(&mut self, dt: f32) -> Option<(f32, f32)> {
        let rate = self.rate;
        let g = self.groan.as_mut()?;
        g.time += dt;
        let at = g.time / g.length;
        // Something heavy gives way: it sticks and slips, so its pitch shivers.
        let shiver = 1.0 + 0.05 * (g.time * 23.0).sin() * (g.time * 3.7).sin();
        g.phase = (g.phase + mix(g.from, g.to, smooth(0.1, 0.9, at)) * shiver / rate).fract();
        let saw = g.phase * 2.0 - 1.0;
        let body = [(173.0, 1.0), (311.0, 0.7), (547.0, 0.35)];
        let mut sum = 0.0;
        for (f, (pitch, loud)) in g.filters.iter_mut().zip(body) {
            sum += f.run(saw, pitch * (1.0 + 0.12 * at) / rate, 5.0).1 * loud;
        }
        let found = (sum * smooth(0.0, 0.3, at) * (1.0 - smooth(0.55, 1.0, at)) * 0.21, g.pan);
        if at > 1.0 {
            self.groan = None;
        }
        Some(found)
    }

    /// Fills a piece of sound, left and right.
    pub fn play(&mut self, out: &mut [[f32; 2]]) {
        let dt = 1.0 / self.rate;
        for block in out.chunks_mut(BLOCK) {
            let much = 1.0 - (-dt * block.len() as f32 / 0.06).exp();
            let (now, to) = (&mut self.now, &self.scene);
            for (v, to) in [
                (&mut now.volume, to.volume),
                (&mut now.inside, to.inside),
                (&mut now.depth, to.depth),
                (&mut now.purity, to.purity),
                (&mut now.body, to.body),
                (&mut now.effort, to.effort),
                (&mut now.speed, to.speed),
                (&mut now.closed, to.closed),
                (&mut now.watched, to.watched),
                (&mut now.hunted, to.hunted),
            ] {
                *v += (to - *v) * much;
            }
            self.happen(dt * block.len() as f32);
            self.rings.retain(|r| !r.is_over());
            self.bursts.retain(|b| !b.is_over());
            for frame in block {
                *frame = self.sample(dt);
            }
        }
    }

    fn sample(&mut self, dt: f32) -> [f32; 2] {
        let now = self.now;
        let (mut near, mut far, mut within) = ([0.0; 2], [0.0; 2], [0.0; 2]);
        let mut add = |v: f32, at: f32, away: f32| {
            for (i, side) in pan(at).into_iter().enumerate() {
                if away == WITHIN {
                    within[i] += v * side;
                    continue;
                }
                near[i] += v * side * (1.0 - away);
                far[i] += v * side * away;
            }
        };
        for r in &mut self.rings {
            add(r.next(), r.pan, r.far);
        }
        for b in &mut self.bursts {
            add(b.next(&mut self.dice), b.pan, b.far);
        }
        if let Some((v, at)) = self.groans(dt) {
            add(v, at, 0.8);
        }
        // Machinery, somewhere below everything.
        let throb = 0.72 + 0.28 * (self.time * TAU * 0.61).sin();
        let noise = self.dice.noise();
        for (f, pitch) in self.hum.iter_mut().zip([58.0, 117.0]) {
            add(f.run(noise, pitch / self.rate, 7.0).1 * 0.30 * now.depth * now.inside * throb, 0.0, 0.25);
        }
        let rush = smooth(3.0, 55.0, now.speed);
        if rush > 0.0 {
            for (i, f) in self.wind.iter_mut().enumerate() {
                let noise = self.dice.noise();
                let pitch = mix(240.0, 950.0, rush) * (1.0 + 0.1 * (self.time * (1.9 + i as f32)).sin());
                add(f.run(noise, pitch / self.rate, 0.8).1 * 2.6 * rush * now.inside, i as f32 * 1.6 - 0.8, 0.1);
            }
        }
        // The void has no walls.
        let lasts = mix(8.5, 5.0, now.depth);
        let bright = mix(5200.0, 2100.0, now.depth);
        let tail = self.hall.run(far.map(|v| v * now.inside), lasts, bright);
        let chord = self.chord();
        let voices = self.voices();
        let breath = self.breathe(dt);
        let shut = (1.0 - now.closed).powi(2);
        std::array::from_fn(|i| {
            let world = near[i] + tail[i] * 0.62 + chord[i] + voices[i];
            // Out cold, you hear it as if from under water.
            let muffled = self.muffle[i].run(world, (230.0 + 17_000.0 * shut) / self.rate, 0.7).0;
            ((muffled + within[i] + breath * 6.2) * now.volume).tanh()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f32 = 48_000.0;

    fn hear(s: &mut Synth, seconds: f32) -> Vec<[f32; 2]> {
        let mut out = vec![[0.0; 2]; (seconds * RATE) as usize];
        s.play(&mut out);
        out
    }

    /// Loudness in decibels.
    fn loud(sound: &[[f32; 2]]) -> f32 {
        let sum: f32 = sound.iter().map(|[l, r]| l * l + r * r).sum();
        10.0 * (sum / (2 * sound.len()) as f32).max(1e-12).log10()
    }

    #[test]
    fn everything_at_once_stays_finite_and_below_the_limit() {
        let mut s = Synth::new(RATE);
        s.set(Scene { depth: 1.0, effort: 1.0, speed: 55.0, watched: 1.0, hunted: 1.0, ..Scene::default() });
        for i in 0..200 {
            s.cue([Cue::Step(8.5), Cue::Hand, Cue::Land(20.0), Cue::Break, Cue::Wake, Cue::Mend, Cue::Smash, Cue::Chain, Cue::Stones, Cue::Cage, Cue::Dark, Cue::Orb, Cue::Take, Cue::Eat, Cue::Warm, Cue::Tear, Cue::Page, Cue::Found, Cue::Gather, Cue::Fire][i % 20]);
            assert!(hear(&mut s, 0.02).iter().flatten().all(|v| v.is_finite() && v.abs() < 1.0));
        }
        // And it all fades away again.
        s.set(Scene { body: 0.0, ..Scene::default() });
        let after = hear(&mut s, 25.0);
        assert!(s.rings.is_empty() && s.bursts.is_empty());
        assert!(loud(&after[20 * RATE as usize..]) < -24.0);
    }

    #[test]
    fn breath_is_the_loudest_thing_in_the_street_and_all_there_is_outside() {
        let street = Scene::default();
        let level = |scene: Scene| {
            let mut s = Synth::new(RATE);
            s.set(scene);
            hear(&mut s, 3.0);
            loud(&hear(&mut s, 18.0))
        };
        let chord = level(Scene { body: 0.0, ..street });
        let breath = level(Scene { inside: 0.0, ..street });
        assert!(breath > chord, "breath {breath}, chord {chord}");
        assert!(level(Scene { body: 0.0, inside: 0.0, ..street }) < -100.0);
        assert!(level(Scene { effort: 1.0, ..street }) > breath + 6.0);
        assert!(level(Scene { volume: 0.0, ..street }) < -100.0);
    }

    #[test]
    fn it_is_fast_enough_to_play() {
        let mut s = Synth::new(RATE);
        s.set(Scene { depth: 1.0, effort: 1.0, speed: 30.0, ..Scene::default() });
        let start = std::time::Instant::now();
        for _ in 0..20 {
            s.cue(Cue::Step(8.5));
            hear(&mut s, 0.5);
        }
        let share = start.elapsed().as_secs_f32() / 10.0;
        println!("{:.1}% of one processor core", share * 100.0);
        // Generous, because tests also run unoptimised and side by side.
        assert!(share < 0.8);
    }
}
