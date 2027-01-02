//! The window, its input, and the loop that keeps the picture moving.

use crate::body::{Stance, Wish};
use crate::camera::{Camera, Motion, VIEWS};
use crate::changes::Changes;
use crate::ears::Ears;
use crate::keys::{Action, Input};
use crate::lamp;
use crate::log::{self, Tally};
use crate::menu::{self, Act, Menu};
use crate::player::{Event, Player};
use crate::story::{Leaf, Story};
use crate::settings::{Setting, Settings};
use crate::travel::{self, Sheet};
use crate::{shot::summary, streamer::Streamer, tour::Tour};
use cubit_render::{hand_width, Page, Renderer, View};
use cubit_sound::Cue;
use cubit_world::city::{shade, Address};
use cubit_world::measure::{cell_at, HALF_CITY};
use cubit_world::power::Near;
use cubit_world::stops::{stop_near, Stop};
use cubit_world::{Piece, Style, STADION};
use glam::{IVec3, Vec3};
use std::collections::HashSet;
use std::time::{Duration, Instant};
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalPosition};
use winit::event::{DeviceEvent, DeviceId, ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::raw_window_handle::{HasDisplayHandle, HasWindowHandle};
use winit::window::{CursorGrabMode, Fullscreen, Window, WindowId};

/// For pictures without a window. In the game it is a setting.
pub const FOV_Y: f32 = 1.13; // 65 degrees
pub const EXPOSURE: f32 = 1.0;
/// Ten steps at once on the sheet at a cage.
const SHIFT: Input = Input::Key(KeyCode::ShiftLeft);

/// Where that is, for the log.
fn place(c: &Camera) -> String {
    let (at, a) = (shade(c.position), Address::of(cell_at(c.position)));
    let inward = HALF_CITY as f64 - c.position.x / STADION;
    format!("At {inward:.2},{:.1},{:.1} in hall {},{},{}", at.height, at.across, a.side, a.hall, a.storey)
}

struct App {
    // Dropped in this order: the renderer uses the window.
    renderer: Option<Renderer>,
    window: Option<Window>,
    streamer: Streamer,
    /// A style being loaded. It takes over once it is complete, so switching never shows a gap.
    next: Option<Streamer>,
    camera: Camera,
    motion: Motion,
    player: Player,
    changes: Changes,
    story: Story,
    /// Everything that moves or can be taken, in this frame.
    actors: Vec<Piece>,
    /// Out of the body: the camera goes wherever it likes.
    flying: bool,
    /// Space was pressed since the last frame.
    jump: bool,
    lamp: bool,
    carried: lamp::Carried,
    ears: Ears,
    settings: Settings,
    /// As they are in the file.
    saved: Settings,
    /// While it is open, the game stands still.
    menu: Option<Menu>,
    /// The same goes for the sheet at a cage.
    sheet: Option<Sheet>,
    cursor: [f32; 2],
    /// Seconds of game.
    time: f64,
    quit: bool,
    tour: Option<Tour>,
    /// Close when the tour is over.
    measure: bool,
    /// Whether what is behind walls is left out. During a tour the tour decides.
    hiding: bool,
    size: (u32, u32),
    logged: bool,
    tally: Tally,
    tallied: Instant,
    /// Long frames written to the log so far.
    hitches: u32,
    was_full: bool,
    was_crowded: bool,
    /// Since when something has been missing.
    loading: Option<Instant>,
    leaks: u32,
    held: HashSet<Input>,
    captured: bool,
    last: Instant,
    titled: Instant,
    frames: u32,
    failure: Option<String>,
}

/// Everything the command line can choose.
pub struct Start {
    pub camera: Camera,
    pub settings: Settings,
    pub style: Style,
    pub lamp: bool,
    pub flying: bool,
    pub measure: bool,
    pub hiding: bool,
    /// Go on where you stopped last time, if there is a save.
    pub resume: bool,
    pub size: (u32, u32),
    /// Whether there is a `log.txt`.
    pub logged: bool,
}

pub fn open(start: Start) -> Result<(), String> {
    let Start { mut camera, settings, style, lamp, flying, measure, hiding, resume, size, logged } = start;
    let events = EventLoop::new().map_err(|e| format!("Could not start the window system: {e}"))?;
    events.set_control_flow(ControlFlow::Poll);
    // A measuring tour is the same for everyone, and leaves nothing behind.
    let mut changes = Changes::open(log::folder().filter(|_| !measure).as_deref());
    let mut player = Player::at(&camera, style, changes.edits.clone());
    changes.resume(&mut player, &mut camera, resume);
    if resume {
        changes.greet();
    }
    let now = Instant::now();
    let mut app = App {
        renderer: None,
        window: None,
        streamer: Streamer::new(style, changes.edits.clone()),
        next: None,
        camera,
        motion: Motion::default(),
        player,
        changes,
        story: Story::new(),
        actors: Vec::new(),
        flying,
        jump: false,
        lamp,
        carried: lamp::Carried::new(camera.forward()),
        ears: Ears::default(),
        settings,
        saved: settings,
        menu: None,
        sheet: None,
        cursor: [-1.0; 2],
        time: 0.0,
        quit: false,
        tour: None,
        measure,
        hiding,
        size,
        logged,
        tally: Tally::default(),
        tallied: now,
        hitches: 0,
        was_full: false,
        was_crowded: false,
        loading: Some(now),
        leaks: 0,
        held: HashSet::new(),
        captured: false,
        last: now,
        titled: now,
        frames: 0,
        failure: None,
    };
    events.run_app(&mut app).map_err(|e| format!("The window system stopped: {e}"))?;
    app.save();
    // Whoever never saw the city has not been here.
    if app.renderer.is_some() {
        app.changes.keep(&app.player);
    }
    app.failure.map_or(Ok(()), Err)
}

impl App {
    fn create(&mut self, events: &ActiveEventLoop) -> Result<(), String> {
        let attributes = Window::default_attributes().with_title(concat!("cubit ", env!("CARGO_PKG_VERSION"))).with_inner_size(LogicalSize::new(self.size.0, self.size.1));
        let window = events.create_window(attributes).map_err(|e| format!("Could not open a window: {e}"))?;
        let size = window.inner_size();
        let display = window.display_handle().map_err(|e| e.to_string())?.as_raw();
        let handle = window.window_handle().map_err(|e| e.to_string())?.as_raw();
        let renderer = Renderer::for_window(display, handle, size.width, size.height)?;
        log::hardware(renderer.hardware());
        log::line(&format!("settings: {}", self.settings.describe()));
        self.ears.open();
        self.renderer = Some(renderer);
        self.window = Some(window);
        self.apply();
        if self.hiding {
            self.hiding = self.hide(true);
        }
        // Creating all that is not a frame.
        (self.last, self.tallied) = (Instant::now(), Instant::now());
        if self.measure {
            self.start_tour();
        }
        Ok(())
    }

    fn capture(&mut self, on: bool) {
        let Some(w) = &self.window else { return };
        if on {
            // Windows supports confining the pointer; other systems lock it.
            let grabbed = w
                .set_cursor_grab(CursorGrabMode::Locked)
                .or_else(|_| w.set_cursor_grab(CursorGrabMode::Confined))
                .is_ok();
            w.set_cursor_visible(!grabbed);
            self.captured = grabbed;
        } else {
            let _ = w.set_cursor_grab(CursorGrabMode::None);
            w.set_cursor_visible(true);
            self.captured = false;
            self.held.clear();
            self.changes.aiming = false;
        }
    }

    /// Makes what is chosen happen.
    fn apply(&mut self) {
        self.ears.volume = self.settings.volume();
        if let (Some(r), None) = (&mut self.renderer, &self.tour) {
            r.set_paced(self.settings.is_on(Setting::VSync));
            r.set_resolution(self.settings.resolution());
        }
        if let Some(w) = &self.window {
            let full = self.settings.is_on(Setting::FullScreen);
            if full != w.fullscreen().is_some() {
                w.set_fullscreen(full.then_some(Fullscreen::Borderless(None)));
            }
        }
    }

    /// Switches hiding on or off, and says so. Returns whether it is on now.
    fn hide(&mut self, on: bool) -> bool {
        let Some(r) = &mut self.renderer else { return on };
        match r.set_hiding(on) {
            Ok(()) => log::line(if on { "hiding: on. What is behind walls is left out" } else { "hiding: off" }),
            Err(e) => log::line(&format!("hiding: stays off, because {e}")),
        }
        r.is_hiding()
    }

    fn save(&mut self) -> bool {
        if self.settings == self.saved {
            return true;
        }
        log::line(&format!("settings: {}", self.settings.describe()));
        self.saved = self.settings;
        self.settings.save()
    }

    fn open_menu(&mut self) {
        if self.menu.is_none() && self.tour.is_none() {
            self.capture(false);
            self.jump = false;
            self.changes.keep(&self.player);
            self.menu = Some(Menu::new(self.cursor));
        }
    }

    /// Does what was chosen in the menu.
    fn act(&mut self, act: Act) {
        match act {
            Act::Nothing => {}
            Act::Changed => self.apply(),
            Act::Close => {
                // If they cannot be kept, say so once before going on.
                let told = self.menu.as_ref().is_some_and(|m| m.unsaved);
                if !self.save() && !told {
                    self.menu.as_mut().unwrap().unsaved = true;
                    return;
                }
                self.menu = None;
                self.capture(true);
            }
            Act::Quit => self.quit = true,
            Act::Again => {
                if let Some(cells) = self.changes.begin_again(&mut self.player, &mut self.camera) {
                    self.show(&cells);
                    self.flying = false;
                    self.motion.forget();
                    self.story.forget();
                }
                self.menu = None;
                self.capture(true);
            }
        }
    }

    /// Draws these cells anew, from the next picture on.
    fn show(&mut self, cells: &[IVec3]) {
        let Some(r) = &mut self.renderer else { return };
        for s in [Some(&mut self.streamer), self.next.as_mut()].into_iter().flatten() {
            s.change(&self.changes.edits, cells, r);
        }
    }

    /// The cage that is close enough to use.
    fn cage(&self) -> Option<Stop> {
        let can = !self.flying && self.tour.is_none() && self.player.can_leave();
        can.then(|| stop_near(self.player.body.feet)).flatten()
    }

    fn open_sheet(&mut self) {
        let Some(here) = self.cage() else { return };
        let luck = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |t| t.as_nanos() as u64);
        self.capture(false);
        self.jump = false;
        self.sheet = Some(Sheet::new(here, self.cursor, luck));
    }

    /// Does what was chosen on the sheet.
    fn travel(&mut self, act: travel::Act) {
        if let travel::Act::Go(to) = act {
            let stops = Story::diverted(&self.changes.life, to);
            if stops != to {
                self.changes.say("The cage will not go nearer to the gate with fire in it.");
            }
            if let Some(from) = self.cage().filter(|from| *from != stops) {
                self.player.leave(from, stops);
                let km = self.player.journey.map_or(0.0, |j| j.km);
                self.ears.cue(Cue::Cage);
                for cue in self.changes.ride(&self.player, km) {
                    self.ears.cue(cue);
                }
            }
        }
        if act != travel::Act::Nothing {
            self.sheet = None;
            self.capture(true);
        }
    }

    fn size(&self) -> [f32; 2] {
        self.window.as_ref().map_or([1.0; 2], |w| [w.inner_size().width as f32, w.inner_size().height as f32])
    }

    /// What lies over the picture.
    fn page(&self) -> Page {
        // Nothing can be aimed at in the dark.
        let awake = self.player.closed() < 0.5;
        let mut page = match &self.menu {
            Some(menu) => return menu.page(&self.settings, self.size()),
            None if self.story.leaf.is_some() => return self.story.page(&self.settings.keys, self.size()).unwrap_or_default(),
            None if self.sheet.is_some() => return self.sheet.as_ref().unwrap().page(self.size()),
            None if self.tour.is_some() => return Page::default(),
            None if self.captured => match self.player.journey.filter(|_| !self.flying) {
                Some(j) if j.is_asleep() => travel::dream(j.km, self.size()),
                _ if self.is_told() && !self.changes.aiming && self.can_use() => {
                    menu::note(&self.story.prompt(&self.changes, &self.player, &self.settings.keys).unwrap_or_default(), self.size())
                }
                _ if self.cage().is_some() && !self.changes.aiming => menu::note(&format!("Press {} to go somewhere else with this cage.", self.settings.keys.name(Action::Cage)), self.size()),
                _ => Page::default(),
            },
            None => menu::note("Click to look around. Esc opens the menu.", self.size()),
        };
        if self.is_told() && self.player.closed() < 0.9 {
            self.story.print(&mut page, &self.changes.life, &self.settings.keys, self.size());
        }
        self.changes.print(&mut page, self.size(), &self.settings.keys, self.streamer.style, self.flying, self.captured && awake);
        page
    }

    /// What was read is closed.
    fn put_back(&mut self) {
        if matches!(self.story.leaf.take(), Some(Leaf::Carried | Leaf::Citizen { .. })) {
            self.motion.forget();
            self.changes.greet_next();
        }
        self.ears.cue(Cue::Page);
    }

    /// Whether the story goes on. It waits while you fly, and in styles that are only there to be looked at.
    fn is_told(&self) -> bool {
        !self.flying && self.tour.is_none() && self.streamer.style == Style::PLAYED
    }

    fn can_use(&self) -> bool {
        self.story.prompt(&self.changes, &self.player, &self.settings.keys).is_some()
    }

    fn start_tour(&mut self) {
        self.tour = Some(Tour::start(self.camera, self.flying));
        self.flying = true;
        if let Some(r) = &mut self.renderer {
            r.set_paced(false);
        }
    }

    fn end_tour(&mut self) {
        let Some(tour) = self.tour.take() else { return };
        (self.camera, self.flying) = (tour.home, tour.was_flying);
        self.motion.forget();
        if let Some(r) = &mut self.renderer {
            r.set_paced(self.settings.is_on(Setting::VSync));
            // If it was on before, it can be again.
            let _ = r.set_hiding(self.hiding);
        }
        (self.tally, self.tallied) = (Tally::default(), Instant::now());
    }

    /// Something was pressed while nothing lies over the picture.
    fn press(&mut self, input: Input) {
        if self.tour.is_some() {
            if input == Input::Key(KeyCode::Escape) {
                log::line("TOUR: stopped by hand.");
                self.end_tour();
            }
            return;
        }
        let action = self.settings.keys.action(input);
        if let (Some(verb), true) = (action.and_then(Changes::verb), self.changes.aiming) {
            if let Some((cell, cue)) = self.changes.act(verb, &mut self.player) {
                self.show(&[cell]);
                self.ears.cue(cue);
            }
            return;
        }
        match action {
            Some(Action::Cage) if self.is_told() && self.can_use() => {
                if let Some(cue) = self.story.use_it(&mut self.changes, &mut self.player) {
                    self.ears.cue(cue);
                }
            }
            Some(Action::Cage) => self.open_sheet(),
            Some(Action::Jump) => self.jump = true,
            Some(Action::Aim) => self.changes.aiming = self.captured,
            Some(Action::Look) => self.player.looking = !self.player.looking,
            Some(a @ (Action::Mend | Action::Eat | Action::Warm)) => {
                if self.is_told() && self.player.can_leave() {
                    if let Some(cue) = self.story.consume(a, &mut self.changes, &mut self.player) {
                        self.ears.cue(cue);
                    }
                }
            }
            Some(Action::Leave) => {
                self.flying = !self.flying;
                if !self.flying {
                    self.player.move_to(&self.camera);
                }
                log::line(if self.flying { "left the body" } else { "back in the body" });
            }
            Some(Action::Lamp) => self.lamp = !self.lamp,
            Some(Action::Mute) => self.ears.muted = !self.ears.muted,
            // The others are looked at in every frame.
            Some(_) => {}
            None => {
                if let Input::Key(code) = input {
                    self.fixed(code);
                }
            }
        }
    }

    /// The keys whose meaning cannot be changed.
    fn fixed(&mut self, code: KeyCode) {
        match code {
            KeyCode::Escape => self.open_menu(),
            KeyCode::F10 => self.hiding = self.hide(!self.hiding),
            KeyCode::F12 => self.start_tour(),
            KeyCode::F11 => {
                self.settings.toggle(Setting::FullScreen);
                self.apply();
                self.save();
            }
            _ => {
                let digits = [
                    KeyCode::Digit1,
                    KeyCode::Digit2,
                    KeyCode::Digit3,
                    KeyCode::Digit4,
                    KeyCode::Digit5,
                    KeyCode::Digit6,
                    KeyCode::Digit7,
                ];
                let views = [KeyCode::F1, KeyCode::F2, KeyCode::F3, KeyCode::F4, KeyCode::F5];
                if let Some(i) = digits.iter().position(|k| *k == code) {
                    self.switch_to(Style::ALL[i]);
                } else if let Some(i) = views.iter().position(|k| *k == code).filter(|i| *i < VIEWS.len()) {
                    self.camera = Camera { speed: self.camera.speed, ..Camera::at_view(i) };
                    self.motion.forget();
                    // The first one is a place to stand. The others are in mid-air.
                    self.flying = i > 0;
                    self.player.move_to(&self.camera);
                }
            }
        }
    }

    fn release(&mut self, input: Input) {
        self.held.remove(&input);
        if self.settings.keys.get(Action::Aim) == input {
            self.changes.aiming = false;
        }
    }

    fn switch_to(&mut self, style: Style) {
        // Whatever was on its way is no longer wanted.
        if let (Some(old), Some(r)) = (self.next.take(), &mut self.renderer) {
            r.clear_style(old.style);
        }
        if style != self.streamer.style {
            self.next = Some(Streamer::new(style, self.changes.edits.clone()));
        }
    }

    /// Returns whether it is time to close.
    fn frame(&mut self) -> Result<bool, String> {
        let page = self.page();
        let told = self.is_told();
        let Some(renderer) = &mut self.renderer else { return Ok(false) };
        let now = Instant::now();
        let ms = (now - self.last).as_secs_f32() * 1e3;
        // After a pause, continue from where we were instead of leaping.
        let dt = (now - self.last).min(Duration::from_millis(100)).as_secs_f64();
        let paused = self.menu.is_some() || self.sheet.is_some() || self.story.leaf.is_some();
        self.time += if paused { 0.0 } else { dt };
        self.last = now;

        let holds = |a: Action| self.held.contains(&self.settings.keys.get(a));
        let axis = |plus: Action, minus: Action| holds(plus) as i32 as f32 - holds(minus) as i32 as f32;
        let push = Vec3::new(
            axis(Action::Right, Action::Left),
            axis(Action::Jump, Action::Down),
            axis(Action::Forward, Action::Back),
        );
        let (fast, climb) = (holds(Action::Run), holds(Action::Jump));
        let jump = std::mem::take(&mut self.jump);
        let before = self.camera.position;
        let mut toured = false;
        let mut event = None;
        if let Some(tour) = self.tour.as_mut().filter(|t| t.hiding != renderer.is_hiding()) {
            if let Err(e) = renderer.set_hiding(tour.hiding) {
                log::line(&format!("TOUR: hiding stays off, because {e}"));
                tour.cannot_hide();
            }
        }
        if let Some(tour) = &mut self.tour {
            let settled = self.streamer.is_settled() && renderer.is_settled() && self.next.is_none();
            match tour.follow(ms, settled, &renderer.stats) {
                Some(camera) => self.camera = camera,
                None => toured = true,
            }
        } else if paused {
            // Nothing moves.
        } else if self.flying {
            self.camera.fly(push, fast, dt);
        } else {
            let (sin, cos) = self.camera.yaw.sin_cos();
            let (ahead, right) = (Vec3::new(-cos, 0.0, sin), Vec3::new(-sin, 0.0, -cos));
            let walk = (ahead * push.z + right * push.x).clamp_length_max(1.0);
            let wish = Wish { walk, run: fast, jump, climb, slow: if told { self.changes.life.slow() } else { 0.0 } };
            let settled = self.streamer.is_settled() && renderer.is_settled() && self.next.is_none();
            self.player.wait(settled, ms / 1e3);
            event = self.player.step(&wish, dt as f32);
            match event {
                Some(Event::Broke(speed)) => log::line(&format!(
                    "broke: landed at {speed:.0} m/s, {:.0} m from street level. Open wounds: {}, seams of gold: {}",
                    self.player.body.feet.y,
                    self.player.wounds.black(),
                    self.player.wounds.gold()
                )),
                Some(Event::Lost) => log::line(&format!(
                    "fell out of the city, and wakes up at the {}",
                    if self.player.home.is_some() { "last cage" } else { "gate" }
                )),
                // Inward, towards the light.
                Some(Event::Carried) => (self.camera.yaw, self.camera.pitch) = (0.0, 0.0),
                Some(Event::Arrived(j)) => {
                    // Once more, because the mouse may have moved in the dark.
                    (self.camera.yaw, self.camera.pitch) = (0.0, 0.0);
                    log::line(&format!(
                        "travelled {:.1} km, from {} to {}. Slept {:.1} s, and everything was there after {}",
                        j.km,
                        travel::brief(j.from),
                        travel::brief(j.to),
                        j.slept.unwrap_or(0.0),
                        j.loaded.map_or("more than that".into(), |s| format!("{s:.1} s"))
                    ));
                }
                None => {}
            }
            self.camera.position = self.player.eye();
            if self.player.solids.leaks > self.leaks {
                // A hole in the walls. It is worth a line each time, but not one for every frame.
                if self.leaks == 0 {
                    log::line(&format!("LEAK: got behind the walls. {}", place(&self.camera)));
                }
                self.leaks = self.player.solids.leaks;
            }
        }
        if told && !paused {
            for cue in self.story.step(&mut self.changes, &mut self.player, &mut self.camera, self.lamp, dt as f32) {
                self.ears.cue(cue);
            }
        } else if !told {
            self.story.forget();
        }
        if self.camera.position.distance(before) > 1000.0 * dt + 1.0 && !(self.flying && self.tour.is_none()) {
            self.motion.forget();
        }
        if self.tour.is_none() {
            self.changes.covered = paused || !self.captured;
            self.changes.follow(&self.player, &self.camera, self.flying);
            if !paused {
                for cue in self.changes.live(&self.player, self.flying, dt) {
                    self.ears.cue(cue);
                }
            }
        }
        // A measuring tour sees the same city everywhere.
        let districts = if self.tour.is_some() { Near::default() } else { self.changes.near(self.camera.position) };
        self.motion.follow(&self.camera, dt);
        self.streamer.update(self.camera.position, renderer);
        if let Some(next) = &mut self.next {
            next.update(self.camera.position, renderer);
            if next.is_settled() && renderer.is_settled() {
                renderer.clear_style(self.streamer.style);
                self.streamer = self.next.take().unwrap();
                let stays = self.player.restyle(self.streamer.style);
                log::line(&format!("now in {}", self.streamer.style.name()));
                // On a tour you only seem to fly.
                if !stays && self.tour.as_ref().map_or(!self.flying, |t| !t.was_flying) {
                    log::line("there is no room here in this style, and you wake up elsewhere");
                    self.changes.say_gone(&self.player);
                }
            }
        }
        let time = self.time as f32;
        let closed = if self.flying { 0.0 } else { self.player.closed() };
        let forward = self.camera.forward();
        let (pace, strides) = match self.player.body.stance {
            Stance::Ground if !self.flying => (self.player.body.velocity.length(), self.player.strides),
            _ => (0.0, self.player.strides),
        };
        if paused {
            self.ears.hold();
        } else {
            self.carried.follow(forward, pace, dt as f32);
            self.ears.follow(self.camera.position, &districts, (!self.flying).then_some((&self.player, event)), self.story.heard(self.camera.position), dt as f32);
        }
        self.player.grips = told && self.changes.life.ember;
        let hands = (!self.flying).then(|| self.player.hands(time));
        self.actors.clear();
        let hand = hands.map(|h| (h.poses[0], hand_width(self.settings.fov_y())));
        let shown = self.streamer.style == Style::PLAYED && self.tour.is_none();
        let glows = if shown { self.story.show(&self.changes.life, &districts, &self.camera, hand, time, &mut self.actors) } else { Default::default() };
        // Somebody who is about to fall over does not see much either.
        let sways = if told { self.changes.life.sways() } else { 0.0 };
        renderer.render(&View {
            style: self.streamer.style,
            position: self.camera.position,
            forward,
            fov_y: self.settings.fov_y(),
            time,
            exposure: EXPOSURE * self.settings.exposure() * (1.0 - closed) * (1.0 - 0.7 * sways * (0.75 + 0.25 * (time * 2.1).sin())),
            lamp: self.lamp.then(|| self.carried.light(strides, time, lamp::axes(forward))),
            turn: self.motion.turn,
            velocity: self.motion.velocity,
            hands,
            closed,
            districts,
            actors: &self.actors,
            glows,
            faded: if shown { self.changes.life.faded() } else { 0.0 },
        }, &page)?;
        self.note(now, ms);
        if let (true, Some(renderer)) = (toured, &self.renderer) {
            let (w, h, mode) = renderer.screen();
            log::line(&format!("TOUR: {w}x{h}, {mode}, resolution {:.0}", self.settings.resolution() * 100.0));
            self.end_tour();
            return Ok(self.measure);
        }
        let (Some(renderer), Some(window)) = (&mut self.renderer, &self.window) else { return Ok(false) };

        self.frames += 1;
        let elapsed = (now - self.titled).as_secs_f64();
        if let (true, Some(tour)) = (elapsed > 0.5, &self.tour) {
            window.set_title(&tour.title());
            (self.titled, self.frames) = (now, 0);
        } else if elapsed > 0.5 {
            let doing = match self.player.body.stance {
                _ if paused => "paused".into(),
                _ if self.flying => format!("flying, {:.0} m/s", self.camera.speed),
                _ if self.player.journey.is_some() => "asleep in the cage".into(),
                Stance::Ground => "on foot".into(),
                Stance::Air => "in the air".into(),
                Stance::Climbing => "climbing".into(),
            };
            let log = if self.logged { "" } else { " | no log.txt: this folder is read-only" };
            let (p, height) = (self.camera.position, shade(self.camera.position).height);
            let loading = match &self.next {
                Some(next) => format!(" (loading {})", next.style.name()),
                None => String::new(),
            };
            window.set_title(&format!(
                "cubit {} | {}{loading} | {:.0} fps, GPU {:.1} ms | {:.2} stadia from the gate, {:.0} m {} the street{} | {doing} | {}{log}",
                env!("CARGO_PKG_VERSION"),
                self.streamer.style.name(),
                self.frames as f64 / elapsed,
                renderer.stats.gpu_ms,
                HALF_CITY as f64 - p.x / STADION,
                height.abs(),
                if height < 0.0 { "below" } else { "above" },
                self.changes.mood(p),
                summary(renderer),
            ));
            self.titled = now;
            self.frames = 0;
        }
        Ok(false)
    }

    /// Keeps the log.
    fn note(&mut self, now: Instant, ms: f32) {
        const EVERY: Duration = Duration::from_secs(10);
        const MOST_HITCHES: u32 = 100;
        let Some(renderer) = &self.renderer else { return };
        let loading = !self.streamer.is_settled() || !renderer.is_settled();
        // What comes in a moment while walking is not worth a line.
        let took = self.loading.filter(|_| !loading).map_or(0.0, |since| (now - since).as_secs_f32());
        if took > 1.0 {
            let (w, h, mode) = renderer.screen();
            log::line(&format!("everything around is loaded, after {took:.1} s. {w}x{h}, {mode}, {} MB of graphics memory", renderer.memory()));
        }
        self.loading = loading.then(|| self.loading.unwrap_or(now));
        if renderer.is_full() && !self.was_full {
            self.was_full = true;
            log::line("FULL: some of the city does not fit and is missing");
        }
        if renderer.is_crowded() && !self.was_crowded {
            self.was_crowded = true;
            log::line("hiding: more is in view than it has room for. Such frames are drawn without it");
        }
        if self.tour.is_some() {
            return;
        }
        if self.tally.is_hitch(ms) && self.hitches < MOST_HITCHES {
            self.hitches += 1;
            let why = if loading { "while loading" } else { "with nothing to load" };
            log::line(&format!("hitch: {ms:.0} ms, {why}. {}", place(&self.camera)));
        }
        self.tally.add(ms, &renderer.stats);
        if now - self.tallied > EVERY {
            let how = if self.menu.is_some() { "in the menu" } else if self.flying { "flying" } else { "on foot" };
            let mood = self.changes.mood(self.camera.position);
            log::line(&format!("{} | {}, {how}. {}{mood}", self.tally.describe(), self.streamer.style.name(), place(&self.camera)));
            (self.tally, self.tallied) = (Tally::default(), now);
        }
    }

    fn check(&mut self, events: &ActiveEventLoop, result: Result<(), String>) {
        if let Err(e) = result {
            self.failure = Some(e);
            events.exit();
        }
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, events: &ActiveEventLoop) {
        if self.window.is_none() {
            let made = self.create(events);
            self.check(events, made);
        }
    }

    fn window_event(&mut self, events: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => events.exit(),
            WindowEvent::Resized(size) => {
                if let Some(r) = &mut self.renderer {
                    r.resize(size.width, size.height);
                }
            }
            WindowEvent::Focused(here) => {
                self.ears.away = !here;
                if !here {
                    // A window can lose its focus before anyone has started to play.
                    let playing = self.captured;
                    self.capture(false);
                    if playing {
                        self.open_menu();
                    }
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                let size = self.size();
                self.cursor = [position.x as f32, position.y as f32];
                if let Some(menu) = &mut self.menu {
                    let act = menu.point(self.cursor, size, &mut self.settings);
                    self.act(act);
                } else if let Some(sheet) = &mut self.sheet {
                    sheet.point(self.cursor, size);
                }
            }
            WindowEvent::MouseInput { state, button: MouseButton::Left, .. } => {
                let (size, pressed) = (self.size(), state == ElementState::Pressed);
                if let (None, Some(sheet)) = (&self.menu, &mut self.sheet) {
                    let act = if pressed { sheet.press(size) } else { travel::Act::Nothing };
                    if !pressed {
                        sheet.release();
                    }
                    return self.travel(act);
                }
                match &mut self.menu {
                    Some(menu) if pressed => {
                        let act = menu.press(size, &mut self.settings);
                        self.act(act);
                    }
                    Some(menu) => menu.release(),
                    None if pressed && self.tour.is_none() => {
                        if self.captured && self.story.leaf.is_some() {
                            self.put_back();
                        }
                        self.capture(true);
                    }
                    None => {}
                }
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let input = Input::Mouse(button);
                if let Some(menu) = &mut self.menu {
                    if let (ElementState::Pressed, Some(act)) = (state, menu.bind(input, &mut self.settings)) {
                        self.act(act);
                    }
                } else if state == ElementState::Released {
                    self.release(input);
                } else if self.captured && self.story.leaf.is_none() && self.held.insert(input) {
                    self.press(input);
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let notches = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y as f64,
                    MouseScrollDelta::PixelDelta(PhysicalPosition { y, .. }) => y / 40.0,
                };
                match &mut self.sheet {
                    Some(sheet) => sheet.wheel(notches, self.held.contains(&SHIFT)),
                    None => self.camera.change_speed(notches),
                }
            }
            WindowEvent::KeyboardInput { event, .. } => {
                let PhysicalKey::Code(code) = event.physical_key else { return };
                if let Some(menu) = self.menu.as_mut().filter(|m| m.is_waiting() || code != KeyCode::F11) {
                    if event.state == ElementState::Pressed {
                        let act = menu.key(code, event.repeat, &mut self.settings);
                        self.act(act);
                    }
                    return;
                }
                if self.sheet.is_some() && ![KeyCode::F11, KeyCode::ShiftLeft].contains(&code) {
                    if event.state == ElementState::Pressed {
                        let fast = self.held.contains(&SHIFT);
                        let leave = self.settings.keys.get(Action::Cage) == Input::Key(code);
                        let act = self.sheet.as_mut().unwrap().key(code, event.repeat, fast, leave);
                        self.travel(act);
                    }
                    return;
                }
                if self.story.leaf.is_some() && event.state == ElementState::Pressed && code != KeyCode::F11 {
                    let closes = [KeyCode::Escape, KeyCode::Enter].contains(&code) || self.settings.keys.get(Action::Cage) == Input::Key(code);
                    if closes && !event.repeat {
                        self.put_back();
                    }
                    return;
                }
                if event.state == ElementState::Released {
                    self.release(Input::Key(code));
                } else if self.held.insert(Input::Key(code)) && !event.repeat {
                    self.press(Input::Key(code));
                }
            }
            WindowEvent::RedrawRequested => {
                let drawn = self.frame();
                if self.quit || matches!(drawn, Ok(true)) {
                    events.exit();
                }
                self.check(events, drawn.map(|_| ()));
            }
            _ => {}
        }
    }

    fn device_event(&mut self, _: &ActiveEventLoop, _: DeviceId, event: DeviceEvent) {
        if let (true, DeviceEvent::MouseMotion { delta: (x, y) }) = (self.captured && self.tour.is_none(), event) {
            let [sideways, up] = self.settings.mouse();
            self.camera.turn(x * sideways, y * up);
        }
    }

    fn about_to_wait(&mut self, _: &ActiveEventLoop) {
        if let Some(w) = &self.window {
            w.request_redraw();
        }
    }
}
