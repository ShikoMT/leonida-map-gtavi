//! Desktop preview: the same app on Windows, in an off-screen window with the size of any tablet or
//! phone. It goes through the screen presets and saves a PNG of each one, or without presets it opens
//! a normal window where the mouse works as a finger.
use crate::android_bridge::{self, ScreenInsets};
use crate::app::{AppEvent, LeonidaApp};
use crate::assets::AssetStore;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;
use winit::application::ApplicationHandler;
use winit::dpi::{PhysicalPosition, PhysicalSize};
use winit::event::{DeviceId, ElementState, MouseButton, MouseScrollDelta, StartCause, Touch, TouchPhase, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::keyboard::{Key, NamedKey};
use winit::window::{WindowAttributes, WindowId};

/// Width and height in dp, and pixels per dp
static SIZE: Mutex<Option<(f32, f32, f32)>> = Mutex::new(None);
static HIDDEN: OnceLock<bool> = OnceLock::new();
/// Text being typed, while the app has its keyboard open
static TYPING: Mutex<Option<String>> = Mutex::new(None);
static ASKED: Mutex<Option<PathBuf>> = Mutex::new(None);
/// Fingers of the capture mode, one report per frame: finger, phase, x and y in pixels
static FINGERS: Mutex<Vec<(u64, TouchPhase, f64, f64)>> = Mutex::new(Vec::new());

/// `dedo:<finger>:<b down, m move, s up>:<x dp>:<y dp>`
fn finger(name: &str, k: f32) -> Option<(u64, TouchPhase, f64, f64)> {
    let p: Vec<&str> = name.strip_prefix("dedo:")?.split(':').collect();
    let phase = match *p.get(1)? {
        "b" => TouchPhase::Started,
        "m" => TouchPhase::Moved,
        _ => TouchPhase::Ended,
    };
    let at = |i: usize| p.get(i).and_then(|v| v.parse::<f64>().ok()).map(|v| v * k as f64);
    Some((p[0].parse().ok()?, phase, at(2)?, at(3)?))
}

/// The app in capture mode, with the fingers that were asked for.
struct Shots(LeonidaApp);

impl ApplicationHandler<AppEvent> for Shots {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        self.0.resumed(el);
    }
    fn suspended(&mut self, el: &ActiveEventLoop) {
        self.0.suspended(el);
    }
    fn user_event(&mut self, el: &ActiveEventLoop, ev: AppEvent) {
        let next = FINGERS.lock().ok().and_then(|mut f| if f.is_empty() { None } else { Some(f.remove(0)) });
        if let (Some((id, phase, x, y)), Some(win)) = (next, self.0.preview_window()) {
            let t = Touch { device_id: DeviceId::dummy(), phase, location: PhysicalPosition::new(x, y), force: None, id };
            self.0.window_event(el, win.id(), WindowEvent::Touch(t));
        }
        self.0.user_event(el, ev);
    }
    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        self.0.about_to_wait(el);
    }
    fn new_events(&mut self, el: &ActiveEventLoop, cause: StartCause) {
        self.0.new_events(el, cause);
    }
    fn window_event(&mut self, el: &ActiveEventLoop, id: WindowId, ev: WindowEvent) {
        self.0.window_event(el, id, ev);
    }
}

pub fn scale() -> Option<f32> {
    SIZE.lock().ok().and_then(|s| s.map(|s| s.2))
}

pub fn window(attrs: WindowAttributes) -> WindowAttributes {
    let Some((w, h, k)) = SIZE.lock().ok().and_then(|s| *s) else { return attrs };
    let attrs = attrs.with_inner_size(winit::dpi::PhysicalSize::new((w * k) as u32, (h * k) as u32));
    if HIDDEN.get() != Some(&true) {
        return attrs.with_title(title(w, h)).with_position(winit::dpi::PhysicalPosition::new(60, 20)).with_resizable(false);
    }
    attrs
        .with_position(winit::dpi::PhysicalPosition::new(-6000, 0))
        .with_decorations(false)
        .with_resizable(false)
        .with_active(false)
}

