<div align="center">

<img src="docs/img/logo_animado.gif" alt="Leonida Map Logo" width="100%" />

<a href="README.md"><img src="https://img.shields.io/badge/Espa%C3%B1ol-30363D?style=flat-square" alt="Español" height="26" /></a> <a href="README.en.md"><img src="https://img.shields.io/badge/English-FF4D94?style=flat-square" alt="English" height="26" /></a>

# Leonida Map — Interactive 3D Map for GTA VI

**Interactive 2D and 3D map of Leonida with live GPS tracking, two-way waypoints, a Day/Night clock synced with the game, 9,046 locations, almost 5,000 places with a photo and more than 50 codes for safes and doors.**

[![Windows](https://img.shields.io/badge/Windows-Native%20Rust-00E5FF?style=for-the-badge&logo=rust&logoColor=white)](#windows)
[![Android](https://img.shields.io/badge/Android-100%25%20Offline%20APK-34D399?style=for-the-badge&logo=android&logoColor=white)](#android)
[![POIs](https://img.shields.io/badge/Locations-9,046%20POIs-F05A94?style=for-the-badge)](#whats-on-the-map)
[![VISE](https://img.shields.io/badge/GTA%20VI%20Mod-VISE%20Luau%20Included-A78BFA?style=for-the-badge)](#connecting-it-to-the-game)
[![Ko-fi](https://img.shields.io/badge/Ko--fi-Support%20the%20project-FF5E5B?style=for-the-badge&logo=ko-fi&logoColor=white)](https://ko-fi.com/O4E22CKP3T)

[🚀 Download the latest version (Releases)](../../releases/latest) · [🧩 GTA VI mod (`leonida_tracker.luau`)](mod/leonida_tracker.luau) · [📖 Mod guide (in Spanish)](mod/INSTALACION.md)

</div>

---

<p align="center">
  <img src="docs/img/3.1.0/en/mapa3d.jpg" alt="Vice Beach in 3D at night, with a waypoint set" width="100%" />
</p>

## Rebuilt from scratch

Version 3 is a different app. The previous ones were a web page wrapped in a program; this one is **native Rust**, on Windows and on Android, and draws the map straight on the graphics card.

- **No browser inside.** Not on PC, not on the phone.
- **Smoother movement**, also with the game running.
- **FPS limit** (30, 60, 120, your monitor's rate or unlimited), to leave more GPU for the game.
- **Your progress carries over.** Found items, notes, markers and photos from the previous version are brought in the first time you open it.

## Download

| | File | What it is for |
| :--- | :--- | :--- |
| **Windows** | [`LeonidaMap-Setup.exe`](../../releases/latest/download/LeonidaMap-Setup.exe) | Installer. The recommended one |
| **Windows** | [`LeonidaMap-Windows-Portable.zip`](../../releases/latest/download/LeonidaMap-Windows-Portable.zip) | Unzip and use, nothing to install |
| **Android** | [`LeonidaMap-Android.apk`](../../releases/latest/download/LeonidaMap-Android.apk) | 64-bit phones and tablets, Android 8 or newer |

All three carry the map, the places and the photos inside: they work **offline**. The release also has `LeonidaMap-Desktop.exe`, which is used by the update button of the app. If this is your first download, use the installer.

## What's on the map

**9,046 places**, with a photo where there is one. The main ones:

| | |
| :--- | :--- |
| **Collectibles** | All 480 trading cards, 112 Ahol artworks, 108 WAiNK, 99 doubloons, 125 flamingos, 35 luxury watches, 72 magazines, 15 Wyman parts and more |
| **Vehicles** | 209 unique ones, split by how you get them |
| **Weapons** | 74 unique variants |
| **Loot** | Over 1,200 safes and strongboxes, 383 SCOOP containers and crates, 375 ATMs |
| **Codes** | More than 50 codes for safes, doors and garages, copied with one click |
| **Activities** | 154 stunt jumps, 25 base jumps, 40 knife flights, 202 bridges to fly under, 100 basketball hoops, fishing, hunting and 8 legendary animals |
| **Secrets** | The Vice City Portal, 12 step-by-step mysteries and 25 things you can miss, by chapter |
| **Businesses** | Shops, garages, gun stores, bars, banks, gas stations and more |
| **Transport** | Bus stops, trains, helipads, airports and where each vehicle spawns |

<p align="center">
  <img src="docs/img/3.1.0/en/filtros.jpg" alt="2D map by day with the vehicle list open" width="100%" />
</p>

Turn on only what you are after. The list keeps count of how many you found, and `H` hides the ones you already have.

## Tour

### Every place, with its photo and its code

The card tells you what is there, how to get it and what it looks like in the game. You can mark it as found, send it to the GPS, write a note and paste your own screenshot with `Ctrl` + `V`.

<table>
  <tr>
    <td align="center" width="50%"><img src="docs/img/3.1.0/en/ficha.jpg" alt="A unique helicopter" width="100%" /><br/><sub>A unique helicopter</sub></td>
    <td align="center" width="50%"><img src="docs/img/3.1.0/en/clave.jpg" alt="A safe with its code" width="100%" /><br/><sub>A safe with its code</sub></td>
  </tr>
</table>

### Mysteries, step by step

**Brief** holds the secret missions and what you can miss in each chapter. Every mystery goes by steps: what to do, where, and which one is next.

<p align="center">
  <img src="docs/img/3.1.0/en/misterio.jpg" alt="The Vice City Portal, step 4 of 14" width="100%" />
</p>

### How much is left

**Progress** gathers everything you marked, by topic. **Counties** does the same by area, and takes you to any neighborhood with one click.

<table>
  <tr>
    <td align="center" width="50%"><img src="docs/img/3.1.0/en/progreso.jpg" alt="Progress" width="100%" /><br/><sub>Progress</sub></td>
    <td align="center" width="50%"><img src="docs/img/3.1.0/en/condados.jpg" alt="The 5 counties" width="100%" /><br/><sub>The 5 counties</sub></td>
  </tr>
</table>

With the map zoomed out, the county under your mouse lights up with its border.

<p align="center">
  <img src="docs/img/3.1.0/en/condado.jpg" alt="Kelly County lit up on the map" width="100%" />
</p>

### All 55 trophies

**Progress → Trophies** lists them all, with what to do for each. Hidden ones stay covered until you tap them. With the mod installed they get marked on their own, and earning one shows a pop-up in PS5, Xbox or Steam style.

<p align="center">
  <img src="docs/img/3.1.0/en/trofeos.jpg" alt="The trophies section" width="100%" />
</p>

### Trading cards in 3D

Open a trading card full size and turn it with the mouse to see both sides.

<p align="center">
  <img src="docs/img/3.1.0/en/carta.jpg" alt="Otis Adams card turned in 3D" width="100%" />
</p>

### Two styles

**Classic**, the usual one, or **GTA**, close to the game's pause menu. One button switches them, and the whole app comes in English and Spanish.

<table>
  <tr>
    <td align="center" width="50%"><img src="docs/img/3.1.0/en/gta.jpg" alt="GTA style: map" width="100%" /><br/><sub>GTA style: map</sub></td>
    <td align="center" width="50%"><img src="docs/img/3.1.0/en/resumen.jpg" alt="GTA style: brief" width="100%" /><br/><sub>GTA style: brief</sub></td>
  </tr>
</table>

### A minimap over the game

`Ctrl` + `Shift` + `M` shrinks the window and keeps it on top of the game. It turns with you, shows the street and draws the way to your waypoint. Handy when you play on a single monitor.

<p align="center">
  <img src="docs/img/3.1.0/en/mini.jpg" alt="Minimap with the way to the waypoint and the street name" width="60%" />
</p>

## Connecting it to the game

The map works on its own. With the **VISE** mods it also connects to your game:

- **Live map** ([`leonida_tracker.luau`](mod/leonida_tracker.luau)): see where you are, share waypoints both ways with the game's GPS, keep the same time of day and get a notice when you pass near something you have not found.
- **Collectibles on the minimap** ([`leonida_coleccionables.luau`](mod/leonida_coleccionables.luau)): the ones near you show up on the game's minimap. Pick one up and it goes away and gets marked on the map, with a separate list for each saved game. It shows the ones switched on in the app's filters.
- **Trophy alerts** ([`leonida_trofeos.luau`](mod/leonida_trofeos.luau)): the pop-up when you earn one, and it gets marked in Progress.
- **Phone app** ([`leonida_phone.luau`](mod/leonida_phone.luau), optional): Leonida Map inside your character's iFruit, with what is near you and GPS in one tap.

The mods work through the VISE log and do not modify the game's files or your save.

**To install them:**

1. Install [**VISE**](https://github.com/letilav0/VISE/releases/latest) with the game closed. It goes in the same folder as the program that runs the game: the one with `vodka.exe` on VODKA, the one with `larp.exe` on Larp. Using something else? See the [VISE list](https://github.com/letilav0/VISE#install-30-seconds).
2. In Leonida Map, hover the **Play** button (bottom left) and click the gear.
3. In **Game**, check that the folder is that same one. If not, pick it with **Change**.
4. In **Live map**, click **Install in GTA VI**: it installs the live map, the collectibles and the trophies. The last two can be turned off right there. If you want the iFruit app, install it from **Phone app**.

<p align="center">
  <img src="docs/img/3.1.0/en/mods.jpg" alt="Game & mods window" width="100%" />
</p>

Rather copy the files by hand, or something is not working? See the [mod guide](mod/INSTALACION.md) (in Spanish).

> The mod cannot detect everything. Unique weapons and stunt jumps are marked by hand, and things you collected before using the mod may need you to mark them.

## Android

The same map, the same places and both styles, driven with your fingers. It works in portrait and landscape.

<table>
  <tr>
    <td align="center" width="25%"><img src="docs/img/3.1.0/en/cel_filtros.jpg" alt="Filters" width="100%" /><br/><sub>Filters</sub></td>
    <td align="center" width="25%"><img src="docs/img/3.1.0/en/cel_ficha.jpg" alt="Card" width="100%" /><br/><sub>Card</sub></td>
    <td align="center" width="25%"><img src="docs/img/3.1.0/en/cel_resumen.jpg" alt="Brief" width="100%" /><br/><sub>Brief</sub></td>
    <td align="center" width="25%"><img src="docs/img/3.1.0/en/cel_progreso.jpg" alt="Progress" width="100%" /><br/><sub>Progress</sub></td>
  </tr>
</table>

<table>
  <tr>
    <td align="center" width="50%"><img src="docs/img/3.1.0/en/cel_horizontal.jpg" alt="Phone in landscape" width="100%" /><br/><sub>Phone in landscape</sub></td>
    <td align="center" width="50%"><img src="docs/img/3.1.0/en/tablet.jpg" alt="Tablet" width="100%" /><br/><sub>Tablet</sub></td>
  </tr>
</table>

**To install it:** download `LeonidaMap-Android.apk` on your phone and open it. If Android asks, allow installing unknown apps. If you had a previous version, **install over it, without uninstalling**: that keeps your progress.

**To see it live with the game**, with the PC and the phone on the same Wi-Fi:

1. On the PC: **Settings → Phone**. The first time, click **Open Firewall port**. Then **Start Wi-Fi Host**.
2. On the phone: **Settings → Your PC → Find PC automatically**.

From then on the phone follows your character, sends waypoints to the game and can sync progress with the PC.

## Windows

1. Download `LeonidaMap-Setup.exe` and open it.
2. Pick the folder and click **Install**. It does not ask for administrator rights.
3. If you had 2.0.0, it updates it and your progress stays.

<details>
<summary><b>I have 2.0.0 and the update button does nothing</b></summary>
<br/>

It happens when the app is in a folder with accents or an ñ in its name. The old version is not damaged and your progress is still there: download `LeonidaMap-Setup.exe` yourself and install it.

</details>

### Shortcuts

| Key | What it does | Key | What it does |
| :--- | :--- | :--- | :--- |
| `W` `A` `S` `D` | Move the map | `F` | Set waypoint |
| Wheel | Zoom in or out | `Shift` + `F` | Remove waypoint |
| Right click | Turn and tilt | `M` | Add marker |
| `Space` | Switch between 2D and 3D | `L` | Open or close the list |
| `C` | Center on you | `H` | Hide or show found |
| `G` | Follow the player | `Ctrl` + `Shift` + `M` | Minimap |
| `N` | Face north | `?` | See every shortcut |

## PC and phone, side by side

| | Windows | Android |
| :--- | :---: | :---: |
| 2D and 3D map, places, photos and codes | Yes | Yes |
| Progress, notes, markers and your own photos | Yes | Yes |
| Classic and GTA styles | Yes | Yes |
| English and Spanish | Yes | Yes |
| Your live position and waypoints | Direct | Over Wi-Fi, with the PC |
| Notice of secrets nearby | Yes | No |
| Minimap over the game | Yes | No |
| Installing the mods | Yes | No |

## Source code

The code of both apps and the installer is in [`src/`](src/README.md), with the steps to build it.

## Support the project

Leonida Map is free and has no paid features. If it helps you, you can buy me a coffee. Found a bug, or a place is missing? Tell me in [Issues](../../issues).

<a href="https://ko-fi.com/O4E22CKP3T" target="_blank"><img src="https://ko-fi.com/img/githubbutton_sm.svg" alt="Support me on Ko-fi" /></a>

---

<div align="center">
<sub>Made by <b>ShikoMT</b>. Fan project, not related to Rockstar Games or Take-Two. GTA VI and its images belong to their owners.<br/>Montserrat typeface, SIL OFL license. The collectibles mod includes parts adapted from <a href="https://github.com/dimouch-design/Leonida-Map-Tracker">Leonida-Map-Tracker</a>, MIT license.</sub>
</div>
