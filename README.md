<div align="center">

<img src="docs/img/logo_animado.gif" alt="Leonida Map Logo" width="100%" />

# Leonida Map — Mapa Interactivo 3D de GTA VI

**Mapa interactivo de Leonida en 2D y 3D con rastreo GPS en vivo, waypoints bidireccionales, reloj Día/Noche sincronizado con el juego, 4.926 ubicaciones, 331 fotos de referencia y 25 claves de cajas fuertes y puertas.**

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
| 🗺️ **Motor 2D ↔ 3D** | Vista cenital clásica de pausa que se inclina automáticamente en **3D real con edificios, relieve, calles con nombre y los 5 condados** al hacer zoom. |
| 🌗 **Ciclo Día / Noche Automático** | Cambia la iluminación, el cielo y los edificios según la **hora real dentro de GTA VI** (o tu reloj de Windows si el juego está cerrado). |
| 📍 **4.926 Ubicaciones Categorizadas** | Vehículos únicos (incluidos 12 Contenedores SCOOP), armas, animales legendarios, pesca, cajas fuertes, guaridas, tiendas, secretos, perdibles por capítulo y todos los locales de Leonida. |
| 🔑 **25 Claves** | Códigos de cajas fuertes, puertas con teclado y garajes bloqueados con botón de **copiado en 1 clic** y subfiltro `Con clave`. |
| 📸 **331 Fotos de Referencia + Capturas** | Fotos de referencia de cada arma, vehículo, animal y pez, más la opción de pegar tus propias capturas con **`Ctrl+V`**. |
| 📲 **Leonida Map en el Teléfono del Juego** *(nuevo en 1.8.0)* | Una app dentro del iFruit del personaje: secretos cerca tuyo, GPS en un toque, Ruta del Portal y todo sincronizado con el mapa de la PC. |
| 📡 **GPS en Vivo + Waypoints 2-Way** | Con el mod [`leonida_tracker.luau`](mod/leonida_tracker.luau) ves tu flecha en tiempo real, sincronizás destinos en el mapa del juego y recibís alertas de **Radar de Proximidad (220 m)**. |
| 🪟 **Ventana Flotante (1 monitor)** | Botón en la barra lateral o **`Ctrl+Shift+M`** para dejar el mapa siempre arriba con control de transparencia mientras jugás. |
| 🌎 **Español e Inglés** | Toda la interfaz en los dos idiomas, con la misma estética minimalista y sin emojis en PC y Android. |
| 📱 **Android Offline + Host Wi-Fi** | APK nativo 100% offline, Host Wi-Fi integrado en la app de PC, botón de **Firewall en 1 clic** y avisos automáticos de actualización. |

---

## 🆕 Novedades de la 1.8.0

### Leonida Map dentro del teléfono del juego
Una app **Leonida Map** en el iFruit del personaje, dibujada en la pantalla real del teléfono. Muestra los secretos más cercanos con su ícono y distancia, pone cualquier punto en el GPS, guía la **Ruta del Portal** paso a paso y te deja marcar lo que encontrás sin salir del juego. Lo que marcás en el teléfono aparece al instante en la PC, y al revés.

<table>
  <tr>
    <td align="center" width="50%">
      <img src="docs/img/v3_telefono.jpg" alt="La app Leonida Map abierta en el teléfono del juego" width="100%" /><br/>
      <sub><b>Cerca tuyo</b>, Ruta del Portal y Categorías</sub>
    </td>
    <td align="center" width="50%">
      <img src="docs/img/v3_telefono_icono.jpg" alt="El ícono de Leonida Map en el iFruit" width="100%" /><br/>
      <sub>El ícono de <b>Leonida Map</b> en el iFruit</sub>
    </td>
  </tr>
</table>

Los avisos de cercanía ahora son una tarjetita chica y discreta a la derecha de la pantalla, con un solo aviso por vez. Se pueden pasar al cartel del juego o apagar desde **Ajustes** en el teléfono.

<p align="center">
  <img src="docs/img/v3_aviso.jpg" alt="Avisos sutiles de cercanía y llegada" width="60%" />
</p>

### Ventana «Juego y mods» y botón Jugar
Todo lo del juego en una sola ventana con pestañas: **Juego** (carpeta, qué abre el botón Jugar y requisitos), **Mapa en vivo** y **App del teléfono**, cada una instalable por separado. El botón **Jugar** queda abajo a la izquierda, chico, y se despliega al pasar el mouse con el estado del mod y una tuerquita para configurarlo.

