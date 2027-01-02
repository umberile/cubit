// Release builds are windowed programs on Windows, without a console behind them.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod angels;
mod body;
mod camera;
mod changes;
mod ears;
mod hands;
mod keys;
mod lamp;
mod life;
mod log;
mod menu;
mod places;
mod player;
mod save;
mod settings;
mod shot;
mod solid;
mod story;
mod streamer;
mod tour;
mod travel;
mod window;

use cubit_world::{city::Address, stops::{Row, Stop}, Style};
use settings::{Setting, Settings};

const HELP: &str = "\
cubit

  cubit                      open the window
  cubit --style NAME         start in: basilica, monolith, engraving, lattice, ossuary,
                             refined, tenebrae
  cubit --view NAME          start at: arrival, gate, nave, below, outside
  cubit --at I,H,A,Y,P       start anywhere: stadia inside the gate, metres above the street,
                             metres across it, and the direction in degrees: left, up
  cubit --hall S,H,T         in which hall that is. Side: 0 east, 1 north, 2 west, 3 south.
                             Hall: -46 to 46, with gates at -33, 0 and 33. Storey: 0 to 155.
                             Goes before --at
  cubit --to S,L,H,G         start at a cage, and --at is then in its hall. Side and hall as above.
                             Level: a storey, or -1 to -12 for a foundation. G: stadia inward.
                             There is a cage at 128 and every 12 after it, or every 48 in the
                             foundations, and at 1, 8 and every 12 after it in a hall with a gate
  cubit --fly                start flying instead of walking
  cubit --measure            go on the measuring tour, write log.txt, and close
  cubit --hiding             leave out what is behind walls. The same picture, maybe sooner
  cubit --shot FILE.png      draw one picture without opening a window
        --size 1920x1080     size of that picture, or of the window
        --turning 60         as if the camera were turning, in degrees per second
        --no-lamp            put out the lamp
        --menu               with the menu open
        --keys               with the page of keys open
        --travel             with the sheet of a cage open
        --needs              with what you need and carry on the screen
        --read WHAT          with something to read: 1, 2, 3, carried, citizen
        --angel WHO,METRES   with one of them ahead: measurer or mender
        --fire               carrying the fire. --like N: as much like them, up to 11
        --brightness 150     in percent, and the same for --resolution
        --city FILE          with what was changed in a save, and from where it was made
        --hands POSE         show your hands: idle, run, fall, climb, look
        --gold N --wounds N  how many of their wounds are closed with gold, and how many are open
  cubit --sound FILE.wav     write down what a walk into the dark sounds like
";

