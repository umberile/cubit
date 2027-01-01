//! What the sounds are made of.

use std::f32::consts::TAU;

/// Noise that is the same every time.
pub struct Dice(u32);

impl Dice {
    pub fn new(seed: u32) -> Dice {
        Dice(seed | 1)
    }

    /// Between 0 and 1.
    pub fn roll(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / (1 << 24) as f32
    }

    pub fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.roll()
    }

    /// Between -1 and 1.
    pub fn noise(&mut self) -> f32 {
        self.roll() * 2.0 - 1.0
    }
}

/// Lets through what is near one pitch (`band`), or below it (`low`).
#[derive(Clone, Copy, Default)]
pub struct Filter {
    a: f32,
    b: f32,
}

impl Filter {
    /// `pitch` is a share of the sample rate. A higher `q` is narrower. Returns (low, band).
    pub fn run(&mut self, input: f32, pitch: f32, q: f32) -> (f32, f32) {
        let g = (std::f32::consts::PI * pitch.clamp(1e-5, 0.45)).tan();
        let k = 1.0 / q;
        let a1 = 1.0 / (1.0 + g * (g + k));
        let v3 = input - self.b;
        let v1 = a1 * self.a + g * a1 * v3;
        let v2 = self.b + g * v1;
        self.a = 2.0 * v1 - self.a;
        self.b = 2.0 * v2 - self.b;
        (v2, v1 * k)
    }
}

/// One thing that rings and fades. A struck object is several at once.
#[derive(Clone, Copy)]
pub struct Ring {
    pub re: f32,
    pub im: f32,
    turn: [f32; 2],
    loud: f32,
    fade: f32,
    /// What is still missing from full loudness.
    rise: f32,
    soften: f32,
    pub pan: f32,
    /// See `Place`.
    pub far: f32,
    /// Samples until it starts.
    wait: u32,
}

pub const WITHIN: f32 = -1.0;

/// Where a sound is.
#[derive(Clone, Copy)]
pub struct Place {
    pub pan: f32,
    /// How much of it reaches you from the walls and not directly. `WITHIN` if it is in your own body.
    pub far: f32,
    /// Seconds until it starts.
    pub after: f32,
}

impl Ring {
    /// `fades` and `rises` are in seconds.
    pub fn new(rate: f32, pitch: f32, loud: f32, fades: f32, rises: f32, at: Place) -> Ring {
        let (sin, cos) = (TAU * pitch / rate).sin_cos();
        let per = |seconds: f32| (-1.0 / (seconds.max(1e-4) * rate)).exp();
        Ring {
            re: 0.0,
            im: 1.0,
            turn: [cos, sin],
            loud,
            fade: per(fades),
            rise: 1.0,
            soften: per(rises),
            pan: at.pan,
            far: at.far,
            wait: (at.after * rate) as u32,
        }
    }

    pub fn next(&mut self) -> f32 {
        if self.wait > 0 {
            self.wait -= 1;
            return 0.0;
        }
        let [c, s] = self.turn;
        (self.re, self.im) = (self.re * c + self.im * s, self.im * c - self.re * s);
        self.loud *= self.fade;
        self.rise *= self.soften;
        self.re * self.loud * (1.0 - self.rise)
    }

    pub fn is_over(&self) -> bool {
        self.wait == 0 && self.loud < 1e-5
    }
}

/// A short rush of noise around one pitch: a scrape, a slap, a click.
#[derive(Clone, Copy)]
pub struct Burst {
    filter: Filter,
    pitch: f32,
    q: f32,
    loud: f32,
    fade: f32,
    rise: f32,
    soften: f32,
    pub pan: f32,
    pub far: f32,
    wait: u32,
}

impl Burst {
    #[allow(clippy::too_many_arguments)]
    pub fn new(rate: f32, pitch: f32, q: f32, loud: f32, fades: f32, rises: f32, at: Place) -> Burst {
        let per = |seconds: f32| (-1.0 / (seconds.max(1e-4) * rate)).exp();
        Burst {
            filter: Filter::default(),
            pitch: pitch / rate,
            q,
            loud,
            fade: per(fades),
            rise: 1.0,
            soften: per(rises),
            pan: at.pan,
            far: at.far,
            wait: (at.after * rate) as u32,
        }
    }

    pub fn next(&mut self, dice: &mut Dice) -> f32 {
        if self.wait > 0 {
            self.wait -= 1;
            return 0.0;
        }
        self.loud *= self.fade;
        self.rise *= self.soften;
        self.filter.run(dice.noise(), self.pitch, self.q).1 * self.loud * (1.0 - self.rise)
    }

    pub fn is_over(&self) -> bool {
        self.wait == 0 && self.loud < 1e-5
    }
}

const LINES: usize = 8;

/// The size of the place: eight echoes that feed each other until they are a single long tail.
pub struct Hall {
    lines: [Vec<f32>; LINES],
    at: [usize; LINES],
    dull: [f32; LINES],
    seconds: [f32; LINES],
    rate: f32,
}

impl Hall {
    pub fn new(rate: f32) -> Hall {
        // No two share a common measure, or the tail would ring.
        let seconds = [0.0613, 0.0737, 0.0891, 0.1039, 0.1217, 0.1423, 0.1627, 0.1873];
        Hall {
            lines: seconds.map(|s| vec![0.0; (s * rate) as usize + 1]),
            at: [0; LINES],
            dull: [0.0; LINES],
            seconds,
            rate,
        }
    }

    /// `lasts` is how long it takes to fall silent, in seconds. `bright` is the highest pitch that
    /// survives the walls.
    pub fn run(&mut self, input: [f32; 2], lasts: f32, bright: f32) -> [f32; 2] {
        let pass = 1.0 - (-TAU * bright / self.rate).exp();
        let mut heard = [0.0; LINES];
        for (i, h) in heard.iter_mut().enumerate() {
            self.dull[i] += (self.lines[i][self.at[i]] - self.dull[i]) * pass;
            // -60 dB after `lasts`.
            *h = self.dull[i] * (-6.908 * self.seconds[i] / lasts).exp();
        }
        let shared = heard.iter().sum::<f32>() * 2.0 / LINES as f32;
        for (i, h) in heard.iter().enumerate() {
            let line = &mut self.lines[i];
            // Never quite zero: processors are very slow with what almost is.
            line[self.at[i]] = input[i % 2] + h - shared + 1e-20;
            self.at[i] = (self.at[i] + 1) % line.len();
        }
        let side = |s: usize| (heard[s] - heard[s + 2] + heard[s + 4] - heard[s + 6]) * 0.5;
        [side(0), side(1)]
    }
}

/// Left and right shares of a sound, from -1 (left) to 1.
pub fn pan(at: f32) -> [f32; 2] {
    let (sin, cos) = ((at + 1.0) * std::f32::consts::FRAC_PI_4).sin_cos();
    [cos, sin]
}
