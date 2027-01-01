//! Plays a `Synth` on the computer's usual sound device.

use crate::{Cue, Scene};
use std::sync::mpsc::Sender;

#[cfg_attr(not(windows), allow(dead_code))]
enum Message {
    Scene(Scene),
    Cue(Cue),
}

/// Plays for as long as it exists.
pub struct Speaker {
    say: Sender<Message>,
    /// How it plays, for the log. Never the name of the device: people name those after themselves.
    pub about: String,
    #[cfg(windows)]
    _stream: cpal::Stream,
}

impl Speaker {
    pub fn set(&self, scene: Scene) {
        let _ = self.say.send(Message::Scene(scene));
    }

    pub fn cue(&self, cue: Cue) {
        let _ = self.say.send(Message::Cue(cue));
    }

    #[cfg(not(windows))]
    pub fn open() -> Result<Speaker, String> {
        Err("sound is only played on Windows so far".into())
    }

    #[cfg(windows)]
    pub fn open() -> Result<Speaker, String> {
        use crate::Synth;
        use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

        let device = cpal::default_host().default_output_device().ok_or("there is no sound device")?;
        let found = device.default_output_config().map_err(|e| format!("sound device: {:?}", e.kind()))?;
        // Windows mixes in this format, whatever the device itself wants.
        if found.sample_format() != cpal::SampleFormat::F32 {
            return Err(format!("the sound device wants {}", found.sample_format()));
        }
        let config: cpal::StreamConfig = found.into();
        let (rate, channels) = (config.sample_rate, config.channels as usize);
        let (say, heard) = std::sync::mpsc::channel();
        let mut synth = Synth::new(rate as f32);
        let mut frames = vec![[0.0f32; 2]; 1024];
        let play = move |out: &mut [f32], _: &cpal::OutputCallbackInfo| {
            while let Ok(message) = heard.try_recv() {
                match message {
                    Message::Scene(s) => synth.set(s),
                    Message::Cue(c) => synth.cue(c),
                }
            }
            for part in out.chunks_mut(1024 * channels) {
                let frames = &mut frames[..part.len() / channels];
                synth.play(frames);
                for (to, from) in part.chunks_mut(channels).zip(frames) {
                    to.fill(0.0);
                    if channels == 1 {
                        to[0] = (from[0] + from[1]) * 0.5;
                    } else {
                        to[..2].copy_from_slice(from);
                    }
                }
            }
        };
        let stream = device
            .build_output_stream(config, play, |_| {}, None)
            .map_err(|e| format!("starting sound: {:?}", e.kind()))?;
        stream.play().map_err(|e| format!("starting sound: {:?}", e.kind()))?;
        Ok(Speaker { say, about: format!("{rate} Hz, {channels} channels"), _stream: stream })
    }
}