fn main() {
    if let Err(message) = run() {
        report("cubit could not continue", &message);
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let mut camera = camera::Camera::at_view(0);
    let mut turning = 0.0f32;
    let mut style = Style::PLAYED;
    let mut shot = None;
    let mut size = None;
    let mut lamp = true;
    let mut hands = None;
    let (mut flying, mut measure, mut hiding) = (false, false, false);
    let mut open = None;
    // Whether to start where a save ends.
    let mut resume = true;
    let mut city = None;
    let mut settings = Settings::default();
    let mut hall = camera::EAST;
    let mut to = None;
    let (mut gold, mut wounds) = (0, 1);
    let (mut life, mut angel, mut needs) = (life::Life::default(), None, false);
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let mut value = |what: &str| args.next().ok_or(format!("{arg} needs {what}\n\n{HELP}"));
        match arg.as_str() {
            "--view" => {
                let name = value("a name")?;
                let view = camera::VIEWS
                    .iter()
                    .position(|v| v.0 == name)
                    .ok_or(format!("There is no view called {name}\n\n{HELP}"))?;
                camera = camera::Camera::at_view(view);
                resume = false;
                flying = view > 0;
                to = None;
            }
            "--style" => {
                let name = value("a name")?;
                style = Style::ALL
                    .into_iter()
                    .find(|s| s.name().split(' ').next().unwrap().eq_ignore_ascii_case(&name))
                    .ok_or(format!("There is no style called {name}\n\n{HELP}"))?;
            }
            "--sound" => {
                let path = value("a file name")?;
                let save = || cubit_sound::write_wav(&mut std::io::BufWriter::new(std::fs::File::create(&path)?), &cubit_sound::demo());
                return save().map_err(|e| format!("Could not write {path}: {e}"));
            }
            "--shot" => shot = Some(value("a file name")?),
            "--size" => {
                let text = value("a size like 1920x1080")?;
                let parsed = text
                    .split_once('x')
                    .and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)))
                    .filter(|&(w, h): &(u32, u32)| (16..=8192).contains(&w) && (16..=8192).contains(&h))
                    // More than 8K takes more memory than a 6 GB card has.
                    .filter(|&(w, h)| w * h <= 7680 * 4320)
                    .ok_or(format!("{text} is not a usable size\n\n{HELP}"))?;
                size = Some(parsed);
            }
            "--at" => {
                let text = value("five numbers, like 1.4,1.68,14,-6,9")?;
                let n: Vec<f64> = text.split(',').filter_map(|n| n.trim().parse().ok()).collect();
                let &[inward, height, across, yaw, pitch] = &n[..] else {
                    return Err(format!("{text} is not five numbers\n\n{HELP}"));
                };
                camera = camera::Camera::within(hall, [inward, height, across], [yaw as f32, pitch as f32]);
                resume = false;
                to = None;
            }
            "--to" => {
                let text = value("four numbers, like 1,40,12,308")?;
                let n: Vec<i32> = text.split(',').filter_map(|n| n.trim().parse().ok()).collect();
                let &[side, level, number, g] = &n[..] else {
                    return Err(format!("{text} is not four numbers\n\n{HELP}"));
                };
                let row = Row::of(side, level, number).ok_or(format!("There is no hall {number} on side {side} at level {level}\n\n{HELP}"))?;
                let near = row.stop(row.index(g));
                if near.g != g {
                    return Err(format!("There is no cage {g} stadia inward in that hall. The nearest is at {}", near.g));
                }
                hall = near.address();
                (flying, resume) = (false, false);
                to = Some(near);
            }
            "--hall" => {
                let text = value("three numbers, like 1,33,0")?;
                let n: Vec<i32> = text.split(',').filter_map(|n| n.trim().parse().ok()).collect();
                let &[side, number, storey] = &n[..] else {
                    return Err(format!("{text} is not three numbers\n\n{HELP}"));
                };
                hall = Address { side, hall: number, storey };
                camera = camera::Camera::within(hall, [1.4, body::EYE, 14.0], [-6.0, 9.0]);
                resume = false;
                to = None;
            }
            "--turning" => {
                let text = value("degrees per second")?;
                turning = text.parse::<f32>().map_err(|_| format!("{text} is not a number\n\n{HELP}"))?.to_radians();
            }
            "--menu" => open = Some(shot::Open::Menu(menu::Leaf::Settings)),
            "--keys" => open = Some(shot::Open::Menu(menu::Leaf::Keys)),
            "--travel" => open = Some(shot::Open::Sheet),
            "--needs" => needs = true,
            "--fire" => (life.ember, life.notes) = (true, 7),
            "--like" => life.likeness = value("a number up to 11")?.parse().ok().filter(|n| *n < life::ALIKE).ok_or(HELP)?,
            "--read" => {
                let what = value("1, 2, 3, carried or citizen")?;
                open = Some(shot::Open::Story(match what.as_str() {
                    "carried" => story::Leaf::Carried,
                    "citizen" => story::Leaf::Citizen { mendings: 7 },
                    n => story::Leaf::Note(n.parse::<usize>().ok().filter(|n| (1..=places::CAMPS.len()).contains(n)).ok_or(format!("There is no note {n}\n\n{HELP}"))? - 1),
                }));
            }
            "--angel" => {
                let text = value("who and how far, like mender,12")?;
                let (who, away) = text.split_once(',').unwrap_or((&text, "14"));
                let kind = match who {
                    "measurer" => angels::Kind::Measurer,
                    "mender" => angels::Kind::Mender,
                    _ => return Err(format!("There is nobody called {who}\n\n{HELP}")),
                };
                angel = Some((kind, away.parse().map_err(|_| HELP)?));
            }
            "--brightness" | "--resolution" => {
                let text = value("a number")?;
                let number = text.parse().map_err(|_| format!("{text} is not a number\n\n{HELP}"))?;
                settings.set(if arg == "--brightness" { Setting::Brightness } else { Setting::Resolution }, number);
            }
            "--city" => {
                let path = value("a file name")?;
                let found = save::Save::from_file(std::path::Path::new(&path)).save();
                city = Some(found.ok_or(format!("{path} cannot be read, or is from a newer version"))?);
            }
            "--no-lamp" => lamp = false,
            "--fly" => (flying, resume) = (true, false),
            "--measure" => measure = true,
            "--hiding" => hiding = true,
            "--hands" => {
                let name = value("a pose")?;
                let doing = hands::Doing::ALL.into_iter().find(|d| d.0 == name);
                hands = Some(doing.ok_or(format!("There is no pose called {name}\n\n{HELP}"))?.1);
            }
            "--gold" => gold = value("a number")?.parse().map_err(|_| HELP)?,
            "--wounds" => wounds = value("a number")?.parse().map_err(|_| HELP)?,
            "--help" | "-h" => {
                report("cubit", HELP);
                return Ok(());
            }
            _ => return Err(format!("Unknown option {arg}\n\n{HELP}")),
        }
    }
    // Once the style is known, because their grounds are not all alike.
    if let Some(at) = to.and_then(|t: Stop| t.landing(style)) {
        camera = camera::Camera { position: at + glam::DVec3::Y * body::EYE, yaw: 0.0, pitch: 0.0, ..camera };
    }
    match shot {
        Some(path) => {
            let power = if style == Style::PLAYED { changes::as_it_begins() } else { Default::default() };
            let city = city.unwrap_or(save::Save { power, ..Default::default() });
            if let (true, Some(feet)) = (resume, city.feet) {
                let [yaw, pitch] = city.look.map(f32::to_radians);
                camera = camera::Camera { position: feet + glam::DVec3::Y * body::EYE, yaw, pitch, ..camera };
            }
            let (edits, power) = (std::sync::Arc::new(city.edits), city.power);
            let hands = hands.map(|d| hands::Wounds::with(gold, wounds).on(if life.ember { hands::Motion::gripping(d) } else { hands::Motion::new(d) }.poses(0.0, 0.0, d)));
            shot::take(shot::Shot { path: &path, size: size.unwrap_or((1920, 1080)), camera, style, edits, power, lamp, turning, hands, open, life, angel, needs, hiding, settings })
        }
        None if city.is_some() => Err("--city goes with --shot. The game itself reads city.txt beside the program.".into()),
        None => {
            let logged = log::open();
            let result = window::open(window::Start { camera, settings: Settings::load(), style, lamp, flying, measure, hiding, resume, size: size.unwrap_or((1600, 900)), logged });
            if let Err(e) = &result {
                log::line(&format!("STOPPED: {e}"));
            }
            result
        }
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
