//! The window, its input, and the loop that keeps the picture moving.

use crate::camera::{Camera, Motion, VIEWS};
use crate::{shot::summary, streamer::Streamer};
use cubit_render::{Renderer, View};
use cubit_world::{measure::HALF_CITY, Style, STADION};
use glam::Vec3;
use std::collections::HashSet;
use std::time::{Duration, Instant};
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalPosition};
use winit::event::{DeviceEvent, DeviceId, ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::raw_window_handle::{HasDisplayHandle, HasWindowHandle};
use winit::window::{CursorGrabMode, Fullscreen, Window, WindowId};

pub const FOV_Y: f32 = 1.13; // 65 degrees
pub const EXPOSURE: f32 = 1.0;

struct App {
    // Dropped in this order: the renderer uses the window.
    renderer: Option<Renderer>,
    window: Option<Window>,
    streamer: Streamer,
    /// A style being loaded. It takes over once it is complete, so switching never shows a gap.
    next: Option<Streamer>,
    camera: Camera,
    motion: Motion,
    lamp: bool,
    held: HashSet<KeyCode>,
    captured: bool,
    start: Instant,
    last: Instant,
    titled: Instant,
    frames: u32,
    failure: Option<String>,
}

pub fn open(camera: Camera, style: Style, lamp: bool) -> Result<(), String> {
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
        lamp,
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
        let attributes = Window::default_attributes().with_title("cubit").with_inner_size(LogicalSize::new(1600, 900));
        let window = events.create_window(attributes).map_err(|e| format!("Could not open a window: {e}"))?;
        let size = window.inner_size();
        let display = window.display_handle().map_err(|e| e.to_string())?.as_raw();
        let handle = window.window_handle().map_err(|e| e.to_string())?.as_raw();
        self.renderer = Some(Renderer::for_window(display, handle, size.width, size.height)?);
        self.window = Some(window);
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

    fn key(&mut self, code: KeyCode) {
        match code {
            KeyCode::Escape => self.capture(false),
            KeyCode::KeyF => self.lamp = !self.lamp,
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

    fn frame(&mut self) -> Result<(), String> {
        let (Some(renderer), Some(window)) = (&mut self.renderer, &self.window) else { return Ok(()) };
        let now = Instant::now();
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
        self.camera.fly(push, self.held.contains(&KeyCode::ShiftLeft), dt);
        self.motion.follow(&self.camera, dt);
        self.streamer.update(self.camera.position, renderer);
        if let Some(next) = &mut self.next {
            next.update(self.camera.position, renderer);
            if next.is_settled() && renderer.is_settled() {
                renderer.clear_style(self.streamer.style);
                self.streamer = self.next.take().unwrap();
            }
        }
        renderer.render(&View {
            style: self.streamer.style,
            position: self.camera.position,
            forward: self.camera.forward(),
            fov_y: FOV_Y,
            time: (now - self.start).as_secs_f32(),
            exposure: EXPOSURE,
            lamp: self.lamp,
            turn: self.motion.turn,
            velocity: self.motion.velocity,
        })?;

        self.frames += 1;
        let elapsed = (now - self.titled).as_secs_f64();
        if elapsed > 0.5 {
            let p = self.camera.position;
            let loading = match &self.next {
                Some(next) => format!(" (loading {})", next.style.name()),
                None => String::new(),
            };
            window.set_title(&format!(
                "cubit | {}{loading} | {:.0} fps, GPU {:.1} ms | {:.2} stadia from the gate, {:.0} m {} the street | {:.0} m/s | {}",
                self.streamer.style.name(),
                self.frames as f64 / elapsed,
                renderer.stats.gpu_ms,
                HALF_CITY as f64 - p.x / STADION,
                p.y.abs(),
                if p.y < 0.0 { "below" } else { "above" },
                self.camera.speed,
                summary(renderer),
            ));
            self.titled = now;
            self.frames = 0;
        }
        Ok(())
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
            WindowEvent::Focused(false) => self.capture(false),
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
                self.check(events, drawn);
            }
            _ => {}
        }
    }

    fn device_event(&mut self, _: &ActiveEventLoop, _: DeviceId, event: DeviceEvent) {
        if let (true, DeviceEvent::MouseMotion { delta: (x, y) }) = (self.captured, event) {
            self.camera.turn(x, y);
        }
    }

    fn about_to_wait(&mut self, _: &ActiveEventLoop) {
        if let Some(w) = &self.window {
            w.request_redraw();
        }
    }
}
