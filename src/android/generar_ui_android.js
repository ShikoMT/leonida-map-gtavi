// generar_ui_android.js — Genera la interfaz móvil 100% adaptada para Android
// desde visor_gtavi.html -> Mapa Leonida Android/app/src/main/assets/ui/index.html
// Incluye: diseño responsive táctil, tarjeta bottom-sheet, gestos 3D, selector táctil de condados,
// puente con LeonidaAndroid (actualizador local OTA + instalador APK + fotos offline) y sync LAN.
const fs = require('fs');
const path = require('path');

const ROOT_MODS = path.resolve(__dirname, '..');
const SRC = path.join(ROOT_MODS, 'Extraer mapa 3D', 'visor_gtavi.html');
const OUT_DIR = path.join(__dirname, 'app', 'src', 'main', 'assets', 'ui');
const VENDOR_SRC = path.join(ROOT_MODS, 'Mapa Leonida App', 'ui', 'vendor');
const DST = path.join(OUT_DIR, 'index.html');

fs.mkdirSync(path.join(OUT_DIR, 'vendor'), { recursive: true });
for (const vf of ['three.module.js', 'MapControls.js', 'OrbitControls.js']) {
  const s = path.join(VENDOR_SRC, vf);
  if (fs.existsSync(s)) fs.copyFileSync(s, path.join(OUT_DIR, 'vendor', vf));
}
const DATA_VER_SRC = path.join(ROOT_MODS, 'Mapa Leonida App', 'release', 'data', 'data_version.txt');
const DATA_VER_DST = path.join(__dirname, 'app', 'src', 'main', 'assets', 'data', 'data_version.txt');
if (fs.existsSync(DATA_VER_SRC)) {
  fs.mkdirSync(path.dirname(DATA_VER_DST), { recursive: true });
  fs.copyFileSync(DATA_VER_SRC, DATA_VER_DST);
}

let html = fs.readFileSync(SRC, 'utf8');

function mustReplace(target, replacement, label) {
  if (!html.includes(target)) {
    throw new Error('Target not found for: ' + label);
  }
  html = html.replace(target, replacement);
}

// 1. Mobile viewport & app title
html = html.replace(
  /<meta name="viewport"[^>]*>/,
  '<meta name="viewport" content="width=device-width, initial-scale=1.0, maximum-scale=1.0, user-scalable=no, viewport-fit=cover">'
);
html = html.replace(/<title>[^<]*<\/title>/, '<title>Leonida Map - Android</title>');
html = html.replace('href="salida/mapa_3d_oficial/icons/leonida_logo.png"', 'href="/data/icons/leonida_logo.png"');

// 2. Offline Three.js vendor importmap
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

