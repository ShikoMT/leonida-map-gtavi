//! JNI bridge between Rust and our minimal Android `MainActivity` (Java).
//! Handles: safe-area insets (cutout + system bars), display Hz, soft keyboard (IME) with full
//! Spanish accents & ñ support, Back button/gesture, private `filesDir`, system Photo Picker
//! (no storage permission needed), SAF import/export JSON, clipboard, URL open, local clock,
//! system-respecting haptics, and benchmark/screen intent extras.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

#[derive(Debug, Clone, Copy, Default)]
pub struct ScreenInsets {
    /// Physical pixels: left, top, right, bottom (max of systemBars + displayCutout).
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
    /// Same as left/right but only for the top row: 0 when the camera hole sits further down.
    pub row_left: f32,
    pub row_right: f32,
    /// Soft keyboard (IME) height in physical pixels.
    pub ime_bottom: f32,
    pub ime_visible: bool,
}

/// What `Updater.java` reports.
#[derive(Debug, Clone, PartialEq)]
pub enum UpdateEvent {
    /// Latest published version
    Version(String),
    /// Percent downloaded
    Progress(u8),
    /// Android is asking whether to install it
    Confirm,
    Failed(String),
    Cancelled,
    Offline,
}

#[derive(Default)]
struct BridgeState {
    insets: ScreenInsets,
    insets_dirty: bool,
    display_hz: f32,
    pending_ime_text: Option<String>,
    pending_ime_submit: bool,
    pending_ime_closed: bool,
    pending_back: bool,
    files_dir: Option<String>,
    progress_file: Option<String>,
    bench_mode: Option<String>,
    screen_preset: Option<String>,
    pending_photo_bytes: Option<Vec<u8>>,
    pending_import_json: Option<String>,
    previous_json: Option<String>,
    pending_export_result: Option<bool>,
    updates: Vec<UpdateEvent>,
    wake_cb: Option<Box<dyn Fn() + Send + Sync>>,
    #[cfg(target_os = "android")]
    java_vm: Option<jni::JavaVM>,
    #[cfg(target_os = "android")]
    activity_ref: Option<jni::objects::GlobalRef>,
}

static STATE: OnceLock<Mutex<BridgeState>> = OnceLock::new();
static HAS_OPEN_OVERLAY: AtomicBool = AtomicBool::new(false);

fn state() -> &'static Mutex<BridgeState> {
    STATE.get_or_init(|| Mutex::new(BridgeState::default()))
}

pub fn set_wake_callback(cb: impl Fn() + Send + Sync + 'static) {
    if let Ok(mut s) = state().lock() {
        s.wake_cb = Some(Box::new(cb));
    }
}

#[cfg(target_os = "android")]
fn wake() {
    if let Ok(s) = state().lock() {
        if let Some(cb) = &s.wake_cb {
            cb();
        }
    }
}

pub fn set_has_open_overlay(open: bool) {
    HAS_OPEN_OVERLAY.store(open, Ordering::Relaxed);
}

pub fn current_insets() -> ScreenInsets {
    state().lock().map(|s| s.insets).unwrap_or_default()
}

pub fn display_hz() -> f32 {
    state()
        .lock()
        .map(|s| if s.display_hz >= 30.0 { s.display_hz } else { 60.0 })
        .unwrap_or(60.0)
}

pub fn take_insets_dirty() -> bool {
    state()
        .lock()
        .map(|mut s| {
            let d = s.insets_dirty;
            s.insets_dirty = false;
            d
        })
        .unwrap_or(false)
}

pub fn take_ime_events() -> (Option<String>, bool, bool) {
    state()
        .lock()
        .map(|mut s| {
            let t = s.pending_ime_text.take();
            let sub = s.pending_ime_submit;
            let closed = s.pending_ime_closed;
            s.pending_ime_submit = false;
            s.pending_ime_closed = false;
            (t, sub, closed)
        })
        .unwrap_or((None, false, false))
}

pub fn take_back_pressed() -> bool {
    state()
        .lock()
        .map(|mut s| {
            let b = s.pending_back;
            s.pending_back = false;
            b
        })
        .unwrap_or(false)
}

pub fn files_dir() -> Option<String> {
    state().lock().ok().and_then(|s| s.files_dir.clone())
}

pub fn progress_file_override() -> Option<String> {
    state().lock().ok().and_then(|s| s.progress_file.clone())
}

