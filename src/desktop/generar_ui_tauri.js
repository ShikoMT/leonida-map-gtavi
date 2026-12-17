// generar_ui_tauri.js — Toma visor_gtavi.html 1:1 y genera Mapa Leonida App/ui/index.html
// con Three.js offline, protocolo mapdata://, IPC nativo de Rust, persistencia en %APPDATA%
// y el botón + modal nativo para instalar/actualizar/desinstalar el mod de VISE.
const fs = require('fs');
const path = require('path');

const SRC = path.resolve(__dirname, '..', 'Extraer mapa 3D', 'visor_gtavi.html');
const DST = path.join(__dirname, 'ui', 'index.html');

let html = fs.readFileSync(SRC, 'utf8');
html = html.replace('href="salida/mapa_3d_oficial/icons/leonida_logo.png"', 'href="http://mapdata.localhost/icons/leonida_logo.png"');

function mustReplace(target, replacement, label) {
  if (!html.includes(target)) {
    throw new Error('Target not found for: ' + label);
  }
  html = html.replace(target, replacement);
}

// 1. Add CSS for #mod-pill and #mod-modal right after #live-pill styles
mustReplace(
`  #live-pill.is-last .live-dot { background: #facc15; }`,
`  #live-pill.is-last .live-dot { background: #facc15; }
  /* Native Rust Mod Installer Pill & Modal */
  #mod-pill {
    display: inline-flex; align-items: center; gap: 6px;
    padding: 5px 10px; border-radius: 99px; cursor: pointer;
    background: rgba(16, 14, 34, 0.85); border: 1px solid rgba(240, 90, 148, 0.55);
    color: #ffd1e6; font-size: 11px; font-weight: 800; letter-spacing: 0.08em;
    text-transform: uppercase; transition: background 0.15s, border-color 0.15s, color 0.15s;
  }
  #mod-pill:hover { background: rgba(32, 26, 58, 0.96); color: #fff; }
  #mod-pill.is-ok { border-color: rgba(73, 209, 160, 0.55); color: #b8fae0; }
  #mod-pill .mod-dot { width: 7px; height: 7px; border-radius: 50%; background: var(--accent-pink); flex-shrink: 0; }
  #mod-pill.is-ok .mod-dot { background: #34d399; box-shadow: 0 0 6px #34d399; }
  #play-pill {
    display: inline-flex; align-items: center; justify-content: center;
    width: 27px; height: 27px; padding: 0; border-radius: 50%; cursor: pointer; margin-left: -2px;
    background: rgba(16, 14, 34, 0.85); border: 1px solid rgba(73, 209, 160, 0.55); color: #b8fae0;
    transition: background 0.15s, border-color 0.15s, color 0.15s, opacity 0.15s;
  }
  #play-pill svg { width: 12px; height: 12px; margin-left: 2px; }
  #play-pill:hover { background: rgba(73, 209, 160, 0.2); color: #fff; border-color: #34d399; }
  #play-pill.no-exe { border-color: rgba(255,255,255,0.22); color: rgba(255,255,255,0.6); }
  #play-pill.is-running { display: none; }

  #mod-modal-bg {
    position: fixed; inset: 0; z-index: 90; display: none;
    align-items: center; justify-content: center;
    background: rgba(6, 5, 16, 0.68); backdrop-filter: blur(6px);
  }
  #mod-modal-bg.open { display: flex; }
  #mod-modal {
    width: 470px; max-width: calc(100vw - 32px);
    background: rgba(14, 12, 30, 0.97); border: 1px solid rgba(255,255,255,0.18);
    border-radius: 8px; box-shadow: 0 22px 56px rgba(0,0,0,0.75); overflow: hidden;
  }
  .mm-head {
    padding: 13px 16px; background: linear-gradient(90deg, rgba(240,90,148,0.16), rgba(73,209,160,0.08));
    border-bottom: 1px solid rgba(255,255,255,0.12);
    display: flex; align-items: center; justify-content: space-between;
  }
  .mm-title { font-size: 13px; font-weight: 900; letter-spacing: 0.1em; text-transform: uppercase; color: #fff; }
  .mm-close { background: none; border: none; color: rgba(255,255,255,0.65); font-size: 20px; cursor: pointer; line-height: 1; }
  .mm-close:hover { color: #fff; }
  .mm-body { padding: 15px 16px 16px; display: flex; flex-direction: column; gap: 12px; }
  .mm-desc { font-size: 12.5px; line-height: 1.48; color: rgba(232, 236, 255, 0.86); }
  .mm-path-box {
    display: flex; align-items: center; gap: 8px; padding: 8px 10px;
    background: rgba(255,255,255,0.05); border: 1px solid rgba(255,255,255,0.12); border-radius: 5px;
  }
  .mm-path {
    flex: 1; min-width: 0; font-size: 11.5px; font-family: Consolas, monospace;
    color: #e2e8f0; white-space: nowrap; overflow: hidden; text-overflow: ellipsis;
  }
  .mm-btn-sm {
    padding: 5px 10px; border-radius: 4px; border: 1px solid rgba(255,255,255,0.18);
    background: rgba(255,255,255,0.09); color: #fff; font-size: 11px; font-weight: 700; cursor: pointer; flex-shrink: 0;
  }
  .mm-btn-sm:hover { background: rgba(255,255,255,0.18); }
  .mm-checks {
    display: flex; flex-direction: column; gap: 6px; padding: 10px 12px;
    background: rgba(255,255,255,0.035); border-radius: 5px; border: 1px solid rgba(255,255,255,0.08);
  }
  .mm-row { display: flex; align-items: center; justify-content: space-between; font-size: 12px; }
  .mm-row-lbl { color: rgba(215, 222, 245, 0.8); font-weight: 600; }
  .mm-row-r { display: flex; align-items: center; gap: 8px; }
  .mm-row-r .mm-btn-sm { padding: 3px 9px; font-size: 10.5px; }
  .mm-badge.info { background: rgba(148, 163, 184, 0.14); color: #cbd5e1; border: 1px solid rgba(148, 163, 184, 0.35); }
  .mm-note { font-size: 11.5px; line-height: 1.45; color: rgba(215, 222, 245, 0.7); }
  .mm-game { display: flex; align-items: center; gap: 8px; padding: 8px 10px;
    background: rgba(73, 209, 160, 0.07); border: 1px solid rgba(73, 209, 160, 0.3); border-radius: 5px; }
  .mm-game .mm-path { color: #c7f9e5; }
  #mm-play { flex-shrink: 0; display: inline-flex; align-items: center; gap: 6px; padding: 7px 14px; }
  #mm-play svg { width: 12px; height: 12px; }
  #live-pill.can-play { cursor: pointer; }
  .mm-badge { font-size: 11px; font-weight: 800; padding: 2px 7px; border-radius: 99px; }
  .mm-badge.ok { background: rgba(52, 211, 153, 0.18); color: #6ee7b7; border: 1px solid rgba(52, 211, 153, 0.45); }
  .mm-badge.warn { background: rgba(250, 204, 21, 0.18); color: #fde68a; border: 1px solid rgba(250, 204, 21, 0.45); }
  .mm-badge.bad { background: rgba(248, 113, 113, 0.18); color: #fecaca; border: 1px solid rgba(248, 113, 113, 0.45); }
  .mm-msg {
    font-size: 12px; line-height: 1.42; padding: 8px 10px; border-radius: 4px;
    background: rgba(73, 209, 160, 0.12); border-left: 3px solid var(--accent-teal); color: #d5f9eb; display: none;
  }
  .mm-msg.err { background: rgba(248, 113, 113, 0.14); border-left-color: #f87171; color: #fee2e2; }
  .mm-actions { display: flex; gap: 8px; margin-top: 2px; }
  .mm-btn {
    flex: 1; padding: 9px 12px; border-radius: 5px; font-size: 12px; font-weight: 800;
    letter-spacing: 0.04em; cursor: pointer; border: 1px solid rgba(255,255,255,0.16);
    background: rgba(255,255,255,0.08); color: #fff; transition: background 0.15s;
  }
  .mm-btn:hover { background: rgba(255,255,255,0.16); }
  .mm-btn.install {
    background: linear-gradient(90deg, rgba(240,90,148,0.42), rgba(73,209,160,0.34));
    border-color: var(--accent-pink);
  }
  .mm-btn.install:hover { background: linear-gradient(90deg, rgba(240,90,148,0.62), rgba(73,209,160,0.48)); }
  .mm-btn.danger { background: rgba(239, 68, 68, 0.18); border-color: rgba(248, 113, 113, 0.5); color: #fecaca; flex: 0 0 auto; }
  .mm-btn.danger:hover { background: rgba(239, 68, 68, 0.34); }
  /* Native Overlay & Transparency Floating Popover */
  .ov-wrap { position: relative; display: inline-flex; align-items: center; }
  #ov-pill {
    display: inline-flex; align-items: center; justify-content: center; gap: 4px;
    padding: 5px 9px; border-radius: 99px; cursor: pointer;
    background: rgba(16, 14, 34, 0.85); border: 1px solid rgba(255,255,255,0.18);
    color: rgba(220,226,250,0.85); font-size: 11px; font-weight: 800;
    transition: background 0.15s, border-color 0.15s, color 0.15s;
  }
  #ov-pill:hover { background: rgba(32, 26, 58, 0.96); color: #fff; }
  #ov-pill.is-on { border-color: rgba(73, 209, 160, 0.72); color: #7bf0c8; background: rgba(20, 48, 44, 0.88); }
  #ov-pop {
    position: absolute; top: calc(100% + 8px); left: 0; width: 256px; z-index: 80;
    display: none; flex-direction: column; gap: 10px; padding: 12px 13px;
    background: rgba(13, 11, 28, 0.97); backdrop-filter: blur(14px);
    border: 1px solid rgba(255,255,255,0.18); border-radius: 7px;
    box-shadow: 0 16px 42px rgba(0,0,0,0.72);
  }
  #ov-pop.open { display: flex; }
  .ov-head { font-size: 10.5px; font-weight: 900; letter-spacing: 0.1em; text-transform: uppercase; color: #fff; display: flex; justify-content: space-between; align-items: center; }
  .ov-row { display: flex; align-items: center; justify-content: space-between; gap: 8px; font-size: 12px; color: rgba(230,236,255,0.88); font-weight: 600; cursor: pointer; }
  .ov-row input[type="checkbox"] { accent-color: var(--accent-teal); width: 15px; height: 15px; cursor: pointer; }
  .ov-slider-box { display: flex; flex-direction: column; gap: 4px; }
  .ov-slider-lbl { display: flex; justify-content: space-between; font-size: 11px; font-weight: 700; color: rgba(215, 224, 248, 0.82); }
  .ov-slider { width: 100%; accent-color: var(--accent-pink); cursor: pointer; }
  .ov-foot { font-size: 10.5px; color: rgba(185, 196, 232, 0.68); padding-top: 6px; border-top: 1px solid rgba(255,255,255,0.1); }
  .ov-foot kbd { background: rgba(255,255,255,0.12); padding: 1px 5px; border-radius: 3px; color: #fff; font-weight: 700; font-size: 10px; }
  /* Local LAN Updater, Wi-Fi Host & Update Notification Banner */
  #host-pill {
    display: inline-flex; align-items: center; justify-content: center; gap: 5px;
    padding: 5px 10px; border-radius: 99px; cursor: pointer;
    background: rgba(16, 14, 34, 0.85); border: 1px solid rgba(125, 211, 252, 0.42);
    color: #bae6fd; font-size: 11px; font-weight: 800; letter-spacing: 0.04em;
    transition: background 0.15s, border-color 0.15s, color 0.15s;
  }
  #host-pill:hover { background: rgba(32, 26, 58, 0.96); color: #fff; }
  #host-pill.is-on {
    border-color: rgba(52, 211, 153, 0.78); color: #86efac;
    background: rgba(16, 54, 44, 0.90);
    box-shadow: 0 0 12px rgba(52, 211, 153, 0.25);
  }
  #host-modal-bg {
    position: fixed; inset: 0; z-index: 93; display: none;
    align-items: center; justify-content: center;
    background: rgba(6, 5, 16, 0.68); backdrop-filter: blur(6px);
  }
  #host-modal-bg.open { display: flex; }
  #host-modal {
    width: 470px; max-width: calc(100vw - 32px);
    background: rgba(14, 12, 30, 0.98); border: 1px solid rgba(255,255,255,0.18);
    border-radius: 9px; box-shadow: 0 22px 56px rgba(0,0,0,0.78); overflow: hidden;
  }
  .hm-url-box {
    display: flex; align-items: center; justify-content: space-between; gap: 8px;
    padding: 9px 11px; border-radius: 6px;
    background: rgba(52, 211, 153, 0.12); border: 1px solid rgba(52, 211, 153, 0.42);
  }
  .hm-url-txt { font-family: Consolas, monospace; font-size: 13.5px; font-weight: 800; color: #a7f3d0; word-break: break-all; }
  .hm-tip {
    font-size: 11.5px; line-height: 1.45; color: rgba(215, 224, 248, 0.8);
    background: rgba(255,255,255,0.04); border-left: 3px solid var(--accent-teal);
    padding: 8px 10px; border-radius: 5px;
  }
  #upd-pill {
    position: relative;
    display: inline-flex; align-items: center; justify-content: center; gap: 4px;
    padding: 5px 9px; border-radius: 99px; cursor: pointer;
    background: rgba(16, 14, 34, 0.85); border: 1px solid rgba(73, 209, 160, 0.45);
    color: #9ff7d6; font-size: 11px; font-weight: 800;
    transition: background 0.15s, border-color 0.15s, color 0.15s;
  }
  #upd-pill:hover { background: rgba(32, 26, 58, 0.96); color: #fff; }
  #upd-pill.has-upd {
    border-color: var(--accent-pink); color: #ffc7e0;
    animation: updPulse 1.8s infinite;
  }
  #upd-pill.has-upd::after {
    content: ''; position: absolute; top: -2px; right: -2px;
    width: 9px; height: 9px; border-radius: 50%;
    background: #ff4b91; border: 1.5px solid #120f24;
  }
  @keyframes updPulse { 0%,100% { box-shadow: 0 0 0 0 rgba(240,90,148,0.5); } 50% { box-shadow: 0 0 0 6px rgba(240,90,148,0); } }
  #upd-toast {
    position: fixed; top: 64px; right: 16px; z-index: 88; display: none;
    align-items: center; gap: 10px; max-width: 390px; padding: 10px 13px;
    background: rgba(16, 13, 34, 0.97); border: 1px solid rgba(240, 90, 148, 0.72);
    border-radius: 9px; box-shadow: 0 14px 36px rgba(0,0,0,0.68);
  }
  #upd-toast.show { display: flex; }
  .ut-txt { font-size: 12px; line-height: 1.35; color: #eef2ff; flex: 1; }
  .ut-txt b { color: #ff8dc0; display: block; font-size: 12.5px; margin-bottom: 1px; }
  .ut-btn {
    padding: 6px 10px; border-radius: 6px; border: 1px solid var(--accent-pink);
    background: linear-gradient(90deg, rgba(240,90,148,0.65), rgba(73,209,160,0.45));
    color: #fff; font-size: 11.5px; font-weight: 800; cursor: pointer; flex-shrink: 0;
  }
  .ut-close { background: none; border: none; color: rgba(255,255,255,0.6); font-size: 18px; cursor: pointer; padding: 0 2px; }
  #upd-modal-bg {
    position: fixed; inset: 0; z-index: 92; display: none;
    align-items: center; justify-content: center;
    background: rgba(6, 5, 16, 0.68); backdrop-filter: blur(6px);
  }
  #upd-modal-bg.open { display: flex; }
  #upd-modal {
    width: 460px; max-width: calc(100vw - 32px);
    background: rgba(14, 12, 30, 0.97); border: 1px solid rgba(255,255,255,0.18);
    border-radius: 8px; box-shadow: 0 22px 56px rgba(0,0,0,0.75); overflow: hidden;
  }
  .um-input {
    flex: 1; min-width: 0; padding: 7px 10px; border-radius: 5px;
    background: rgba(255,255,255,0.06); border: 1px solid rgba(255,255,255,0.18);
    color: #fff; font-size: 12px; font-family: Consolas, monospace; outline: none;
  }
  .um-input:focus { border-color: var(--accent-teal); }

  /* 1-Click Floating Mini-Window Mode (body.is-floating) */
  #float-hud {
    position: fixed; top: 0; left: 0; right: 0; height: 34px;
    z-index: 95; display: none; align-items: center; justify-content: space-between; gap: 6px;
    padding: 0 10px;
    background: rgba(12, 10, 26, 0.94);
    border-bottom: 1px solid rgba(240, 90, 148, 0.5);
    box-shadow: 0 4px 18px rgba(0, 0, 0, 0.55);
    cursor: grab; user-select: none;
  }
  #float-hud:active { cursor: grabbing; }
  .fh-grip {
    display: inline-flex; align-items: center; gap: 5px;
    font-size: 11px; font-weight: 800; letter-spacing: 0.06em;
    color: rgba(255, 255, 255, 0.72); pointer-events: none; white-space: nowrap;
  }
  .fh-actions { display: inline-flex; align-items: center; gap: 5px; }
  body.is-floating #float-hud { display: flex; }
  body.is-floating #topbar,
  body.is-floating #county-bar,
  body.is-floating #county-dropdown,
  body.is-floating #subfilter-bar,
  body.is-floating #legend,
  body.is-floating #coords-pill,
  body.is-floating #guide-fab,
  body.is-floating #upd-toast { display: none !important; }
  body.is-floating #fd-tab { top: 44px !important; }
  body.is-floating #filter-drawer { top: 42px !important; max-height: calc(100vh - 50px) !important; width: 250px !important; }
  body.is-floating #info-card {
    left: 8px !important; right: 8px !important; bottom: 8px !important; top: auto !important;
    width: auto !important; max-width: calc(100vw - 16px) !important; max-height: 55vh !important;
    overflow-y: auto !important; transform: none !important;
  }
  .fh-btn {
    background: rgba(255,255,255,0.08); border: 1px solid rgba(255,255,255,0.16);
    color: #fff; font-size: 11px; font-weight: 800; padding: 4px 8px; border-radius: 99px;
    cursor: pointer; white-space: nowrap; transition: background 0.14s, border-color 0.14s;
  }
  .fh-btn:hover { background: rgba(255,255,255,0.18); }
  .fh-btn.exit {
    background: linear-gradient(90deg, rgba(240,90,148,0.72), rgba(73,209,160,0.45));
    border-color: rgba(255,150,196,0.7);
  }
  .fh-op-wrap { display: inline-flex; align-items: center; gap: 5px; }
  .fh-slider { width: 68px; accent-color: #f05a94; cursor: pointer; height: 4px; }
  .fh-pct { font-size: 10.5px; font-weight: 800; color: #7bf0c8; min-width: 30px; text-align: right; }
  /* Frameless floating mini-window edge & corner resize handles (active only in body.is-floating) */
  .win-rz { display: none; position: fixed; z-index: 99999; background: transparent; touch-action: none; }
  body.is-floating .win-rz { display: block; }
  .win-rz[data-dir="n"]  { top: 0; left: 14px; right: 14px; height: 7px; cursor: ns-resize; }
  .win-rz[data-dir="s"]  { bottom: 0; left: 14px; right: 14px; height: 7px; cursor: ns-resize; }
  .win-rz[data-dir="w"]  { left: 0; top: 14px; bottom: 14px; width: 7px; cursor: ew-resize; }
  .win-rz[data-dir="e"]  { right: 0; top: 14px; bottom: 14px; width: 7px; cursor: ew-resize; }
  .win-rz[data-dir="nw"] { top: 0; left: 0; width: 14px; height: 14px; cursor: nwse-resize; }
  .win-rz[data-dir="ne"] { top: 0; right: 0; width: 14px; height: 14px; cursor: nesw-resize; }
  .win-rz[data-dir="sw"] { bottom: 0; left: 0; width: 14px; height: 14px; cursor: nesw-resize; }
  .win-rz[data-dir="se"] { bottom: 0; right: 0; width: 14px; height: 14px; cursor: nwse-resize; }`,
  'mod CSS'
);