<table>
  <tr>
    <td align="center" width="50%">
      <img src="docs/img/v3_mod_telefono.jpg" alt="Pestaña App del teléfono en la ventana Juego y mods" width="100%" />
    </td>
    <td align="center" width="50%">
      <img src="docs/img/v3_mod_juego.jpg" alt="Pestaña Juego con la carpeta, el programa de Jugar y los requisitos" width="100%" />
    </td>
  </tr>
</table>

<p align="center">
  <img src="docs/img/v3_app.jpg" alt="Leonida Map 1.8.0: barra superior simétrica, Jugar abajo a la izquierda y estado del juego abajo a la derecha" width="100%" />
</p>

---

## 📸 Recorrido Visual por Cada Función

> Capturas reales de la versión actual (interfaz nueva, sin emojis, en español e inglés).

### 1. GPS en Vivo y Destinos en 3D
Fijá un destino en el mapa y aparece al instante en el GPS de GTA VI. Si lo marcás dentro del juego, también se dibuja en Leonida Map, con una línea de luz para encontrarlo en 3D. Al acercarte, la vista pasa sola de 2D a 3D con los edificios reales.

<p align="center">
  <img src="docs/img/v2_gps.jpg" alt="Destino fijado en 3D con la ficha de una joyería y su clave" width="100%" />
</p>

---

### 2. Los 5 Condados, a un Clic
Vista 2D completa de Leonida con los límites de **Vice-Dale, Kelly, Lummox, Leonard y Mariana**. Pasá el cursor por un condado en la barra de arriba para saltar directo a cualquier ciudad, isla o barrio.

<p align="center">
  <img src="docs/img/v2_condados.jpg" alt="Mapa 2D con el menú del condado de Vice-Dale" width="100%" />
</p>

---

### 3. Filtros para No Perderte Nada
Cada categoría muestra sus subfiltros solo cuando la activás, con contador de progreso:
- **8 animales legendarios**, pesca y caza.
- **191 vehículos únicos** separados por cómo se obtienen (guarida, garaje, zona, misión).
- **25 perdibles por capítulo** (Prólogo a Cap. 5).
- Botón **Más cercano sin encontrar** y opción para **ocultar lo que ya encontraste** (`H`).
- Botón **Capas** para mostrar u ocultar edificios, calles, nombres y límites.

<p align="center">
  <img src="docs/img/v2_filtros.jpg" alt="Panel de filtros con subfiltros y progreso" width="100%" />
</p>

---

### 4. Fichas con Foto y Claves
Cada lugar tiene su ficha con su foto de referencia, qué podés hacer ahí y, si tiene, la **clave de la caja fuerte o la puerta lista para copiar**. Podés sumar tu propia captura con **`Ctrl+V`** y anotar recordatorios.

<p align="center">
  <img src="docs/img/v2_ficha.jpg" alt="Ficha de la pantera legendaria con su foto, de noche" width="100%" />
</p>

| Arma Especial | Vehículo Único | Vehículo de Colección | Fauna de Leonida | Fauna Legendaria | Pesca |
| :---: | :---: | :---: | :---: | :---: | :---: |
| <img src="docs/img/ref_1.jpg" width="135" /> | <img src="docs/img/ref_2.jpg" width="135" /> | <img src="docs/img/ref_3.jpg" width="135" /> | <img src="docs/img/ref_4.jpg" width="135" /> | <img src="docs/img/ref_5.jpg" width="135" /> | <img src="docs/img/ref_6.jpg" width="135" /> |

---

### 5. Configuración Nueva (Español / English)
Idioma, actualizaciones y conexión con el celular en una sola ventana. **Toda la app está traducida al inglés.**

<table>
  <tr>
    <td align="center" width="50%">
      <img src="docs/img/v2_config.jpg" alt="Ventana de Configuración en español" width="100%" /><br/>
      <sub><b>Configuración</b> en español</sub>
    </td>
    <td align="center" width="50%">
      <img src="docs/img/v2_gps_en.jpg" alt="Leonida Map in English" width="100%" /><br/>
      <sub><b>Leonida Map in English</b></sub>
    </td>
  </tr>
