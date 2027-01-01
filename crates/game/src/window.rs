//! The window, its input, and the loop that keeps the picture moving.

use crate::body::{Stance, Wish};
use crate::camera::{Camera, Motion, VIEWS};
use crate::ears::Ears;
use crate::lamp;
use crate::log::{self, Tally};
use crate::player::{Event, Player};
use crate::{shot::summary, streamer::Streamer, tour::Tour};
use cubit_render::{Renderer, View};
use cubit_sound::Cue;
use cubit_world::{measure::HALF_CITY, Style, STADION};
use glam::Vec3;
use std::collections::HashSet;
use std::time::{Duration, Instant};
use crate::solid::Solids;
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalPosition};
use winit::event::{DeviceEvent, DeviceId, ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::raw_window_handle::{HasDisplayHandle, HasWindowHandle};
use winit::window::{CursorGrabMode, Fullscreen, Window, WindowId};

pub const FOV_Y: f32 = 1.13; // 65 degrees
pub const EXPOSURE: f32 = 1.0;

/// Where that is, for the log.
fn place(c: &Camera) -> String {
    let inward = HALF_CITY as f64 - c.position.x / STADION;
    format!("At {inward:.2},{:.1},{:.1}", c.position.y, c.position.z)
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
    /// Out of the body: the camera goes wherever it likes.
    flying: bool,
    /// Space was pressed since the last frame.
    jump: bool,
    lamp: bool,
    carried: lamp::Carried,
    ears: Ears,
    tour: Option<Tour>,
    /// Close when the tour is over.
    measure: bool,
    size: (u32, u32),
    logged: bool,
    tally: Tally,
    tallied: Instant,
    /// Long frames written to the log so far.
    hitches: u32,
    was_full: bool,
    /// Since when something has been missing.
    loading: Option<Instant>,
    leaks: u32,
    held: HashSet<KeyCode>,
    captured: bool,
    start: Instant,
    last: Instant,
    titled: Instant,
    frames: u32,
    failure: Option<String>,
}

/// Everything the command line can choose.
pub struct Start {
    pub camera: Camera,
    pub style: Style,
    pub lamp: bool,
    pub flying: bool,
    pub measure: bool,
    pub size: (u32, u32),
    /// Whether there is a `log.txt`.
    pub logged: bool,
}

pub fn open(start: Start) -> Result<(), String> {
    let Start { camera, style, lamp, flying, measure, size, logged } = start;
    let events = EventLoop::new().map_err(|e| format!("Could not start the window system: {e}"))?;
    events.set_control_flow(ControlFlow::Poll);
    let now = Instant::now();
    let mut app = App {
        renderer: None,
        window: None,
        streamer: Streamer::new(style),
        next: None,
        camera,
        motion: Motion::default(),
        player: Player::at(&camera, style),
        flying,
        jump: false,
        lamp,
        carried: lamp::Carried::new(camera.forward()),
        ears: Ears::default(),
        tour: None,
        measure,
        size,
        logged,
        tally: Tally::default(),
        tallied: now,
        hitches: 0,
        was_full: false,
        loading: Some(now),
        leaks: 0,
        held: HashSet::new(),
        captured: false,
        start: now,
        last: now,
        titled: now,
        frames: 0,
        failure: None,
    };
    events.run_app(&mut app).map_err(|e| format!("The window system stopped: {e}"))?;
    app.failure.map_or(Ok(()), Err)
}

impl App {
    fn create(&mut self, events: &ActiveEventLoop) -> Result<(), String> {
        let attributes = Window::default_attributes().with_title("cubit").with_inner_size(LogicalSize::new(self.size.0, self.size.1));
        let window = events.create_window(attributes).map_err(|e| format!("Could not open a window: {e}"))?;
        let size = window.inner_size();
        let display = window.display_handle().map_err(|e| e.to_string())?.as_raw();
        let handle = window.window_handle().map_err(|e| e.to_string())?.as_raw();
        let renderer = Renderer::for_window(display, handle, size.width, size.height)?;
        log::hardware(renderer.hardware());
        self.ears.open();
        self.renderer = Some(renderer);
        self.window = Some(window);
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
        }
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
            r.set_paced(true);
        }
        (self.tally, self.tallied) = (Tally::default(), Instant::now());
    }

    fn key(&mut self, code: KeyCode) {
        if self.tour.is_some() {
            if code == KeyCode::Escape {
                log::line("TOUR: stopped by hand.");
                self.end_tour();
            }
            return;
        }
        match code {
            KeyCode::Escape => self.capture(false),
            KeyCode::F12 => self.start_tour(),
            KeyCode::Space => self.jump = true,
            KeyCode::KeyH => self.player.looking = !self.player.looking,
            KeyCode::KeyG => {
                if self.player.mend() {
                    self.ears.cue(Cue::Mend);
                    log::line(&format!("mended. Seams of gold: {}", self.player.wounds.gold()));
                }
            }
            KeyCode::KeyV => {
                self.flying = !self.flying;
                if !self.flying {
                    self.player.move_to(&self.camera);
                }
                log::line(if self.flying { "left the body" } else { "back in the body" });
            }
            KeyCode::KeyF => self.lamp = !self.lamp,
            KeyCode::KeyM => self.ears.muted = !self.ears.muted,
            KeyCode::F11 => {
                if let Some(w) = &self.window {
                    let full = w.fullscreen().is_none().then_some(Fullscreen::Borderless(None));
                    w.set_fullscreen(full);
                }
            }
            _ => {
                let digits = [
                    KeyCode::Digit1,
                    KeyCode::Digit2,
                    KeyCode::Digit3,
                    KeyCode::Digit4,
                    KeyCode::Digit5,
                    KeyCode::Digit6,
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

    fn switch_to(&mut self, style: Style) {
        // Whatever was on its way is no longer wanted.
        if let (Some(old), Some(r)) = (self.next.take(), &mut self.renderer) {
            r.clear_style(old.style);
        }
        if style != self.streamer.style {
            self.next = Some(Streamer::new(style));
        }
    }

    /// Returns whether it is time to close.
    fn frame(&mut self) -> Result<bool, String> {
        let Some(renderer) = &mut self.renderer else { return Ok(false) };
        let now = Instant::now();
        let ms = (now - self.last).as_secs_f32() * 1e3;
        // After a pause, continue from where we were instead of leaping.
        let dt = (now - self.last).min(Duration::from_millis(100)).as_secs_f64();
        self.last = now;

        let axis = |plus: KeyCode, minus: KeyCode| {
            self.held.contains(&plus) as i32 as f32 - self.held.contains(&minus) as i32 as f32
        };
        let push = Vec3::new(
            axis(KeyCode::KeyD, KeyCode::KeyA),
            axis(KeyCode::Space, KeyCode::ControlLeft),
            axis(KeyCode::KeyW, KeyCode::KeyS),
        );
        let fast = self.held.contains(&KeyCode::ShiftLeft);
        let jump = std::mem::take(&mut self.jump);
        let before = self.camera.position;
        let mut toured = false;
        let mut event = None;
        if let Some(tour) = &mut self.tour {
            let settled = self.streamer.is_settled() && renderer.is_settled() && self.next.is_none();
            match tour.follow(ms, settled, &renderer.stats) {
                Some(camera) => self.camera = camera,
                None => toured = true,
            }
        } else if self.flying {
            self.camera.fly(push, fast, dt);
        } else {
            let (sin, cos) = self.camera.yaw.sin_cos();
            let (ahead, right) = (Vec3::new(-cos, 0.0, sin), Vec3::new(-sin, 0.0, -cos));
            let walk = (ahead * push.z + right * push.x).clamp_length_max(1.0);
            let wish = Wish { walk, run: fast, jump, climb: self.held.contains(&KeyCode::Space) };
            event = self.player.step(&wish, dt as f32);
            match event {
                Some(Event::Broke(speed)) => log::line(&format!(
                    "broke: landed at {speed:.0} m/s, {:.0} m from street level. Open wounds: {}, seams of gold: {}",
                    self.player.body.feet.y,
                    self.player.wounds.black(),
                    self.player.wounds.gold()
                )),
                Some(Event::Lost) => log::line("fell out of the city, and woke up at the gate"),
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
        if self.camera.position.distance(before) > 1000.0 * dt + 1.0 && !(self.flying && self.tour.is_none()) {
            self.motion.forget();
        }
        self.motion.follow(&self.camera, dt);
        self.streamer.update(self.camera.position, renderer);
        if let Some(next) = &mut self.next {
            next.update(self.camera.position, renderer);
            if next.is_settled() && renderer.is_settled() {
                renderer.clear_style(self.streamer.style);
                self.streamer = self.next.take().unwrap();
                self.player.solids = Solids::new(self.streamer.style);
                log::line(&format!("now in {}", self.streamer.style.name()));
            }
        }
        let time = (now - self.start).as_secs_f32();
        let closed = if self.flying { 0.0 } else { self.player.closed() };
        let forward = self.camera.forward();
        let (pace, strides) = match self.player.body.stance {
            Stance::Ground if !self.flying => (self.player.body.velocity.length(), self.player.strides),
            _ => (0.0, self.player.strides),
        };
        self.carried.follow(forward, pace, dt as f32);
        self.ears.follow(self.camera.position, (!self.flying).then_some((&self.player, event)), dt as f32);
        renderer.render(&View {
            style: self.streamer.style,
            position: self.camera.position,
            forward,
            fov_y: FOV_Y,
            time,
            exposure: EXPOSURE * (1.0 - closed),
            lamp: self.lamp.then(|| self.carried.light(strides, time, lamp::axes(forward))),
            turn: self.motion.turn,
            velocity: self.motion.velocity,
            hands: (!self.flying).then(|| self.player.hands(time)),
            closed,
        })?;
        self.note(now, ms);
        if toured {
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
                _ if self.flying => format!("flying, {:.0} m/s", self.camera.speed),
                Stance::Ground => "on foot".into(),
                Stance::Air => "in the air".into(),
                Stance::Climbing => "climbing".into(),
            };
            let log = if self.logged { "" } else { " | no log.txt: this folder is read-only" };
            let p = self.camera.position;
            let loading = match &self.next {
                Some(next) => format!(" (loading {})", next.style.name()),
                None => String::new(),
            };
            window.set_title(&format!(
                "cubit | {}{loading} | {:.0} fps, GPU {:.1} ms | {:.2} stadia from the gate, {:.0} m {} the street | {doing} | {}{log}",
                self.streamer.style.name(),
                self.frames as f64 / elapsed,
                renderer.stats.gpu_ms,
                HALF_CITY as f64 - p.x / STADION,
                p.y.abs(),
                if p.y < 0.0 { "below" } else { "above" },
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
            let how = if self.flying { "flying" } else { "on foot" };
            log::line(&format!("{} | {}, {how}. {}", self.tally.describe(), self.streamer.style.name(), place(&self.camera)));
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
                    self.capture(false);
                }
            }
            WindowEvent::MouseInput { state: ElementState::Pressed, button: MouseButton::Left, .. } => {
                self.capture(true)
            }
            WindowEvent::MouseWheel { delta, .. } => self.camera.change_speed(match delta {
                MouseScrollDelta::LineDelta(_, y) => y as f64,
                MouseScrollDelta::PixelDelta(PhysicalPosition { y, .. }) => y / 40.0,
            }),
            WindowEvent::KeyboardInput { event, .. } => {
                let PhysicalKey::Code(code) = event.physical_key else { return };
                if event.state == ElementState::Released {
                    self.held.remove(&code);
                } else if self.held.insert(code) && !event.repeat {
                    self.key(code);
                }
            }
            WindowEvent::RedrawRequested => {
                let drawn = self.frame();
                if let Ok(true) = drawn {
                    events.exit();
                }
                self.check(events, drawn.map(|_| ()));
            }
            _ => {}
        }
    }

    fn device_event(&mut self, _: &ActiveEventLoop, _: DeviceId, event: DeviceEvent) {
        if let (true, DeviceEvent::MouseMotion { delta: (x, y) }) = (self.captured && self.tour.is_none(), event) {
            self.camera.turn(x, y);
        }
    }

    fn about_to_wait(&mut self, _: &ActiveEventLoop) {
        if let Some(w) = &self.window {
            w.request_redraw();
        }
    }
}