/// Copies the finished frame to the PNG that was asked for.
pub fn save_if_asked(device: &wgpu::Device, queue: &wgpu::Queue, tex: &wgpu::Texture) {
    let Some(path) = ASKED.lock().ok().and_then(|mut a| a.take()) else { return };
    if !tex.usage().contains(wgpu::TextureUsages::COPY_SRC) {
        eprintln!("esta placa no deja copiar la pantalla");
        return;
    }
    let (w, h) = (tex.width(), tex.height());
    let row = (w * 4).div_ceil(256) * 256;
    let buf = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("vista"),
        size: (row * h) as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut enc = device.create_command_encoder(&Default::default());
    enc.copy_texture_to_buffer(
        tex.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buf,
            layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None },
        },
        tex.size(),
    );
    queue.submit([enc.finish()]);
    buf.slice(..).map_async(wgpu::MapMode::Read, |_| {});
    device.poll(wgpu::Maintain::Wait);
    let bgra = matches!(tex.format(), wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb);
    let data = buf.slice(..).get_mapped_range();
    let img = image::RgbImage::from_fn(w, h, |x, y| {
        let i = (y * row + x * 4) as usize;
        let c = &data[i..i + 3];
        image::Rgb(if bgra { [c[2], c[1], c[0]] } else { [c[0], c[1], c[2]] })
    });
    if let Err(e) = img.save(&path) {
        eprintln!("{}: {e}", path.display());
    }
}

/// `vista <width dp> <height dp> <scale> <folder> <preset>...`
pub fn run() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        return play();
    }
    let _ = HIDDEN.set(true);
    let num = |i: usize| args.get(i).and_then(|a| a.parse::<f32>().ok()).expect("vista ANCHO ALTO ESCALA CARPETA PANTALLAS...");
    let k = num(2);
    *SIZE.lock().unwrap() = Some((num(0), num(1), k));
    let out = PathBuf::from(&args[3]);
    let files = out.join("datos");
    std::fs::create_dir_all(&files).expect("carpeta");
    android_bridge::preview_setup(&files.to_string_lossy(), "vista.json", insets(num(0) > num(1), k));

    let event_loop = EventLoop::<AppEvent>::with_user_event().build().expect("ventana");
    let mut app = Shots(LeonidaApp::new(AssetStore::from_desktop("."), event_loop.create_proxy()));
    let shots = args[4..].to_vec();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(4));
        for (n, name) in shots.into_iter().enumerate() {
            if let Some(f) = finger(&name, k) {
                FINGERS.lock().unwrap().push(f);
                for _ in 0..3 {
                    android_bridge::preview_wake();
                    std::thread::sleep(Duration::from_millis(60));
                }
                continue;
            }
            // "foto": the screen as it is, without opening anything
            let name = if name == "foto" { format!("foto_{n}") } else { android_bridge::preview_show(&name); name };
            for _ in 0..25 {
                std::thread::sleep(Duration::from_millis(100));
                android_bridge::preview_wake();
            }
            *ASKED.lock().unwrap() = Some(out.join(format!("{}.png", name.replace(':', "_"))));
            android_bridge::preview_wake();
            std::thread::sleep(Duration::from_millis(700));
        }
        std::process::exit(0);
    });
    event_loop.run_app(&mut app).expect("vista");
}

// ---------------------------------------------------------------- window to play with

const DEVICES: [(&str, f32, f32); 3] = [("Tablet 10\"", 1280.0, 800.0), ("Tablet 8\"", 960.0, 600.0), ("Teléfono", 915.0, 412.0)];

fn title(w: f32, h: f32) -> String {
    let name = DEVICES.iter().find(|d| d.1 == w.max(h)).map_or("Pantalla", |d| d.0);
    format!("Leonida Map · {name}  |  F2 girar · F3 cambiar tamaño · Esc atrás · rueda: zoom · botón derecho: girar en 3D")
}

pub fn keyboard(text: Option<&str>) {
    if let Ok(mut t) = TYPING.lock() {
        *t = text.map(str::to_owned);
    }
}

pub fn keyboard_text(text: &str) {
    if let Ok(mut t) = TYPING.lock() {
        if t.is_some() {
            *t = Some(text.to_owned());
        }
    }
}

struct Desk {
    app: LeonidaApp,
    device: usize,
    upright: bool,
    /// Space for the window on the monitor, in pixels
    room: (f32, f32),
    mouse: PhysicalPosition<f64>,
    finger: bool,
    turning: bool,
}

impl Desk {
    fn pick(&self) -> (f32, f32, f32) {
        let (_, long, short) = DEVICES[self.device];
        let (w, h) = if self.upright { (short, long) } else { (long, short) };
        // Whole pixels per dp are not needed, but never below 1: the app does not draw smaller
        (w, h, (self.room.0 / w).min(self.room.1 / h).clamp(1.0, 1.5))
    }

    fn change(&mut self) {
        let (w, h, k) = self.pick();
        *SIZE.lock().unwrap() = Some((w, h, k));
        set_insets(w > h, k);
        if let Some(win) = self.app.preview_window() {
            win.set_title(&title(w, h));
            let _ = win.request_inner_size(PhysicalSize::new((w * k) as u32, (h * k) as u32));
        }
        android_bridge::preview_wake();
    }