</table>

---

### 6. App para Android (100% Offline y Conectada a tu PC por Wi-Fi)
El mismo mapa en el celular, pensado para pantalla táctil: botones grandes, fichas que suben desde abajo y gestos. Funciona sin conexión y se conecta a tu PC por Wi-Fi para el GPS en vivo.

<p align="center">
  <img src="docs/img/v2_movil.jpg" alt="Tres pantallas de la app de Android: mapa, ficha y configuración" width="100%" />
</p>

---

## 🧩 Mod de GTA VI (VISE) — Qué Hace y Cómo Instalarlo

Leonida Map trae **dos mods de VISE**, que se instalan por separado:

- **Mapa en vivo — [`mod/leonida_tracker.luau`](mod/leonida_tracker.luau):** tu posición, el GPS y la hora del juego en el mapa.
- **App del teléfono — [`mod/leonida_phone.luau`](mod/leonida_phone.luau)** *(opcional)*: la app Leonida Map dentro del iFruit, con sus datos en `mod/lib/` y sus imágenes en `mod/leonida_map/`.

El mod del mapa en vivo es un script liviano en Luau para **VISE** que conecta tu partida de GTA VI con Leonida Map (tanto en la app de Windows como en tu celular Android por Wi-Fi).

### ¿Qué sincroniza en tiempo real?
1. **Posición y dirección del jugador (`LEONIDA_POS`)** cada `100 ms`: mueve tu flecha en vivo sobre el mapa 2D/3D y activa el **Radar de Proximidad (220 m)** cuando pasás cerca de coleccionables o secretos.
2. **Waypoints bidireccionales (`LEONIDA_WP` + `leonida_waypoint_cmd.luau`)**:
   - Si fijás un destino en Leonida Map (PC o Android), el mod dispara un hot-reload limpio que marca ese punto en el GPS del juego.
   - Si marcás un punto en el mapa de pausa del juego, aparece instantáneamente en Leonida Map.
3. **Reloj del juego (`LEONIDA_TIME`)**: sincroniza la hora interna de Leonida para cambiar automáticamente la paleta de Día, Atardecer y Noche del mapa 3D.

### Opción 1: Instalación Automática en 1 Clic (Recomendada)
1. Abrí **`Leonida Map - Mapa Interactivo.exe`** en Windows.
2. Pasá el mouse por el botón **Jugar** (abajo a la izquierda) y tocá la **tuerquita**: se abre la ventana **Juego y mods**.
3. En la pestaña **Juego**, la app detecta tu carpeta de GTA VI (`vodka-win64`, o `bin` según el port). Si la tenés en otro lado, elegila con **Cambiar**.
4. En **Mapa en vivo**, tocá **Instalar**: copia `leonida_tracker.luau`, habilita `enable_luau_watch = true` en `vise.ini` y deja todo listo.
5. En **App del teléfono**, tocá **Instalar en el teléfono** si querés la app en el iFruit. En el juego, abrí el teléfono y buscá el ícono **Leonida Map**.
6. Cada uno se desinstala por separado desde su pestaña.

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