// 1b. Update HTML title to official app name
html = html.replace(/<title>[^<]*<\/title>/, '<title>Leonida Map - Mapa Interactivo</title>');

// 2. Replace importmap with 100% offline local Three.js vendor modules
mustReplace(
`<script type="importmap">
{
  "imports": {
    "three": "https://unpkg.com/three@0.160.0/build/three.module.js",
    "three/addons/": "https://unpkg.com/three@0.160.0/examples/jsm/"
  }
}
</script>`,
`<script type="importmap">
{
  "imports": {
    "three": "./vendor/three.module.js",
    "three/addons/controls/MapControls.js": "./vendor/MapControls.js"
  }
}
</script>`,
  'offline importmap'
);

// 3. Add #mod-pill button right next to #live-pill in #topbar
mustReplace(
`    <button id="live-pill" title="Ir a tu ubicación en el juego (VISE vise.log)">
      <span class="live-dot"></span>
      <span id="live-txt">ESPERANDO JUEGO</span>
    </button>
  </div>`,
`    <button id="live-pill" title="Ir a tu ubicación en el juego (VISE vise.log)">
      <span class="live-dot"></span>
      <span id="live-txt">ESPERANDO JUEGO</span>
    </button>
    <button id="mod-pill" title="Instalar o configurar el mod de rastreo y GPS en GTA VI (VISE)">
      <span class="mod-dot"></span>
      <span id="mod-txt">MOD</span>
    </button>
    <button id="play-pill" title="Jugar GTA VI"><svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><path d="M7 4.5v15a1 1 0 0 0 1.5.86l12.5-7.5a1 1 0 0 0 0-1.72L8.5 3.64A1 1 0 0 0 7 4.5Z"/></svg></button>
    <div class="ov-wrap">
      <button id="ov-pill" title="Activar Ventana Flotante (mini-mapa siempre arriba redimensionable) · Atajo Ctrl+Shift+M">📌</button>
    </div>
  </div>`,
  'topbar mod button'
);

