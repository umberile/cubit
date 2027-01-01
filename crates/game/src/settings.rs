//! What the player can choose, and `settings.txt`, where it is kept.

use crate::keys::{Action, Keys};
use crate::log;
use std::fs;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Setting {
    Brightness,
    View,
    Resolution,
    FullScreen,
    VSync,
    MouseSpeed,
    InvertMouse,
    Volume,
}

/// How a setting looks in the menu and in the file, and what it can be.
pub struct About {
    pub label: &'static str,
    /// Its name in `settings.txt`.
    key: &'static str,
    pub hint: &'static str,
    pub least: i32,
    pub most: i32,
    pub step: i32,
    usual: i32,
}

impl About {
    pub fn is_switch(&self) -> bool {
        (self.least, self.most) == (0, 1)
    }
}

impl Setting {
    pub const ALL: [Setting; 8] = [
        Setting::Brightness,
        Setting::View,
        Setting::Resolution,
        Setting::FullScreen,
        Setting::VSync,
        Setting::MouseSpeed,
        Setting::InvertMouse,
        Setting::Volume,
    ];

    pub fn about(self) -> About {
        let a = |label, key, hint, [least, most, step]: [i32; 3], usual| About { label, key, hint, least, most, step, usual };
        match self {
            Setting::Brightness => a("Brightness", "brightness", "How much you can make out in the dark.", [50, 200, 5], 100),
            Setting::View => a("Field of view", "field-of-view", "How much you see at once, from left to right on a wide screen.", [75, 120, 1], 97),
            Setting::Resolution => a("Resolution", "resolution", "Lower is faster and less sharp. Writing stays sharp.", [50, 100, 5], 100),
            Setting::FullScreen => a("Full screen", "full-screen", "F11 does the same.", [0, 1, 1], 0),
            Setting::VSync => a("V-sync", "v-sync", "On is calm. Off is as fast as it can be, and may tear the picture.", [0, 1, 1], 1),
            Setting::MouseSpeed => a("Mouse speed", "mouse-speed", "How far you turn when you move the mouse.", [10, 300, 5], 100),
            Setting::InvertMouse => a("Invert mouse", "invert-mouse", "Pull the mouse towards you to look up.", [0, 1, 1], 0),
            Setting::Volume => a("Volume", "volume", "", [0, 100, 5], 100),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {
    values: [i32; Setting::ALL.len()],
    pub keys: Keys,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings { values: Setting::ALL.map(|s| s.about().usual), keys: Keys::default() }
    }
}

impl Settings {
    pub fn get(&self, s: Setting) -> i32 {
        self.values[s as usize]
    }

    pub fn is_on(&self, s: Setting) -> bool {
        self.get(s) != 0
    }

    pub fn set(&mut self, s: Setting, value: i32) {
        let a = s.about();
        self.values[s as usize] = value.clamp(a.least, a.most);
    }

    pub fn toggle(&mut self, s: Setting) {
        self.set(s, 1 - self.get(s).min(1));
    }

    /// From the bottom of the picture to the top, in radians. The setting is the width at 16:9, and a
    /// wider window shows more at the sides.
    pub fn fov_y(&self) -> f32 {
        2.0 * ((self.get(Setting::View) as f32 * 0.5).to_radians().tan() * 9.0 / 16.0).atan()
    }

    pub fn exposure(&self) -> f32 {
        self.get(Setting::Brightness) as f32 / 100.0
    }

    pub fn resolution(&self) -> f32 {
        self.get(Setting::Resolution) as f32 / 100.0
    }

    /// Ears hear loudness in ratios, so half way has to be less than half as strong.
    pub fn volume(&self) -> f32 {
        (self.get(Setting::Volume) as f32 / 100.0).powi(2)
    }

    /// How much to multiply a movement of the mouse with, sideways and up.
    pub fn mouse(&self) -> [f64; 2] {
        let speed = self.get(Setting::MouseSpeed) as f64 / 100.0;
        [speed, if self.is_on(Setting::InvertMouse) { -speed } else { speed }]
    }

    /// One `name = value` per line. Whatever cannot be understood stays as it usually is.
    fn read(text: &str) -> Settings {
        let mut settings = Settings::default();
        for (key, value) in text.lines().filter_map(|l| l.split_once('=')) {
            if let Some(action) = Action::ALL.into_iter().find(|a| a.about().key == key.trim()) {
                settings.keys.read(action, value.trim());
                continue;
            }
            let found = Setting::ALL.into_iter().find(|s| s.about().key == key.trim());
            let value = match value.trim() {
                "on" => Some(1),
                "off" => Some(0),
                number => number.parse().ok(),
            };
            if let (Some(s), Some(v)) = (found, value) {
                settings.set(s, v);
            }
        }
        settings
    }

    fn write(&self) -> Vec<String> {
        let line = |s: Setting| {
            let (a, v) = (s.about(), self.get(s));
            let value = if a.is_switch() { ["off", "on"][v as usize].into() } else { v.to_string() };
            format!("{} = {value}", a.key)
        };
        let keys = Action::ALL.map(|a| format!("{} = {}", a.about().key, self.keys.get(a).name()));
        Setting::ALL.map(line).into_iter().chain(keys).collect()
    }

    /// What was chosen last time.
    pub fn load() -> Settings {
        let file = log::folder().and_then(|f| fs::read_to_string(f.join("settings.txt")).ok());
        file.map_or_else(Settings::default, |text| Settings::read(&text))
    }

    /// False if the folder cannot be written to.
    pub fn save(&self) -> bool {
        let Some(folder) = log::folder() else { return false };
        // Written beside it first, so that a crash never leaves half a file.
        let (new, file) = (folder.join("settings.new"), folder.join("settings.txt"));
        let text = self.write().join("\r\n") + "\r\n";
        fs::write(&new, text).and_then(|_| fs::rename(&new, file)).is_ok()
    }

    /// In one line, for the log.
    pub fn describe(&self) -> String {
        // Keys only where they are not the usual ones.
        let usual = Settings::default().write();
        let worth = |(i, line): (usize, String)| (i < Setting::ALL.len() || line != usual[i]).then_some(line);
        self.write().into_iter().enumerate().filter_map(worth).collect::<Vec<_>>().join(", ").replace(" = ", " ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn they_survive_being_written_and_read() {
        let mut s = Settings::default();
        for (i, setting) in Setting::ALL.into_iter().enumerate() {
            assert_eq!(setting as usize, i);
            let a = setting.about();
            assert!((a.least..=a.most).contains(&a.usual) && (a.most - a.least) % a.step == 0, "{}", a.label);
            s.set(setting, a.least);
        }
        assert_eq!(Settings::read(&s.write().join("\r\n")), s);
        assert_eq!(s.volume(), 0.0);
    }

    #[test]
    fn saving_again_replaces_the_file() {
        // Beside the test program, and not the player's.
        let mut s = Settings::default();
        for volume in [30, 55] {
            s.set(Setting::Volume, volume);
            assert!(s.save());
            assert_eq!(Settings::load(), s);
        }
    }

    #[test]
    fn a_damaged_file_does_no_harm() {
        let s = Settings::read("volume = 9999\nbrightness=-3\nnonsense\n=\nfield-of-view = wide\nunknown = 4\nfull-screen = on\n\0\0");
        let mut expected = Settings::default();
        expected.set(Setting::Brightness, 50);
        expected.set(Setting::FullScreen, 1);
        assert_eq!(s, expected);
    }

    #[test]
    fn the_usual_view_is_the_one_everything_was_drawn_for() {
        assert!((Settings::default().fov_y() - crate::window::FOV_Y).abs() < 0.01);
    }
}