// 3. Inject Mobile-First Responsive CSS + LAN Update/Sync Modal CSS right before </style>
mustReplace(
`  @keyframes sp { to { transform: rotate(360deg); } }
</style>`,
`  @keyframes sp { to { transform: rotate(360deg); } }

  /* ===== MOBILE & ANDROID ADAPTATION ===== */
  #sync-pill {
    display: inline-flex; align-items: center; gap: 5px;
    padding: 5px 10px; border-radius: 99px; cursor: pointer;
    background: rgba(16, 14, 34, 0.88); border: 1px solid rgba(73, 209, 160, 0.55);
    color: #9ff7d6; font-size: 11px; font-weight: 800; letter-spacing: 0.06em;
    flex-shrink: 0;
  }
  #sync-pill:hover { background: rgba(32, 26, 58, 0.96); color: #fff; }
  #sync-pill.has-upd { border-color: var(--accent-pink); color: #ffc7e0; animation: pulseUpd 1.8s infinite; position: relative; }
  #sync-pill.has-upd::after {
    content: ''; position: absolute; top: -2px; right: -2px;
    width: 9px; height: 9px; border-radius: 50%;
    background: #ff4b91; border: 1.5px solid #120f24;
  }
  @keyframes pulseUpd { 0%,100% { box-shadow: 0 0 0 0 rgba(240,90,148,0.45); } 50% { box-shadow: 0 0 0 6px rgba(240,90,148,0); } }
  #mob-upd-toast {
    position: fixed; left: 10px; right: 10px; top: calc(96px + env(safe-area-inset-top, 0px));
    z-index: 82; display: none; align-items: center; gap: 9px;
    padding: 10px 12px; border-radius: 10px;
    background: rgba(16, 13, 34, 0.98); border: 1px solid rgba(240, 90, 148, 0.78);
    box-shadow: 0 12px 32px rgba(0,0,0,0.72);
  }
  #mob-upd-toast.show { display: flex; }
  .mut-txt { flex: 1; font-size: 12px; line-height: 1.3; color: #eef2ff; }
  .mut-txt b { display: block; color: #ff8dc0; font-size: 12.5px; margin-bottom: 1px; }
  .mut-btn {
    padding: 7px 10px; border-radius: 7px; border: 1px solid var(--accent-pink);
    background: linear-gradient(90deg, rgba(240,90,148,0.65), rgba(73,209,160,0.45));
    color: #fff; font-size: 11.5px; font-weight: 800; cursor: pointer; flex-shrink: 0;
  }
  .mut-close { background: none; border: none; color: rgba(255,255,255,0.65); font-size: 20px; padding: 0 2px; cursor: pointer; }

  #mob-menu-btn {
    display: none; align-items: center; justify-content: center;
    width: 38px; height: 38px; border-radius: 8px; flex-shrink: 0;
    background: rgba(240, 90, 148, 0.24); border: 1px solid rgba(240, 90, 148, 0.55);
    color: #fff; font-size: 18px; font-weight: 900; cursor: pointer;
  }
  #mob-drawer-backdrop {
    display: none; position: fixed; inset: 0; z-index: 21;
    background: rgba(6, 5, 16, 0.52); backdrop-filter: blur(2px);
  }
  #mob-drawer-backdrop.open { display: block; }
  #mob-fab-stack {
    display: none; position: fixed; right: 12px; bottom: calc(16px + env(safe-area-inset-bottom, 0px));
    z-index: 19; flex-direction: column; gap: 9px;
  }
  .mob-fab {
    width: 46px; height: 46px; border-radius: 50%;
    background: rgba(14, 12, 30, 0.92); border: 1px solid rgba(255,255,255,0.22);
    color: #fff; font-size: 15px; font-weight: 900;
    display: flex; align-items: center; justify-content: center;
    box-shadow: 0 6px 18px rgba(0,0,0,0.55); cursor: pointer;
    -webkit-tap-highlight-color: transparent;
  }
  .mob-fab:active { transform: scale(0.93); background: rgba(240, 90, 148, 0.65); }
  .mob-fab.active { border-color: var(--accent-teal); color: #8af5cf; background: rgba(20, 48, 44, 0.94); }

  /* Local Update + Sync Modal */
  #sync-modal-bg {
    position: fixed; inset: 0; z-index: 95; display: none;
    align-items: center; justify-content: center; padding: 14px;
    background: rgba(6, 5, 16, 0.72); backdrop-filter: blur(6px);
  }
  #sync-modal-bg.open { display: flex; }
  #sync-modal {
    width: 440px; max-width: 100%; max-height: 90vh; overflow-y: auto;
    background: rgba(14, 12, 30, 0.98); border: 1px solid rgba(255,255,255,0.2);
    border-radius: 12px; box-shadow: 0 22px 56px rgba(0,0,0,0.78);
  }
  .sm-head {
    padding: 13px 16px; display: flex; align-items: center; justify-content: space-between;
    background: linear-gradient(90deg, rgba(240,90,148,0.2), rgba(73,209,160,0.12));
    border-bottom: 1px solid rgba(255,255,255,0.12);
  }
  .sm-title { font-size: 13px; font-weight: 900; letter-spacing: 0.08em; text-transform: uppercase; color: #fff; }
  .sm-close { background: none; border: none; color: rgba(255,255,255,0.7); font-size: 24px; cursor: pointer; line-height: 1; padding: 0 4px; }
  .sm-body { padding: 14px 16px 16px; display: flex; flex-direction: column; gap: 11px; }
  .sm-lbl { font-size: 11px; font-weight: 800; letter-spacing: 0.06em; text-transform: uppercase; color: rgba(205,214,245,0.75); }
  .sm-row { display: flex; gap: 8px; align-items: center; }
  .sm-input {
    flex: 1; min-width: 0; padding: 9px 10px; border-radius: 7px;
    background: rgba(255,255,255,0.07); border: 1px solid rgba(255,255,255,0.2);
    color: #fff; font-size: 13px; font-family: Consolas, monospace; outline: none;
  }
  .sm-input:focus { border-color: var(--accent-teal); }
  .sm-btn {
    padding: 10px 12px; border-radius: 8px; border: 1px solid rgba(255,255,255,0.2);
    background: rgba(255,255,255,0.09); color: #fff; font-size: 12.5px; font-weight: 800;
    cursor: pointer; text-align: center; flex-shrink: 0;
  }
  .sm-btn:active { transform: scale(0.97); }
  .sm-btn.pri { background: linear-gradient(90deg, rgba(240,90,148,0.55), rgba(73,209,160,0.45)); border-color: var(--accent-pink); width: 100%; }
  .sm-btn.teal { background: rgba(73,209,160,0.22); border-color: var(--accent-teal); color: #b9fae2; width: 100%; }
  .sm-btn.full { width: 100%; }
  .sm-box {
    background: rgba(255,255,255,0.04); border: 1px solid rgba(255,255,255,0.1);
    border-radius: 8px; padding: 10px 12px; display: flex; flex-direction: column; gap: 6px;
    font-size: 12px; color: rgba(225,232,255,0.88);
  }
  .sm-kv { display: flex; justify-content: space-between; gap: 8px; }
  .sm-kv b { font-family: Consolas, monospace; color: #fff; }
  .sm-prog-wrap { height: 7px; border-radius: 99px; background: rgba(255,255,255,0.12); overflow: hidden; display: none; }
  .sm-prog-bar { height: 100%; width: 0%; background: linear-gradient(90deg, var(--accent-pink), var(--accent-teal)); transition: width 0.15s; }
  .sm-log { font-size: 11.5px; line-height: 1.4; color: #9ff7d6; min-height: 16px; }
  .sm-log.err { color: #fca5a5; }
  .sm-check { display: flex; align-items: center; justify-content: space-between; gap: 10px; font-size: 12.5px; font-weight: 600; color: #eef2ff; padding: 4px 0; }
  .sm-check input { width: 18px; height: 18px; accent-color: var(--accent-teal); }

  /* Mobile Responsive Breakpoint (phones & tablets portrait) */
  @media (max-width: 900px), (pointer: coarse) {
    /* CRITICAL ANDROID FPS FIX: backdrop-filter blur over a live WebGL canvas stalls mobile GPUs! */
    *, *::before, *::after { backdrop-filter: none !important; -webkit-backdrop-filter: none !important; }
    #topbar, #filter-drawer, #info-card, #coords-bar, #prox-radar, #search-results, .county-dd {
      background: rgba(13, 11, 28, 0.96) !important;
    }
    html, body { overscroll-behavior: none; -webkit-user-select: none; user-select: none; }
    #canvas-wrap, #canvas-wrap canvas { touch-action: none; }
    #topbar {
      height: auto !important; padding: calc(6px + env(safe-area-inset-top, 0px)) 8px 6px !important;
      flex-wrap: wrap !important; gap: 6px !important; align-items: center !important;
    }
    #mob-menu-btn { display: inline-flex !important; order: 1; }
    .top-left { order: 2; gap: 5px !important; flex: 1 1 auto; justify-content: flex-end; min-width: 0; }
    #clock { padding: 4px 7px !important; font-size: 11px !important; flex-shrink: 0; }
    #live-pill { padding: 4px 7px !important; font-size: 9.5px !important; max-width: 148px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
    .search-wrap { order: 3; flex: 1 1 65% !important; min-width: 140px !important; width: auto !important; }
    .search-wrap input, #search { height: 34px !important; font-size: 13px !important; padding: 0 10px 0 30px !important; width: 100% !important; }
    #sync-pill { order: 4; padding: 6px 10px !important; font-size: 11px !important; }
    .nav-tabs {
      order: 5; width: 100% !important; overflow-x: auto !important; overflow-y: visible !important;
      justify-content: flex-start !important; gap: 4px !important; padding: 2px 0 2px !important;
      -webkit-overflow-scrolling: touch; scrollbar-width: none;
    }
    .nav-tabs::-webkit-scrollbar { display: none; }
    .nav-tab { font-size: 11px !important; padding: 5px 9px !important; white-space: nowrap; flex-shrink: 0; }
    .county-dd {
      position: fixed !important; left: 10px !important; right: 10px !important; top: calc(92px + env(safe-area-inset-top, 0px)) !important;
      transform: none !important; width: auto !important; max-width: none !important;
      max-height: 55vh !important; overflow-y: auto !important; z-index: 60 !important;
    }
    .county-item:hover .county-dd { display: none; }
    .county-item.mob-open .county-dd { display: block !important; }
    #search-results {
      position: fixed !important; left: 8px !important; right: 8px !important; top: calc(52px + env(safe-area-inset-top, 0px)) !important;
      width: auto !important; max-height: 55vh !important; z-index: 70 !important;
    }

    #sidebar { display: none !important; }
    #bottom-right { display: none !important; }
    #mob-fab-stack { display: flex !important; }
    #poi-tooltip { display: none !important; }

    #filter-drawer {
      left: 0 !important; top: 0 !important; bottom: 0 !important;
      width: min(86vw, 330px) !important; max-height: none !important;
      border-radius: 0 14px 14px 0 !important; z-index: 45 !important;
      padding-top: env(safe-area-inset-top, 0px);
    }
    .fd-cat { padding: 8px 8px !important; font-size: 13px !important; }
    .fd-ico-wrap { width: 26px !important; height: 26px !important; }

    /* Bottom-Sheet POI Info Card — leaves upper 54% of screen unobstructed for the centered pin! */
    #info-card {
      left: 8px !important; right: 8px !important; top: auto !important;
      bottom: calc(8px + env(safe-area-inset-bottom, 0px)) !important;
      width: auto !important; max-width: none !important;
      max-height: 45vh !important; overflow-y: auto !important;
      border-radius: 14px !important; z-index: 40 !important;
      box-shadow: 0 -8px 32px rgba(0,0,0,0.75) !important;
    }
    .ic-head { padding: 14px 13px 8px !important; position: relative; }
    .ic-head::before {
      content: ''; position: absolute; top: 5px; left: 50%; transform: translateX(-50%);
      width: 38px; height: 4px; border-radius: 99px; background: rgba(255,255,255,0.28);
    }
    #help-modal { max-height: 88vh !important; }
    .hm-head { position: relative; padding-top: 15px !important; }
    .hm-head::before, .sm-head::before {
      content: ''; position: absolute; top: 5px; left: 50%; transform: translateX(-50%);
      width: 36px; height: 4px; border-radius: 99px; background: rgba(255,255,255,0.25);
    }
    .sm-head { position: relative; padding-top: 15px !important; }
    .hm-grid { grid-template-columns: 1fr !important; }
    .hm-keys { grid-template-columns: 1fr !important; }
    .ic-body { padding: 9px 13px 12px !important; gap: 7px !important; display: flex; flex-direction: column; }
    .ic-user-box { order: -1; margin-top: 0 !important; }
    .ic-cat-row { order: -3; }
    .ic-miss-banner, .ic-vm-banner { order: -2; }
    .ic-photo-img { max-height: 138px !important; }
    .ic-btn { padding: 9px 8px !important; font-size: 12px !important; }

    #bottom-left {
      left: 10px !important; bottom: calc(12px + env(safe-area-inset-bottom, 0px)) !important;
      max-width: calc(100vw - 80px);
    }
    #coords-bar { font-size: 10px !important; padding: 4px 8px !important; }
    #prox-radar {
      left: 10px !important; right: 68px !important; transform: none !important;
      bottom: calc(44px + env(safe-area-inset-bottom, 0px)) !important;
      width: auto !important; max-width: none !important;
    }
    #loader { top: 108px !important; font-size: 11px !important; padding: 5px 12px !important; }
  }
</style>`,
  'mobile CSS'
);

// 4. Add mobile hamburger button & sync button in #topbar
mustReplace(
`<div id="topbar">
  <div class="top-left">`,
`<div id="topbar">
  <button id="mob-menu-btn" aria-label="Menú y filtros">☰</button>
  <div class="top-left">`,
  'topbar hamburger'
);

mustReplace(
`    <button id="live-pill" title="Ir a tu ubicación en el juego (VISE vise.log)">
      <span class="live-dot"></span>
      <span id="live-txt">ESPERANDO JUEGO</span>
    </button>
  </div>`,
`    <button id="live-pill" title="GPS en vivo desde tu PC (VISE)">
      <span class="live-dot"></span>
      <span id="live-txt">OFFLINE</span>
    </button>
  </div>
  <button id="sync-pill" title="Actualizar datos/app y sincronizar con tu PC">🔄 <span>PC</span></button>`,
  'topbar sync button'
);