pub fn take_bench_mode() -> Option<String> {
    state().lock().ok().and_then(|mut s| s.bench_mode.take())
}

pub fn take_screen_preset() -> Option<String> {
    state().lock().ok().and_then(|mut s| s.screen_preset.take())
}

#[cfg(not(target_os = "android"))]
pub fn preview_setup(files_dir: &str, progress_file: &str, insets: ScreenInsets) {
    if let Ok(mut s) = state().lock() {
        s.files_dir = Some(files_dir.into());
        s.progress_file = Some(progress_file.into());
        s.insets = insets;
    }
}

#[cfg(not(target_os = "android"))]
pub fn preview_show(preset: &str) {
    if let Ok(mut s) = state().lock() {
        s.screen_preset = Some(preset.into());
    }
    preview_wake();
}

#[cfg(not(target_os = "android"))]
pub fn preview_type(text: Option<String>, submit: bool) {
    if let Ok(mut s) = state().lock() {
        s.pending_ime_text = text;
        s.pending_ime_submit |= submit;
    }
    preview_wake();
}

#[cfg(not(target_os = "android"))]
pub fn preview_back() {
    if let Ok(mut s) = state().lock() {
        s.pending_back = true;
    }
    preview_wake();
}

#[cfg(not(target_os = "android"))]
pub fn preview_wake() {
    if let Ok(s) = state().lock() {
        if let Some(cb) = &s.wake_cb {
            cb();
        }
    }
}

pub fn take_picked_photo() -> Option<Vec<u8>> {
    state()
        .lock()
        .ok()
        .and_then(|mut s| s.pending_photo_bytes.take())
}

pub fn take_import_json() -> Option<String> {
    state()
        .lock()
        .ok()
        .and_then(|mut s| s.pending_import_json.take())
}

/// Progress of the previous (web) version, if MainActivity found one.
pub fn take_previous_json() -> Option<String> {
    state().lock().ok().and_then(|mut s| s.previous_json.take())
}

/// Leaves a mark so the previous version is not read again.
pub fn previous_progress_done() {
    if let Some(dir) = files_dir() {
        let _ = std::fs::write(std::path::Path::new(&dir).join("progreso_anterior_listo"), "1");
    }
}

pub fn take_export_result() -> Option<bool> {
    state()
        .lock()
        .ok()
        .and_then(|mut s| s.pending_export_result.take())
}

pub fn take_updates() -> Vec<UpdateEvent> {
    state().lock().map(|mut s| std::mem::take(&mut s.updates)).unwrap_or_default()
}

#[cfg(target_os = "android")]
pub fn check_update() {
    with_activity(|env, activity| {
        let _ = env.call_method(activity, "checkUpdateFromNative", "()V", &[]);
    });
}
#[cfg(not(target_os = "android"))]
pub fn check_update() {}

#[cfg(target_os = "android")]
pub fn install_update() {
    with_activity(|env, activity| {
        let _ = env.call_method(activity, "installUpdateFromNative", "()V", &[]);
    });
}
#[cfg(not(target_os = "android"))]
pub fn install_update() {}

/// Name the owner gave the phone ("Galaxy A52"), or its model. Only plain letters: it travels in a header.
pub fn device_name() -> String {
    #[allow(unused_mut)]
    let mut name = String::new();
    #[cfg(target_os = "android")]
    with_activity(|env, activity| {
        if let Ok(v) = env.call_method(activity, "deviceName", "()Ljava/lang/String;", &[]).and_then(|v| v.l()) {
            name = jstr_opt(env, &v.into()).unwrap_or_default();
        }
    });
    let name: String = name.chars().filter(|c| c.is_ascii_graphic() || *c == ' ').take(24).collect();
    if name.trim().is_empty() { "Android".into() } else { name.trim().into() }
}

#[cfg(target_os = "android")]
pub fn show_keyboard(current_text: &str) {
    with_activity(|env, activity| {
        if let Ok(jtext) = env.new_string(current_text) {
            let _ = env.call_method(
                activity,
                "showKeyboardFromNative",
                "(Ljava/lang/String;)V",
                &[jni::objects::JValue::Object(&jtext)],
            );
        }
    });
}
#[cfg(not(target_os = "android"))]
pub fn show_keyboard(current_text: &str) {
    crate::vista::keyboard(Some(current_text));
}