// 4. Add #mod-modal HTML right after #info-card
mustReplace(
`<!-- Loader -->`,
`<!-- Compact Floating Mini-Window HUD (visible only in body.is-floating) -->
<div class="win-rz" data-dir="n"></div><div class="win-rz" data-dir="s"></div>
<div class="win-rz" data-dir="w"></div><div class="win-rz" data-dir="e"></div>
<div class="win-rz" data-dir="nw"></div><div class="win-rz" data-dir="ne"></div>
<div class="win-rz" data-dir="sw"></div><div class="win-rz" data-dir="se"></div>
<div id="float-hud" title="Arrastrá desde acá para mover la mini-ventana">
  <span class="fh-grip">⋮⋮</span>
  <div class="fh-actions">
    <button class="fh-btn" id="fh-center" title="Centrar en tu posición en GTA VI">⌖</button>
    <button class="fh-btn" id="fh-filters" title="Mostrar u ocultar panel de filtros">☰</button>
    <div class="fh-op-wrap" title="Transparencia de la ventana flotante">
      <input class="fh-slider" id="fh-opacity" type="range" min="35" max="100" step="2" value="90">
      <span class="fh-pct" id="fh-pct">90%</span>
    </div>
    <button class="fh-btn exit" id="fh-exit" title="Volver a la ventana normal (Esc)">⛶ Expandir</button>
  </div>
</div>

<!-- Native Rust VISE Mod Manager Modal -->
<div id="mod-modal-bg">
  <div id="mod-modal">
    <div class="mm-head">
      <div class="mm-title">🧩 Mod de Rastreo y GPS · GTA VI (VISE)</div>
      <button class="mm-close" id="mm-close">×</button>
    </div>
    <div class="mm-body">
      <div class="mm-desc">
        Instalá el script <b>leonida_tracker.luau</b> en tu carpeta de VISE para ver tu ubicación en vivo, sincronizar la hora Día/Noche del juego y fijar destinos GPS desde este mapa directo a GTA VI.
      </div>
      <div class="mm-path-box">
        <div class="mm-path" id="mm-path">Detectando carpeta VISE...</div>
        <button class="mm-btn-sm" id="mm-pick">📁 Elegir carpeta</button>
      </div>
      <div class="mm-checks">
        <div class="mm-row"><span class="mm-row-lbl" id="mm-lbl-dir">Carpeta del juego (vodka-win64)</span><span class="mm-badge warn" id="mm-st-vise">…</span></div>
        <div class="mm-row"><span class="mm-row-lbl" id="mm-lbl-loader">VISE (cargador de mods)</span><span class="mm-row-r"><button class="mm-btn-sm" id="mm-get-vise">Descargar VISE</button><span class="mm-badge warn" id="mm-st-loader">…</span></span></div>
        <div class="mm-row"><span class="mm-row-lbl">ScriptHook VI</span><span class="mm-badge info" id="mm-st-shvi">…</span></div>
        <div class="mm-row"><span class="mm-row-lbl">Script leonida_tracker.luau</span><span class="mm-badge warn" id="mm-st-mod">…</span></div>
        <div class="mm-row"><span class="mm-row-lbl">Hot-reload en vise.ini (enable_luau_watch)</span><span class="mm-badge warn" id="mm-st-watch">…</span></div>
      </div>
      <div class="mm-note" id="mm-note"></div>
      <div class="mm-game">
        <div class="mm-path" id="mm-game-path">…</div>
        <button class="mm-btn-sm" id="mm-game-pick">Elegir .exe</button>
        <button class="mm-btn install" id="mm-play"><svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><path d="M7 4.5v15a1 1 0 0 0 1.5.86l12.5-7.5a1 1 0 0 0 0-1.72L8.5 3.64A1 1 0 0 0 7 4.5Z"/></svg><span id="mm-play-txt">Jugar</span></button>
      </div>
      <div class="mm-msg" id="mm-msg"></div>
      <div class="mm-actions">
        <button class="mm-btn install" id="mm-install">⬇ Instalar / Actualizar Mod</button>
        <button class="mm-btn danger" id="mm-uninstall">Desinstalar</button>
      </div>
    </div>
  </div>
</div>

<!-- Native Rust Local LAN Updater & PC <-> Android Sync Modal -->
<div id="upd-modal-bg">
  <div id="upd-modal">
    <div class="mm-head">
      <div class="mm-title">🔄 Actualizador (GitHub Releases)</div>
      <button class="mm-close" id="um-close">×</button>
    </div>
    <div class="mm-body">
      <div class="mm-desc">
        Buscá actualizaciones oficiales en <b>GitHub Releases</b> para mantener al día el mapa, las fotos y el <b>.exe</b> en 1 clic, o sincronizá tu progreso con Android por Wi-Fi.
      </div>
      <button class="mm-btn install" id="um-check" style="width:100%">🔍 Buscar actualizaciones en GitHub</button>
      <div class="mm-checks">
        <div class="mm-row"><span class="mm-row-lbl">Estado GitHub</span><span class="mm-badge warn" id="um-st-srv">Sin comprobar</span></div>
        <div class="mm-row"><span class="mm-row-lbl">Datos locales / GitHub</span><span class="mm-badge warn" id="um-st-ver">—</span></div>
        <div class="mm-row"><span class="mm-row-lbl">Ejecutable (.exe)</span><span class="mm-badge warn" id="um-st-exe">—</span></div>
      </div>
      <div class="mm-msg" id="um-msg"></div>
      <div class="mm-actions">
        <button class="mm-btn install" id="um-upd-data">⬇ Actualizar Mapa y Fotos</button>
        <button class="mm-btn" id="um-upd-exe">💻 Actualizar .exe</button>
      </div>
      <button class="mm-btn" id="um-sync-prog">☁️ Sincronizar progreso PC ↔ Android</button>
    </div>
  </div>
</div>

<!-- Native Rust Embedded Wi-Fi Host for Phone + 1-Click Firewall Modal -->
<div id="host-modal-bg">
  <div id="host-modal">
    <div class="mm-head">
      <div class="mm-title">📱 Host Wi-Fi Integrado · Conectar Teléfono</div>
      <button class="mm-close" id="hm-host-close">×</button>
    </div>
    <div class="mm-body">
      <div class="mm-desc">
        Activá el <b>servidor local integrado</b> en esta app (sin instalar Node.js ni scripts aparte) para usar el mapa, el <b>GPS en vivo de GTA VI</b>, fijar destinos y sincronizar progreso desde tu teléfono en el mismo Wi-Fi.
      </div>
      <div class="mm-path-box">
        <span style="font-size:11.5px;font-weight:700;color:rgba(215,224,248,0.8)">Puerto TCP:</span>
        <input class="um-input" id="hm-port" type="number" min="1024" max="65535" value="8787" style="max-width:105px;text-align:center">
        <button class="mm-btn install" id="hm-toggle" style="flex:1;padding:7px 10px">▶ Iniciar Host Wi-Fi</button>
      </div>
      <div class="hm-url-box">
        <div>
          <div style="font-size:10px;font-weight:800;letter-spacing:0.08em;text-transform:uppercase;color:#86efac">Dirección en tu Wi-Fi</div>
          <div class="hm-url-txt" id="hm-url">http://127.0.0.1:8787</div>
        </div>
        <button class="mm-btn-sm" id="hm-copy">Copiar</button>
      </div>
      <div class="mm-checks">
        <div class="mm-row"><span class="mm-row-lbl">Estado del Host Wi-Fi</span><span class="mm-badge warn" id="hm-st-run">Detenido</span></div>
        <div class="mm-row"><span class="mm-row-lbl">Firewall de Windows (TCP)</span><span class="mm-badge warn" id="hm-st-fw">Sin comprobar</span></div>
        <div class="mm-row"><span class="mm-row-lbl">App Android (.apk) para compartir</span><span class="mm-badge warn" id="hm-st-apk">—</span></div>
      </div>
      <label class="ov-row" style="padding:2px 2px">
        <span>Iniciar Host Wi-Fi automáticamente al abrir la app</span>
        <input type="checkbox" id="hm-autostart">
      </label>
      <div class="mm-msg" id="hm-msg"></div>
      <div class="mm-actions">
        <button class="mm-btn" id="hm-firewall" style="border-color:rgba(250,204,21,0.55);color:#fde68a">🛡️ Abrir puerto en Firewall</button>
      </div>
      <div class="hm-tip">
        <b>Cómo conectar tu teléfono:</b> asegurate de estar en el mismo Wi-Fi, tocá <b>🛡️ Abrir puerto en Firewall</b> una vez, activá <b>▶ Iniciar Host Wi-Fi</b> y en el celular abrí la app Android (<b>🔄 PC → Buscar PC en Wi-Fi</b>) o entrá a la dirección de arriba desde el navegador.
      </div>
    </div>
  </div>
</div>

<!-- Automatic Update Notification Banner -->
<div id="upd-toast">
  <div class="ut-txt">
    <b id="ut-title">🔔 ¡Actualización disponible!</b>
    <span id="ut-desc">Hay nuevos datos o una nueva versión lista en el servidor local.</span>
  </div>
  <button class="ut-btn" id="ut-open">Actualizar</button>
  <button class="ut-close" id="ut-close">×</button>
</div>

<!-- Loader -->`,
  'mod modal HTML'
);