// 5. Add mobile backdrop, floating FAB stack, and Sync/Update modal right before <!-- Loader -->
mustReplace(
`<!-- Loader -->`,
`<div id="mob-drawer-backdrop"></div>
<div id="mob-fab-stack">
  <button class="mob-fab" id="mob-fab-view" title="Cambiar vista 2D / 3D">3D</button>
  <button class="mob-fab" id="mob-fab-center" title="Centrar mapa / Mi ubicación">⌖</button>
  <button class="mob-fab" id="mob-fab-nearest" title="Coleccionable más cercano sin encontrar">🎯</button>
  <button class="mob-fab" id="mob-fab-help" title="Guía rápida">?</button>
</div>

<div id="sync-modal-bg">
  <div id="sync-modal">
    <div class="sm-head">
      <div class="sm-title">🔄 Actualizar y Sincronizar (Servidor Local)</div>
      <button class="sm-close" id="sm-close">×</button>
    </div>
    <div class="sm-body">
      <div class="sm-lbl">☁️ Actualizaciones (Cloudflare o Servidor Local)</div>
      <div class="sm-row">
        <input class="sm-input" id="sm-upd-url" type="url" placeholder="https://leonida-map-updater.xxx.workers.dev">
      </div>
      <div class="sm-row">
        <input class="sm-input" id="sm-upd-key" type="password" placeholder="🔑 Clave privada Cloudflare (opcional en LAN)">
        <button class="sm-btn" id="sm-key-eye">👁</button>
      </div>
      <div class="sm-box" id="sm-status-box">
        <div class="sm-kv"><span>Estado servidor</span><b id="sm-st-srv">Sin comprobar</b></div>
        <div class="sm-kv"><span>Versión local datos</span><b id="sm-st-loc">Integrada (APK)</b></div>
        <div class="sm-kv"><span>Versión servidor</span><b id="sm-st-rem">—</b></div>
        <div class="sm-kv"><span>Archivos para actualizar</span><b id="sm-st-diff">—</b></div>
      </div>
      <div class="sm-prog-wrap" id="sm-prog-wrap"><div class="sm-prog-bar" id="sm-prog-bar"></div></div>
      <div class="sm-log" id="sm-log">Tocá "Buscar actualizaciones" para revisar Cloudflare o tu PC.</div>
      <button class="sm-btn pri" id="sm-check">🔍 Buscar actualizaciones</button>
      <button class="sm-btn teal" id="sm-apply-ota" style="display:none">⬇ Actualizar Mapa, Fotos e Interfaz</button>
      <button class="sm-btn full" id="sm-apply-apk" style="display:none">📦 Descargar e Instalar nuevo APK</button>
      <hr style="border:none;border-top:1px solid rgba(255,255,255,0.1);margin:2px 0">
      <div class="sm-lbl">📡 GPS en vivo y Sync con tu PC (Wi-Fi)</div>
      <div class="sm-row">
        <input class="sm-input" id="sm-url" type="url" placeholder="http://192.168.1.100:8787" value="http://192.168.1.100:8787">
        <button class="sm-btn" id="sm-ping">Probar</button>
      </div>
      <button class="sm-btn full" id="sm-discover" style="border-color:rgba(125,211,252,0.5);color:#bae6fd">📡 Buscar PC automáticamente en mi Wi-Fi</button>
      <button class="sm-btn full" id="sm-sync-prog">☁️ Sincronizar progreso PC ↔ Teléfono</button>
      <label class="sm-check">
        <span>📡 GPS en vivo de GTA VI por Wi-Fi</span>
        <input type="checkbox" id="sm-live-wifi">
      </label>
      <label class="sm-check">
        <span>⚡ Modo Ultra-Fluido (ahorra batería / sin 3D lejano)</span>
        <input type="checkbox" id="sm-perf-mode">
      </label>
    </div>
  </div>
</div>

<div id="mob-upd-toast">
  <div class="mut-txt">
    <b id="mut-title">🔔 ¡Actualización disponible!</b>
    <span id="mut-desc">Hay nuevos datos o una nueva versión lista en tu PC.</span>
  </div>
  <button class="mut-btn" id="mut-open">Actualizar</button>
  <button class="mut-close" id="mut-close">×</button>
</div>

<!-- Loader -->`,
  'mobile FAB and sync modal'
);

// 6. Add Android constants + DATA_BASE + mobile pixelRatio & touch controls
mustReplace(
`import * as THREE from 'three';
import { MapControls } from 'three/addons/controls/MapControls.js';`,
`import * as THREE from 'three';
import { MapControls } from 'three/addons/controls/MapControls.js';

const IS_ANDROID = !!(window.LeonidaAndroid);
const IS_MOBILE_UI = IS_ANDROID || window.matchMedia('(max-width: 900px), (pointer: coarse)').matches;
const DATA_BASE = IS_ANDROID ? 'https://appassets.androidplatform.net/data/' : '/data/';
const DEFAULT_LAN_SERVER = (IS_ANDROID && window.LeonidaAndroid.getServerUrl)
  ? (window.LeonidaAndroid.getServerUrl() || 'http://192.168.1.100:8787')
  : (localStorage.getItem('leonida_lan_server') || (location.origin.startsWith('http') ? location.origin : 'http://192.168.1.100:8787'));
let lanServerUrl = localStorage.getItem('leonida_lan_server') || DEFAULT_LAN_SERVER;
const DEFAULT_UPD_URL = (IS_ANDROID && window.LeonidaAndroid.getUpdateUrl)
  ? (window.LeonidaAndroid.getUpdateUrl() || lanServerUrl)
  : (localStorage.getItem('leonida_upd_url') || lanServerUrl);
const DEFAULT_UPD_KEY = (IS_ANDROID && window.LeonidaAndroid.getUpdateKey)
  ? (window.LeonidaAndroid.getUpdateKey() || '')
  : (localStorage.getItem('leonida_upd_key') || '');
let updServerUrl = localStorage.getItem('leonida_upd_url') || DEFAULT_UPD_URL;
let updApiKey = localStorage.getItem('leonida_upd_key') || DEFAULT_UPD_KEY;
let wifiLiveEnabled = localStorage.getItem('leonida_wifi_live') !== '0';
let mobileFastMode = localStorage.getItem('leonida_mobile_fast') === '1';
let _renderDirtyUntil = performance.now() + 2500;
function markRenderDirty(ms = 900) {
  const t = performance.now() + ms;
  if (t > _renderDirtyUntil) _renderDirtyUntil = t;
}
window.addEventListener('pointerdown', () => markRenderDirty(1400), { passive: true });
window.addEventListener('pointermove', () => markRenderDirty(900), { passive: true });
window.addEventListener('touchstart', () => markRenderDirty(1600), { passive: true });
window.addEventListener('touchmove', () => markRenderDirty(1200), { passive: true });
window.addEventListener('wheel', () => markRenderDirty(1200), { passive: true });
window.addEventListener('click', () => markRenderDirty(1200), { passive: true });

// Bulletproof LAN HTTP helpers (uses fast fetch, falls back to native Android bridge if WebView blocks LAN HTTP)
async function lanGetJson(path) {
  const base = (lanServerUrl || '').replace(/[/]+$/, '');
  if (!base) throw new Error('Sin URL de servidor');
  const url = base + path;
  try {
    const ctrl = typeof AbortController !== 'undefined' ? new AbortController() : null;
    const tid = ctrl ? setTimeout(() => ctrl.abort(), 2400) : null;
    const res = await fetch(url, { cache: 'no-store', signal: ctrl ? ctrl.signal : undefined });
    if (tid) clearTimeout(tid);
    if (!res.ok) throw new Error('HTTP ' + res.status);
    return await res.json();
  } catch (e) {
    if (IS_ANDROID && window.LeonidaAndroid && window.LeonidaAndroid.fetchHttp) {
      const txt = window.LeonidaAndroid.fetchHttp(url);
      if (txt) return JSON.parse(txt);
    }
    throw e;
  }
}
async function updGetJson(path) {
  const base = (updServerUrl || lanServerUrl || '').replace(/[/]+$/, '');
  if (!base) throw new Error('Sin URL de actualizaciones');
  const url = base + path;
  const key = (updApiKey || '').trim();
  try {
    const ctrl = typeof AbortController !== 'undefined' ? new AbortController() : null;
    const tid = ctrl ? setTimeout(() => ctrl.abort(), 4500) : null;
    const headers = key ? { 'X-Leonida-Key': key } : {};
    const res = await fetch(url, { cache: 'no-store', headers, signal: ctrl ? ctrl.signal : undefined });
    if (tid) clearTimeout(tid);
    if (!res.ok) throw new Error('HTTP ' + res.status);
    return await res.json();
  } catch (e) {
    if (IS_ANDROID && window.LeonidaAndroid && window.LeonidaAndroid.fetchHttpWithKey) {
      const txt = window.LeonidaAndroid.fetchHttpWithKey(url, key);
      if (txt) return JSON.parse(txt);
    }
    throw e;
  }
}
async function lanPostJson(path, bodyObj) {
  const base = (lanServerUrl || '').replace(/[/]+$/, '');
  if (!base) throw new Error('Sin URL de servidor');
  const url = base + path;
  const bodyStr = JSON.stringify(bodyObj || {});
  try {
    const ctrl = typeof AbortController !== 'undefined' ? new AbortController() : null;
    const tid = ctrl ? setTimeout(() => ctrl.abort(), 3500) : null;
    const res = await fetch(url, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: bodyStr,
      signal: ctrl ? ctrl.signal : undefined,
    });
    if (tid) clearTimeout(tid);
    if (!res.ok) throw new Error('HTTP ' + res.status);
    return await res.json();
  } catch (e) {
    if (IS_ANDROID && window.LeonidaAndroid && window.LeonidaAndroid.postHttp) {
      const txt = window.LeonidaAndroid.postHttp(url, bodyStr);
      if (txt) return JSON.parse(txt);
    }
    throw e;
  }
}`,
  'android constants'
);