#[cfg(target_os = "android")]
pub fn sync_keyboard_text(current_text: &str) {
    with_activity(|env, activity| {
        if let Ok(jtext) = env.new_string(current_text) {
            let _ = env.call_method(
                activity,
                "syncKeyboardTextFromNative",
                "(Ljava/lang/String;)V",
                &[jni::objects::JValue::Object(&jtext)],
            );
        }
    });
}
#[cfg(not(target_os = "android"))]
pub fn sync_keyboard_text(current_text: &str) {
    crate::vista::keyboard_text(current_text);
}

#[cfg(target_os = "android")]
pub fn hide_keyboard() {
    with_activity(|env, activity| {
        let _ = env.call_method(activity, "hideKeyboardFromNative", "()V", &[]);
    });
}
#[cfg(not(target_os = "android"))]
pub fn hide_keyboard() {
    crate::vista::keyboard(None);
}

#[cfg(target_os = "android")]
pub fn haptic(long_press: bool) {
    with_activity(|env, activity| {
        let _ = env.call_method(
            activity,
            "hapticFromNative",
            "(Z)V",
            &[jni::objects::JValue::Bool(if long_press { 1 } else { 0 })],
        );
    });
}
#[cfg(not(target_os = "android"))]
pub fn haptic(_long_press: bool) {}

#[cfg(target_os = "android")]
pub fn pick_photo() {
    with_activity(|env, activity| {
        let _ = env.call_method(activity, "pickPhotoFromNative", "()V", &[]);
    });
}
#[cfg(not(target_os = "android"))]
pub fn pick_photo() {}

#[cfg(target_os = "android")]
pub fn pick_import_json() {
    with_activity(|env, activity| {
        let _ = env.call_method(activity, "pickImportJsonFromNative", "()V", &[]);
    });
}
#[cfg(not(target_os = "android"))]
pub fn pick_import_json() {}

#[cfg(target_os = "android")]
pub fn export_progress_json(json: &str) {
    with_activity(|env, activity| {
        if let Ok(jtext) = env.new_string(json) {
            let _ = env.call_method(
                activity,
                "exportProgressJsonFromNative",
                "(Ljava/lang/String;)V",
                &[jni::objects::JValue::Object(&jtext)],
            );
        }
    });
}
#[cfg(not(target_os = "android"))]
pub fn export_progress_json(_json: &str) {}

#[cfg(target_os = "android")]
pub fn copy_to_clipboard(text: &str) {
    with_activity(|env, activity| {
        if let Ok(jtext) = env.new_string(text) {
            let _ = env.call_method(
                activity,
                "copyToClipboardFromNative",
                "(Ljava/lang/String;)V",
                &[jni::objects::JValue::Object(&jtext)],
            );
        }
    });
}
#[cfg(not(target_os = "android"))]
pub fn copy_to_clipboard(_text: &str) {}

#[cfg(target_os = "android")]
pub fn open_url(url: &str) {
    with_activity(|env, activity| {
        if let Ok(jtext) = env.new_string(url) {
            let _ = env.call_method(
                activity,
                "openUrlFromNative",
                "(Ljava/lang/String;)V",
                &[jni::objects::JValue::Object(&jtext)],
            );
        }
    });
}
#[cfg(not(target_os = "android"))]
pub fn open_url(_url: &str) {}

/// Returns local system `(hour, minute)` using Android's `Calendar` or Windows `GetLocalTime`.
pub fn local_hour_minute() -> (u32, u32) {
    #[cfg(target_os = "android")]
    {
        let mut res = (1, 50);
        with_activity(|env, activity| {
            if let Ok(val) = env.call_method(activity, "getLocalHourMinuteFromNative", "()I", &[]) {
                if let Ok(mins) = val.i() {
                    if mins >= 0 && mins < 1440 {
                        res = ((mins / 60) as u32, (mins % 60) as u32);
                    }
                }
            }
        });
        res
    }
    #[cfg(windows)]
    {
        #[repr(C)]
        struct SystemTime {
            year: u16,
            month: u16,
            dow: u16,
            day: u16,
            hour: u16,
            minute: u16,
            second: u16,
            ms: u16,
        }
        unsafe extern "system" {
            fn GetLocalTime(st: *mut SystemTime);
        }
        let mut st = SystemTime {
            year: 0,
            month: 0,
            dow: 0,
            day: 0,
            hour: 0,
            minute: 0,
            second: 0,
            ms: 0,
        };
        unsafe { GetLocalTime(&mut st) };
        (st.hour as u32, st.minute as u32)
    }
    #[cfg(all(not(target_os = "android"), not(windows)))]
    {
        (1, 50)
    }
}