// 5. Add IS_TAURI + DATA_BASE helper right after MapControls import
mustReplace(
`import * as THREE from 'three';
import { MapControls } from 'three/addons/controls/MapControls.js';`,
`import * as THREE from 'three';
import { MapControls } from 'three/addons/controls/MapControls.js';

const IS_TAURI = !!(window.__TAURI__ && window.__TAURI__.core);
const DATA_BASE = IS_TAURI ? 'http://mapdata.localhost/' : 'salida/mapa_3d_oficial/';
async function tauriInvoke(cmd, args) {
  return window.__TAURI__.core.invoke(cmd, args || {});
}`,
  'tauri constants'
);

// 6. Use DATA_BASE for chunk fetches, ICON_BASE, crossOrigin for offscreen icon canvas, and boot fetches
mustReplace(
`const res = await fetch('salida/mapa_3d_oficial/' + entry.meta.file);`,
`const res = await fetch(DATA_BASE + entry.meta.file);`,
  'chunk fetch DATA_BASE'
);
mustReplace(
`const ICON_BASE = 'salida/mapa_3d_oficial/icons/';`,
`const ICON_BASE = DATA_BASE + 'icons/';`,
  'ICON_BASE DATA_BASE'
);
mustReplace(
`const REF_BASE = 'salida/mapa_3d_oficial/refs/';`,
`const REF_BASE = DATA_BASE + 'refs/';`,
  'REF_BASE DATA_BASE'
);
mustReplace(
`    const img = new Image();
    rec = { ok: false, canvas: null, hasDarkOutline: false, img };`,
`    const img = new Image();
    img.crossOrigin = 'anonymous';
    rec = { ok: false, canvas: null, hasDarkOutline: false, img };`,
  'icon crossOrigin'
);
mustReplace(
`    fetch('salida/mapa_3d_oficial/manifest.json').then(r => r.json()),
    fetch('salida/mapa_3d_oficial/labels_es.json').then(r => r.json()),
    fetch('salida/mapa_3d_oficial/streets.json').then(r => r.json()),
    fetch('salida/mapa_3d_oficial/pois.json').then(r => r.json()).catch(() => null),
    fetch('salida/mapa_3d_oficial/county_borders.json').then(r => r.json()).catch(() => null),
    fetch('salida/mapa_3d_oficial/i18n_en.json').then(r => r.json()).catch(() => ({})),`,
`    fetch(DATA_BASE + 'manifest.json').then(r => r.json()),
    fetch(DATA_BASE + 'labels_es.json').then(r => r.json()),
    fetch(DATA_BASE + 'streets.json').then(r => r.json()),
    fetch(DATA_BASE + 'pois.json').then(r => r.json()).catch(() => null),
    fetch(DATA_BASE + 'county_borders.json').then(r => r.json()).catch(() => null),
    fetch(DATA_BASE + 'i18n_en.json').then(r => r.json()).catch(() => ({})),`,
  'boot fetches DATA_BASE'
);

// 7. Persist progress to %APPDATA%\MapaLeonidaGTAVI\progreso.json in Rust when running in Tauri
mustReplace(
`function saveFound() {
  try { localStorage.setItem('gtavi_found_v1', JSON.stringify([...foundSet])); } catch {}
}
function saveCats() {
  try { localStorage.setItem('gtavi_cats_v2', JSON.stringify([...enabledCats])); } catch {}
}`,
`let _diskSaveTimer = null;
function scheduleDiskProgressSave() {
  if (!IS_TAURI) return;
  clearTimeout(_diskSaveTimer);
  _diskSaveTimer = setTimeout(() => {
    try {
      const payload = JSON.stringify({
        found: [...foundSet],
        cats: [...enabledCats],
        markers: customMarkers,
        notes: userNotes,
        hideFound,
        todMode,
      });
      tauriInvoke('save_progress', { json: payload }).catch(() => {});
    } catch {}
  }, 250);
}
function saveFound() {
  try { localStorage.setItem('gtavi_found_v1', JSON.stringify([...foundSet])); } catch {}
  scheduleDiskProgressSave();
}
function saveCats() {
  try { localStorage.setItem('gtavi_cats_v2', JSON.stringify([...enabledCats])); } catch {}
  scheduleDiskProgressSave();
}`,
  'appdata persistence save'
);

// 8. Wire native Rust IPC for setGameWaypoint / clearGameWaypoint / connectLiveFeed + Mod Manager modal
mustReplace(
`    const res = await fetch('/api/waypoint', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ x, y, z, name: label }),
    }).then(r => r.json());`,
`    const res = IS_TAURI
      ? await tauriInvoke('set_waypoint', { x, y, z, name: label, clear: false })
      : await fetch('/api/waypoint', {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({ x, y, z, name: label }),
        }).then(r => r.json());`,
  'setGameWaypoint IPC'
);

mustReplace(
`    const res = await fetch('/api/waypoint', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ clear: true }),
    }).then(r => r.json());`,
`    const res = IS_TAURI
      ? await tauriInvoke('set_waypoint', { clear: true })
      : await fetch('/api/waypoint', {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({ clear: true }),
        }).then(r => r.json());`,
  'clearGameWaypoint IPC'
);