mustReplace(
`const renderer = new THREE.WebGLRenderer({ antialias: true, powerPreference: 'high-performance' });
renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));`,
`const renderer = new THREE.WebGLRenderer({ antialias: !IS_MOBILE_UI, powerPreference: 'high-performance', stencil: false });
renderer.setPixelRatio(Math.min(window.devicePixelRatio || 1, IS_MOBILE_UI ? (mobileFastMode ? 1.0 : 1.18) : 2));`,
  'mobile WebGLRenderer & pixelRatio'
);

// Mobile 2D POI Canvas DPR cap + eliminate expensive per-pin shadowBlur on mobile!
mustReplace(
`function resizePoiCanvas() {
  const dpr = Math.min(window.devicePixelRatio || 1, 2);`,
`function resizePoiCanvas() {
  const dpr = Math.min(window.devicePixelRatio || 1, IS_MOBILE_UI ? (mobileFastMode ? 1.0 : 1.25) : 2);`,
  'mobile poiCanvas DPR'
);

mustReplace(
`      poiCtx.fillStyle = fill;
      poiCtx.shadowColor = 'rgba(0, 0, 0, 0.55)';
      poiCtx.shadowBlur = isPortal ? 10 : 4;
      poiCtx.shadowOffsetY = 1.5;
      poiCtx.fill();
      poiCtx.shadowBlur = 0;
      poiCtx.shadowOffsetY = 0;`,
`      poiCtx.fillStyle = fill;
      if (!IS_MOBILE_UI) {
        poiCtx.shadowColor = 'rgba(0, 0, 0, 0.55)';
        poiCtx.shadowBlur = isPortal ? 10 : 4;
        poiCtx.shadowOffsetY = 1.5;
        poiCtx.fill();
        poiCtx.shadowBlur = 0;
        poiCtx.shadowOffsetY = 0;
      } else {
        poiCtx.fill();
      }`,
  'mobile disable per-pin shadowBlur'
);

// Mobile streaming budget (avoid stalling main thread decoding 10 chunks or rendering 16km of distant buildings!)
mustReplace(
`const MAX_FETCHES = 10;`,
`const MAX_FETCHES = IS_MOBILE_UI ? 4 : 10;`,
  'mobile MAX_FETCHES'
);

mustReplace(
`  const bldRadius = Math.max(5500, Math.min(16000, dist * 1.6));`,
`  const bldRadius = IS_MOBILE_UI
    ? (mobileFastMode ? 0 : (dist > 5600 ? 0 : Math.max(2000, Math.min(4400, dist * 1.15))))
    : Math.max(5500, Math.min(16000, dist * 1.6));`,
  'mobile bldRadius'
);

mustReplace(
`    if (bucket === 'base') { baseGroup.add(mesh); loadedBase++; }
    else { bldGroup.add(mesh); loadedBld++; }
    updateLoaderUI();`,
`    if (bucket === 'base') { baseGroup.add(mesh); loadedBase++; }
    else { bldGroup.add(mesh); loadedBld++; }
    markRenderDirty(600);
    updateLoaderUI();`,
  'mark dirty on chunk load'
);

// Mobile idle-frame throttling + auto-hide distant 3D buildings in 2D overview + cached DOM refs
mustReplace(
`renderer.setAnimationLoop(now => {`,
`const _actViewBtn = document.getElementById('act-view');
const _actViewTxt = document.getElementById('act-view-txt');
let _lastDayCls = null;
let _lastMobIdleDraw = 0;
let _lastCamKey = '';
let _idleFrames = 0;
renderer.setAnimationLoop(now => {
  if (document.hidden) return;`,
  'render loop preamble'
);

mustReplace(
`  // Update VISTA 2D / VISTA 3D button state just like GTA VI
  const actViewBtn = document.getElementById('act-view');
  const actViewTxt = document.getElementById('act-view-txt');
  const in3DZone = dist < TILT_START_DIST;
  if (!in3DZone) {
    actViewTxt.textContent = 'VISTA 3D';
    actViewBtn.classList.add('dimmed');
  } else {
    actViewBtn.classList.remove('dimmed');
    actViewTxt.textContent = force2D ? 'VISTA 3D' : 'VISTA 2D';
  }`,
`  // Auto-hide 3D buildings on mobile when zoomed way out in 2D overview (huge GPU boost!)
  if (IS_MOBILE_UI) {
    const showBldNow = !mobileFastMode && dist < 5600 && uniforms.uShowBld.value > 0.5;
    if (bldGroup.visible !== showBldNow) bldGroup.visible = showBldNow;
  }

  // Smart idle throttling on mobile: full 60 FPS while interacting/moving, ~4 FPS when idle so phone stays cool!
  if (IS_MOBILE_UI) {
    const camKey = (camera.position.x|0) + ',' + (camera.position.y|0) + ',' + (camera.position.z|0) + '|'
      + (controls.target.x|0) + ',' + (controls.target.z|0) + '|' + (player.dispX|0) + ',' + (player.dispY|0) + '|'
      + (selectedPoi ? selectedPoi.id : '') + '|' + enabledCats.size + '|' + foundSet.size;
    const isMoving = !!anim || !!keysDown.size || now < _renderDirtyUntil || camKey !== _lastCamKey
      || Math.abs(curDay - targetDay) > 0.01 || (followPlayer && player.live);
    _lastCamKey = camKey;
    if (!isMoving) {
      _idleFrames++;
      if (_idleFrames > 3 && (now - _lastMobIdleDraw) < 250) return;
    } else {
      _idleFrames = 0;
    }
    _lastMobIdleDraw = now;
  }

  // Update VISTA 2D / VISTA 3D button state just like GTA VI
  const in3DZone = dist < TILT_START_DIST;
  if (_actViewBtn && _actViewTxt) {
    if (!in3DZone) {
      if (_actViewTxt.textContent !== 'VISTA 3D') _actViewTxt.textContent = 'VISTA 3D';
      _actViewBtn.classList.add('dimmed');
    } else {
      _actViewBtn.classList.remove('dimmed');
      const nextLbl = force2D ? 'VISTA 3D' : 'VISTA 2D';
      if (_actViewTxt.textContent !== nextLbl) _actViewTxt.textContent = nextLbl;
    }
  }`,
  'mobile idle throttling & cached view button'
);

mustReplace(
`  document.body.classList.toggle('day-mode', curDay > 0.55);`,
`  const isDayCls = curDay > 0.55;
  if (isDayCls !== _lastDayCls) { document.body.classList.toggle('day-mode', isDayCls); _lastDayCls = isDayCls; }`,
  'cache day-mode class toggle'
);

mustReplace(
`controls.rotateSpeed = 0.7;
controls.target.set(-3400, 0, -2100);`,
`controls.rotateSpeed = 0.7;
controls.touches = { ONE: THREE.TOUCH.PAN, TWO: THREE.TOUCH.DOLLY_ROTATE };
controls.target.set(-3400, 0, -2100);`,
  'touch MapControls'
);

