//! Native Windows helpers for Paso 8:
//! - Layered window opacity (`WS_EX_LAYERED` + `SetLayeredWindowAttributes`) for Floating Window (35–100%).
//! - Global system-wide hotkey `Ctrl+Shift+M` (`RegisterHotKey`) that works even when focus is in GTA VI.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use winit::window::Window;

/// Sets window opacity in `[0.35, 1.0]` using Win32 layered window attributes.
pub fn set_window_opacity(window: &Window, opacity: f32) {
    #[cfg(windows)]
    {
        use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
        const GWL_EXSTYLE: i32 = -20;
        const WS_EX_LAYERED: isize = 0x0008_0000;
        const LWA_ALPHA: u32 = 0x0000_0002;

        unsafe extern "system" {
            fn GetWindowLongPtrW(hwnd: isize, index: i32) -> isize;
            fn SetWindowLongPtrW(hwnd: isize, index: i32, new_long: isize) -> isize;
            fn SetLayeredWindowAttributes(
                hwnd: isize,
                cr_key: u32,
                b_alpha: u8,
                dw_flags: u32,
            ) -> i32;
        }

        if let Ok(wh) = window.window_handle() {
            if let RawWindowHandle::Win32(h) = wh.as_raw() {
                let hwnd = h.hwnd.get();
                let clamped = opacity.clamp(0.35, 1.0);
                let alpha = (clamped * 255.0).round() as u8;
                unsafe {
                    let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
                    if (ex & WS_EX_LAYERED) == 0 {
                        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex | WS_EX_LAYERED);
                    }
                    SetLayeredWindowAttributes(hwnd, 0, alpha, LWA_ALPHA);
                }
            }
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (window, opacity);
    }
}

/// Esquinas redondeadas de Windows 11 para la ventana flotante.
pub fn set_rounded(window: &Window, on: bool) {
    #[cfg(windows)]
    {
        use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
        #[link(name = "dwmapi")]
        unsafe extern "system" {
            fn DwmSetWindowAttribute(hwnd: isize, attr: u32, value: *const u32, size: u32) -> i32;
        }
        const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
        if let Ok(RawWindowHandle::Win32(h)) = window.window_handle().map(|h| h.as_raw()) {
            // 0 = lo que decida Windows, 2 = redondeadas
            let v: u32 = if on { 2 } else { 0 };
            unsafe {
                DwmSetWindowAttribute(h.hwnd.get(), DWMWA_WINDOW_CORNER_PREFERENCE, &v, 4);
            }
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (window, on);
    }
}

/// Registers global `Ctrl+Shift+M` hotkey on a dedicated Win32 message-pump thread so it fires
/// even while GTA VI or another app has keyboard focus.
pub struct GlobalHotkey {
    stop: Arc<AtomicBool>,
    #[cfg(windows)]
    thread_id: u32,
}

impl GlobalHotkey {
    pub fn start(on_trigger: Arc<dyn Fn() + Send + Sync>) -> Option<Self> {
        #[cfg(windows)]
        {
            const MOD_CONTROL: u32 = 0x0002;
            const MOD_SHIFT: u32 = 0x0004;
            const MOD_NOREPEAT: u32 = 0x4000;
            const WM_HOTKEY: u32 = 0x0312;
            const VK_M: u32 = 0x4D;

            #[repr(C)]
            struct Point {
                x: i32,
                y: i32,
            }
            #[repr(C)]
            struct Msg {
                hwnd: isize,
                message: u32,
                wparam: usize,
                lparam: isize,
                time: u32,
                pt: Point,
                lprivate: u32,
            }

            unsafe extern "system" {
                fn GetCurrentThreadId() -> u32;
                fn RegisterHotKey(hwnd: isize, id: i32, fs_modifiers: u32, vk: u32) -> i32;
                fn UnregisterHotKey(hwnd: isize, id: i32) -> i32;
                fn GetMessageW(msg: *mut Msg, hwnd: isize, min: u32, max: u32) -> i32;
            }

            let stop = Arc::new(AtomicBool::new(false));
            let stop_c = stop.clone();
            let (tx, rx) = std::sync::mpsc::channel::<Option<u32>>();

            std::thread::spawn(move || {
                let tid = unsafe { GetCurrentThreadId() };
                let ok = unsafe { RegisterHotKey(0, 1, MOD_CONTROL | MOD_SHIFT | MOD_NOREPEAT, VK_M) };
                if ok == 0 {
                    let _ = tx.send(None);
                    return;
                }
                let _ = tx.send(Some(tid));
                let mut msg = Msg {
                    hwnd: 0,
                    message: 0,
                    wparam: 0,
                    lparam: 0,
                    time: 0,
                    pt: Point { x: 0, y: 0 },
                    lprivate: 0,
                };
                while !stop_c.load(Ordering::Relaxed) {
                    let r = unsafe { GetMessageW(&mut msg, 0, 0, 0) };
                    if r <= 0 {
                        break;
                    }
                    if msg.message == WM_HOTKEY && msg.wparam == 1 {
                        on_trigger();
                    }
                }
                unsafe { UnregisterHotKey(0, 1) };
            });

            let tid = rx.recv().ok().flatten()?;
            Some(Self { stop, thread_id: tid })
        }
        #[cfg(not(windows))]
        {
            let _ = on_trigger;
            None
        }
    }
}

impl Drop for GlobalHotkey {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        #[cfg(windows)]
        {
            const WM_QUIT: u32 = 0x0012;
            unsafe extern "system" {
                fn PostThreadMessageW(id_thread: u32, msg: u32, wparam: usize, lparam: isize) -> i32;
            }
            unsafe {
                PostThreadMessageW(self.thread_id, WM_QUIT, 0, 0);
            }
        }
    }
}