#[cfg(target_os = "android")]
fn with_activity(f: impl FnOnce(&mut jni::JNIEnv<'_>, &jni::objects::JObject<'_>)) {
    let (vm_ptr, act_ref) = {
        let Ok(s) = state().lock() else {
            return;
        };
        let Some(vm) = s.java_vm.as_ref() else {
            return;
        };
        let Some(act) = s.activity_ref.as_ref() else {
            return;
        };
        (vm.get_java_vm_pointer(), act.clone())
    };
    let Ok(vm) = (unsafe { jni::JavaVM::from_raw(vm_ptr) }) else {
        return;
    };
    if let Ok(mut env) = vm.attach_current_thread() {
        f(&mut env, act_ref.as_obj());
        if env.exception_check().unwrap_or(false) {
            let _ = env.exception_describe();
            let _ = env.exception_clear();
        }
    }
}

// ---- JNI Exports called by com.leonidamap.gtavi.MainActivity ----

#[cfg(target_os = "android")]
fn jstr_opt(env: &mut jni::JNIEnv<'_>, s: &jni::objects::JString<'_>) -> Option<String> {
    if s.is_null() {
        return None;
    }
    env.get_string(s)
        .ok()
        .map(|v| v.to_string_lossy().into_owned())
        .filter(|v| !v.is_empty())
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_leonidamap_gtavi_MainActivity_nativeOnInit(
    mut env: jni::JNIEnv<'_>,
    activity: jni::objects::JObject<'_>,
    files_dir: jni::objects::JString<'_>,
    bench_mode: jni::objects::JString<'_>,
    screen_preset: jni::objects::JString<'_>,
    progress_file: jni::objects::JString<'_>,
) {
    let java_vm = env.get_java_vm().ok();
    let activity_ref = env.new_global_ref(&activity).ok();
    let dir_str = jstr_opt(&mut env, &files_dir);
    let bench_str = jstr_opt(&mut env, &bench_mode);
    let screen_str = jstr_opt(&mut env, &screen_preset);
    let prog_str = jstr_opt(&mut env, &progress_file);

    if let Ok(mut s) = state().lock() {
        if let Some(vm) = java_vm {
            s.java_vm = Some(vm);
        }
        if let Some(act) = activity_ref {
            s.activity_ref = Some(act);
        }
        s.files_dir = dir_str;
        if bench_str.is_some() {
            s.bench_mode = bench_str;
        }
        if screen_str.is_some() {
            s.screen_preset = screen_str;
        }
        if prog_str.is_some() {
            s.progress_file = prog_str;
        }
    }
    wake();
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_leonidamap_gtavi_MainActivity_nativeOnBenchIntent(
    mut env: jni::JNIEnv<'_>,
    _class: jni::objects::JObject<'_>,
    bench_mode: jni::objects::JString<'_>,
) {
    if let Some(mode) = jstr_opt(&mut env, &bench_mode) {
        if let Ok(mut s) = state().lock() {
            s.bench_mode = Some(mode);
        }
        wake();
    }
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_leonidamap_gtavi_MainActivity_nativeOnScreenIntent(
    mut env: jni::JNIEnv<'_>,
    _class: jni::objects::JObject<'_>,
    screen_preset: jni::objects::JString<'_>,
) {
    if let Some(sc) = jstr_opt(&mut env, &screen_preset) {
        if let Ok(mut s) = state().lock() {
            s.screen_preset = Some(sc);
        }
        wake();
    }
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_leonidamap_gtavi_MainActivity_nativeOnDisplayHz(
    _env: jni::JNIEnv<'_>,
    _class: jni::objects::JObject<'_>,
    hz: jni::sys::jfloat,
) {
    if hz >= 30.0 && hz <= 240.0 {
        if let Ok(mut s) = state().lock() {
            s.display_hz = hz;
        }
    }
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_leonidamap_gtavi_MainActivity_nativeOnInsets(
    _env: jni::JNIEnv<'_>,
    _class: jni::objects::JObject<'_>,
    left: jni::sys::jint,
    top: jni::sys::jint,
    right: jni::sys::jint,
    bottom: jni::sys::jint,
    ime_bottom: jni::sys::jint,
    ime_visible: jni::sys::jboolean,
    row_left: jni::sys::jint,
    row_right: jni::sys::jint,
) {
    let was_vis;
    let now_vis = ime_visible != 0;
    if let Ok(mut s) = state().lock() {
        was_vis = s.insets.ime_visible;
        s.insets = ScreenInsets {
            left: left.max(0) as f32,
            top: top.max(0) as f32,
            right: right.max(0) as f32,
            bottom: bottom.max(0) as f32,
            row_left: row_left.max(0) as f32,
            row_right: row_right.max(0) as f32,
            ime_bottom: ime_bottom.max(0) as f32,
            ime_visible: now_vis,
        };
        s.insets_dirty = true;
        if was_vis && !now_vis {
            s.pending_ime_closed = true;
        }
    }
    wake();
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_leonidamap_gtavi_MainActivity_nativeOnImeText(
    mut env: jni::JNIEnv<'_>,
    _class: jni::objects::JObject<'_>,
    text: jni::objects::JString<'_>,
    submitted: jni::sys::jboolean,
) {
    let txt = env
        .get_string(&text)
        .ok()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    if let Ok(mut s) = state().lock() {
        s.pending_ime_text = Some(txt);
        if submitted != 0 {
            s.pending_ime_submit = true;
        }
    }
    wake();
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_leonidamap_gtavi_MainActivity_nativeOnBackPressed(
    _env: jni::JNIEnv<'_>,
    _class: jni::objects::JObject<'_>,
) -> jni::sys::jboolean {
    if HAS_OPEN_OVERLAY.load(Ordering::Relaxed) {
        if let Ok(mut s) = state().lock() {
            s.pending_back = true;
        }
        wake();
        1
    } else {
        0
    }
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_leonidamap_gtavi_MainActivity_nativeOnPhotoPicked(
    env: jni::JNIEnv<'_>,
    _class: jni::objects::JObject<'_>,
    bytes: jni::objects::JByteArray<'_>,
) {
    if let Ok(vec) = env.convert_byte_array(bytes) {
        if !vec.is_empty() {
            if let Ok(mut s) = state().lock() {
                s.pending_photo_bytes = Some(vec);
            }
            wake();
        }
    }
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_leonidamap_gtavi_MainActivity_nativeOnImportJson(
    mut env: jni::JNIEnv<'_>,
    _class: jni::objects::JObject<'_>,
    json: jni::objects::JString<'_>,
) {
    if let Some(txt) = jstr_opt(&mut env, &json) {
        if let Ok(mut s) = state().lock() {
            s.pending_import_json = Some(txt);
        }
        wake();
    }
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_leonidamap_gtavi_MainActivity_nativeOnPreviousProgress(
    mut env: jni::JNIEnv<'_>,
    _class: jni::objects::JObject<'_>,
    json: jni::objects::JString<'_>,
) {
    if let Some(txt) = jstr_opt(&mut env, &json) {
        if let Ok(mut s) = state().lock() {
            s.previous_json = Some(txt);
        }
        wake();
    }
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_leonidamap_gtavi_MainActivity_nativeOnUpdate(
    mut env: jni::JNIEnv<'_>,
    _class: jni::objects::JObject<'_>,
    kind: jni::sys::jint,
    text: jni::objects::JString<'_>,
    pct: jni::sys::jint,
) {
    let text = jstr_opt(&mut env, &text).unwrap_or_default();
    let ev = match kind {
        0 => UpdateEvent::Version(text),
        1 => UpdateEvent::Progress(pct.clamp(0, 100) as u8),
        2 => UpdateEvent::Confirm,
        4 => UpdateEvent::Cancelled,
        5 => UpdateEvent::Offline,
        _ => UpdateEvent::Failed(text),
    };
    if let Ok(mut s) = state().lock() {
        s.updates.push(ev);
    }
    wake();
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_leonidamap_gtavi_MainActivity_nativeOnExportResult(
    _env: jni::JNIEnv<'_>,
    _class: jni::objects::JObject<'_>,
    ok: jni::sys::jboolean,
) {
    if let Ok(mut s) = state().lock() {
        s.pending_export_result = Some(ok != 0);
    }
    wake();
}