    fn touch(&mut self, el: &ActiveEventLoop, id: WindowId, phase: TouchPhase) {
        let t = Touch { device_id: DeviceId::dummy(), phase, location: self.mouse, force: None, id: 0 };
        self.app.window_event(el, id, WindowEvent::Touch(t));
    }

    fn key(&mut self, ev: &winit::event::KeyEvent) {
        match &ev.logical_key {
            Key::Named(NamedKey::F2) => {
                self.upright = !self.upright;
                return self.change();
            }
            Key::Named(NamedKey::F3) => {
                self.device = (self.device + 1) % DEVICES.len();
                return self.change();
            }
            Key::Named(NamedKey::Escape) => return android_bridge::preview_back(),
            _ => {}
        }
        let Some(mut text) = TYPING.lock().ok().and_then(|t| t.clone()) else { return };
        match &ev.logical_key {
            Key::Named(NamedKey::Enter) => return android_bridge::preview_type(None, true),
            Key::Named(NamedKey::Backspace) => {
                text.pop();
            }
            _ => match &ev.text {
                Some(t) if !t.chars().any(char::is_control) => text.push_str(t),
                _ => return,
            },
        }
        keyboard(Some(&text));
        android_bridge::preview_type(Some(text), false);
    }
}

impl ApplicationHandler<AppEvent> for Desk {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if let Some(m) = el.primary_monitor().or_else(|| el.available_monitors().next()) {
            self.room = (m.size().width as f32 - 120.0, m.size().height as f32 - 110.0);
        }
        self.change();
        self.app.resumed(el);
    }
    fn suspended(&mut self, el: &ActiveEventLoop) {
        self.app.suspended(el);
    }
    fn user_event(&mut self, el: &ActiveEventLoop, ev: AppEvent) {
        self.app.user_event(el, ev);
    }
    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        self.app.about_to_wait(el);
    }
    fn new_events(&mut self, el: &ActiveEventLoop, cause: StartCause) {
        self.app.new_events(el, cause);
    }
    fn window_event(&mut self, el: &ActiveEventLoop, id: WindowId, ev: WindowEvent) {
        match ev {
            WindowEvent::CursorMoved { position, .. } => {
                let (dx, dy) = ((position.x - self.mouse.x) as f32, (position.y - self.mouse.y) as f32);
                self.mouse = position;
                if self.finger {
                    self.touch(el, id, TouchPhase::Moved);
                } else if self.turning {
                    self.app.preview_two_finger(self.at(), 1.0, dx * 0.006, dy * 0.005);
                }
            }
            WindowEvent::MouseInput { state, button: MouseButton::Left, .. } => {
                let down = state == ElementState::Pressed;
                if down != self.finger {
                    self.finger = down;
                    self.touch(el, id, if down { TouchPhase::Started } else { TouchPhase::Ended });
                }
            }
            WindowEvent::MouseInput { state, button: MouseButton::Right, .. } => self.turning = state == ElementState::Pressed,
            WindowEvent::MouseWheel { delta, .. } => {
                let n = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(p) => p.y as f32 / 60.0,
                };
                self.app.preview_two_finger(self.at(), 1.18_f32.powf(n), 0.0, 0.0);
            }
            WindowEvent::KeyboardInput { event, is_synthetic: false, .. } if event.state == ElementState::Pressed => self.key(&event),
            WindowEvent::KeyboardInput { .. } | WindowEvent::MouseInput { .. } | WindowEvent::CursorLeft { .. } | WindowEvent::CursorEntered { .. } => {}
            other => self.app.window_event(el, id, other),
        }
    }
}

impl Desk {
    fn at(&self) -> glam::Vec2 {
        glam::Vec2::new(self.mouse.x as f32, self.mouse.y as f32)
    }
}

/// Like the app on Android: in landscape it hides the status bar.
fn insets(landscape: bool, k: f32) -> ScreenInsets {
    ScreenInsets { top: if landscape { 0.0 } else { 24.0 * k }, bottom: 16.0 * k, ..Default::default() }
}

fn set_insets(landscape: bool, k: f32) {
    let files = PathBuf::from("resultados/tableta/ventana");
    let _ = std::fs::create_dir_all(&files);
    android_bridge::preview_setup(&files.to_string_lossy(), "vista.json", insets(landscape, k));
}

fn play() {
    set_insets(true, 1.5);
    let event_loop = EventLoop::<AppEvent>::with_user_event().build().expect("ventana");
    let app = LeonidaApp::new(AssetStore::from_desktop("."), event_loop.create_proxy());
    let mut desk = Desk {
        app,
        device: 0,
        upright: false,
        room: (1800.0, 970.0),
        mouse: PhysicalPosition::new(0.0, 0.0),
        finger: false,
        turning: false,
    };
    event_loop.run_app(&mut desk).expect("vista");
}