// 7. Rewrite data/icon/ref fetches to DATA_BASE + crossOrigin
mustReplace(
`const res = await fetch('salida/mapa_3d_oficial/' + entry.meta.file);`,
`const res = await fetch(DATA_BASE + entry.meta.file);`,
  'chunk fetch DATA_BASE'
);
mustReplace(
`const ICON_BASE = 'salida/mapa_3d_oficial/icons/';
const REF_BASE = 'salida/mapa_3d_oficial/refs/';`,
`const ICON_BASE = DATA_BASE + 'icons/';
const REF_BASE = DATA_BASE + 'refs/';`,
  'ICON_BASE and REF_BASE'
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
    fetch('salida/mapa_3d_oficial/county_borders.json').then(r => r.json()).catch(() => null),`,
`    fetch(DATA_BASE + 'manifest.json').then(r => r.json()),
    fetch(DATA_BASE + 'labels_es.json').then(r => r.json()),
    fetch(DATA_BASE + 'streets.json').then(r => r.json()),
    fetch(DATA_BASE + 'pois.json').then(r => r.json()).catch(() => null),
    fetch(DATA_BASE + 'county_borders.json').then(r => r.json()).catch(() => null),`,
  'boot fetches DATA_BASE'
);

// 8. Generous touch hit-testing for fingers
mustReplace(
`function hitTestPoi(mx, my) {
  let best = null, bestD2 = 1e9;
  for (let i = visibleScreenPois.length - 1; i >= 0; i--) {
    const v = visibleScreenPois[i];
    const dx = mx - v.sx, dy = my - v.sy;
    const d2 = dx * dx + dy * dy;
    if (d2 <= v.r * v.r && d2 < bestD2) {
      bestD2 = d2;
      best = v;
    }
  }
  return best;
}`,
`function hitTestPoi(mx, my) {
  let best = null, bestD2 = 1e9;
  const mult = IS_MOBILE_UI ? 1.85 : 1.0;
  for (let i = visibleScreenPois.length - 1; i >= 0; i--) {
    const v = visibleScreenPois[i];
    const dx = mx - v.sx, dy = my - v.sy;
    const d2 = dx * dx + dy * dy;
    const rad = Math.max(v.r * mult, IS_MOBILE_UI ? 24 : v.r);
    if (d2 <= rad * rad && d2 < bestD2) {
      bestD2 = d2;
      best = v;
    }
  }
  return best;
}`,
  'touch hitTestPoi'
);

// 9. Route /api/waypoint and connectLiveFeed to lanServerUrl with native Android bridge fallback!
mustReplace(
`    const res = await fetch('/api/waypoint', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ x, y, z, name: label }),
    }).then(r => r.json());`,
`    const res = await lanPostJson('/api/waypoint', { x, y, z, name: label });`,
  'LAN waypoint set'
);

mustReplace(
`    const res = await fetch('/api/waypoint', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ clear: true }),
    }).then(r => r.json());`,
`    const res = await lanPostJson('/api/waypoint', { clear: true });`,
  'LAN waypoint clear'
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
}`,
`let _liveEs = null;
let _livePollTimer = null;
let _livePollBusy = false;
let _liveFailCount = 0;

function stopLiveFeed() {
  if (_liveEs) { try { _liveEs.close(); } catch {} _liveEs = null; }
  if (_livePollTimer) { clearTimeout(_livePollTimer); _livePollTimer = null; }
}

async function pollLiveOnce() {
  if (!wifiLiveEnabled) return;
  if (document.hidden) {
    _livePollTimer = setTimeout(pollLiveOnce, 1500);
    return;
  }
  if (_livePollBusy) return;
  _livePollBusy = true;
  let nextMs = 420;
  try {
    const data = await lanGetJson('/api/pos');
    if (data && typeof data === 'object') {
      _liveFailCount = 0;
      onLiveData(data);
      markRenderDirty(500);
      nextMs = data.live ? 260 : 1400;
    }
  } catch {
    _liveFailCount++;
    if (_liveFailCount >= 2 && player.live) {
      player.live = false;
      updateLiveUI();
    }
    nextMs = Math.min(4000, 1200 + _liveFailCount * 600);
  } finally {
    _livePollBusy = false;
    if (wifiLiveEnabled) _livePollTimer = setTimeout(pollLiveOnce, nextMs);
  }
}

function connectLiveFeed() {
  stopLiveFeed();
  if (!wifiLiveEnabled) {
    player.live = false;
    updateLiveUI();
    return;
  }
  const base = (lanServerUrl || '').replace(/\\/+$/, '');
  if (!base) return;
  _liveFailCount = 0;
  // Always start reliable LAN polling (works 100% on Android WebView + native Java bridge!)
  pollLiveOnce();
  // On non-Android mobile browsers, also attach SSE for instant push
  if (!IS_ANDROID && typeof EventSource !== 'undefined') {
    try {
      _liveEs = new EventSource(base + '/api/live');
      _liveEs.onmessage = ev => {
        try {
          _liveFailCount = 0;
          onLiveData(JSON.parse(ev.data));
          markRenderDirty(500);
        } catch {}
      };
    } catch {}
  }
}
document.addEventListener('visibilitychange', () => {
  if (!document.hidden && wifiLiveEnabled) {
    markRenderDirty(800);
    if (_livePollTimer) clearTimeout(_livePollTimer);
    pollLiveOnce();
  }
});`,
  'LAN live GPS feed'
);

