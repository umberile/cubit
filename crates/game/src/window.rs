//! The window, its input, and the loop that keeps the picture moving.

use crate::camera::{Camera, VIEWS};
use crate::{shot::summary, streamer::Streamer};
use cubit_render::{Renderer, View};
use cubit_world::{measure::HALF_CITY, STADION};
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
    camera: Camera,
    lamp: bool,
    held: HashSet<KeyCode>,
    captured: bool,
    start: Instant,
    last: Instant,
    titled: Instant,
    frames: u32,
    failure: Option<String>,
}

pub fn open(camera: Camera, lamp: bool) -> Result<(), String> {
    let events = EventLoop::new().map_err(|e| format!("Could not start the window system: {e}"))?;
    events.set_control_flow(ControlFlow::Poll);
    let now = Instant::now();
    let mut app = App {
        renderer: None,
        window: None,
        streamer: Streamer::new(),
        camera,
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
            KeyCode::Digit1 | KeyCode::Digit2 | KeyCode::Digit3 | KeyCode::Digit4 | KeyCode::Digit5 => {
                let i = code as usize - KeyCode::Digit1 as usize;
                self.camera = Camera { speed: self.camera.speed, ..Camera::at_view(i.min(VIEWS.len() - 1)) };
            }
            _ => {}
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
        self.streamer.update(self.camera.position, renderer);
        renderer.render(&View {
            position: self.camera.position,
            forward: self.camera.forward(),
            fov_y: FOV_Y,
            time: (now - self.start).as_secs_f32(),
            exposure: EXPOSURE,
            lamp: self.lamp,
        })?;

        self.frames += 1;
        let elapsed = (now - self.titled).as_secs_f64();
        if elapsed > 0.5 {
            let p = self.camera.position;
            window.set_title(&format!(
                "cubit | {:.0} fps | {:.2} stadia from the gate, {:.0} m {} the street | {:.0} m/s | {}",
                self.frames as f64 / elapsed,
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