1. Descargá **`LeonidaMap-Setup.exe`** desde la **[página de Leonida Map](https://shikomt.github.io/leonida-map-gtavi/)** o desde **[Releases](../../releases/latest)**.
2. Abrilo y tocá **Instalar**: se instala en tu usuario sin pedir permisos de administrador, crea los accesos directos en el **Escritorio** y el **menú Inicio**, y ya trae el mapa 3D completo y las 331 fotos de referencia.
3. **Atajos útiles:**
   - **`Ctrl + Shift + M`** (o el botón de la barra lateral): modo **Ventana Flotante** sobre el juego, con transparencia para jugar en un solo monitor.
   - **`Ctrl + V`** con una ficha abierta: pega una captura como foto de referencia de ese punto.
   - **`F`** fija un destino, **`M`** agrega un marcador, **`Espacio`** cambia entre 2D y 3D, **`C`** centra el mapa.
   - **Configuración → Actualizaciones**: busca y descarga datos nuevos (puntos, fotos, claves) o una versión nueva de la app.

---

## 📱 Instalación en Android y Conexión Wi-Fi con tu PC

1. Descargá **`LeonidaMap-Android.apk`** en tu teléfono desde **[Releases](../../releases/latest)** e instalalo (habilitá *"Instalar apps desconocidas"* si Android lo pide).
2. La app funciona **100% offline** con el mapa 3D completo, los 4.926 puntos, las 331 fotos de referencia y las 25 claves.
3. **Para ver tu GPS de GTA VI en vivo en el celular (misma red Wi-Fi):**
   - En la app de **Windows**: **Configuración → Celular** → **Abrir puerto en Firewall** (la primera vez) → **Iniciar Host Wi-Fi**.
   - En el **celular**: botón **PC** → **Buscar PC automáticamente**. Listo: vas a ver tu posición en tiempo real y vas a poder fijar destinos en el juego desde el teléfono.

---

## 📊 Comparativa de Plataformas

| Función | 💻 Windows (Rust + Tauri) | 📱 Android (APK Nativo) |
| :--- | :---: | :---: |
| Mapa 2D ↔ 3D + 5 Condados | ✅ | ✅ |
| 4.926 POIs + 25 Claves + 331 Renders | ✅ | ✅ (100% Offline) |
| Ciclo Día / Noche + Reloj del Juego | ✅ | ✅ (vía Wi-Fi) |
| GPS en Vivo + Radar 220 m + Waypoints | ✅ (Directo) | ✅ (vía Host Wi-Fi) |
| Instalador 1-Clic del Mod VISE | ✅ | — |
| Ventana Flotante Transparente (`Ctrl+Shift+M`) | ✅ | — |
| Host Wi-Fi Integrado + Botón Firewall | ✅ | — |
| Español e Inglés | ✅ | ✅ |
| Fichas Táctiles + Gestos | — | ✅ |
| Notificaciones Automáticas de Update | ✅ | ✅ |

---

## 📂 Estructura del Repositorio

```text
leonida-map-gtavi/
├── README.md                              # Esta documentación visual completa
├── mod/                                   # Mods de VISE para GTA VI
│   ├── leonida_tracker.luau               # Mapa en vivo (GPS + Waypoints + Reloj in-game)
│   ├── leonida_phone.luau                 # App Leonida Map para el teléfono del juego
│   ├── lib/leonida_phone_data_*.luau      # Puntos que usa la app del teléfono
│   ├── leonida_map/                       # Ícono e imágenes de la app del teléfono
│   └── INSTALACION.md                     # Guía paso a paso (1 clic y manual)
├── docs/                                  # Página de Leonida Map (GitHub Pages)
│   ├── index.html                         # Página bilingüe ES/EN
│   ├── intro-v2.html                      # Logo animado de la primera visita
│   └── img/                               # Logo + capturas reales (PC/Android, ES/EN) + fotos de referencia
├── data/                                  # Base de datos del mapa (sin binarios pesados)
│   ├── pois.json                          # 4.926 POIs categorizados + 25 claves
│   ├── manifest.json                      # Configuración de grilla, altura y capas 3D
│   ├── labels_es.json                     # Etiquetas en español de barrios y zonas
│   ├── streets.json                       # Calles con nombre
│   ├── county_borders.json                # Polígonos de los 5 condados
│   ├── icons/                             # Íconos del mapa + leonida_logo.png
│   └── refs/                              # 331 fotos de referencia
└── src/                                   # Código fuente organizado por plataforma
    ├── desktop/
    │   ├── main.rs                        # Backend nativo en Rust (Tauri, Host Wi-Fi, VISE, Firewall)
    │   ├── tauri.conf.json                # Configuración de ventana e íconos
    │   ├── generar_ui_tauri.js            # Generador de UI de escritorio
    │   └── barra_ventana.cjs              # Barra de título integrada (minimizar, maximizar, cerrar)
    ├── installer/                         # Instalador propio (Rust + Tauri)
    │   ├── main.rs / empaquetar.rs        # Instalación, desinstalación y armado del paquete
    │   └── plantilla.html / app-ui.js     # Diseño de las pantallas del instalador
    ├── ui/                                # Interfaz compartida PC/Android (estilos, Configuración, ayuda, capas, traducciones)
    ├── android/
    │   ├── MainActivity.java              # Wrapper Android nativo (puente HTTP/Wi-Fi, OTA APK)
    │   ├── AndroidManifest.xml            # Permisos y configuración Android
    │   └── generar_ui_android.js          # Generador de UI táctil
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
