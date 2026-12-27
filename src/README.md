# Código fuente

| Carpeta | Qué es |
| :--- | :--- |
| `windows/` | La app de Windows: Rust, con `winit`, `wgpu` y `egui` |
| `android/` | La app de Android: Rust, más un poco de Java para lo que Android no deja hacer de otra forma |
| `installer/` | El instalador de Windows (Tauri 2). También es el `LeonidaMap-Desktop.exe` que actualiza la 2.0.0 |

En las dos apps, `vendor/epaint` es [epaint 0.31.1](https://github.com/emilk/egui) (licencia MIT o Apache-2.0) con cambios chicos, marcados con `LEONIDA`.

## Los datos del mapa

El mapa 3D, los íconos y las fotos no están en esta carpeta porque pesan mucho. Vienen en `LeonidaMap-Windows-Portable.zip`, en [Releases](../../../releases/latest): copiá su carpeta `datos` adentro de `windows/`, o de `android/`.

## Windows

Hace falta [Rust](https://rustup.rs) con las herramientas de Visual Studio.

```powershell
cd src/windows
cargo run --release
```

## Android

Hacen falta el SDK (plataforma 35, build-tools 35.0.0), el NDK, un JDK 17 o más nuevo y `rustup target add aarch64-linux-android`. En `android/.cargo/config.toml` poné la ruta de tu NDK (hay un ejemplo en `config.ejemplo.toml`).

```powershell
cd src/android
cargo run --release --bin convert_mobile   # una sola vez: pasa el mapa al formato del celular
./build_apk.ps1                            # arma y firma una app de prueba
```

---

**In short:** `windows/` and `android/` are the native Rust apps, `installer/` is the Windows installer. The map data is not here because of its size: copy the `datos` folder from `LeonidaMap-Windows-Portable.zip` into `windows/` or `android/`, then run `cargo run --release` on Windows, or `convert_mobile` and `build_apk.ps1` for Android.
