# Ficha para gta6-mods.fr

- **Título:** Leonida Map – Carte interactive 2D/3D + GPS en direct (PC & Android)
- **Versión:** 1.6
- **Categoría sugerida:** Outils (o Interface & HUD)
- **Compatibilidad:** port PC no oficial con VISE (el sitio pide marcarlo)
- **Imágenes:** el logo animado (`leonida-map-intro.gif`) y las capturas de `img/`:
  `shot_3d_night_code.png`, `shot_3d_day.png`, `shot_2d_counties.png`, `shot_legendary.png`,
  `shot_mobile_night.png`, `shot_mobile_card.png`, `shot_mobile_sync.png`
- **Enlaces:** repo https://github.com/ShikoMT/leonida-map-gtavi ·
  página https://shikomt.github.io/leonida-map-gtavi/?lang=en ·
  descargas https://github.com/ShikoMT/leonida-map-gtavi/releases/latest

---

## Description (FR, para pegar en el sitio)

**Leonida Map** est une carte interactive complète de Leonida, à l'échelle 1:1, en 2D et en 3D, pour Windows et Android. Avec le petit script VISE inclus, elle se connecte à votre partie : votre position s'affiche en direct, les destinations se synchronisent dans les deux sens avec le GPS du jeu et la carte passe en mode jour ou nuit selon l'heure du jeu.

⚠️ **Langue :** l'application est pour l'instant en espagnol. **La version anglaise arrive bientôt.** La page de présentation est déjà disponible en anglais.

🔗 **Code source, téléchargements et guide complet :** https://github.com/ShikoMT/leonida-map-gtavi
🌐 **Page de présentation :** https://shikomt.github.io/leonida-map-gtavi/?lang=en

### FONCTIONNALITÉS

**🗺️ Carte 2D ↔ 3D à l'échelle 1:1**
- Vue du dessus comme la carte de pause, qui s'incline automatiquement en vraie 3D quand vous zoomez : bâtiments, relief et rues nommées.
- Les frontières des 5 comtés (Vice-Dale, Kelly, Leonard, Lummox et Mariana) ; survolez un comté dans la barre du haut pour voir ses villes et points clés et y aller en un clic.

