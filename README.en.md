<div align="center">

<img src="docs/img/logo_animado.gif" alt="Leonida Map Logo" width="100%" />

<a href="README.md"><img src="https://img.shields.io/badge/Espa%C3%B1ol-30363D?style=flat-square" alt="Español" height="26" /></a> <a href="README.en.md"><img src="https://img.shields.io/badge/English-FF4D94?style=flat-square" alt="English" height="26" /></a>

# Leonida Map — Interactive 3D Map for GTA VI

**Interactive 2D and 3D map of Leonida with live GPS tracking, two-way waypoints, a Day/Night clock synced with the game, 6,217 locations, 905 reference photos and more than 50 codes for safes and doors.**

[![Leonida Map website](https://img.shields.io/badge/🌐_Leonida_Map_Website-FF4D94?style=for-the-badge)](https://shikomt.github.io/leonida-map-gtavi/?lang=en)
[![Windows](https://img.shields.io/badge/Windows-Rust%20%2B%20Tauri%20(~9%20MB)-00E5FF?style=for-the-badge&logo=rust&logoColor=white)](#-installing-on-windows-native-rust-app)
[![Android](https://img.shields.io/badge/Android-100%25%20Offline%20APK-34D399?style=for-the-badge&logo=android&logoColor=white)](#-installing-on-android-and-connecting-to-your-pc-over-wi-fi)
[![POIs](https://img.shields.io/badge/Locations-6,217%20POIs-F05A94?style=for-the-badge)](#-visual-tour-of-every-feature)
[![VISE mod](https://img.shields.io/badge/GTA%20VI%20Mod-VISE%20Luau%20Included-A78BFA?style=for-the-badge)](#-gta-vi-mod-vise--what-it-does-and-how-to-install-it)
[![Ko-fi](https://img.shields.io/badge/Ko--fi-Support%20the%20project-FF5E5B?style=for-the-badge&logo=ko-fi&logoColor=white)](https://ko-fi.com/O4E22CKP3T)

[🌐 Leonida Map website](https://shikomt.github.io/leonida-map-gtavi/?lang=en) · [🚀 Download the latest version (Releases)](../../releases/latest) · [🧩 GTA VI mod (`leonida_tracker.luau`)](mod/leonida_tracker.luau) · [📖 Mod guide (in Spanish)](mod/INSTALACION.md)

</div>

---

## 📋 Quick Overview

| Feature | Details |
| :--- | :--- |
| 🗺️ **2D ↔ 3D engine** | Classic top-down pause map that tilts on its own into **real 3D with buildings, terrain, named streets and all 5 counties** as you zoom in. |
| 🌗 **Automatic Day / Night cycle** | Changes the lighting, sky and buildings to match the **actual time inside GTA VI** (or your Windows clock if the game is closed). |
| 📍 **6,217 categorized locations** | Unique vehicles (including 19 in SCOOP containers), 480 trading cards, 383 SCOOP containers and crates, graffiti, watches, doubloons, weapons, legendary animals, fishing, safes, hideouts, stores, secrets, missables by chapter and every business in Leonida. |
| 🔑 **50+ codes** | Codes for safes, keypad doors and locked garages, with a **1-click copy** button and a subfilter that shows only the spots with a code. |
| 📸 **905 reference photos + your own** | Reference photos of weapons, vehicles, animals and fish, plus the option to paste your own screenshots with **`Ctrl+V`**. |
| 📲 **Leonida Map on the in-game phone** | An app inside your character's iFruit: nearby secrets, one-tap GPS, the Portal route, all synced with the PC map. |
| 📡 **Live GPS + two-way waypoints** | With the [`leonida_tracker.luau`](mod/leonida_tracker.luau) mod you see your arrow in real time, sync destinations with the game map and get **Proximity Radar (220 m)** alerts. |
| 🪟 **Floating window (1 monitor)** | Sidebar button or **`Ctrl+Shift+M`** to keep the map on top, with adjustable transparency, while you play. |
| 🌎 **Spanish and English** | The whole interface in both languages, with the same clean, emoji-free look on PC and Android. |
| 📱 **Offline Android + Wi-Fi Host** | Native 100% offline APK, Wi-Fi Host built into the PC app, **1-click Firewall** button and automatic update notices. |

---

## 📸 Visual Tour of Every Feature

### 1. Live GPS and 3D Destinations
Set a destination on the map and it shows up instantly in the GTA VI GPS. If you mark it inside the game, it is also drawn in Leonida Map, with a beam of light so you can find it in 3D. As you zoom in, the view goes from 2D to 3D on its own, with the real buildings.

<p align="center">
  <img src="docs/img/v2_gps_en.jpg" alt="Destination set in 3D with a jewelry store card and its code" width="100%" />
</p>

---

### 2. All 5 Counties, One Click Away
Full 2D view of Leonida with the borders of **Vice-Dale, Kelly, Lummox, Leonard and Mariana**. Hover over a county in the top bar to jump straight to any city, island or neighborhood.

<p align="center">
  <img src="docs/img/v2_condados_en.jpg" alt="2D map with the Vice-Dale county menu" width="100%" />
</p>

---

### 3. Filters So You Don't Miss Anything
Each category shows its subfilters only when you turn it on, with a progress counter:
- **8 legendary animals**, fishing and hunting.
- **209 unique vehicles** split by how you get them (hideout, garage, area, mission, SCOOP container).
- **480 trading cards** and **12 step-by-step mysteries**, with numbered spots.
- **25 missables by chapter** (Prologue to Ch. 5).
- **Nearest unfound** button and an option to **hide what you already found** (`H`).
- A layers button to show or hide buildings, streets, names and borders.

<p align="center">
  <img src="docs/img/v2_filtros_en.jpg" alt="Filter panel with subfilters and progress" width="100%" />
</p>

---

### 4. Cards with Photos and Codes
Every place has its own card with what you can do there, a reference photo when there is one and, if it has one, the **safe or door code ready to copy**. You can add your own screenshot with **`Ctrl+V`** and write notes.

<p align="center">
  <img src="docs/img/v2_ficha_en.jpg" alt="Legendary panther card with its photo, at night" width="100%" />
</p>

| Unique Vehicle | Collector Vehicle | Helicopter | Legendary Wildlife | Leonida Wildlife | Special Weapon |
| :---: | :---: | :---: | :---: | :---: | :---: |
| <img src="docs/img/ref_1.jpg" width="135" /> | <img src="docs/img/ref_2.jpg" width="135" /> | <img src="docs/img/ref_3.jpg" width="135" /> | <img src="docs/img/ref_4.jpg" width="135" /> | <img src="docs/img/ref_5.jpg" width="135" /> | <img src="docs/img/ref_6.jpg" width="135" /> |

---

### 5. Settings in Spanish and English
Language, updates and phone connection in a single window. **The whole app is available in both languages.**

<table>
  <tr>
    <td align="center" width="50%">
      <img src="docs/img/v2_config_en.jpg" alt="Settings window in English" width="100%" /><br/>
      <sub><b>Settings</b> in English</sub>
    </td>
    <td align="center" width="50%">
      <img src="docs/img/v2_gps.jpg" alt="Leonida Map in Spanish" width="100%" /><br/>
      <sub><b>Leonida Map in Spanish</b></sub>
    </td>
  </tr>
</table>

---

### 6. Android App (100% Offline, Connects to Your PC over Wi-Fi)
The same map on your phone, designed for touch: large buttons, cards that slide up from the bottom and gestures. It works without a connection and links to your PC over Wi-Fi for live GPS.

<p align="center">
  <img src="docs/img/v2_movil_en.jpg" alt="Three screens of the Android app: map, card and settings" width="100%" />
</p>

---

### 7. App on the In-Game Phone
Leonida Map also opens on your character's iFruit: it shows what is closest, sends any spot to the GPS and marks what you find without leaving the game. It is available in Spanish and English.

<p align="center">
  <img src="docs/img/v3_telefono.jpg" alt="The Leonida Map app open on the in-game phone" width="60%" />
</p>

---

## 🆕 Latest version: 2.0.0

Wi-Fi Host fixed, all 480 trading cards with their pictures, SCOOP containers, Ahol graffiti and more: 1,291 new spots. **[See everything new, with photos, and download](../../releases/latest)**.

---

## 🧩 GTA VI Mod (VISE) — What It Does and How to Install It

Leonida Map comes with **two VISE mods**, installed separately:

- **Live map — [`mod/leonida_tracker.luau`](mod/leonida_tracker.luau):** your position, the GPS and the in-game time on the map.
- **Phone app — [`mod/leonida_phone.luau`](mod/leonida_phone.luau)** *(optional)*: the Leonida Map app inside the iFruit, with its data in `mod/lib/` and its images in `mod/leonida_map/`.

The live map mod is a lightweight Luau script for **VISE** that connects your GTA VI session with Leonida Map (both the Windows app and your Android phone over Wi-Fi).

### What does it sync in real time?
1. **Player position and heading (`LEONIDA_POS`)** every `100 ms`: moves your arrow live on the 2D/3D map and triggers the **Proximity Radar (220 m)** when you pass near collectibles or secrets.
2. **Two-way waypoints (`LEONIDA_WP` + `leonida_waypoint_cmd.luau`)**:
   - If you set a destination in Leonida Map (PC or Android), the mod runs a clean hot reload that marks that spot in the game GPS.
   - If you mark a spot on the game's pause map, it appears instantly in Leonida Map.
3. **Game clock (`LEONIDA_TIME`)**: syncs Leonida's internal time to switch the 3D map between its Day, Sunset and Night palettes automatically.

### Option 1: Automatic 1-Click Install (Recommended)
1. Open **`Leonida Map - Mapa Interactivo.exe`** on Windows.
2. Hover over the **Play** button (bottom left) and click the small **gear**: the **Game & mods** window opens.
3. In the **Game** tab, the app detects your GTA VI folder (`vodka-win64`, or `bin` depending on the port). If it is somewhere else, pick it there.
4. In **Live map**, click **Install**: it copies `leonida_tracker.luau`, sets `enable_luau_watch = true` in `vise.ini` and leaves everything ready.
5. In **Phone app**, click **Install on the phone** if you want the app on the iFruit. In the game, open the phone and look for the **Leonida Map** icon.
6. Each one can be uninstalled separately from its own tab.

### Option 2: Manual Install
1. Download **[`mod/leonida_tracker.luau`](mod/leonida_tracker.luau)** from this repository.
2. Copy it into the VISE `scripts` folder of your GTA VI installation:
   ```text
   <GTA VI folder>\vodka-win64\scripts\leonida_tracker.luau
   ```
3. Open `<GTA VI folder>\vodka-win64\vise.ini` with Notepad and make sure automatic reloading of Luau scripts is on (needed to send destinations from the map to the game):
   ```ini
   enable_luau_watch = true
   ```
4. Start GTA VI. Once your save loads, the **`LIVE`** badge in the Leonida Map top bar turns green on its own.

> 📖 For advanced details, checking `vise.log` and troubleshooting, see **[`mod/INSTALACION.md`](mod/INSTALACION.md)** (in Spanish).

---

## 💻 Installing on Windows (Native Rust App)

1. Download **`LeonidaMap-Setup.exe`** from the **[Leonida Map website](https://shikomt.github.io/leonida-map-gtavi/?lang=en)** or from **[Releases](../../releases/latest)**.
2. Open it, choose **EN** if it starts in Spanish and click **Install**: it installs for your user without asking for administrator rights, creates shortcuts on the **Desktop** and in the **Start menu**, and already includes the full 3D map and all 905 reference photos.
3. **Handy shortcuts:**
   - **`Ctrl + Shift + M`** (or the sidebar button): **Floating window** mode over the game, with transparency for playing on a single monitor.
   - **`Ctrl + V`** with a card open: pastes a screenshot as the reference photo for that spot.
   - **`F`** sets a destination, **`M`** adds a marker, **`Space`** switches between 2D and 3D, **`C`** centers the map.
   - **Settings → Updates**: finds and downloads new data (spots, photos, codes) or a new version of the app.

---

## 📱 Installing on Android and Connecting to Your PC over Wi-Fi

1. Download **`LeonidaMap-Android.apk`** on your phone from **[Releases](../../releases/latest)** and install it (allow *"Install unknown apps"* if Android asks).
2. The app works **100% offline** with the full 3D map, all 6,217 spots, 905 reference photos and more than 50 codes.
3. **To see your GTA VI GPS live on your phone (same Wi-Fi network):**
   - In the **Windows** app: **Settings → Phone** → **Open Firewall port** (first time only) → **Start Wi-Fi Host**.
   - On your **phone**: **PC** button → **Find my PC on Wi-Fi automatically**. That's it: you will see your position in real time and can set destinations in the game from your phone.

---

## 📊 Platform Comparison

| Feature | 💻 Windows (Rust + Tauri) | 📱 Android (Native APK) |
| :--- | :---: | :---: |
| 2D ↔ 3D map + 5 counties | ✅ | ✅ |
| 6,217 POIs + 50+ codes + 905 renders | ✅ | ✅ (100% offline) |
| Day / Night cycle + game clock | ✅ | ✅ (over Wi-Fi) |
| Live GPS + 220 m radar + waypoints | ✅ (direct) | ✅ (via Wi-Fi Host) |
| 1-click VISE mod installer | ✅ | — |
| Transparent floating window (`Ctrl+Shift+M`) | ✅ | — |
| Built-in Wi-Fi Host + Firewall button | ✅ | — |
| Spanish and English | ✅ | ✅ |
| Touch cards + gestures | — | ✅ |
| Automatic update notices | ✅ | ✅ |

---

## 📂 Repository Structure

```text
leonida-map-gtavi/
├── README.md / README.en.md               # This guide, in Spanish and English
├── mod/                                   # VISE mods for GTA VI
│   ├── leonida_tracker.luau               # Live map (GPS + waypoints + in-game clock)
│   ├── leonida_phone.luau                 # Leonida Map app for the in-game phone
│   ├── lib/leonida_phone_data_*.luau      # Spots used by the phone app
│   ├── leonida_map/                       # Phone app icon and images
│   └── INSTALACION.md                     # Step-by-step guide, in Spanish (1-click and manual)
├── docs/                                  # Leonida Map website (GitHub Pages)
│   ├── index.html                         # Bilingual ES/EN page
│   ├── intro-v2.html                      # Animated logo shown on the first visit
│   └── img/                               # Logo + real screenshots (PC/Android, ES/EN) + reference photos
├── data/                                  # Map database (no heavy binaries)
│   ├── pois.json                          # 6,217 categorized POIs + more than 50 codes
│   ├── manifest.json                      # Grid, height and 3D layer settings
│   ├── labels_es.json                     # Spanish labels for neighborhoods and areas
│   ├── streets.json                       # Named streets
│   ├── county_borders.json                # Polygons of the 5 counties
│   ├── icons/                             # Map icons + leonida_logo.png
│   └── refs/                              # 905 reference photos
└── src/                                   # Source code organized by platform
    ├── desktop/
    │   ├── main.rs                        # Native Rust backend (Tauri, Wi-Fi Host, VISE, Firewall)
    │   ├── tauri.conf.json                # Window and icon settings
    │   ├── generar_ui_tauri.js            # Desktop UI generator
    │   └── barra_ventana.cjs              # Built-in title bar (minimize, maximize, close)
    ├── installer/                         # Custom installer (Rust + Tauri)
    │   ├── main.rs / empaquetar.rs        # Install, uninstall and package building
    │   └── plantilla.html / app-ui.js     # Installer screens
    ├── ui/                                # Shared PC/Android interface (styles, Settings, help, layers, translations)
    ├── android/
    │   ├── MainActivity.java              # Native Android wrapper (HTTP/Wi-Fi bridge, OTA APK)
    │   ├── AndroidManifest.xml            # Android permissions and settings
    │   └── generar_ui_android.js          # Touch UI generator
    └── server/
        ├── local_server.js                # Standalone LAN server in Node.js (port 8787)
        └── cloudflare_worker.js           # Free private proxy for OTA updates
```

---

## ☕ Support the Project

Leonida Map is and will always be **free**, with no paid features. If you find it useful and want to support its development, you can buy me a coffee on Ko-fi. Thank you! 💜

<a href="https://ko-fi.com/O4E22CKP3T" target="_blank"><img src="https://ko-fi.com/img/githubbutton_sm.svg" alt="Support me on Ko-fi" /></a>

---

## 📸 Gallery

<table>
  <tr>
    <td align="center" width="50%"><img src="docs/img/2.0.0/cartas_en.jpg" alt="Trading cards" width="100%" /><br/><sub>Trading cards</sub></td>
    <td align="center" width="50%"><img src="docs/img/2.0.0/claves_en.jpg" alt="Safes with codes" width="100%" /><br/><sub>Safes with codes</sub></td>
  </tr>
  <tr>
    <td align="center" width="50%"><img src="docs/img/2.0.0/coleccionables_en.jpg" alt="Graffiti, watches and magazines" width="100%" /><br/><sub>Graffiti, watches and magazines</sub></td>
    <td align="center" width="50%"><img src="docs/img/2.0.0/scoop_en.jpg" alt="SCOOP containers and crates" width="100%" /><br/><sub>SCOOP containers and crates</sub></td>
  </tr>
  <tr>
    <td align="center" width="50%"><img src="docs/img/2.0.0/telefono.jpg" alt="In-game phone app" width="100%" /><br/><sub>In-game phone app</sub></td>
    <td align="center" width="50%"><img src="docs/img/2.0.0/mods.jpg" alt="One-click mod install" width="100%" /><br/><sub>One-click mod install</sub></td>
  </tr>
</table>

<p align="center">
  <img src="docs/img/v2_movil_en.jpg" alt="Android app" width="100%" /><br/><sub>Android app</sub>
</p>

---

<div align="center">
<sub>Made by <b>ShikoMT</b> · Community interactive map project for GTA VI (Leonida). The compiled binaries (<code>.exe</code> and <code>.apk</code>) are published on <a href="../../releases/latest">GitHub Releases</a>.</sub>
</div>