mustReplace(
`function connectLiveFeed() {
  if (typeof EventSource === 'undefined') return;
  const es = new EventSource('/api/live');
  es.onmessage = ev => {
    try { onLiveData(JSON.parse(ev.data)); } catch {}
  };
  es.onerror = () => {
    player.live = false;
    updateLiveUI();
  };
}
connectLiveFeed();`,
`function connectLiveFeed() {
  if (IS_TAURI) {
    tauriInvoke('get_live_state').then(onLiveData).catch(() => {});
    if (window.__TAURI__.event && window.__TAURI__.event.listen) {
      window.__TAURI__.event.listen('leonida-live', ev => {
        if (ev && ev.payload) onLiveData(ev.payload);
      });
    }
    return;
  }
  if (typeof EventSource === 'undefined') return;
  const es = new EventSource('/api/live');
  es.onmessage = ev => {
    try { onLiveData(JSON.parse(ev.data)); } catch {}
  };
  es.onerror = () => {
    player.live = false;
    updateLiveUI();
  };
}
connectLiveFeed();

// =========================================================================
// 5E. NATIVE RUST MOD INSTALLER UI (VISE leonida_tracker.luau)
// =========================================================================
const modPill = document.getElementById('mod-pill');
const modTxt = document.getElementById('mod-txt');
const modModalBg = document.getElementById('mod-modal-bg');
const mmPath = document.getElementById('mm-path');
const mmStVise = document.getElementById('mm-st-vise');
const mmStMod = document.getElementById('mm-st-mod');
const mmStWatch = document.getElementById('mm-st-watch');
const mmMsg = document.getElementById('mm-msg');
const mmInstall = document.getElementById('mm-install');
const mmUninstall = document.getElementById('mm-uninstall');

function setMmBadge(el, kind, text) {
  if (!el) return;
  el.className = 'mm-badge ' + kind;
  el.textContent = text;
}

function renderModStatus(st, errMsg) {
  if (!st) return;
  const allOk = st.viseFound && st.modInstalled && st.modUpToDate && st.watchEnabled;
  modPill.classList.toggle('is-ok', allOk);
  modTxt.textContent = allOk ? 'MOD OK' : (st.modInstalled ? 'ACTUALIZAR MOD' : 'INSTALAR MOD');
  mmPath.textContent = st.viseDir || '(sin carpeta)';
  mmPath.title = st.viseDir || '';
  setMmBadge(mmStVise, st.viseFound ? 'ok' : 'bad', st.viseFound ? T('✓ Detectada', '✓ Found') : T('✗ No encontrada', '✗ Not found'));
  setMmBadge(document.getElementById('mm-st-loader'), st.viseLoader ? 'ok' : 'bad', st.viseLoader ? T('✓ Instalado', '✓ Installed') : T('✗ No instalado', '✗ Not installed'));
  document.getElementById('mm-get-vise').style.display = st.viseLoader ? 'none' : '';
  setMmBadge(document.getElementById('mm-st-shvi'), st.scripthook ? 'ok' : 'info', st.scripthook ? T('✓ Detectado · compatible', '✓ Found · compatible') : T('No hace falta', 'Not needed'));
  document.getElementById('mm-lbl-dir').textContent = T('Carpeta del juego (vodka-win64)', 'Game folder (vodka-win64)');
  document.getElementById('mm-lbl-loader').textContent = T('VISE (cargador de mods)', 'VISE (mod loader)');
  document.getElementById('mm-get-vise').textContent = T('Descargar VISE', 'Download VISE');
  document.getElementById('mm-note').innerHTML = T(
    'El mapa usa un script de <b>VISE</b>. Puede convivir con <b>ScriptHook VI</b> (por ejemplo OwnWave): VISE se carga con <b>xinput1_4.dll</b> y ScriptHook VI con <b>hid.dll</b>.',
    'The map uses a <b>VISE</b> script. It works alongside <b>ScriptHook VI</b> (for example OwnWave): VISE loads through <b>xinput1_4.dll</b> and ScriptHook VI through <b>hid.dll</b>.');
  const gp = document.getElementById('mm-game-path');
  gp.textContent = st.gameExe || T('Elegí el .exe del juego o del launcher del port', 'Choose the game .exe or the port launcher');
  gp.title = st.gameExe || '';
  document.getElementById('mm-game-pick').textContent = T('Elegir .exe', 'Choose .exe');
  document.getElementById('mm-play-txt').textContent = T('Jugar', 'Play');
  document.getElementById('mm-play').disabled = !st.gameExe;
  window.__lmGameExe = st.gameExe || '';
  setMmBadge(
    mmStMod,
    st.modInstalled ? (st.modUpToDate ? 'ok' : 'warn') : 'bad',
    st.modInstalled ? (st.modUpToDate ? '✓ Instalado y al día' : '⚠ Versión vieja') : '✗ No instalado'
  );
  setMmBadge(mmStWatch, st.watchEnabled ? 'ok' : 'warn', st.watchEnabled ? '✓ Activo' : '⚠ Se activa al instalar');
  mmInstall.textContent = st.modInstalled ? (st.modUpToDate ? T('↻ Reinstalar Mod', '↻ Reinstall Mod') : T('⬆ Actualizar Mod', '⬆ Update Mod')) : T('⬇ Instalar Mod en GTA VI', '⬇ Install Mod');
  mmUninstall.style.display = st.modInstalled ? 'inline-block' : 'none';
  if (errMsg) {
    mmMsg.className = 'mm-msg err';
    mmMsg.textContent = errMsg;
    mmMsg.style.display = 'block';
  } else if (st.message) {
    mmMsg.className = 'mm-msg';
    mmMsg.textContent = st.message;
    mmMsg.style.display = 'block';
  }
}

async function refreshModStatus() {
  if (!IS_TAURI) {
    modPill.style.display = 'none';
    return;
  }
  try {
    const st = await tauriInvoke('get_mod_status');
    renderModStatus(st);
  } catch {}
}

modPill.onclick = () => {
  mmMsg.style.display = 'none';
  modModalBg.classList.add('open');
  refreshModStatus();
};
document.getElementById('mm-close').onclick = () => modModalBg.classList.remove('open');
modModalBg.onclick = e => { if (e.target === modModalBg) modModalBg.classList.remove('open'); };
document.getElementById('mm-pick').onclick = async () => {
  if (!IS_TAURI) return;
  try {
    const st = await tauriInvoke('pick_vise_folder');
    renderModStatus(st);
  } catch (e) {
    renderModStatus(await tauriInvoke('get_mod_status').catch(() => null), String(e));
  }
};
document.getElementById('mm-get-vise').onclick = () => {
  const url = 'https://github.com/letilav0/VISE';
  if (IS_TAURI) tauriInvoke('open_external_url', { url }).catch(() => window.open(url, '_blank', 'noopener'));
  else window.open(url, '_blank', 'noopener');
};
document.getElementById('mm-game-pick').onclick = async () => {
  if (!IS_TAURI) return;
  try { renderModStatus(await tauriInvoke('pick_game_exe')); }
  catch (e) { renderModStatus(await tauriInvoke('get_mod_status').catch(() => null), String(e)); }
};
async function lmLaunchGame() {
  if (!IS_TAURI) return false;
  try {
    const name = await tauriInvoke('launch_game');
    showWpToast(T('Abriendo ', 'Launching ') + name + '…', 'ok');
    return true;
  } catch (e) {
    showWpToast(String(e), 'err');
    return false;
  }
}
document.getElementById('mm-play').onclick = async () => {
  if (await lmLaunchGame()) modModalBg.classList.remove('open');
};
// «Esperando juego»: si el juego no está conectado, tocarlo lo abre (o abre la ventana del MOD para elegir el .exe)
(function () {
  const lp = document.getElementById('live-pill');
  if (!IS_TAURI) { const p = document.getElementById('play-pill'); if (p) p.style.display = 'none'; }
  if (!lp || !IS_TAURI) return;
  lp.addEventListener('click', e => {
    if (player.live || player.hasPos) return;
    e.stopImmediatePropagation();
    if (window.__lmGameExe) lmLaunchGame();
    else modPill.onclick();
  }, true);
  const pp = document.getElementById('play-pill');
  if (pp) pp.onclick = () => { if (window.__lmGameExe) lmLaunchGame(); else modPill.onclick(); };
  setInterval(() => {
    const can = !player.live && !player.hasPos;
    if (pp) {
      pp.classList.toggle('is-running', !!player.live);
      pp.classList.toggle('no-exe', !window.__lmGameExe);
      pp.title = window.__lmGameExe ? T('Jugar GTA VI', 'Play GTA VI') : T('Elegí el .exe del juego para jugar desde acá', 'Choose the game .exe to play from here');
    }
    lp.classList.toggle('can-play', can);
    lp.title = can ? T('Tocá para abrir el juego', 'Click to launch the game') : '';
  }, 1000);
})();
mmInstall.onclick = async () => {
  if (!IS_TAURI) return;
  mmMsg.style.display = 'none';
  try {
    const st = await tauriInvoke('install_mod');
    renderModStatus(st);
    showWpToast('✓ Mod instalado en GTA VI (VISE)', 'ok');
  } catch (e) {
    renderModStatus(await tauriInvoke('get_mod_status').catch(() => null), String(e));
  }
};
mmUninstall.onclick = async () => {
  if (!IS_TAURI) return;
  if (!confirm('¿Desinstalar leonida_tracker.luau de tu carpeta de VISE?')) return;
  try {
    const st = await tauriInvoke('uninstall_mod');
    renderModStatus(st);
    showWpToast('Mod desinstalado de VISE');
  } catch (e) {
    renderModStatus(await tauriInvoke('get_mod_status').catch(() => null), String(e));
  }
};
refreshModStatus();

// =========================================================================
// 5F. 1-CLICK FLOATING MINI-WINDOW MODE (Resizable PiP Overlay over GTA VI)
// =========================================================================
const ovPill = document.getElementById('ov-pill');
const fhCenter = document.getElementById('fh-center');
const fhFilters = document.getElementById('fh-filters');
const fhOpacity = document.getElementById('fh-opacity');
const fhPct = document.getElementById('fh-pct');
const fhExit = document.getElementById('fh-exit');

if (ovPill) {
  if (!IS_TAURI) {
    ovPill.parentElement.style.display = 'none';
  } else {
    let isFloating = false;
    let wasDrawerOpenBeforeFloat = true;
    const savedOp = Math.min(100, Math.max(35, Number(localStorage.getItem('leonida_float_opacity') || 92)));
    if (fhOpacity) fhOpacity.value = String(savedOp);
    if (fhPct) fhPct.textContent = savedOp + '%';

    const setFloatingMode = async (enable) => {
      try {
        const opPct = fhOpacity ? Number(fhOpacity.value || 92) : 92;
        if (enable) {
          wasDrawerOpenBeforeFloat = typeof fdDrawer !== 'undefined' && fdDrawer && !fdDrawer.classList.contains('collapsed');
          if (wasDrawerOpenBeforeFloat && typeof toggleFilterDrawer === 'function') toggleFilterDrawer();
        }
        await tauriInvoke('toggle_floating_mode', { enable, opacity: enable ? opPct / 100 : 1.0 });
        isFloating = !!enable;
        document.body.classList.toggle('is-floating', isFloating);
        ovPill.classList.toggle('is-on', isFloating);
        if (!enable && wasDrawerOpenBeforeFloat && typeof fdDrawer !== 'undefined' && fdDrawer && fdDrawer.classList.contains('collapsed')) {
          if (typeof toggleFilterDrawer === 'function') toggleFilterDrawer();
        }
        // Let Three.js renderer adjust immediately to the new window dimensions
        setTimeout(() => window.dispatchEvent(new Event('resize')), 60);
        setTimeout(() => window.dispatchEvent(new Event('resize')), 240);
        if (isFloating) {
          showWpToast('📌 Modo flotante activo — arrastrá los bordes para agrandar a tu gusto', 'ok');
        }
      } catch (err) {
        showWpToast('Error cambiando modo flotante: ' + err, 'err');
      }
    };

    ovPill.onclick = () => setFloatingMode(!isFloating);
    if (fhExit) fhExit.onclick = () => setFloatingMode(false);
    if (fhFilters) fhFilters.onclick = () => { if (typeof toggleFilterDrawer === 'function') toggleFilterDrawer(); };
    if (fhCenter) fhCenter.onclick = () => {
      const lp = document.getElementById('live-pill');
      if (lp) lp.click();
    };
    if (fhOpacity) {
      fhOpacity.oninput = () => {
        const pct = Number(fhOpacity.value || 92);
        if (fhPct) fhPct.textContent = pct + '%';
        try { localStorage.setItem('leonida_float_opacity', String(pct)); } catch {}
        if (isFloating) {
          tauriInvoke('set_window_opacity', { opacity: pct / 100 }).catch(() => {});
        }
      };
    }
    window.addEventListener('keydown', (e) => {
      if (e.key === 'Escape' && isFloating) {
        const ic = document.getElementById('info-card');
        if (!ic || !ic.classList.contains('open')) {
          setFloatingMode(false);
        }
      }
    });
  }
  const kofiPill = document.getElementById('kofi-pill');
  if (kofiPill) {
    kofiPill.onclick = () => {
      const url = 'https://ko-fi.com/O4E22CKP3T';
      if (IS_TAURI) tauriInvoke('open_external_url', { url }).catch(() => window.open(url, '_blank', 'noopener'));
      else window.open(url, '_blank', 'noopener');
    };
  }
  // Mount Updater & Wi-Fi Host panels inside the unified Settings modal tabs
  const setTabUpd = document.getElementById('set-tab-upd');
  const updBody = document.querySelector('#upd-modal .mm-body');
  if (setTabUpd && updBody) { setTabUpd.innerHTML = ''; setTabUpd.appendChild(updBody); }
  const setTabHost = document.getElementById('set-tab-host');
  const hostBody = document.querySelector('#host-modal .mm-body');
  if (setTabHost && hostBody) { setTabHost.innerHTML = ''; setTabHost.appendChild(hostBody); }
  const setHostBtn = document.getElementById('set-tab-btn-host');
  if (setHostBtn) setHostBtn.addEventListener('click', () => setTimeout(() => { if (typeof refreshHostStatus === 'function') refreshHostStatus(); }, 40));

  // Windows-specific ES / EN i18n
  const _winEsCache = new Map();
  const WIN_I18N_EN = [
    ['#mod-pill', 'title', 'Install or configure GTA VI live tracking & GPS mod (VISE)'],
    ['#ov-pill', 'title', 'Toggle Floating Window (always-on-top resizable mini-map) · Shortcut Ctrl+Shift+M'],
    ['#host-pill', 'title', 'Start built-in Wi-Fi Host to connect your phone (live GPS, mobile map & APK)'],
    ['#host-pill-txt', 'text', 'PHONE'],
    ['#upd-pill', 'title', 'Check GitHub updates & sync progress with Android'],
    ['#kofi-pill', 'title', 'Support the project on Ko-fi ☕'],
    ['#float-hud', 'title', 'Drag from here to move mini-window'],
    ['#fh-center', 'title', 'Center on your GTA VI position'],
    ['#fh-filters', 'title', 'Show or hide filters panel'],
    ['#fh-opacity', 'title', 'Floating window opacity'],
    ['#fh-exit', 'title', 'Return to normal window (Esc)'],
    ['#fh-exit', 'text', '⛶ Expand'],
    ['#mod-modal .mm-title', 'text', '🧩 Live Tracking & GPS Mod · GTA VI (VISE)'],
    ['#mod-modal .mm-desc', 'html', 'Install <b>leonida_tracker.luau</b> into your VISE folder to see your live location, sync in-game Day/Night time, and set GTA VI GPS waypoints straight from this map.'],
    ['#mm-pick', 'text', '📁 Choose folder'],
    ['#mm-install', 'text', '✓ Install Mod'],
    ['#mm-uninstall', 'text', 'Uninstall'],
    ['#upd-modal .mm-title', 'text', '🔄 Updater (GitHub Releases)'],
    ['#set-tab-upd .mm-desc', 'html', 'Check official updates on <b>GitHub Releases</b> to keep the map, photos, and <b>.exe</b> up to date in 1 click, or sync your progress with Android over Wi-Fi.'],
    ['#um-check', 'text', '🔍 Check for updates on GitHub'],
    ['#set-tab-upd .mm-row:nth-child(1) .mm-row-lbl', 'text', 'GitHub status'],
    ['#set-tab-upd .mm-row:nth-child(2) .mm-row-lbl', 'text', 'Local / GitHub data'],
    ['#set-tab-upd .mm-row:nth-child(3) .mm-row-lbl', 'text', 'Executable (.exe)'],
    ['#um-upd-data', 'text', '⬇ Update Map & Photos'],
    ['#um-upd-exe', 'text', '💻 Update .exe'],
    ['#um-sync-prog', 'text', '☁️ Sync progress PC ↔ Android'],
    ['#host-modal .mm-title', 'text', '📱 Built-in Wi-Fi Host · Connect Phone'],
    ['#set-tab-host .mm-desc', 'html', 'Enable the <b>built-in local server</b> in this app (no Node.js or extra scripts needed) to use the map, <b>live GTA VI GPS</b>, set waypoints, and sync progress from your phone on the same Wi-Fi.'],
    ['#set-tab-host .mm-path-box span', 'text', 'TCP Port:'],
    ['#hm-copy', 'text', 'Copy'],
    ['#set-tab-host .mm-row:nth-child(1) .mm-row-lbl', 'text', 'Wi-Fi Host status'],
    ['#set-tab-host .mm-row:nth-child(2) .mm-row-lbl', 'text', 'Windows Firewall (TCP)'],
    ['#set-tab-host .mm-row:nth-child(3) .mm-row-lbl', 'text', 'Android App (.apk)'],
    ['#set-tab-host .ov-row span', 'text', 'Start Wi-Fi Host automatically on app launch'],
    ['#hm-firewall', 'text', '🛡️ Open Firewall port'],
    ['#set-tab-host .hm-tip', 'html', '<b>How to connect your phone:</b> make sure you are on the same Wi-Fi, click <b>🛡️ Open Firewall port</b> once, enable <b>▶ Start Wi-Fi Host</b>, and in the Android app tap <b>🔄 PC → Find PC on Wi-Fi</b>.'],
    ['#ut-title', 'text', '🔔 Update available!'],
    ['#ut-open', 'text', 'Update'],
  ];
  const applyTauriI18n = () => {
    const isEn = window.LEONIDA_I18N && window.LEONIDA_I18N.isEn();
    for (const [sel, kind, enVal] of WIN_I18N_EN) {
      const el = document.querySelector(sel);
      if (!el) continue;
      const k = sel + '::' + kind;
      if (!_winEsCache.has(k)) {
        _winEsCache.set(k, kind === 'text' ? el.textContent : (kind === 'html' ? el.innerHTML : el.getAttribute(kind)));
      }
      const val = isEn ? enVal : _winEsCache.get(k);
      if (kind === 'text') el.textContent = val;
      else if (kind === 'html') el.innerHTML = val;
      else el.setAttribute(kind, val);
    }
    const hmToggle = document.getElementById('hm-toggle');
    if (hmToggle && hmToggle.textContent) {
      if (isEn) hmToggle.textContent = hmToggle.textContent.replace('Iniciar Host Wi-Fi', 'Start Wi-Fi Host').replace('Detener Host Wi-Fi', 'Stop Wi-Fi Host');
      else hmToggle.textContent = hmToggle.textContent.replace('Start Wi-Fi Host', 'Iniciar Host Wi-Fi').replace('Stop Wi-Fi Host', 'Detener Host Wi-Fi');
    }
  };
  if (window.LEONIDA_I18N) {
    applyTauriI18n();
    window.LEONIDA_I18N.onChange(applyTauriI18n);
  }
}

// =========================================================================
// 5G. LOCAL LAN UPDATER & PC <-> ANDROID PROGRESS SYNC
// =========================================================================
const updPill = document.getElementById('btn-settings');
const updModalBg = document.getElementById('upd-modal-bg');
const umClose = document.getElementById('um-close');
const umCheck = document.getElementById('um-check');
const umUpdData = document.getElementById('um-upd-data');
const umUpdExe = document.getElementById('um-upd-exe');
const umSyncProg = document.getElementById('um-sync-prog');
const umMsg = document.getElementById('um-msg');

if (updPill) {
  const GH_UPD_BASE = 'https://github.com/ShikoMT/leonida-map-gtavi/releases/latest/download';
  let localInfo = null;
  const setUmMsg = (txt, isErr = false) => {
    umMsg.style.display = 'block';
    umMsg.textContent = txt;
    umMsg.classList.toggle('err', isErr);
  };
  const openUpdModal = async () => {
    if (window.openSettingsModal) window.openSettingsModal('upd');
    if (IS_TAURI) {
      localInfo = await tauriInvoke('get_local_update_info').catch(() => null);
    }
  };
  if (umClose && updModalBg) umClose.onclick = () => updModalBg.classList.remove('open');
  if (updModalBg) updModalBg.onclick = e => { if (e.target === updModalBg) updModalBg.classList.remove('open'); };

  const getUpdCreds = () => ({ base: GH_UPD_BASE, apiKey: '' });

  umCheck.onclick = async () => {
    const { base, apiKey } = getUpdCreds();
    setUmMsg('Consultando GitHub Releases...');
    try {
      const m = IS_TAURI
        ? await tauriInvoke('fetch_update_manifest', { serverUrl: base, apiKey })
        : await fetch(base + '/manifest.json', { cache: 'no-store' }).then(r => r.json());
      const stSrv = document.getElementById('um-st-srv');
      const stVer = document.getElementById('um-st-ver');
      const stExe = document.getElementById('um-st-exe');
      stSrv.textContent = '✅ GitHub OK'; stSrv.className = 'mm-badge ok';
      const locV = localInfo?.localDataVersion || 'Local';
      stVer.textContent = locV.slice(0, 8) + ' → ' + (m.data_version || '').slice(0, 8);
      stVer.className = 'mm-badge ' + (locV === m.data_version ? 'ok' : 'warn');
      if (m.desktop_exe) {
        stExe.textContent = (m.desktop_exe.size / 1048576).toFixed(2) + ' MB (' + m.desktop_exe.sha256.slice(0, 8) + ')';
        stExe.className = 'mm-badge ok';
      } else {
        stExe.textContent = 'No disponible'; stExe.className = 'mm-badge warn';
      }
      const hasUpd = !m.embedded && ((m.data_version && locV !== m.data_version) || (m.desktop_exe && localStorage.getItem('leonida_pc_exe_sha') && localStorage.getItem('leonida_pc_exe_sha') !== m.desktop_exe.sha256));
      updPill.classList.toggle('has-upd', !!hasUpd);
      setUmMsg('Conectado a GitHub Releases · ' + m.pois_count + ' POIs y ' + m.data_files_count + ' archivos listos.');
    } catch (e) {
      const stSrv = document.getElementById('um-st-srv');
      stSrv.textContent = 'Sin conexión'; stSrv.className = 'mm-badge bad';
      setUmMsg('No se pudo consultar GitHub Releases (' + e + ').', true);
    }
  };

  if (IS_TAURI && window.__TAURI__ && window.__TAURI__.event) {
    window.__TAURI__.event.listen('update-progress', (ev) => {
      if (ev && typeof ev.payload === 'string' && ev.payload) {
        setUmMsg('⏳ ' + ev.payload);
      }
    }).catch(() => {});
  }

  umUpdData.onclick = async () => {
    const { base, apiKey } = getUpdCreds();
    if (!IS_TAURI) { setUmMsg('Esta función requiere la app nativa de Windows.', true); return; }
    umUpdData.disabled = true;
    umUpdExe.disabled = true;
    setUmMsg('⏳ Verificando archivos locales contra ' + base + '...');
    try {
      const res = await tauriInvoke('apply_local_data_update', { serverUrl: base, apiKey });
      updPill.classList.remove('has-upd');
      const stVer = document.getElementById('um-st-ver');
      if (stVer && res.dataVersion) {
        stVer.textContent = res.dataVersion.slice(0, 8) + ' (Al día)';
        stVer.className = 'mm-badge ok';
      }
      if (res.updatedCount === 0) {
        setUmMsg('✅ Todos los archivos (' + res.totalFiles + ') ya estaban al día (' + res.dataVersion.slice(0, 8) + '). No hizo falta descargar nada.');
      } else {
        setUmMsg('✅ Listo: ' + res.updatedCount + ' de ' + res.totalFiles + ' archivos actualizados (' + res.dataVersion.slice(0, 8) + '). Recargando mapa...');
        setTimeout(() => location.reload(), 900);
      }
    } catch (e) {
      setUmMsg('Error actualizando datos: ' + e, true);
    } finally {
      umUpdData.disabled = false;
      umUpdExe.disabled = false;
    }
  };

  umUpdExe.onclick = async () => {
    const { base, apiKey } = getUpdCreds();
    if (!IS_TAURI) { setUmMsg('Esta función requiere la app nativa de Windows.', true); return; }
    umUpdData.disabled = true;
    umUpdExe.disabled = true;
    setUmMsg('⏳ Descargando nuevo Leonida Map - Mapa Interactivo.exe y preparando reinicio...');
    try {
      try {
        const m = await tauriInvoke('fetch_update_manifest', { serverUrl: base, apiKey });
        if (m && m.desktop_exe && m.desktop_exe.sha256) localStorage.setItem('leonida_pc_exe_sha', m.desktop_exe.sha256);
      } catch {}
      const msg = await tauriInvoke('apply_local_exe_update', { serverUrl: base, apiKey });
      setUmMsg('✅ ' + msg);
    } catch (e) {
      setUmMsg('Error actualizando .exe: ' + e, true);
      umUpdData.disabled = false;
      umUpdExe.disabled = false;
    }
  };

  umSyncProg.onclick = async () => {
    const lanPort = (document.getElementById('hm-port')?.value || '8787').trim();
    const lanBase = 'http://127.0.0.1:' + lanPort;
    setUmMsg('Sincronizando progreso PC ↔ Android...');
    try {
      const merged = await fetch(lanBase + '/api/progress', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          mode: 'merge',
          found: [...foundSet],
          notes: userNotes || {},
          markers: customMarkers || [],
        }),
      }).then(r => r.json());
      if (merged.ok) {
        foundSet.clear();
        for (const id of (merged.found || [])) foundSet.add(id);
        Object.assign(userNotes, merged.notes || {});
        if (Array.isArray(merged.markers)) {
          customMarkers.length = 0;
          for (const mk of merged.markers) customMarkers.push(mk);
        }
        saveFound();
        saveNotes();
        if (typeof saveCustomMarkers === 'function') saveCustomMarkers();
        if (typeof refreshFilterCounts === 'function') refreshFilterCounts();
        setUmMsg('✅ Progreso sincronizado con el Host Wi-Fi: ' + foundSet.size + ' encontrados · ' + Object.keys(userNotes).length + ' notas.');
      } else {
        setUmMsg('Error sincronizando: ' + (merged.error || ''), true);
      }
    } catch (e) {
      setUmMsg('Nota: para sincronizar progreso con Android, iniciá primero el Host Wi-Fi en 📱 CELU.', true);
    }
  };

  // Automatic silent update check on PC startup via GitHub Releases
  const updToast = document.getElementById('upd-toast');
  const utTitle = document.getElementById('ut-title');
  const utDesc = document.getElementById('ut-desc');
  const utOpen = document.getElementById('ut-open');
  const utClose = document.getElementById('ut-close');
  if (utOpen) utOpen.onclick = () => { updToast && updToast.classList.remove('show'); openUpdModal(); setTimeout(() => umCheck.click(), 120); };
  if (utClose) utClose.onclick = () => updToast && updToast.classList.remove('show');

  setTimeout(async () => {
    if (!IS_TAURI) return;
    try {
      localInfo = await tauriInvoke('get_local_update_info').catch(() => null);
      const m = await tauriInvoke('fetch_update_manifest', { serverUrl: GH_UPD_BASE, apiKey: '' });
      if (!m || m.embedded) return; // never notify against our own embedded host
      const locVer = localInfo?.localDataVersion || 'Local';
      const seenExe = localStorage.getItem('leonida_pc_exe_sha') || '';
      const dataNew = m.data_version && locVer !== 'Local' && locVer !== m.data_version;
      const exeNew = m.desktop_exe && m.desktop_exe.sha256 && seenExe && seenExe !== m.desktop_exe.sha256;
      if (m.desktop_exe && m.desktop_exe.sha256 && !seenExe) {
        localStorage.setItem('leonida_pc_exe_sha', m.desktop_exe.sha256);
      }
      if (dataNew || exeNew || (m.data_version && locVer === 'Local')) {
        updPill.classList.add('has-upd');
        if (updToast && utTitle && utDesc) {
          utTitle.textContent = exeNew ? '🔔 ¡Nueva versión de Leonida Map!' : '🔔 ¡Actualización de mapa disponible!';
          utDesc.textContent = exeNew
            ? 'Hay un nuevo .exe y datos actualizados (' + (m.pois_count || 0) + ' POIs) listos para descargar.'
            : 'Hay nuevos datos/claves/fotos disponibles (' + (m.pois_count || 0) + ' POIs · v' + String(m.data_version).slice(0, 8) + ').';
          updToast.classList.add('show');
        }
      }
    } catch {}
  }, 3200);
}

// =========================================================================
// 5H. EMBEDDED WI-FI HOST FOR PHONE + 1-CLICK WINDOWS FIREWALL
// =========================================================================
const hostPill = document.getElementById('host-pill');
const hostPillTxt = document.getElementById('host-pill-txt');
const hostModalBg = document.getElementById('host-modal-bg');
const hmHostClose = document.getElementById('hm-host-close');
const hmPort = document.getElementById('hm-port');
const hmToggle = document.getElementById('hm-toggle');
const hmUrl = document.getElementById('hm-url');
const hmCopy = document.getElementById('hm-copy');
const hmStRun = document.getElementById('hm-st-run');
const hmStFw = document.getElementById('hm-st-fw');
const hmStApk = document.getElementById('hm-st-apk');
const hmAutostart = document.getElementById('hm-autostart');
const hmFirewall = document.getElementById('hm-firewall');
const hmMsg = document.getElementById('hm-msg');

if (hostPill && hostModalBg) {
  let curHost = null;
  const setHmMsg = (txt, isErr = false) => {
    if (!hmMsg) return;
    if (!txt) { hmMsg.style.display = 'none'; return; }
    hmMsg.style.display = 'block';
    hmMsg.textContent = txt;
    hmMsg.classList.toggle('err', isErr);
  };
  const renderHostStatus = (st, err) => {
    if (st) {
      curHost = st;
      hostPill.classList.toggle('is-on', !!st.running);
      if (hostPillTxt) hostPillTxt.textContent = st.running ? 'HOST ON' : 'CELU';
      if (hmPort && document.activeElement !== hmPort) hmPort.value = st.port || 8787;
      if (hmUrl) hmUrl.textContent = st.serverUrl || ('http://' + st.lanIp + ':' + st.port);
      if (hmAutostart) hmAutostart.checked = !!st.autoStart;
      if (hmToggle) {
        hmToggle.textContent = st.running ? '⏹ Detener Host Wi-Fi' : '▶ Iniciar Host Wi-Fi';
        hmToggle.className = st.running ? 'mm-btn danger' : 'mm-btn install';
      }
      if (hmStRun) {
        hmStRun.textContent = st.running ? ('✓ Activo (:' + st.port + ')') : 'Detenido';
        hmStRun.className = 'mm-badge ' + (st.running ? 'ok' : 'warn');
      }
      if (hmStFw) {
        hmStFw.textContent = st.firewallOpen ? '✓ Puerto abierto' : '⚠ Pendiente (tocá abajo)';
        hmStFw.className = 'mm-badge ' + (st.firewallOpen ? 'ok' : 'warn');
      }
      if (hmStApk) {
        hmStApk.textContent = st.hasApk ? '✓ Lista en /download/android' : 'Opcional (usá /mobile en navegador)';
        hmStApk.className = 'mm-badge ' + (st.hasApk ? 'ok' : 'warn');
      }
    }
    if (err) setHmMsg(err, true);
    else if (st && st.message) setHmMsg(st.message, false);
  };
  const refreshHostStatus = async () => {
    if (!IS_TAURI) return;
    try { renderHostStatus(await tauriInvoke('get_host_status')); } catch {}
  };
  if (hostPill) {
    hostPill.onclick = () => {
      setHmMsg('');
      if (window.openSettingsModal) window.openSettingsModal('host');
      refreshHostStatus();
    };
  }
  if (hmHostClose && hostModalBg) hmHostClose.onclick = () => hostModalBg.classList.remove('open');
  if (hostModalBg) hostModalBg.onclick = e => { if (e.target === hostModalBg) hostModalBg.classList.remove('open'); };
  hmCopy.onclick = () => {
    const u = hmUrl ? hmUrl.textContent : '';
    try { navigator.clipboard && navigator.clipboard.writeText(u); } catch {}
    showWpToast('📋 Dirección copiada: ' + u, 'ok');
  };
  hmToggle.onclick = async () => {
    if (!IS_TAURI) return;
    setHmMsg('');
    try {
      if (curHost && curHost.running) {
        renderHostStatus(await tauriInvoke('stop_lan_host'));
      } else {
        const port = parseInt(hmPort.value || '8787', 10) || 8787;
        renderHostStatus(await tauriInvoke('start_lan_host', { port, autoStart: !!(hmAutostart && hmAutostart.checked) }));
      }
    } catch (e) {
      renderHostStatus(await tauriInvoke('get_host_status').catch(() => null), String(e));
    }
  };
  hmAutostart.onchange = async () => {
    if (!IS_TAURI) return;
    const port = parseInt(hmPort.value || '8787', 10) || 8787;
    try { renderHostStatus(await tauriInvoke('set_host_auto_start', { autoStart: hmAutostart.checked, port })); } catch {}
  };
  hmFirewall.onclick = async () => {
    if (!IS_TAURI) return;
    const port = parseInt(hmPort.value || '8787', 10) || 8787;
    setHmMsg('Abriendo permiso de administrador de Windows para permitir el puerto TCP ' + port + '...');
    try {
      const st = await tauriInvoke('open_firewall_port', { port });
      renderHostStatus(st);
    } catch (e) {
      renderHostStatus(await tauriInvoke('get_host_status').catch(() => null), String(e));
    }
  };
  // Receive live progress syncs pushed from phone directly into PC map!
  if (IS_TAURI && window.__TAURI__.event && window.__TAURI__.event.listen) {
    window.__TAURI__.event.listen('leonida-progress-sync', ev => {
      const d = ev && ev.payload;
      if (!d) return;
      if (Array.isArray(d.found)) { foundSet.clear(); for (const x of d.found) foundSet.add(x); }
      if (d.notes && typeof d.notes === 'object') Object.assign(userNotes, d.notes);
      if (typeof updateProgressUI === 'function') updateProgressUI();
      showWpToast('☁️ Progreso sincronizado desde tu teléfono (' + foundSet.size + ' encontrados)', 'ok');
    });
  }
  refreshHostStatus();

  // Floating mini-window drag (#float-hud) & edge-resize (.win-rz) when frameless
  if (IS_TAURI) {
    document.querySelectorAll('.win-rz').forEach(el => {
      let rzState = null, rzDown = false, rzRaf = 0;
      el.addEventListener('pointerdown', async (e) => {
        if (e.button !== 0 || !document.body.classList.contains('is-floating')) return;
        e.preventDefault(); e.stopPropagation();
        rzDown = true;
        try { el.setPointerCapture(e.pointerId); } catch {}
        const dir = el.dataset.dir, sx = e.screenX, sy = e.screenY;
        const b = await tauriInvoke('win_get_bounds').catch(() => null);
        if (!b || !rzDown) return;
        rzState = { dir, sx, sy, b };
      });
      el.addEventListener('pointermove', (e) => {
        if (!rzState || !rzDown) return;
        const { dir, sx, sy, b } = rzState;
        const dx = e.screenX - sx, dy = e.screenY - sy;
        let x = b.x, y = b.y, w = b.w, h = b.h;
        if (dir.includes('e')) w = Math.max(280, b.w + dx);
        if (dir.includes('s')) h = Math.max(220, b.h + dy);
        if (dir.includes('w')) { const nw = Math.max(280, b.w - dx); x = b.x + (b.w - nw); w = nw; }
        if (dir.includes('n')) { const nh = Math.max(220, b.h - dy); y = b.y + (b.h - nh); h = nh; }
        if (rzRaf) cancelAnimationFrame(rzRaf);
        rzRaf = requestAnimationFrame(() => tauriInvoke('win_set_bounds', { x, y, w, h }).catch(() => {}));
      });
      const endRz = (e) => { rzDown = false; rzState = null; try { el.releasePointerCapture(e.pointerId); } catch {} };
      el.addEventListener('pointerup', endRz);
      el.addEventListener('pointercancel', endRz);
    });

    const fh = document.getElementById('float-hud');
    if (fh) {
      let dragState = null, dragDown = false, dragRaf = 0;
      fh.addEventListener('pointerdown', async (e) => {
        if (e.button !== 0 || e.target.closest('button, input, a, select, label')) return;
        e.preventDefault();
        dragDown = true;
        try { fh.setPointerCapture(e.pointerId); } catch {}
        const sx = e.screenX, sy = e.screenY;
        const b = await tauriInvoke('win_get_bounds').catch(() => null);
        if (!b || !dragDown) return;
        dragState = { sx, sy, b };
      });
      fh.addEventListener('pointermove', (e) => {
        if (!dragState || !dragDown) return;
        const { sx, sy, b } = dragState;
        const x = b.x + (e.screenX - sx), y = b.y + (e.screenY - sy);
        if (dragRaf) cancelAnimationFrame(dragRaf);
        dragRaf = requestAnimationFrame(() => tauriInvoke('win_set_bounds', { x, y, w: b.w, h: b.h }).catch(() => {}));
      });
      const endDrag = (e) => { dragDown = false; dragState = null; try { fh.releasePointerCapture(e.pointerId); } catch {} };
      fh.addEventListener('pointerup', endDrag);
      fh.addEventListener('pointercancel', endDrag);
    }
  }
}`,
  'connectLiveFeed + mod manager'
);

