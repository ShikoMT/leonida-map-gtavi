<div align="center">

<img src="docs/img/logo_animado.gif" alt="Leonida Map Logo" width="100%" />

# Leonida Map — Mapa Interactivo 3D de GTA VI

**Mapa interactivo 1:1 de Leonida en 2D y 3D con rastreo GPS en vivo, waypoints bidireccionales, reloj Día/Noche sincronizado con el juego, 4.926 ubicaciones, 331 fotos oficiales de referencia y 25 claves de cajas fuertes y puertas.**

[![Web Leonida Map](https://img.shields.io/badge/🌐_Web_Leonida_Map-FF4D94?style=for-the-badge)](https://shikomt.github.io/leonida-map-gtavi/?lang=en)
[![Plataforma Windows](https://img.shields.io/badge/Windows-Rust%20%2B%20Tauri%20(~9%20MB)-00E5FF?style=for-the-badge&logo=rust&logoColor=white)](#-instalación-en-windows-app-nativa-rust)
[![Plataforma Android](https://img.shields.io/badge/Android-APK%20100%25%20Offline-34D399?style=for-the-badge&logo=android&logoColor=white)](#-instalación-en-android-y-conexión-wi-fi-con-tu-pc)
[![POIs](https://img.shields.io/badge/Ubicaciones-4.926%20POIs-F05A94?style=for-the-badge)](#-recorrido-visual-por-cada-función)
[![Mod VISE](https://img.shields.io/badge/Mod%20GTA%20VI-VISE%20Luau%20Incluido-A78BFA?style=for-the-badge)](#-mod-de-gta-vi-vise--qué-hace-y-cómo-instalarlo)
[![Ko-fi](https://img.shields.io/badge/Ko--fi-Apoyá%20el%20proyecto-FF5E5B?style=for-the-badge&logo=ko-fi&logoColor=white)](https://ko-fi.com/O4E22CKP3T)

[🌐 Web Leonida Map](https://shikomt.github.io/leonida-map-gtavi/?lang=en) · [🚀 Descargar última versión (Releases)](../../releases/latest) · [🧩 Mod de GTA VI (`leonida_tracker.luau`)](mod/leonida_tracker.luau) · [📖 Guía del Mod](mod/INSTALACION.md)

</div>

---

## 📋 Resumen Rápido

| Característica | Detalle |
| :--- | :--- |
| 🗺️ **Motor 2D ↔ 3D 1:1** | Vista cenital clásica de pausa que se inclina automáticamente en **3D real con edificios, relieve, calles con nombre y los 5 condados** al hacer zoom. |
| 🌗 **Ciclo Día / Noche Automático** | Cambia la iluminación, el cielo y los edificios según la **hora real dentro de GTA VI** (o tu reloj de Windows si el juego está cerrado). |
| 📍 **4.926 Ubicaciones Categorizadas** | Vehículos únicos (incluidos 12 Contenedores SCOOP), armas, animales legendarios, pesca, cajas fuertes, guaridas, tiendas, secretos, perdibles por capítulo y todos los locales de Leonida. |
| 🔑 **25 Claves Oficiales** | Códigos de cajas fuertes, puertas con teclado y garajes bloqueados con botón de **copiado en 1 clic** y filtro dedicado `🔑 Con Clave`. |
| 📸 **331 Renders Oficiales + Capturas** | Fotos oficiales de referencia de cada arma, vehículo, animal y pez, más la opción de pegar tus propias capturas con **`Ctrl+V`**. |
| 📡 **GPS en Vivo + Waypoints 2-Way** | Con el mod [`leonida_tracker.luau`](mod/leonida_tracker.luau) ves tu flecha en tiempo real, sincronizás destinos en el mapa del juego y recibís alertas de **Radar de Proximidad (220 m)**. |
| 🪟 **Overlay Flotante (1 monitor)** | Apretá **`Ctrl+Shift+M`** en Windows para dejar el mapa siempre arriba con control de transparencia mientras jugás. |
| 📱 **Android Offline + Host Wi-Fi** | APK nativo 100% offline con **Modo Ultra-Fluido**, Host Wi-Fi integrado en la app de PC, botón de **Firewall en 1 clic** y avisos automáticos de actualización. |

---

## 📸 Recorrido Visual por Cada Función

### 1. Vista 3D Nocturna, Ciclo Día/Noche y Claves de Cajas Fuertes
Al acercarte, el mapa transiciona suavemente a **3D con volumetría de edificios**. Cuando anochece en el juego, toda la paleta pasa a modo nocturno Vice City automáticamente. Cada caja fuerte, puerta o garaje con código muestra un banner resaltado en verde listo para copiar en 1 clic.

<p align="center">
  <img src="docs/img/shot_3d_night_code.png" alt="Vista 3D nocturna con tarjeta de clave de caja fuerte" width="100%" />
</p>

---

### 2. Vista 3D Diurna, Marcadores Oficiales y Waypoints Bidireccionales
Fijá un destino desde cualquier tarjeta del mapa interactivo con **🎯 Fijar Destino en el Juego** y el GPS oficial de GTA VI traza la ruta instantáneamente. También funciona al revés: si ponés un marcador en el mapa de pausa de GTA VI, aparece al toque en Leonida Map.

<p align="center">
  <img src="docs/img/shot_3d_day.png" alt="Vista 3D diurna con calles, edificios e íconos oficiales" width="100%" />
</p>

---

### 3. Mapa 2D Completo, Fronteras de los 5 Condados y Menú por Zona
Incluye las fronteras oficiales de los **5 condados de Leonida** (Vice-Dale, Kelly, Leonard, Lummox y Mariana). Al pasar el cursor por cualquier condado en la barra superior, se despliegan sus ciudades y puntos clave para volar directo con un clic.

<p align="center">
  <img src="docs/img/shot_2d_counties.png" alt="Mapa 2D con divisiones de los 5 condados de Leonida" width="100%" />
</p>

---

### 4. Filtros Inteligentes: Legendarios, Perdibles por Capítulo, Vehículos por Método y Armas
Cada categoría despliega subfiltros dinámicos solo cuando la activás para mantener la pantalla limpia:
- **🐾 8 Animales Legendarios** y especies de caza/pesca filtrables individualmente.
- **🚗 191 Vehículos Únicos** separados por cómo se obtienen (`🟡 Guarida`, `🔐 Garaje`, `🔵 Zona`, `🏁 Misión`), con coordenadas verificadas.
- **⚠️ 25 Perdibles por Capítulo** (`Prólogo` a `Cap. 5`) para no dejar pasar armas ni eventos únicos en tu partida.
- **✅ Progreso Guardado:** marcá lo que ya encontraste para ocultarlo automáticamente (con botón para volver a verlo cuando quieras).

<p align="center">
  <img src="docs/img/shot_legendary.png" alt="Subfiltros de animales legendarios, vehículos y coleccionables" width="100%" />
</p>

---

### 5. 331 Fotos Oficiales de Referencia + Tus Propias Capturas
Cada arma única, vehículo especial, animal legendario o pez muestra su render oficial de estudio para que reconozcas exactamente qué estás buscando. Además podés sumar o reemplazar la foto de cualquier punto pegando una captura del juego con **`Ctrl+V`**.

| Arma Especial | Vehículo Único | Vehículo de Colección | Fauna de Leonida | Fauna Legendaria | Pesca |
| :---: | :---: | :---: | :---: | :---: | :---: |
| <img src="docs/img/ref_1.jpg" width="135" /> | <img src="docs/img/ref_2.jpg" width="135" /> | <img src="docs/img/ref_3.jpg" width="135" /> | <img src="docs/img/ref_4.jpg" width="135" /> | <img src="docs/img/ref_5.jpg" width="135" /> | <img src="docs/img/ref_6.jpg" width="135" /> |

---

### 6. App Nativa para Android (100% Offline, Ultra-Fluida y Conectada a tu PC por Wi-Fi)
Pensada para usar el celular como **segunda pantalla en vivo** mientras jugás en la PC, o para explorar el mapa completo sin conexión:
- **Rendimiento optimizado:** aceleración por hardware, throttler inteligente en reposo y botón **⚡ Modo Ultra-Fluido** para máxima suavidad.
- **Tarjeta deslizable (Bottom-Sheet):** muestra descripción natural, foto oficial, clave copiable y botón de **🎯 Fijar Destino en el Juego** desde el teléfono.
- **Conexión Wi-Fi y Updates automáticos:** detecta tu PC en la red en 1 toque (`🔎 Buscar PC`) y te avisa automáticamente cuando sale una nueva versión de datos o APK.

<table>
  <tr>
    <td align="center" width="33%">
      <img src="docs/img/shot_mobile_night.png" alt="Android vista nocturna y barra táctil" width="100%" /><br/>
      <sub><b>Vista táctil móvil</b> con selector de condados y aviso de actualización</sub>
    </td>
    <td align="center" width="33%">
      <img src="docs/img/shot_mobile_card.png" alt="Tarjeta inferior en Android" width="100%" /><br/>
      <sub><b>Bottom-Sheet táctil</b> con foto oficial, guía clara y botón de progreso</sub>
    </td>
    <td align="center" width="33%">
      <img src="docs/img/shot_mobile_sync.png" alt="Modal de sincronización PC y actualizaciones" width="100%" /><br/>
      <sub><b>Sincronización LAN / Cloud</b> con búsqueda automática de PC y updates OTA</sub>
    </td>
  </tr>
</table>

---

## 🧩 Mod de GTA VI (VISE) — Qué Hace y Cómo Instalarlo

El mod incluido en **[`mod/leonida_tracker.luau`](mod/leonida_tracker.luau)** es un script liviano en Luau para **VISE** que conecta tu partida de GTA VI con Leonida Map (tanto en la app de Windows como en tu celular Android por Wi-Fi).

### ¿Qué sincroniza en tiempo real?
1. **Posición y dirección del jugador (`LEONIDA_POS`)** cada `100 ms`: mueve tu flecha en vivo sobre el mapa 2D/3D y activa el **Radar de Proximidad (220 m)** cuando pasás cerca de coleccionables o secretos.
2. **Waypoints bidireccionales (`LEONIDA_WP` + `leonida_waypoint_cmd.luau`)**:
   - Si fijás un destino en Leonida Map (PC o Android), el mod dispara un hot-reload limpio que marca ese punto en el GPS del juego.
   - Si marcás un punto en el mapa de pausa del juego, aparece instantáneamente en Leonida Map.
3. **Reloj oficial del juego (`LEONIDA_TIME`)**: sincroniza la hora interna de Leonida para cambiar automáticamente la paleta de Día, Atardecer y Noche del mapa 3D.

### Opción 1: Instalación Automática en 1 Clic (Recomendada)
1. Abrí **`Leonida Map - Mapa Interactivo.exe`** en Windows.
2. Hacé clic en el botón **`MOD`** en la barra superior.
3. La app detecta automáticamente tu carpeta de GTA VI (`vodka-win64`). Si la tenés en otro disco, elegila con **Elegir carpeta**.
4. Presioná **`Instalar Mod`**. La app copia `leonida_tracker.luau`, habilita `enable_luau_watch = true` en `vise.ini` y deja todo listo.
5. Para sacarlo en cualquier momento, hacé clic en **`Desinstalar Mod`**.

### Opción 2: Instalación Manual
1. Descargá el archivo **[`mod/leonida_tracker.luau`](mod/leonida_tracker.luau)** desde este repositorio.
2. Copialo dentro de la carpeta `scripts` de VISE en tu instalación de GTA VI:
   ```text
   <Carpeta de GTA VI>\vodka-win64\scripts\leonida_tracker.luau
   ```
3. Abrí `<Carpeta de GTA VI>\vodka-win64\vise.ini` con el Bloc de notas y asegurate de tener habilitada la recarga automática de scripts Luau (necesaria para enviar destinos desde el mapa al juego):
   ```ini
   enable_luau_watch = true
   ```
4. Iniciá GTA VI. Cuando cargue la partida, el badge **`EN VIVO`** en la barra superior de Leonida Map se pondrá en verde automáticamente.

> 📖 Para detalles avanzados, verificación de `vise.log` y solución de problemas, consultá **[`mod/INSTALACION.md`](mod/INSTALACION.md)**.

---

## 💻 Instalación en Windows (App Nativa Rust)

1. Descargá el instalador **`LeonidaMap-Setup.exe`** (`45 MB`) desde la **[Página de Presentación](https://shikomt.github.io/leonida-map-gtavi/)** o desde **[Releases](../../releases/latest)**.
2. Ejecutalo (`Siguiente → Instalar`): instala el programa en tu usuario sin pedir permisos de administrador, crea automáticamente el **acceso directo en el Escritorio y Menú Inicio**, y ya incluye el mapa 3D completo, las 331 fotos oficiales y las actualizaciones configuradas.
3. **Atajos útiles:**
   - **`Ctrl + Shift + M`**: activa/desactiva el modo **Ventana Flotante** sobre el juego (con slider de transparencia para jugar en 1 solo monitor).
   - **`Ctrl + V`** sobre una tarjeta abierta: pega una captura del portapapeles como foto de referencia de ese punto.
   - **Botón `ℹ️ Guía`**: muestra todas las funciones y atajos directamente dentro de la app.
   - **Botón `🔄`**: busca y descarga actualizaciones nuevas de datos (`pois.json`, fotos, claves) o nuevas versiones del ejecutable.

---

## 📱 Instalación en Android y Conexión Wi-Fi con tu PC

1. Descargá **`LeonidaMap-Android.apk`** en tu teléfono desde **[Releases](../../releases/latest)** e instalalo (habilitá *"Instalar apps desconocidas"* si Android lo solicita).
2. La app funciona **100% offline** con el mapa 3D completo, los 4.926 POIs, las 331 fotos oficiales y las 25 claves integradas.
3. **Para ver tu GPS de GTA VI en vivo en el celular (misma red Wi-Fi):**
   - En la app de **Windows**, hacé clic en el botón **`📱 CELU`** en la barra superior.
   - Presioná **`Iniciar Host Wi-Fi`** (puerto `8787`) y, la primera vez, hacé clic en **`🛡️ Abrir Firewall (1 clic)`** para permitir la conexión local de Windows.
   - En el **celular**, tocá el botón **`🔄 PC`** → **`🔎 Buscar PC en Wi-Fi`** (o ingresá la IP local que te muestra la app de Windows). ¡Listo! Vas a ver tu posición de GTA VI en tiempo real en el teléfono y vas a poder fijar destinos en el juego desde la pantalla táctil.

---

## 📊 Comparativa de Plataformas

| Función | 💻 Windows (Rust + Tauri) | 📱 Android (APK Nativo) |
| :--- | :---: | :---: |
| Mapa 1:1 2D ↔ 3D + 5 Condados | ✅ | ✅ |
| 4.926 POIs + 25 Claves + 331 Renders | ✅ | ✅ (100% Offline) |
| Ciclo Día / Noche + Reloj del Juego | ✅ | ✅ (vía Wi-Fi) |
| GPS en Vivo + Radar 220 m + Waypoints | ✅ (Directo) | ✅ (vía Host Wi-Fi) |
| Instalador 1-Clic del Mod VISE | ✅ | — |
| Ventana Flotante Transparente (`Ctrl+Shift+M`) | ✅ | — |
| Host Wi-Fi Integrado + Botón Firewall | ✅ | — |
| Modo Ultra-Fluido + Bottom-Sheet Táctil | — | ✅ |
| Notificaciones Automáticas de Update | ✅ | ✅ |

---

## 📂 Estructura del Repositorio

```text
leonida-map-gtavi/
├── README.md                              # Esta documentación visual completa
├── mod/                                   # Mod oficial de VISE para GTA VI
│   ├── leonida_tracker.luau               # Script Luau (GPS + Waypoints + Reloj in-game)
│   └── INSTALACION.md                     # Guía paso a paso (1 clic y manual)
├── docs/                                  # Página de presentación animada (GitHub Pages ready)
│   ├── index.html
│   └── img/                               # Logo + capturas reales (PC/Android) + renders oficiales
├── data/                                  # Base de datos del mapa (sin binarios pesados)
│   ├── pois.json                          # 4.926 POIs categorizados + 25 claves oficiales
│   ├── manifest.json                      # Configuración de grilla, altura y capas 3D
│   ├── labels_es.json                     # Etiquetas en español de barrios y zonas
│   ├── streets.json                       # Calles con nombre
│   ├── county_borders.json                # Polígonos de los 5 condados
│   ├── icons/                             # Íconos oficiales del juego + leonida_logo.png
│   └── refs/                              # 331 renders oficiales de referencia
└── src/                                   # Código fuente organizado por plataforma
    ├── desktop/
    │   ├── main.rs                        # Backend nativo en Rust (Tauri, Host Wi-Fi, VISE, Firewall)
    │   ├── tauri.conf.json                # Configuración de ventana e íconos
    │   └── generar_ui_tauri.js            # Generador de UI de escritorio
    ├── android/
    │   ├── MainActivity.java              # Wrapper Android nativo (puente HTTP/Wi-Fi, OTA APK)
    │   ├── AndroidManifest.xml            # Permisos y configuración Android
    │   └── generar_ui_android.js          # Generador de UI táctil + Modo Ultra-Fluido
    └── server/
        ├── local_server.js                # Servidor LAN standalone en Node.js (puerto 8787)
        └── cloudflare_worker.js           # Proxy privado gratuito para updates OTA
```

---

## ☕ Apoyá el Proyecto

Leonida Map es y va a seguir siendo **gratis**, sin funciones pagas. Si te sirve y querés apoyar el desarrollo, podés invitarme un café en Ko-fi. ¡Gracias! 💜

<a href="https://ko-fi.com/O4E22CKP3T" target="_blank"><img src="https://ko-fi.com/img/githubbutton_sm.svg" alt="Apoyame en Ko-fi" /></a>

---

<div align="center">
<sub>Hecho por <b>ShikoMT</b> · Proyecto comunitario de mapa interactivo para GTA VI (Leonida). Los binarios compilados (<code>.exe</code> y <code>.apk</code>) se publican automáticamente en <a href="../../releases/latest">GitHub Releases</a>.</sub>
</div>