// 10. Replace PC help modal & Ctrl+V hints with Mobile Touch Guide, then wire Mobile drawer, touch gestures, FABs, and Sync Modal
mustReplace(
`<div class="hm-title">ℹ️ Leonida Map — Qué podés hacer y atajos</div>
      <button class="hm-close" id="hm-close">×</button>
    </div>
    <div class="hm-body">
      <div class="hm-grid">
        <div class="hm-card">
          <div class="hm-ctitle">🗺️ Mapa 1:1 2D ↔ 3D y Condados</div>
          <div class="hm-ctext">Al acercar el zoom pasa automáticamente de 2D a 3D con edificios reales. Pasá el mouse por los <b>5 condados arriba</b> para desplegar barrios, ciudades y volar directo.</div>
        </div>
        <div class="hm-card">
          <div class="hm-ctitle">🎮 Sincronización en vivo con GTA VI</div>
          <div class="hm-ctext">Con el mod de VISE instalado (botón <b>MOD</b>), ves tu posición, barrio y velocidad en vivo, el mapa cambia a <b>Día/Noche</b> según la hora del juego y fijás destinos GPS directo a GTA VI.</div>
        </div>
        <div class="hm-card">
          <div class="hm-ctitle">🎯 Subfiltros y Más Cercano</div>
          <div class="hm-ctext">Al activar categorías mixtas (<i>Vehículos, Pesca/Caza/8 Legendarios, Perdibles, Armas Únicas, Pistas, Talleres…</i>), sus subfiltros aparecen arriba con botón <b>🎯</b> para ir al más cercano sin encontrar.</div>
        </div>
        <div class="hm-card">
          <div class="hm-ctitle">📸 Fotos de Referencia y Notas</div>
          <div class="hm-ctext">Abrí cualquier punto del mapa para guardar notas propias y adjuntar una captura (o pegar directo con <b>Ctrl+V</b>) para recordar qué buscar o qué puerta abrir.</div>
        </div>
        <div class="hm-card">
          <div class="hm-ctitle">🔔 Radar de Cercanía en Vivo</div>
          <div class="hm-ctext">Mientras jugás, si pasás a menos de 220 m de un coleccionable, perdible, arma o auto único sin encontrar, te avisa abajo con botones rápidos para marcarlo o fijar GPS.</div>
        </div>
        <div class="hm-card">
          <div class="hm-ctitle">📌 Ventana Flotante, Wi-Fi y Progreso</div>
          <div class="hm-ctext">En la app nativa tocá <b>📌</b> para pasar en 1 clic a <b>mini-ventana flotante siempre arriba</b> redimensionable (con transparencia <b>35–100%</b>, centrar <b>⌖</b>, filtros <b>☰</b> y expandir <b>⛶</b> / <b>Esc</b>). El <b>Servidor Local / Host Wi-Fi</b> muestra estado GPS en vivo y sync (sin descargas). Usá <b>Exportar / Importar</b> para respaldar tu progreso.</div>
        </div>
      </div>
      <div class="hm-keys">
        <div class="hm-krow"><span>Cambiar Vista 2D / 3D</span><kbd>Espacio</kbd></div>
        <div class="hm-krow"><span>Mostrar / ocultar app (global)</span><kbd>Ctrl + Shift + M</kbd></div>
        <div class="hm-krow"><span>Fijar / quitar destino en GTA VI</span><kbd>F / Shift+F</kbd></div>
        <div class="hm-krow"><span>Ocultar / ver ya encontrados</span><kbd>H</kbd></div>
        <div class="hm-krow"><span>Seguir jugador en vivo</span><kbd>G</kbd></div>
        <div class="hm-krow"><span>Centrar en vos / Leonida</span><kbd>C</kbd></div>
        <div class="hm-krow"><span>Abrir / cerrar panel filtros</span><kbd>L</kbd></div>
        <div class="hm-krow"><span>Añadir marcador propio</span><kbd>M</kbd></div>
        <div class="hm-krow"><span>Estela (Shift+clic borra)</span><kbd>T</kbd></div>
        <div class="hm-krow"><span>Alinear al Norte / Guía</span><kbd>N / ?</kbd></div>
      </div>`,
`<div class="hm-title">ℹ️ Leonida Map — Guía Táctil y Gestos</div>
      <button class="hm-close" id="hm-close">×</button>
    </div>
    <div class="hm-body">
      <div class="hm-grid">
        <div class="hm-card">
          <div class="hm-ctitle">🗺️ Mapa 1:1 2D ↔ 3D y Condados</div>
          <div class="hm-ctext">Al acercar el zoom con <b>2 dedos</b> pasa automáticamente de 2D a 3D. Tocá los <b>5 condados arriba</b> para desplegar barrios, ciudades y volar directo.</div>
        </div>
        <div class="hm-card">
          <div class="hm-ctitle">📡 GPS en vivo y Sync con tu PC</div>
          <div class="hm-ctext">Tocá <b>🔄 PC</b> arriba para buscar tu PC en el Wi-Fi, ver tu posición de GTA VI en vivo, cambiar a <b>Día/Noche</b> según el juego y fijar destinos GPS al mapa del juego.</div>
        </div>
        <div class="hm-card">
          <div class="hm-ctitle">🎯 Filtros, Fotos y Notas</div>
          <div class="hm-ctext">Abrí los filtros con <b>☰</b> (o deslizando desde el borde izquierdo). En cada punto podés marcarlo encontrado, guardar notas, adjuntar fotos y usar el botón <b>🎯</b> para ir al más cercano.</div>
        </div>
        <div class="hm-card">
          <div class="hm-ctitle">👆 Gestos para Cerrar Pestañas</div>
          <div class="hm-ctext">Deslizá hacia la <b>izquierda ←</b> en el panel de filtros para cerrarlo, o deslizá hacia <b>abajo ↓</b> en las tarjetas, modales y fotos para cerrarlos rápido sin buscar la <b>×</b>.</div>
        </div>
      </div>
      <div class="hm-keys">
        <div class="hm-krow"><span>Mover el mapa</span><kbd>1 dedo (arrastrar)</kbd></div>
        <div class="hm-krow"><span>Zoom 2D ↔ 3D automático</span><kbd>2 dedos (pellizcar)</kbd></div>
        <div class="hm-krow"><span>Rotar / inclinar cámara 3D</span><kbd>2 dedos (girar)</kbd></div>
        <div class="hm-krow"><span>Abrir panel de filtros (☰)</span><kbd>Deslizar → borde izq.</kbd></div>
        <div class="hm-krow"><span>Cerrar panel de filtros</span><kbd>Deslizar ← en panel</kbd></div>
        <div class="hm-krow"><span>Cerrar tarjeta, guía o foto</span><kbd>Deslizar ↓ o tocar fuera</kbd></div>
        <div class="hm-krow"><span>Cambiar 2D/3D · Centrar · Cercano</span><kbd>Botones 3D · ⌖ · 🎯</kbd></div>
        <div class="hm-krow"><span>Volver / cerrar ventana activa</span><kbd>Botón Atrás Android</kbd></div>
      </div>`,
  'mobile touch help modal'
);
html = html.replace(/Adjuntá una captura o pegala con <b>Ctrl\+V<\/b>/g, 'Tocá <b>Adjuntar captura</b>');

