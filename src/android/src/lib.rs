pub mod android_bridge;
pub mod app;
pub mod assets;
pub mod bench;
pub mod camera;
pub mod chains;
pub mod gestures;
pub mod i18n;
pub mod icons;
pub mod lan;
pub mod menu;
pub mod mobile_format;
pub mod photos_mobile;
pub mod pois;
pub mod progress;
pub mod renderer_mobile;
pub mod route;
pub mod scroll;
pub mod streaming;
pub mod trophies;
pub mod update;
pub mod ui;
/// Desktop preview at any screen size, for captures. Not in the APK
#[cfg(not(target_os = "android"))]
pub mod vista;
pub mod world_data;

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(app: android_activity::AndroidApp) {
    app::run_android_app(app);
}