// 9. Load %APPDATA% progress at the start of boot() when running in Tauri
mustReplace(
`async function boot() {`,
`async function boot() {
  if (IS_TAURI) {
    try {
      const savedRaw = await tauriInvoke('load_progress');
      if (savedRaw) {
        const saved = JSON.parse(savedRaw);
        if (Array.isArray(saved.found)) { foundSet.clear(); for (const x of saved.found) foundSet.add(x); }
        if (Array.isArray(saved.cats) && saved.cats.length) { enabledCats.clear(); for (const x of saved.cats) enabledCats.add(x); }
        if (Array.isArray(saved.markers)) { customMarkers.length = 0; for (const m of saved.markers) customMarkers.push(m); }
        if (saved.notes && typeof saved.notes === 'object') { userNotes = { ...userNotes, ...saved.notes }; }
        if (typeof saved.hideFound === 'boolean') setHideFound(saved.hideFound, false);
        if (saved.todMode) { todMode = saved.todMode; updateClock(); }
      }
    } catch {}
  }`,
  'boot load_progress'
);

html = require(path.resolve(__dirname, '..', 'Extraer mapa 3D', 'rediseno', 'sin_emojis.cjs'))(html); // estilo minimalista sin emojis
html = require('./barra_ventana.cjs')(html); // barra de título integrada (minimizar, maximizar, cerrar)
fs.writeFileSync(DST, html, 'utf8');
console.log('Generated 1:1 Tauri UI at:', DST, 'size:', html.length, 'bytes');