**🌗 Cycle jour / nuit automatique**
- L'éclairage, le ciel et les bâtiments changent selon l'heure réelle dans GTA VI (ou l'horloge de Windows si le jeu est fermé).

**📍 4 926 emplacements classés**
- 191 véhicules uniques, classés selon leur obtention (repaire, garage, zone, mission), dont 12 conteneurs SCOOP.
- Armes uniques et 25 objets manquables classés par chapitre (du Prologue au Chapitre 5), pour ne rien rater.
- 8 animaux légendaires, espèces de chasse et de pêche filtrables une par une.
- Coffres-forts, repaires, magasins, secrets et tous les commerces de Leonida.
- Progression enregistrée : marquez ce que vous avez trouvé pour le masquer.

**🔑 25 codes officiels**
- Codes des coffres-forts, des portes à clavier et des garages verrouillés, copiables en un clic, avec un filtre dédié.

**📸 331 photos de référence**
- Chaque arme unique, véhicule spécial, animal légendaire et poisson a sa photo de référence pour savoir exactement ce que vous cherchez.
- Ajoutez vos propres captures sur n'importe quel point avec `Ctrl+V`.

**📡 GPS en direct et destinations dans les deux sens (avec le script VISE)**
- Votre flèche se déplace en temps réel sur la carte (mise à jour toutes les 100 ms).
- Fixez une destination dans Leonida Map et le GPS du jeu trace l'itinéraire ; placez un marqueur sur la carte de pause du jeu et il apparaît dans Leonida Map.
- Radar de proximité : alerte quand vous passez à moins de 220 m d'un objet ou d'un secret.

**🪟 Fenêtre flottante (un seul écran)**
- `Ctrl+Shift+M` garde la carte au-dessus du jeu, avec réglage de la transparence.

**📱 Application Android**
- Fonctionne 100 % hors ligne avec la carte 3D complète, les emplacements, les photos et les codes.
- Utilisez votre téléphone comme deuxième écran : il se connecte au PC par Wi-Fi pour afficher votre position en direct et envoyer des destinations au jeu.
- Mode ultra-fluide et fiche coulissante tactile.

**🔄 Mises à jour automatiques**
- Les applications vous préviennent quand de nouvelles données ou une nouvelle version sont disponibles.

### PRÉREQUIS
- GTA VI sur PC avec **VISE** (port non officiel) pour le GPS en direct et les destinations. Sans le jeu, la carte fonctionne quand même pour explorer.
- Windows 10/11. Android pour l'application mobile (optionnel).

### CONTENU
- `LeonidaMap-Setup.exe` : installateur Windows (raccourci sur le Bureau, sans droits administrateur).
- `LeonidaMap-Android.apk` : application Android.
- `leonida_tracker.luau` : le script VISE qui relie le jeu à la carte.

---

## Installation (FR)

**Windows**
1. Téléchargez `LeonidaMap-Setup.exe` sur https://github.com/ShikoMT/leonida-map-gtavi/releases/latest et lancez-le (Suivant → Installer).
2. Ouvrez Leonida Map depuis le raccourci du Bureau.

**Script VISE (GPS en direct) — installation en 1 clic**
1. Dans l'application, cliquez sur **MOD** dans la barre du haut.
2. L'application détecte votre dossier GTA VI (`vodka-win64`) ; sinon, choisissez-le avec *Elegir carpeta*.
3. Cliquez sur **Instalar Mod**. Le script est copié et `enable_luau_watch = true` est activé dans `vise.ini`.
4. Lancez GTA VI : le badge **EN VIVO** passe au vert.

**Installation manuelle du script**
1. Copiez `leonida_tracker.luau` dans `<dossier GTA VI>\vodka-win64\scripts\`.
2. Dans `<dossier GTA VI>\vodka-win64\vise.ini`, vérifiez la ligne `enable_luau_watch = true`.

**Android (deuxième écran)**
1. Installez `LeonidaMap-Android.apk` (autorisez les applications inconnues si Android le demande).
2. Sur le PC : bouton **📱 CELU** → **Iniciar Host Wi-Fi**, puis une seule fois **🛡️ Abrir Firewall**.
3. Sur le téléphone : **🔄 PC** → **Buscar PC en Wi-Fi**. Le PC et le téléphone doivent être sur le même réseau Wi-Fi.

*Les noms des boutons sont en espagnol tant que la version anglaise n'est pas sortie.*

---

## Note de version (FR)

**1.6**
- Nouveau logo et nouvelle page de présentation (espagnol et anglais).
- Script VISE inclus avec installation en 1 clic depuis l'application.
- 4 926 emplacements, 25 codes et 331 photos de référence.
- Bientôt : application en anglais.

---

## Traducción al español (solo para revisar, no se pega)

Leonida Map es un mapa interactivo completo de Leonida, a escala 1:1, en 2D y 3D, para Windows y Android. Con el script de VISE incluido se conecta a tu partida: ves tu posición en vivo, los destinos se sincronizan en los dos sentidos con el GPS del juego y el mapa pasa a día o noche según la hora del juego. La app por ahora está en español y pronto sale en inglés. Siguen los enlaces al repo y a la página, y las mismas funciones del README: mapa 2D/3D con los 5 condados, ciclo día/noche, 4.926 ubicaciones (191 vehículos únicos, 25 perdibles por capítulo, 8 legendarios, cajas fuertes, tiendas), 25 claves copiables, 331 fotos de referencia, GPS en vivo con radar de 220 m, ventana flotante con Ctrl+Shift+M, app de Android offline como segunda pantalla y actualizaciones automáticas. Después vienen los requisitos, la instalación (Windows, script de VISE en 1 clic o manual, Android) y la nota de la versión 1.6.
