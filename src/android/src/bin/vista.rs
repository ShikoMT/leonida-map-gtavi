#![cfg_attr(windows, windows_subsystem = "windows")]
fn main() {
    #[cfg(not(target_os = "android"))]
    leonida_map_android::vista::run();
}