// 11. Wire Mobile drawer toggle, touch swipe gestures, county touch dropdowns, FABs, and Local Update + Sync Modal at end of script
mustReplace(
`</script>
</body>`,
`
// ===== MOBILE UX + LOCAL LAN UPDATER & PROGRESS SYNC =====
(function initMobileAndSync() {
  const menuBtn = document.getElementById('mob-menu-btn');
  const backdrop = document.getElementById('mob-drawer-backdrop');
  const fd = document.getElementById('filter-drawer');
  const setMobDrawer = (open) => {
    if (!fd) return;
    fd.classList.toggle('collapsed', !open);
    backdrop && backdrop.classList.toggle('open', open);
  };
  if (IS_MOBILE_UI) setMobDrawer(false);
  menuBtn && (menuBtn.onclick = () => setMobDrawer(fd.classList.contains('collapsed')));
  backdrop && (backdrop.onclick = () => setMobDrawer(false));
  const fdCloseBtn = document.getElementById('fd-close');
  if (fdCloseBtn) {
    fdCloseBtn.onclick = () => setMobDrawer(false);
  }

  // Touch-friendly county dropdowns (tap to open, tap outside to close)
  document.addEventListener('click', (e) => {
    const cBtn = e.target.closest('.county-item > .nav-tab');
    if (cBtn && IS_MOBILE_UI) {
      const parent = cBtn.parentElement;
      const wasOpen = parent.classList.contains('mob-open');
      document.querySelectorAll('.county-item.mob-open').forEach(el => el.classList.remove('mob-open'));
      if (!wasOpen) {
        parent.classList.add('mob-open');
        e.stopPropagation();
        e.preventDefault();
      }
      return;
    }
    if (!e.target.closest('.county-item')) {
      document.querySelectorAll('.county-item.mob-open').forEach(el => el.classList.remove('mob-open'));
    }
    if (e.target.closest('.cdd-loc')) {
      document.querySelectorAll('.county-item.mob-open').forEach(el => el.classList.remove('mob-open'));
    }
  }, true);

  // Mobile floating action buttons
  const fabView = document.getElementById('mob-fab-view');
  const fabCenter = document.getElementById('mob-fab-center');
  const fabNearest = document.getElementById('mob-fab-nearest');
  const fabHelp = document.getElementById('mob-fab-help');
  fabView && (fabView.onclick = () => {
    const b = document.getElementById('act-view');
    if (b) b.click();
    setTimeout(() => {
      const vt = document.getElementById('act-view-txt')?.textContent || '';
      fabView.textContent = vt.includes('3D') ? '3D' : '2D';
    }, 60);
  });
  fabCenter && (fabCenter.onclick = () => {
    const b = document.getElementById('act-center');
    b && b.click();
  });
  fabNearest && (fabNearest.onclick = () => {
    const b = document.getElementById('btn-nearest-unfound');
    b && b.click();
  });
  fabHelp && (fabHelp.onclick = () => {
    const b = document.getElementById('btn-help');
    b && b.click();
  });

  // Sync & Update Modal
  const syncPill = document.getElementById('sync-pill');
  const modalBg = document.getElementById('sync-modal-bg');
  const smClose = document.getElementById('sm-close');
  const smUrl = document.getElementById('sm-url');
  const smUpdUrl = document.getElementById('sm-upd-url');
  const smUpdKey = document.getElementById('sm-upd-key');
  const smKeyEye = document.getElementById('sm-key-eye');
  const smPing = document.getElementById('sm-ping');
  const smDiscover = document.getElementById('sm-discover');
  const smCheck = document.getElementById('sm-check');
  const smApplyOta = document.getElementById('sm-apply-ota');
  const smApplyApk = document.getElementById('sm-apply-apk');
  const smSyncProg = document.getElementById('sm-sync-prog');
  const smLiveWifi = document.getElementById('sm-live-wifi');
  const smPerfMode = document.getElementById('sm-perf-mode');
  const smLog = document.getElementById('sm-log');
  const smProgWrap = document.getElementById('sm-prog-wrap');
  const smProgBar = document.getElementById('sm-prog-bar');

  if (smUrl) smUrl.value = lanServerUrl;
  if (smUpdUrl) smUpdUrl.value = updServerUrl;
  if (smUpdKey) smUpdKey.value = updApiKey;
  if (smKeyEye && smUpdKey) smKeyEye.onclick = () => { smUpdKey.type = smUpdKey.type === 'password' ? 'text' : 'password'; };
  if (smLiveWifi) smLiveWifi.checked = wifiLiveEnabled;
  if (smPerfMode) {
    smPerfMode.checked = mobileFastMode;
    smPerfMode.onchange = () => {
      mobileFastMode = smPerfMode.checked;
      try { localStorage.setItem('leonida_mobile_fast', mobileFastMode ? '1' : '0'); } catch {}
      renderer.setPixelRatio(Math.min(window.devicePixelRatio || 1, IS_MOBILE_UI ? (mobileFastMode ? 1.0 : 1.18) : 2));
      resizePoiCanvas();
      if (IS_MOBILE_UI && mobileFastMode) bldGroup.visible = false;
      markRenderDirty(1200);
      setLog(mobileFastMode ? '⚡ Modo Ultra-Fluido activado (máximos FPS y menor batería).' : 'Modo Balanceado 3D activado.');
    };
  }

  // If user taps the GPS pill while disconnected, open the PC connection modal directly!
  const livePillBtn = document.getElementById('live-pill');
  if (livePillBtn) {
    const origLiveClick = livePillBtn.onclick;
    livePillBtn.onclick = (e) => {
      if (!player.hasPos && !player.live) {
        refreshLocalInfo();
        modalBg && modalBg.classList.add('open');
        smPing && smPing.click();
        return;
      }
      if (typeof origLiveClick === 'function') origLiveClick.call(livePillBtn, e);
    };
  }

  const setLog = (msg, isErr = false) => {
    if (!smLog) return;
    smLog.textContent = msg;
    smLog.classList.toggle('err', isErr);
  };
  const saveServerUrl = () => {
    const v = (smUrl?.value || '').trim().replace(/[/]+$/, '');
    if (!v) return '';
    lanServerUrl = v;
    try { localStorage.setItem('leonida_lan_server', v); } catch {}
    if (IS_ANDROID && window.LeonidaAndroid.setServerUrl) {
      try { window.LeonidaAndroid.setServerUrl(v); } catch {}
    }
    return v;
  };
  const saveUpdateConfig = () => {
    const u = ((smUpdUrl?.value || '').trim() || saveServerUrl()).replace(/[/]+$/, '');
    const k = (smUpdKey?.value || '').trim();
    updServerUrl = u;
    updApiKey = k;
    try { localStorage.setItem('leonida_upd_url', u); localStorage.setItem('leonida_upd_key', k); } catch {}
    if (IS_ANDROID && window.LeonidaAndroid.setUpdateConfig) {
      try { window.LeonidaAndroid.setUpdateConfig(u, k); } catch {}
    }
    return { base: u, key: k };
  };
  const refreshLocalInfo = () => {
    const locVer = (IS_ANDROID && window.LeonidaAndroid.getLocalDataVersion)
      ? (window.LeonidaAndroid.getLocalDataVersion() || 'Integrada (APK)')
      : (localStorage.getItem('leonida_data_ver') || 'Web local');
    const el = document.getElementById('sm-st-loc');
    if (el) el.textContent = locVer;
  };

  syncPill && (syncPill.onclick = () => {
    refreshLocalInfo();
    modalBg.classList.add('open');
  });
  smClose && (smClose.onclick = () => modalBg.classList.remove('open'));
  modalBg && (modalBg.onclick = e => { if (e.target === modalBg) modalBg.classList.remove('open'); });

  smLiveWifi && (smLiveWifi.onchange = () => {
    wifiLiveEnabled = smLiveWifi.checked;
    try { localStorage.setItem('leonida_wifi_live', wifiLiveEnabled ? '1' : '0'); } catch {}
    saveServerUrl();
    connectLiveFeed();
    setLog(wifiLiveEnabled ? 'GPS en vivo por Wi-Fi activado.' : 'GPS por Wi-Fi pausado (modo 100% offline).');
  });

  window.__onLanServerFound = (url) => {
    if (smDiscover) { smDiscover.disabled = false; smDiscover.textContent = '📡 Buscar PC automáticamente en mi Wi-Fi'; }
    if (url) {
      if (smUrl) smUrl.value = url;
      saveServerUrl();
      setLog('✅ ¡PC encontrada automáticamente en ' + url + '! Conectando GPS...');
      smPing && smPing.click();
    } else {
      setLog('No se encontró ninguna PC con Host Wi-Fi activo en tu red (puerto 8787). Activá "📱 CELU → Iniciar Host Wi-Fi" y abrí el Firewall en tu PC.', true);
    }
  };
  smDiscover && (smDiscover.onclick = () => {
    if (IS_ANDROID && window.LeonidaAndroid && window.LeonidaAndroid.discoverLanServer) {
      smDiscover.disabled = true;
      smDiscover.textContent = '⏳ Buscando PC en tu Wi-Fi...';
      setLog('Escaneando tu red Wi-Fi buscando el Host de Leonida Map (puerto 8787)...');
      window.LeonidaAndroid.discoverLanServer(8787);
    } else {
      setLog('En el navegador web ya estás conectado a ' + location.origin + '.');
    }
  });

  // Automatic silent update check on Android startup + notification banner
  const mobUpdToast = document.getElementById('mob-upd-toast');
  const mutTitle = document.getElementById('mut-title');
  const mutDesc = document.getElementById('mut-desc');
  const mutOpen = document.getElementById('mut-open');
  const mutClose = document.getElementById('mut-close');
  if (mutOpen) mutOpen.onclick = () => {
    mobUpdToast && mobUpdToast.classList.remove('show');
    refreshLocalInfo();
    modalBg && modalBg.classList.add('open');
    setTimeout(() => smCheck && smCheck.click(), 120);
  };
  if (mutClose) mutClose.onclick = () => mobUpdToast && mobUpdToast.classList.remove('show');

  setTimeout(async () => {
    try {
      const m = await updGetJson('/api/manifest?refresh=1');
      if (!m || !m.data_version) return;
      const locVer = (IS_ANDROID && window.LeonidaAndroid.getLocalDataVersion)
        ? (window.LeonidaAndroid.getLocalDataVersion() || '')
        : (localStorage.getItem('leonida_data_ver') || '');
      const seenApkSha = localStorage.getItem('leonida_apk_sha') || '';
      const apkNew = !!(m.android_apk && m.android_apk.sha256 && seenApkSha && seenApkSha !== m.android_apk.sha256);
      if (m.android_apk && m.android_apk.sha256 && !seenApkSha) {
        try { localStorage.setItem('leonida_apk_sha', m.android_apk.sha256); } catch {}
      }
      const dataNew = locVer !== m.data_version;
      if (dataNew || apkNew) {
        syncPill && syncPill.classList.add('has-upd');
        if (mobUpdToast && mutTitle && mutDesc) {
          mutTitle.textContent = apkNew ? '🔔 ¡Nueva versión del APK lista!' : (m.cloud ? '🔔 ¡Actualización disponible (Cloud)!' : '🔔 ¡Actualización lista en tu PC!');
          mutDesc.textContent = apkNew
            ? 'Hay un nuevo APK y datos actualizados (' + (m.pois_count || 0) + ' POIs) disponibles.'
            : 'Hay nuevos datos, claves o mejoras de interfaz (' + (m.pois_count || 0) + ' POIs).';
          mobUpdToast.classList.add('show');
        }
      }
    } catch {}
  }, 2600);

  smPing && (smPing.onclick = async () => {
    const base = saveServerUrl();
    setLog('Probando conexión con ' + base + '...');
    try {
      const r = await lanGetJson('/api/ping');
      document.getElementById('sm-st-srv').textContent = r.ok ? '✅ Conectado' : '⚠️ Respuesta inválida';
      setLog('Conectado a ' + (r.server_url || base) + (r.live ? ' · 🟢 GTA VI EN VIVO' : (r.hasPos ? ' · Última posición lista' : ' · Esperando que abras GTA VI')));
      if (wifiLiveEnabled) connectLiveFeed();
    } catch (e) {
      document.getElementById('sm-st-srv').textContent = '❌ Sin respuesta';
      setLog('No se pudo conectar con ' + base + '. Verificá: 1) Mismo Wi-Fi que tu PC, 2) "Leonida Local Server" abierto, 3) Puerto 8787 habilitado en el Firewall de Windows.', true);
    }
  });

  let lastManifest = null;
  smCheck && (smCheck.onclick = async () => {
    const { base } = saveUpdateConfig();
    setLog('Consultando manifiesto en ' + base + '...');
    try {
      const m = await updGetJson('/api/manifest?refresh=1');
      lastManifest = m;
      document.getElementById('sm-st-srv').textContent = m.cloud ? '☁️ Cloudflare OK' : '✅ Conectado';
      document.getElementById('sm-st-rem').textContent = (m.data_version || '—') + ' (' + (m.pois_count || 0) + ' POIs)';
      const locVer = (IS_ANDROID && window.LeonidaAndroid.getLocalDataVersion)
        ? window.LeonidaAndroid.getLocalDataVersion()
        : (localStorage.getItem('leonida_data_ver') || '');
      const needsOta = locVer !== m.data_version;
      document.getElementById('sm-st-diff').textContent = needsOta ? ('Disponible (' + m.data_files_count + ' archivos)') : 'Al día ✅';
      smApplyOta.style.display = 'block';
      if (m.android_apk) smApplyApk.style.display = 'block';
      if (needsOta) {
        syncPill && syncPill.classList.add('has-upd');
        setLog('Hay una versión nueva lista (' + m.data_version + '). Tocá "Actualizar Mapa, Fotos e Interfaz".');
      } else {
        syncPill && syncPill.classList.remove('has-upd');
        setLog('Tus datos y fotos ya están al día (podés forzar sincronización igual).');
      }
    } catch (e) {
      document.getElementById('sm-st-srv').textContent = '❌ Sin conexión / Clave';
      setLog('Error conectando a ' + base + ' (revisá URL y clave privada): ' + e.message, true);
    }
  });

  window.__onAndroidUpdateProgress = (pct, msg, done, isErr) => {
    if (smProgWrap) smProgWrap.style.display = 'block';
    if (smProgBar) smProgBar.style.width = Math.max(0, Math.min(100, pct)) + '%';
    setLog(msg, !!isErr);
    if (done && !isErr) {
      syncPill && syncPill.classList.remove('has-upd');
      setTimeout(() => location.reload(), 900);
    }
  };

  smApplyOta && (smApplyOta.onclick = () => {
    const { base, key } = saveUpdateConfig();
    if (IS_ANDROID && window.LeonidaAndroid.startOtaUpdateWithKey) {
      if (smProgWrap) smProgWrap.style.display = 'block';
      if (smProgBar) smProgBar.style.width = '5%';
      setLog('Iniciando actualización OTA desde ' + base + '...');
      window.LeonidaAndroid.startOtaUpdateWithKey(base, key);
    } else {
      if (lastManifest?.data_version) localStorage.setItem('leonida_data_ver', lastManifest.data_version);
      setLog('Recargando versión más reciente...');
      setTimeout(() => location.reload(), 400);
    }
  });

  smApplyApk && (smApplyApk.onclick = () => {
    const { base, key } = saveUpdateConfig();
    if (lastManifest && lastManifest.android_apk && lastManifest.android_apk.sha256) {
      try { localStorage.setItem('leonida_apk_sha', lastManifest.android_apk.sha256); } catch {}
    }
    if (IS_ANDROID && window.LeonidaAndroid.downloadAndInstallApkWithKey) {
      if (smProgWrap) smProgWrap.style.display = 'block';
      if (smProgBar) smProgBar.style.width = '5%';
      setLog('Descargando APK actualizado desde ' + base + '...');
      window.LeonidaAndroid.downloadAndInstallApkWithKey(base + '/download/android', key);
    } else {
      const q = key ? ('?key=' + encodeURIComponent(key)) : '';
      window.open(base + '/download/android' + q, '_blank');
    }
  });

  smSyncProg && (smSyncProg.onclick = async () => {
    const base = saveServerUrl();
    setLog('Sincronizando progreso PC ↔ Teléfono...');
    try {
      const payload = {
        mode: 'merge',
        found: [...foundSet],
        notes: userNotes || {},
        markers: customMarkers || [],
      };
      const merged = await lanPostJson('/api/progress', payload);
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
        setLog('✅ Progreso sincronizado: ' + foundSet.size + ' encontrados · ' + Object.keys(userNotes).length + ' notas.');
      } else {
        setLog('Error al sincronizar: ' + (merged.error || 'desconocido'), true);
      }
    } catch (e) {
      setLog('No se pudo sincronizar con ' + base + ': ' + e.message, true);
    }
  });

  // ===== MOBILE TOUCH SWIPE GESTURES (close drawers/cards/modals naturally) =====
  if (IS_MOBILE_UI) {
    // 1. Swipe LEFT on #filter-drawer to close it
    if (fd) {
      let sx = 0, sy = 0, tracking = false;
      fd.addEventListener('touchstart', (e) => {
        if (e.touches.length !== 1) { tracking = false; return; }
        sx = e.touches[0].clientX;
        sy = e.touches[0].clientY;
        tracking = true;
      }, { passive: true });
      fd.addEventListener('touchend', (e) => {
        if (!tracking || !e.changedTouches.length) return;
        tracking = false;
        const dx = e.changedTouches[0].clientX - sx;
        const dy = e.changedTouches[0].clientY - sy;
        if (dx < -55 && Math.abs(dx) > Math.abs(dy) * 1.25) {
          setMobDrawer(false);
        }
      }, { passive: true });
    }

    // 2. Edge swipe RIGHT from left edge (<26px) to open #filter-drawer
    let edgeSx = 0, edgeSy = 0, edgeTrack = false;
    document.addEventListener('touchstart', (e) => {
      if (e.touches.length !== 1) { edgeTrack = false; return; }
      const t = e.touches[0];
      const hm = document.getElementById('help-modal-bg');
      const lb = document.getElementById('photo-lightbox');
      const anyModalOpen = (modalBg && modalBg.classList.contains('open'))
        || (hm && hm.classList.contains('open'))
        || (lb && lb.classList.contains('open'));
      if (!anyModalOpen && fd && fd.classList.contains('collapsed') && t.clientX <= 26) {
        edgeSx = t.clientX;
        edgeSy = t.clientY;
        edgeTrack = true;
      } else {
        edgeTrack = false;
      }
    }, { passive: true });
    document.addEventListener('touchend', (e) => {
      if (!edgeTrack || !e.changedTouches.length) return;
      edgeTrack = false;
      const dx = e.changedTouches[0].clientX - edgeSx;
      const dy = e.changedTouches[0].clientY - edgeSy;
      if (dx > 55 && Math.abs(dx) > Math.abs(dy) * 1.35) {
        setMobDrawer(true);
      }
    }, { passive: true });

    // 3. Helper: swipe DOWN to close bottom-sheet / modals / lightbox
    const attachSwipeDownClose = (panelEl, closeFn, threshold = 58) => {
      if (!panelEl) return;
      let sx = 0, sy = 0, canSwipe = false;
      panelEl.addEventListener('touchstart', (e) => {
        if (e.touches.length !== 1) { canSwipe = false; return; }
        sx = e.touches[0].clientX;
        sy = e.touches[0].clientY;
        const onHead = !!e.target.closest('.ic-head, .hm-head, .sm-head');
        canSwipe = onHead || panelEl.scrollTop <= 2;
      }, { passive: true });
      panelEl.addEventListener('touchend', (e) => {
        if (!canSwipe || !e.changedTouches.length) return;
        canSwipe = false;
        const dx = e.changedTouches[0].clientX - sx;
        const dy = e.changedTouches[0].clientY - sy;
        if (dy > threshold && Math.abs(dy) > Math.abs(dx) * 1.25) {
          closeFn();
        }
      }, { passive: true });
    };

    const ic = document.getElementById('info-card');
    attachSwipeDownClose(ic, () => {
      const btn = document.getElementById('ic-close');
      if (btn) btn.click();
      else if (ic) ic.style.display = 'none';
    }, 55);

    const hm = document.getElementById('help-modal');
    const hmBg = document.getElementById('help-modal-bg');
    attachSwipeDownClose(hm, () => {
      const btn = document.getElementById('hm-close');
      if (btn) btn.click();
      else if (hmBg) hmBg.classList.remove('open');
    }, 62);

    const sm = document.getElementById('sync-modal');
    attachSwipeDownClose(sm, () => modalBg && modalBg.classList.remove('open'), 62);

    const lb = document.getElementById('photo-lightbox');
    attachSwipeDownClose(lb, () => lb && lb.classList.remove('open'), 50);
  }
})();
</script>
</body>`,
  'mobile & sync script'
);

fs.writeFileSync(DST, html, 'utf8');
console.log('Generated Android Mobile UI:', DST, 'size:', Buffer.byteLength(html, 'utf8'), 'bytes');
