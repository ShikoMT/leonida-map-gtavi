<div align="center">

<img src="docs/img/logo_animado.gif" alt="Leonida Map Logo" width="100%" />

<a href="README.md"><img src="https://img.shields.io/badge/Espa%C3%B1ol-FF4D94?style=flat-square" alt="Español" height="26" /></a> <a href="README.en.md"><img src="https://img.shields.io/badge/English-30363D?style=flat-square" alt="English" height="26" /></a>

# Leonida Map — Mapa Interactivo 3D de GTA VI

**Mapa interactivo de Leonida en 2D y 3D con rastreo GPS en vivo, waypoints bidireccionales, reloj Día/Noche sincronizado con el juego, 9.046 ubicaciones, casi 5.000 lugares con foto y más de 50 claves de cajas fuertes y puertas.**

[![Windows](https://img.shields.io/badge/Windows-Rust%20nativo-00E5FF?style=for-the-badge&logo=rust&logoColor=white)](#windows)
[![Android](https://img.shields.io/badge/Android-APK%20100%25%20Offline-34D399?style=for-the-badge&logo=android&logoColor=white)](#android)
[![POIs](https://img.shields.io/badge/Ubicaciones-9.046%20POIs-F05A94?style=for-the-badge)](#qué-hay-en-el-mapa)
[![VISE](https://img.shields.io/badge/Mod%20GTA%20VI-VISE%20Luau%20Incluido-A78BFA?style=for-the-badge)](#conectarlo-con-el-juego)
[![Ko-fi](https://img.shields.io/badge/Ko--fi-Apoyá%20el%20proyecto-FF5E5B?style=for-the-badge&logo=ko-fi&logoColor=white)](https://ko-fi.com/O4E22CKP3T)

[🚀 Descargar última versión (Releases)](../../releases/latest) · [🧩 Mod de GTA VI (`leonida_tracker.luau`)](mod/leonida_tracker.luau) · [📖 Guía del Mod](mod/INSTALACION.md)

</div>

---

<p align="center">
  <img src="docs/img/3.1.0/es/mapa3d.jpg" alt="Vice Beach en 3D de noche, con un destino fijado" width="100%" />
</p>

## Hecho de nuevo, desde cero

La versión 3 es otra app. Las anteriores eran una página web metida adentro de un programa; esta es **nativa en Rust**, en Windows y en Android, y dibuja el mapa directo con la placa de video.

- **Sin navegador adentro.** Ni en la PC ni en el celular.
- **Movimiento más fluido**, también con el juego abierto.
- **Límite de FPS** (30, 60, 120, el de tu pantalla o sin límite), para dejarle más placa al juego.
- **Tu progreso sigue.** Encontrados, notas, marcadores y fotos de la versión anterior pasan solos la primera vez que la abrís.

## Descargar

| | Archivo | Para qué |
| :--- | :--- | :--- |
| **Windows** | [`LeonidaMap-Setup.exe`](../../releases/latest/download/LeonidaMap-Setup.exe) | Instalador. Es el recomendado |
| **Windows** | [`LeonidaMap-Windows-Portable.zip`](../../releases/latest/download/LeonidaMap-Windows-Portable.zip) | Se descomprime y se usa, sin instalar |
| **Android** | [`LeonidaMap-Android.apk`](../../releases/latest/download/LeonidaMap-Android.apk) | Celulares y tabletas de 64 bits, Android 8 o más nuevo |

Los tres traen el mapa, los lugares y las fotos adentro: andan **sin internet**. En la release también está `LeonidaMap-Desktop.exe`, que lo usa el botón de actualizar de la app. Si bajás la app por primera vez, usá el instalador.

## Qué hay en el mapa

**9.046 lugares**, con su foto cuando la hay. Los principales:

| | |
| :--- | :--- |
| **Coleccionables** | Las 480 cartas, 112 obras de Ahol, 108 WAiNK, 99 doblones, 125 flamencos, 35 relojes de lujo, 72 revistas, 15 piezas de Wyman y más |
| **Vehículos** | 209 únicos, separados por cómo se consiguen |
| **Armas** | 74 variantes únicas |
| **Botín** | Más de 1.200 cajas fuertes y cofres, 383 contenedores y cajones SCOOP, 375 cajeros |
| **Claves** | Más de 50 códigos de cajas fuertes, puertas y garajes, para copiar con un clic |
| **Actividades** | 154 saltos acrobáticos, 25 saltos base, 40 vuelos de cuchillo, 202 puentes para pasar por abajo, 100 aros de básquet, pesca, caza y 8 animales legendarios |
| **Secretos** | El Portal de Vice City, 12 misterios paso a paso y 25 cosas que podés perderte según el capítulo |
| **Locales** | Tiendas, talleres, armerías, bares, bancos, estaciones de servicio y más |
| **Transporte** | Paradas de colectivo, trenes, helipuertos, aeropuertos y dónde aparece cada vehículo |

<p align="center">
  <img src="docs/img/3.1.0/es/filtros.jpg" alt="Mapa 2D de día con la lista de vehículos abierta" width="100%" />
</p>

Prendé solo lo que buscás, o todo lo que suma a la colección con el botón **Coleccionables**. La lista va contando cuánto encontraste de cada cosa, y con `H` escondés lo que ya tenés.

## Recorrido

### Cada lugar, con su foto y su clave

La ficha dice qué hay, cómo conseguirlo y cómo se ve en el juego. Podés marcarlo como encontrado, mandarlo al GPS, escribir una nota y pegar tu propia captura con `Ctrl` + `V`.

<table>
  <tr>
    <td align="center" width="50%"><img src="docs/img/3.1.0/es/ficha.jpg" alt="Un helicóptero único" width="100%" /><br/><sub>Un helicóptero único</sub></td>
    <td align="center" width="50%"><img src="docs/img/3.1.0/es/clave.jpg" alt="Una caja fuerte con su clave" width="100%" /><br/><sub>Una caja fuerte con su clave</sub></td>
  </tr>
</table>

### Misterios paso a paso

En **Resumen** están las misiones secretas y lo que podés perderte en cada capítulo. Cada misterio va por pasos: qué hacer, dónde, y cuál te toca ahora.

<p align="center">
  <img src="docs/img/3.1.0/es/misterio.jpg" alt="El Portal de Vice City, paso 4 de 14" width="100%" />
</p>

### Cuánto te falta

**Progreso** junta todo lo que marcaste, por tema. **Condados** hace lo mismo por zona, y te lleva a cualquier barrio con un clic.

<table>
  <tr>
    <td align="center" width="50%"><img src="docs/img/3.1.0/es/progreso.jpg" alt="Progreso" width="100%" /><br/><sub>Progreso</sub></td>
    <td align="center" width="50%"><img src="docs/img/3.1.0/es/condados.jpg" alt="Los 5 condados" width="100%" /><br/><sub>Los 5 condados</sub></td>
  </tr>
</table>

Con el mapa alejado, el condado donde ponés el mouse se ilumina con su contorno.

<p align="center">
  <img src="docs/img/3.1.0/es/condado.jpg" alt="El condado de Kelly iluminado en el mapa" width="100%" />
</p>

### Los 55 trofeos

En **Progreso → Trofeos** están todos, con lo que hay que hacer para cada uno. Los ocultos quedan tapados hasta que los tocás. Con el mod instalado se marcan solos y, al ganar uno, salta un cartel con el estilo de PS5, Xbox o Steam.

<p align="center">
  <img src="docs/img/3.1.0/es/trofeos.jpg" alt="La sección de trofeos" width="100%" />
</p>

### Las cartas, en 3D

Abrí una carta coleccionable en grande y girala con el mouse para verla de los dos lados.

<p align="center">
  <img src="docs/img/3.1.0/es/carta.jpg" alt="Carta de Otis Adams girada en 3D" width="100%" />
</p>

### Dos estilos

**Clásico**, el de siempre, o **GTA**, parecido al menú de pausa del juego. Se cambia con un botón, y la app entera está en español y en inglés.

<table>
  <tr>
    <td align="center" width="50%"><img src="docs/img/3.1.0/es/gta.jpg" alt="Estilo GTA: mapa" width="100%" /><br/><sub>Estilo GTA: mapa</sub></td>
    <td align="center" width="50%"><img src="docs/img/3.1.0/es/resumen.jpg" alt="Estilo GTA: resumen" width="100%" /><br/><sub>Estilo GTA: resumen</sub></td>
  </tr>
</table>

### Un minimapa sobre el juego

Con `Ctrl` + `Shift` + `M` la ventana se achica y queda por encima del juego. Gira con vos, muestra la calle y dibuja el camino al destino. Sirve para jugar con un solo monitor.

<p align="center">
  <img src="docs/img/3.1.0/es/mini.jpg" alt="Minimapa con el camino al destino y el nombre de la calle" width="60%" />
</p>

## Conectarlo con el juego

El mapa se puede usar solo. Con los mods de **VISE**, además se conecta con tu partida:

- **Mapa en vivo** ([`leonida_tracker.luau`](mod/leonida_tracker.luau)): ves dónde estás, los destinos van y vienen entre el mapa y el GPS del juego, la hora es la misma y te avisa cuando pasás cerca de algo que no encontraste.
- **Coleccionables en el minimapa** ([`leonida_coleccionables.luau`](mod/leonida_coleccionables.luau)): los que tenés cerca salen en el minimapa del juego. Al agarrar uno desaparece y queda marcado en el mapa, con una lista aparte para cada partida guardada. Se ven los que tengas prendidos en los filtros de la app.
- **Avisos de trofeos** ([`leonida_trofeos.luau`](mod/leonida_trofeos.luau)): el cartel al ganar uno, y se marca solo en Progreso.
- **App del teléfono** ([`leonida_phone.luau`](mod/leonida_phone.luau), opcional): Leonida Map adentro del iFruit de tu personaje, con lo que tenés cerca y GPS en un toque.

Los mods leen el registro de VISE y no modifican los archivos del juego ni tu partida guardada.

**Para instalarlos:**

1. Instalá [**VISE**](https://github.com/letilav0/VISE/releases/latest) con el juego cerrado. Va en la misma carpeta que el programa que abre el juego: la de `vodka.exe` en VODKA, la de `larp.exe` en Larp. Si usás otro, mirá la [lista de VISE](https://github.com/letilav0/VISE#install-30-seconds).
2. En Leonida Map, pasá el mouse por el botón **Jugar** (abajo a la izquierda) y tocá la tuerquita.
3. En **Juego**, revisá que la carpeta sea esa misma. Si no, elegila con **Cambiar**.
4. En **Mapa en vivo**, tocá **Instalar en GTA VI**: instala el mapa en vivo, los coleccionables y los trofeos. Los dos últimos se pueden apagar ahí mismo. Si querés la app del iFruit, instalala desde **App del teléfono**.

<p align="center">
  <img src="docs/img/3.1.0/es/mods.jpg" alt="Ventana Juego y mods" width="100%" />
</p>

¿Preferís copiar los archivos a mano, o algo no anda? Está explicado en la [guía del mod](mod/INSTALACION.md).

> El mod no puede detectar todo. Las armas únicas y los saltos acrobáticos se marcan a mano, y lo que ya habías juntado sin el mod puede necesitar que lo marques vos.

## Android

El mismo mapa, los mismos lugares y los dos estilos, manejado con los dedos. Anda en vertical y en horizontal.

<table>
  <tr>
    <td align="center" width="25%"><img src="docs/img/3.1.0/es/cel_filtros.jpg" alt="Filtros" width="100%" /><br/><sub>Filtros</sub></td>
    <td align="center" width="25%"><img src="docs/img/3.1.0/es/cel_ficha.jpg" alt="Ficha" width="100%" /><br/><sub>Ficha</sub></td>
    <td align="center" width="25%"><img src="docs/img/3.1.0/es/cel_resumen.jpg" alt="Resumen" width="100%" /><br/><sub>Resumen</sub></td>
    <td align="center" width="25%"><img src="docs/img/3.1.0/es/cel_progreso.jpg" alt="Progreso" width="100%" /><br/><sub>Progreso</sub></td>
  </tr>
</table>

<table>
  <tr>
    <td align="center" width="50%"><img src="docs/img/3.1.0/es/cel_horizontal.jpg" alt="Celular en horizontal" width="100%" /><br/><sub>Celular en horizontal</sub></td>
    <td align="center" width="50%"><img src="docs/img/3.1.0/es/tablet.jpg" alt="Tableta" width="100%" /><br/><sub>Tableta</sub></td>
  </tr>
</table>

**Para instalarla:** bajá `LeonidaMap-Android.apk` en el celular y abrilo. Si Android lo pide, permití instalar apps desconocidas. Si ya tenías una versión anterior, **instalala encima, sin desinstalar**: así se conserva tu progreso.

**Para verla en vivo con el juego**, con la PC y el celular en la misma red Wi-Fi:

1. En la PC: **Configuración → Celular**. La primera vez, tocá **Abrir puerto en Firewall**. Después, **Iniciar Host Wi-Fi**.
2. En el celular: **Configuración → Tu PC → Buscar PC automáticamente**.

Desde ahí el celular sigue a tu personaje, manda destinos al juego y puede sincronizar el progreso con la PC.

## Windows

1. Bajá `LeonidaMap-Setup.exe` y abrilo.
2. Elegí la carpeta y tocá **Instalar**. No pide permisos de administrador.
3. Si tenías la 2.0.0, se actualiza y tu progreso queda.

<details>
<summary><b>Tengo la 2.0.0 y el botón de actualizar no hace nada</b></summary>
<br/>

Pasa cuando la app está en una carpeta con ñ o acentos en el nombre. La versión vieja no se rompe y tu progreso sigue ahí: bajá `LeonidaMap-Setup.exe` a mano e instalalo.

</details>

### Atajos

| Tecla | Qué hace | Tecla | Qué hace |
| :--- | :--- | :--- | :--- |
| `W` `A` `S` `D` | Mover el mapa | `F` | Fijar destino |
| Rueda | Acercar o alejar | `Shift` + `F` | Quitar el destino |
| Clic derecho | Girar e inclinar | `M` | Añadir marcador |
| `Espacio` | Cambiar entre 2D y 3D | `L` | Abrir o cerrar la lista |
| `C` | Centrar en vos | `H` | Ocultar o ver encontrados |
| `G` | Seguir al jugador | `Ctrl` + `Shift` + `M` | Minimapa |
| `N` | Mirar al norte | `?` | Ver todos los atajos |

## PC y celular, qué tiene cada una

| | Windows | Android |
| :--- | :---: | :---: |
| Mapa 2D y 3D, lugares, fotos y claves | Sí | Sí |
| Progreso, notas, marcadores y fotos propias | Sí | Sí |
| Estilos Clásico y GTA | Sí | Sí |
| Español e inglés | Sí | Sí |
| Tu posición y los destinos en vivo | Directo | Por Wi-Fi, con la PC |
| Trofeos | Sí | Sí |
| Aviso de secretos cerca | Sí | No |
| Minimapa sobre el juego | Sí | No |
| Instalar los mods | Sí | No |

## Código

El código de las dos apps y del instalador está en [`src/`](src/README.md), con los pasos para compilarlo.

## Apoyá el proyecto

Leonida Map es gratis y no tiene funciones pagas. Si te sirve, podés invitarme un café. ¿Encontraste un error o falta un lugar? Contalo en [Issues](../../issues).

<a href="https://ko-fi.com/O4E22CKP3T" target="_blank"><img src="https://ko-fi.com/img/githubbutton_sm.svg" alt="Apoyame en Ko-fi" /></a>

---

<div align="center">
<sub>Hecho por <b>ShikoMT</b>. Proyecto de fans, sin relación con Rockstar Games ni Take-Two. GTA VI y sus imágenes son de sus dueños.<br/>Tipografía Montserrat, licencia SIL OFL. El mod de coleccionables incluye partes adaptadas de <a href="https://github.com/dimouch-design/Leonida-Map-Tracker">Leonida-Map-Tracker</a>, licencia MIT.</sub>
</div>
