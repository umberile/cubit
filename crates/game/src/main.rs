// Release builds are windowed programs on Windows, without a console behind them.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod camera;
mod shot;
mod streamer;
mod window;

use cubit_world::Style;

const HELP: &str = "\
cubit

  cubit                      open the window
  cubit --style NAME         start in: basilica, monolith, engraving, lattice, ossuary
  cubit --view NAME          start at: arrival, gate, nave, below, outside
  cubit --shot FILE.png      draw one picture without opening a window
        --size 1920x1080     size of that picture
        --no-lamp            put out the lamp
";

fn main() {
    if let Err(message) = run() {
        report("cubit could not continue", &message);
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let mut view = 0;
    let mut style = Style::Basilica;
    let mut shot = None;
    let mut size = (1920, 1080);
    let mut lamp = true;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let mut value = |what: &str| args.next().ok_or(format!("{arg} needs {what}\n\n{HELP}"));
        match arg.as_str() {
            "--view" => {
                let name = value("a name")?;
                view = camera::VIEWS
                    .iter()
                    .position(|v| v.0 == name)
                    .ok_or(format!("There is no view called {name}\n\n{HELP}"))?;
            }
            "--style" => {
                let name = value("a name")?;
                style = Style::ALL
                    .into_iter()
                    .find(|s| s.name().eq_ignore_ascii_case(&name))
                    .ok_or(format!("There is no style called {name}\n\n{HELP}"))?;
            }
            "--shot" => shot = Some(value("a file name")?),
            "--size" => {
                let text = value("a size like 1920x1080")?;
                size = text
                    .split_once('x')
                    .and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)))
                    .filter(|&(w, h): &(u32, u32)| (16..=8192).contains(&w) && (16..=8192).contains(&h))
                    // More than 8K takes more memory than a 6 GB card has.
                    .filter(|&(w, h)| w * h <= 7680 * 4320)
                    .ok_or(format!("{text} is not a usable size\n\n{HELP}"))?;
            }
            "--no-lamp" => lamp = false,
            "--help" | "-h" => {
                report("cubit", HELP);
                return Ok(());
            }
            _ => return Err(format!("Unknown option {arg}\n\n{HELP}")),
        }
    }
    let camera = camera::Camera::at_view(view);
    match shot {
        Some(path) => shot::take(&path, size, camera, style, lamp),
        None => window::open(camera, style, lamp),
    }
}

/// Shows a message where the player will see it. Windows release builds have no console.
fn report(title: &str, message: &str) {
    eprintln!("{title}\n\n{message}");
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        #[link(name = "user32")]
        extern "system" {
            fn MessageBoxW(owner: *mut std::ffi::c_void, text: *const u16, title: *const u16, kind: u32) -> i32;
        }
        let wide = |s: &str| std::ffi::OsStr::new(s).encode_wide().chain([0]).collect::<Vec<u16>>();
        // SAFETY: both strings are zero-terminated and outlive the call.
        unsafe { MessageBoxW(std::ptr::null_mut(), wide(message).as_ptr(), wide(title).as_ptr(), 0) };
    }
}
