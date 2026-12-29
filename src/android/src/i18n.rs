//! Complete ES / EN internationalization engine for Leonida Map.
//! Loads `datos/i18n_en.json` for POI names/descriptions/hints/subtitles and provides
//! complete UI translations matching the reference app's English interface.

use std::collections::HashMap;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Lang {
    #[default]
    Es,
    En,
}

impl Lang {
    /// The ones that can be chosen in Settings, in that order.
    pub const ALL: [Lang; 2] = [Lang::Es, Lang::En];

    pub fn from_code(s: &str) -> Self {
        Self::ALL.into_iter().find(|l| s.eq_ignore_ascii_case(l.code())).unwrap_or_default()
    }

    /// Its name in its own language
    pub fn name(self) -> &'static str {
        match self {
            Lang::Es => "Español",
            Lang::En => "English",
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Lang::Es => "es",
            Lang::En => "en",
        }
    }

    pub fn is_en(self) -> bool {
        matches!(self, Lang::En)
    }
}

/// Inline translation helper for static Spanish / English pairs.
#[inline]
pub fn tr(lang: Lang, es: &'static str, en: &'static str) -> &'static str {
    match lang {
        Lang::Es => es,
        Lang::En => en,
    }
}

/// Complete registry of UI strings (key, Spanish, English) verified by unit test.
pub const UI_STRINGS: &[(&str, &str, &str)] = &[
    // Top bar & Search
    ("search_placeholder", "Buscar zona, calle, local o secreto...", "Search area, street, shop or secret..."),
    ("clock_tip", "Hora actual (clic para alternar Auto / Día / Noche)", "Current time (click to toggle Auto / Day / Night)"),
    ("tod_day", "DÍA", "DAY"),
    ("tod_night", "NOC", "NGT"),
    ("tod_pc", "PC", "PC"),
    ("tod_game", "GTA", "GTA"),
    ("search_no_results", "Sin resultados", "No results"),
    ("search_tag_zone", "ZONA", "AREA"),
    ("search_tag_street", "CALLE", "STREET"),
    ("county_view_all", "Ver todo el condado", "View entire county"),

    // Sidebar tooltips
    ("tip_filters", "Filtros, Secretos y Locales [L]", "Filters, Secrets & Shops [L]"),
    ("tip_layers", "Capas del mapa", "Map layers"),
    ("tip_markers", "Mis marcadores", "My Markers"),
    ("tip_follow", "Seguir al jugador en vivo [G]", "Follow player live [G]"),
    ("tip_trail", "Estela del recorrido [T] (Shift+clic borra)", "Player trail [T] (Shift+click clears)"),
    ("tip_radar", "Radar de cercanía en vivo (secretos sin encontrar)", "Live Proximity Radar (unfound secrets)"),
    ("tip_north", "Alinear al Norte [N]", "Align North [N]"),
    ("tip_float", "Ventana flotante [Ctrl+Shift+M]", "Floating window [Ctrl+Shift+M]"),
    ("tip_settings", "Configuración: idioma, updates y host [,]", "Settings: language, updates & host [,]"),
    ("tip_help", "Guía rápida: qué se puede hacer y atajos [?]", "Quick Guide: features & shortcuts [?]"),

    // Layers popup
    ("layers_title", "CAPAS DEL MAPA", "MAP LAYERS"),
    ("layer_all", "Vista completa", "Full view"),
    ("layer_buildings", "Edificios 3D", "3D Buildings"),
    ("layer_roads", "Calles y autopistas", "Streets & Highways"),
    ("layer_labels", "Nombres de lugares", "Map labels"),
    ("layer_borders", "Límites de condados", "County Borders"),

    // Filters drawer
    ("fd_title", "SECRETOS Y LOCALES", "SECRETS & SHOPS"),
    ("fd_progress", "MI PROGRESO", "MY PROGRESS"),
    ("fd_hide_found", "Ocultar encontrados", "Hide found"),
    ("fd_hide_all", "Ocultar todo", "Hide all"),
    ("fd_show_all", "Mostrar", "Show all"),
    ("fd_import", "Importar", "Import"),
    ("fd_export", "Exportar", "Export"),
    ("fd_reset", "Reset", "Reset"),
    ("fd_portal_title", "Portal de Vice City (1 → 14)", "Vice City Portal (1 → 14)"),
    ("fd_portal_sub", "Ver circuito neón de subestaciones LPL", "View LPL neon substation circuit"),
    ("fd_mist_title", "Misterios paso a paso", "Step-by-step mysteries"),
    ("fd_mist_sub", "Elegí cuál querés seguir", "Choose which one to follow"),
    ("fd_nearest", "Más cercano sin encontrar", "Nearest unfound"),
    ("fd_all", "Todos", "All"),
    ("fd_none", "Ninguno", "None"),
    ("reset_title", "Reiniciar progreso", "Reset progress"),
    ("reset_body", "¿Seguro que querés borrar todos los puntos marcados como encontrados?", "Are you sure you want to clear all items marked as found?"),
    ("btn_cancel", "Cancelar", "Cancel"),
    ("btn_confirm_reset", "Sí, reiniciar", "Yes, reset"),

    // Bottom right & dock
    ("act_center", "CENTRAR", "CENTER"),
    ("act_view_2d", "VISTA 2D", "2D VIEW"),
    ("act_view_3d", "VISTA 3D", "3D VIEW"),
    ("act_space", "ESPACIO", "SPACE"),
    ("act_marker", "AÑADIR MARCADOR", "ADD MARKER"),
    ("act_waypoint", "FIJAR DESTINO", "SET WAYPOINT"),
    ("live_waiting", "ESPERANDO JUEGO", "WAITING FOR GAME"),
    ("live_connected", "EN VIVO", "LIVE"),
    ("dock_play", "JUGAR", "PLAY"),
    ("dock_setup_mod", "CONFIGURAR MOD", "SETUP MOD"),
    ("dock_mod_ready", "MOD LISTO", "MOD READY"),

    // POI card & Location card
    ("ic_step_of", "Paso", "Step"),
    ("ic_of", "de", "of"),
    ("ic_done", "hechos", "done"),
    ("ic_missable", "PERDIBLE", "MISSABLE"),
    ("ic_code_lbl", "CLAVE / CÓDIGO", "KEY / CODE"),
    ("ic_copy", "Copiar", "Copy"),
    ("ic_copied", "Copiado", "Copied"),
    ("ic_inventory", "INVENTARIO", "INVENTORY"),
    ("ic_includes", "INCLUYE", "INCLUDES"),
    ("ic_services", "servicios", "services"),
    ("ic_how_missable", "CÓMO NO PERDERLO", "HOW NOT TO MISS IT"),
    ("ic_how_do", "QUÉ HAY QUE HACER", "WHAT TO DO"),
    ("ic_how_here", "QUÉ PODÉS HACER ACÁ", "WHAT YOU CAN DO HERE"),
    ("ic_found", "Encontrado", "Found"),
    ("ic_mark_found", "Marcar encontrado", "Mark found"),
    ("ic_set_wp", "Fijar en GTA VI", "Set in GTA VI"),
    ("ic_view_3d", "Ver en 3D", "View in 3D"),
    ("ic_ref_user_title", "REFERENCIA Y CAPTURA PROPIA", "REFERENCE & MY SCREENSHOT"),
    ("ic_photo_note_title", "FOTO DE REFERENCIA Y NOTA", "REFERENCE PHOTO & NOTE"),
    ("ic_add_capture", "+ Mi captura", "+ My capture"),
    ("ic_change", "Cambiar", "Change"),
    ("ic_attach", "Adjuntar", "Attach"),
    ("ic_delete", "Borrar", "Delete"),
    ("ic_your_capture", "Tu captura", "Your capture"),
    ("ic_game_ref", "Referencia del juego", "Game reference"),
    ("ic_photo_hint", "Adjuntá una captura o pegala con Ctrl+V para recordar este lugar.", "Attach a screenshot or paste with Ctrl+V to remember this spot."),
    ("ic_note_hint", "Anotá un recordatorio propio (ej. código 5270, entrar por el techo, de noche)...", "Write a personal note (e.g. code 5270, roof entrance, at night)..."),
    ("ic_lightbox_close", "Clic o Esc para cerrar", "Click or Esc to close"),
    ("loc_subtitle", "UBICACIÓN EN EL MAPA", "MAP LOCATION"),
    ("loc_street", "Calle:", "Street:"),
    ("loc_add_marker", "Añadir marcador", "Add marker"),
    ("loc_set_wp", "Fijar destino", "Set waypoint"),
    ("loc_clear_wp", "Quitar destino", "Clear waypoint"),

    // Marker editor
    ("mk_new", "Nuevo marcador", "New marker"),
    ("mk_edit", "Editar marcador", "Edit marker"),
    ("mk_wp", "Destino", "Waypoint"),
    ("mk_add", "Agregar", "Add"),
    ("mk_save", "Guardar", "Save"),
    ("mk_default_name", "Marcador", "Marker"),
    ("mk_wp_tag", "DESTINO", "WAYPOINT"),

    // Settings modal
    ("set_title", "Configuración", "Settings"),
    ("set_sub", "Leonida Map · Mapa Interactivo", "Leonida Map · Interactive Map"),
    ("set_tab_lang", "General", "General"),
    ("set_tab_upd", "Actualizaciones", "Updates"),
    ("set_tab_host", "Celular", "Phone"),
    ("set_lang_desc", "Idioma, aspecto y avisos de la app. Se guarda solo.", "Language, look and notices of the app. Saved automatically."),
    ("set_when_opening", "AL ABRIR", "WHEN OPENING"),
    ("set_splash_title", "Logo animado", "Animated logo"),
    ("set_splash_sub", "Muestra la intro de Leonida Map mientras carga el mapa", "Plays the Leonida Map intro while the map loads"),
    ("set_perf_lbl", "RENDIMIENTO", "PERFORMANCE"),
    ("set_perf_title", "Modo rendimiento", "Performance mode"),
    ("set_perf_sub", "Menos efectos y resolución. Útil si el juego pierde FPS con el mapa abierto", "Fewer effects and lower resolution. Useful if the game loses FPS with the map open"),
    ("set_fps_lbl", "LÍMITE DE FPS Y MEDIDOR", "FPS LIMIT & METER"),
    ("set_fps_title", "Límite de cuadros", "Frame rate limit"),
    ("set_fps_meter", "Mostrar medidor de FPS en pantalla", "Show on-screen FPS meter"),
    ("set_kofi_btn", "Apoyame en Ko-fi", "Support me on Ko-fi"),
    ("set_kofi_sub", "Gratis y sin funciones pagas", "Free, with no paid features"),
    ("upd_desc", "Buscá actualizaciones en **GitHub Releases** para mantener al día el mapa, las fotos y el **.exe** en 1 clic, o sincronizá tu progreso con Android por Wi-Fi.", "Check for updates on **GitHub Releases** to keep the map, photos, and **.exe** up to date in 1 click, or sync your progress with Android over Wi-Fi."),
    ("upd_check", "Buscar actualizaciones en GitHub", "Check for updates on GitHub"),
    ("upd_row_srv", "Estado GitHub", "GitHub status"),
    ("upd_row_data", "Datos locales / GitHub", "Local / GitHub data"),
    ("upd_row_exe", "Ejecutable (.exe)", "Executable (.exe)"),
    ("upd_unchecked", "Sin comprobar", "Not checked"),
    ("upd_btn_data", "Actualizar Mapa y Fotos", "Update Map & Photos"),
    ("upd_btn_exe", "Actualizar .exe", "Update .exe"),
    ("upd_btn_sync", "Sincronizar progreso PC ↔ Android", "Sync progress PC ↔ Android"),
    ("host_desc", "Activá el **servidor local integrado** en esta app (sin instalar Node.js ni scripts aparte) para usar el mapa, el **GPS en vivo de GTA VI**, fijar destinos y sincronizar progreso desde tu teléfono en el mismo Wi-Fi.", "Enable the **built-in local server** in this app (no Node.js or extra scripts needed) to use the map, **live GTA VI GPS**, set waypoints, and sync progress from your phone on the same Wi-Fi."),
    ("host_port", "Puerto TCP:", "TCP Port:"),
    ("host_start", "▶ Iniciar Host Wi-Fi", "▶ Start Wi-Fi Host"),
    ("host_stop", "■ Detener Host Wi-Fi", "■ Stop Wi-Fi Host"),
    ("host_addr_lbl", "DIRECCIÓN EN TU WI-FI", "ADDRESS ON YOUR WI-FI"),
    ("host_row_run", "Estado del Host Wi-Fi", "Wi-Fi Host status"),
    ("host_row_fw", "Firewall de Windows (TCP)", "Windows Firewall (TCP)"),
    ("host_row_apk", "App Android (.apk) para compartir", "Android App (.apk)"),
    ("host_stopped", "Detenido", "Stopped"),
    ("host_running", "Activo", "Running"),
    ("host_fw_none", "Sin regla propia (tocá abajo)", "No rule found (click below)"),
    ("host_fw_ok", "Puerto abierto", "Port open"),
    ("host_apk_missing", "No está en esta PC", "Not on this PC"),
    ("host_apk_ready", "Lista para descargar", "Ready to download"),
    ("host_autostart", "Iniciar Host Wi-Fi automáticamente al abrir la app", "Start Wi-Fi Host automatically on app launch"),
    ("host_firewall_btn", "Abrir puerto en Firewall", "Open Firewall port"),
    ("host_tip", "**Cómo conectar tu teléfono:** asegurate de estar en el mismo Wi-Fi, tocá **Abrir puerto en Firewall** una vez, activá **▶ Iniciar Host Wi-Fi** y en el celular abrí la app Android y tocá **PC → Buscar PC en Wi-Fi**.", "**How to connect your phone:** make sure you are on the same Wi-Fi, click **Open Firewall port** once, enable **▶ Start Wi-Fi Host**, and in the Android app tap **PC → Find PC on Wi-Fi**."),

    // Help modal
    ("help_title", "Qué podés hacer", "What you can do"),
    ("help_sub", "Guía rápida de Leonida Map", "Quick guide to Leonida Map"),
    ("help_tab_feats", "Funciones", "Features"),
    ("help_tab_keys", "Atajos de teclado", "Keyboard shortcuts"),
    ("help_tip_feats", "Respaldá tu progreso con **Exportar / Importar**, o pasalo al celular desde **Configuración → Celular**.", "Back up your progress with **Export / Import**, or send it to your phone from **Settings → Phone**."),
    ("help_tip_keys", "**Ctrl+Shift+M** funciona aunque estés dentro del juego.", "**Ctrl+Shift+M** works even while you're in the game."),

    // Splash
    ("splash_skip", "Saltar ›", "Skip ›"),
];

/// Zone names the dictionary does not bring
const REGIONS_EN: &[(&str, &str)] = &[
    ("Condado de Kelly", "Kelly County"),
    ("Río Pelican", "Pelican River"),
    ("Sur del condado de Leonard", "South Leonard County"),
    ("Centro", "Downtown"),
    ("Norte del condado de Kelly", "North Kelly County"),
    ("Norte del condado de Leonard", "North Leonard County"),
    ("Río Nehrling", "Nehrling River"),
    ("Río Leith", "Leith River"),
    ("Oeste del condado de Vice-Dale", "West Vice-Dale County"),
    ("Condado de Vice-Dale", "Vice-Dale County"),
    ("Río Emerald", "Emerald River"),
    ("Distrito de Decor", "Decor District"),
    ("Condado de Lummox", "Lummox County"),
    ("Sur del condado de Kelly", "South Kelly County"),
    ("Sur del condado de Vice-Dale", "South Vice-Dale County"),
    ("Embalse Kalaga", "Kalaga Reservoir"),
    ("Suroeste del condado de Lummox", "Southwest Lummox County"),
    ("Presa Dawson", "Dawson Dam"),
    ("Condado de Leonard", "Leonard County"),
    ("Condado de Mariana", "Mariana County"),
    ("Río Moreau", "Moreau River"),
    ("Aeropuerto de Vice City", "Vice City International Airport"),
    ("Central eléctrica T. H.", "T. H. Power Plant"),
    ("Cuenca de Millport", "Millport Basin"),
    ("Lago Tallaloko", "Lake Tallaloko"),
    ("Lago Three Toe", "Three Toe Lake"),
    ("Reserva Natural Monte Kalaga", "Mount Kalaga Nature Preserve"),
    ("Norte del condado de Mariana", "North Mariana County"),
    ("Este del condado de Lummox", "East Lummox County"),
    ("Parque estatal Richard Barebone", "Richard Barebone State Park"),
    ("Estrechos de Leonida", "Straits of Leonida"),
    ("Océano Atlántico", "Atlantic Ocean"),
    ("Moreau · Monte Kalaga", "Moreau · Mount Kalaga"),
];

pub struct I18n {
    poi_en: HashMap<String, String>,
    ui_map: HashMap<&'static str, (&'static str, &'static str)>,
}

impl Default for I18n {
    fn default() -> Self {
        Self::new(HashMap::new())
    }
}

impl I18n {
    pub fn new(poi_en: HashMap<String, String>) -> Self {
        // The places lose their emojis when they load: the dictionary has to lose them too
        let clean = crate::pois::strip_emojis;
        let mut poi_en: HashMap<String, String> = poi_en.into_iter().map(|(es, en)| (clean(&es), clean(&en))).collect();
        for (es, en) in REGIONS_EN {
            poi_en.entry((*es).to_owned()).or_insert_with(|| (*en).to_owned());
        }
        let mut ui_map = HashMap::with_capacity(UI_STRINGS.len());
        for &(k, es, en) in UI_STRINGS {
            ui_map.insert(k, (es, en));
        }
        Self { poi_en, ui_map }
    }

    pub fn load(datos_dir: &Path) -> Self {
        let path = datos_dir.join("i18n_en.json");
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        Self::load_from_str(&text)
    }

    pub fn load_from_str(text: &str) -> Self {
        let poi_en = serde_json::from_str::<HashMap<String, String>>(text).unwrap_or_default();
        Self::new(poi_en)
    }

    pub fn ui(&self, lang: Lang, key: &str) -> &'static str {
        if let Some(&(es, en)) = self.ui_map.get(key) {
            tr(lang, es, en)
        } else {
            ""
        }
    }

    /// Translates POI text (name, description, hint, subtitle, guide) using `datos/i18n_en.json`.
    pub fn poi<'a>(&'a self, lang: Lang, es: &'a str) -> &'a str {
        if !lang.is_en() || es.is_empty() {
            return es;
        }
        if let Some(en) = self.poi_en.get(es) {
            return en.as_str();
        }
        es
    }

    /// Translates category IDs when a category name isn't coming from `MenuRow`.
    pub fn cat_name<'a>(&'a self, lang: Lang, cat_id: &str, fallback_es: &'a str) -> &'a str {
        if !lang.is_en() {
            return fallback_es;
        }
        match cat_id {
            "portal" => "Vice City Portal",
            "misterios" => "Step-by-step Mysteries",
            "perdibles" => "Missables by Chapter",
            "armas_unicas" => "Unique Weapons",
            "saltos" => "Stunt Jumps",
            "vuelo" => "Knife Flights",
            "puentes" => "Under the Bridge",
            "drones" => "Drone Races",
            "aros" => "Basketball Hoops",
            "billar" => "Pool Tables",
            "meditacion" => "Meditation",
            "golf" => "Golf & Mini Golf",
            "tiro" => "Shooting Ranges",
            "carreras" => "Races",
            "waink" => "WAiNK",
            "peristas" => "Fences",
            "colectivo" => "Bus Stops",
            "trenes" => "Train & Metro",
            "ferry" => "Ferry",
            "helipuertos" => "Helipads",
            "estacionamientos" => "Covered Parking",
            "concesionarios" => "Car Dealerships",
            "alquiler" => "Vehicle Rentals",
            "paracaidas" => "Parachutes",
            "chalecos" => "Body Armor",
            "hospitales" => "Hospitals",
            "bomberos" => "Fire Stations",
            "policia" => "Police Stations",
            "laboratorios" => "Kitty Litter Labs",
            "botellas" => "Messages in Bottles",
            "wyman" => "Wyman's Car Parts",
            "pedidos" => "Vehicle Requests",
            "atuendos" => "Clothing Pickups",
            "aeropuertos" => "Airports & Airfields",
            "aparicion" => "Vehicle Spawns",
            "saltos_base" => "Base Jumps",
            "secretos" => "Secrets & Easter Eggs",
            "submarino" => "Underwater Mysteries",
            "pistas" => "Clues & Events",
            "cajas_fuertes" => "Safes, Codes & Doors",
            "guaridas" => "Gang Hideouts",
            "veh_raros" => "Unique Vehicles",
            "pesca_caza" => "Fishing, Hunting & Legendary",
            "atms" => "ATMs",
            "arcades" => "Arcade Machines",
            "armerias" => "Gun Shops",
            "bancos" => "Banks",
            "empeno" => "Pawn Shops & Jewelry",
            "talleres" => "Mod Shops",
            "propiedades" => "Properties & Safehouses",
            "ropa" => "Clothing Stores",
            "barberias" => "Barber Shops",
            "tatuajes" => "Tattoo Parlors",
            "gimnasios" => "Gyms",
            "bares_comida" => "Bars & Food",
            "comercios" => "Shops & Convenience Stores",
            "combustible" => "Gas Stations & EV",
            "botes" => "Docks & Impounds",
            "clubes" => "Clubs & Nightlife",
            "misiones" => "Missions & Story",
            "lugares" => "Landmarks & Buildings",
            "zonas_poi" => "Areas & Neighborhoods",
            "cartas" => "Trading Cards",
            "doblones" => "Gold Doubloons",
            "listas" => "Unique Playlists",
            "libros" => "Book Swaps",
            "revistas" => "Magazines",
            "estilo" => "Style Magazines",
            "relojes" => "Luxury Watches",
            "flamencos" => "Cocaine Flamingos",
            "ahol" => "Ahol Street Art",
            "scoop_contenedor" => "SCOOP Containers",
            "scoop_cajon" => "SCOOP Crates",
            _ => self.poi(lang, fallback_es),
        }
    }

    pub fn sf_label<'a>(&'a self, lang: Lang, sf_id: &str, fallback_es: &'a str) -> &'a str {
        if !lang.is_en() {
            return fallback_es;
        }
        match sf_id {
            "exterior" => "Outdoors",
            "interior" => "Indoors",
            "paint_tub" => "Buckets",
            "container" => "Drums",
            "matress" => "Mattresses",
            "trafficdrum" => "Traffic drums",
            "rub_fridge" => "Fridges",
            "wheel" => "Rims",
            "tyre" => "Tires",
            "pallet" => "Pallets",
            "metal_chair" => "Chairs",
            "chair" => "Armchairs",
            "tv" => "TVs",
            "jason" => "Jason's look",
            "lucia" => "Lucía's look",
            "tatuaje" => "Tattoo",
            "deportes" => "Sports",
            "clubes" => "Clubs",
            "comics" => "Comics",
            "hooker" => "Top Hooker",
            "bam" => "B.A.M. wrestling",
            "Prólogo" => "Prologue",
            "Cap. 1" => "Ch. 1",
            "Cap. 2" => "Ch. 2",
            "Cap. 3" => "Ch. 3",
            "Cap. 4" => "Ch. 4",
            "Cap. 5" => "Ch. 5",
            "guarida" => "Hideout",
            "armeria" => "Gun Shop",
            "secreto" => "Secret",
            "submarina" => "Underwater",
            "kenton" => "Kenton",
            "naufragios" => "Shipwrecks",
            "criaturas" => "Creatures",
            "estaciones" => "Ruins/Labs",
            "snapmatic" => "Snapmatic 1010",
            "meteoritos" => "Meteorites",
            "acertijos" => "Riddles",
            "alijos" => "Stashes/Cartels",
            "claves" => "With Code",
            "grandes" => "Large Safes",
            "cofres" => "Chests",
            "garaje" => "Garage",
            "zona" => "Zone",
            "mision" => "Mission",
            "scoop" => "SCOOP Container",
            "pesca" => "Fishing",
            "caza" => "Hunting Zones",
            "legendario" => "8 Legendary",
            "joyeria" => "Jewelry",
            "empeno" => "Pawn Shops",
            "paynspray" => "Pay 'n' Spray",
            "modshop" => "Mod Shops",
            "motos" => "Bikes",
            "lavado" => "Car Wash",
            "ropa" => "Clothing",
            "zapatos" => "Shoes",
            "restaurante" => "Food",
            "bar" => "Bars",
            "cafe" => "Café/Sweets",
            "rapida" => "Fast Food",
            "licoreria" => "Liquor",
            "nafta" => "Gas",
            "ev" => "EV",
            "muelle" => "Docks",
            "deposito" => "Impounds",
            _ => self.poi(lang, fallback_es),
        }
    }

    pub fn poi_dict_len(&self) -> usize {
        self.poi_en.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::{FilterState, LM_GROUPS};
    use crate::pois::PoiDatabase;
    use std::collections::HashSet;

    #[test]
    fn places_are_in_english_once_their_emojis_are_gone() {
        let i18n = I18n::load(Path::new("datos"));
        let pois = PoiDatabase::load(Path::new("datos")).expect("pois");
        let spanish = [" con ", " desde ", " del ", " para ", "Entrá", "Buscá", "Condado", "Río "];
        for it in &pois.items {
            for s in [&it.n, &it.r, &it.d, &it.h] {
                let en = i18n.poi(Lang::En, s);
                // Hay nombres propios en español que el juego deja igual en inglés.
                let same = i18n.poi_en.contains_key(s.as_str());
                assert!(same || en != s.as_str() || !spanish.iter().any(|w| s.contains(w)), "{}: {s}", it.id);
            }
        }
    }

    #[test]
    fn zero_untranslated_ui_keys_groups_and_rows_in_english() {
        let i18n = I18n::load(Path::new("datos"));
        assert!(
            i18n.poi_dict_len() > 2000,
            "Expected >2000 entries in datos/i18n_en.json, got {}",
            i18n.poi_dict_len()
        );

        let mut seen = HashSet::new();
        for &(key, es, en) in UI_STRINGS {
            assert!(seen.insert(key), "Duplicate UI key: {key}");
            assert!(!es.trim().is_empty(), "Empty ES text for {key}");
            assert!(!en.trim().is_empty(), "Empty EN text for {key}");
            assert_eq!(i18n.ui(Lang::Es, key), es);
            assert_eq!(i18n.ui(Lang::En, key), en);
            // Enforce no forbidden terms anywhere in UI strings
            let low_es = es.to_lowercase();
            let low_en = en.to_lowercase();
            assert!(!low_es.contains("oficial"), "Forbidden word in {key}: {es}");
            assert!(!low_en.contains("official"), "Forbidden word in {key}: {en}");
            assert!(!low_es.contains("1:1") && !low_en.contains("1:1"), "Forbidden 1:1 in {key}");
        }

        for grp in LM_GROUPS {
            assert!(!grp.name_es.is_empty());
            assert!(!grp.name_en.is_empty(), "Missing EN group name for {}", grp.id);
        }

        let pois = PoiDatabase::load(Path::new("datos")).expect("load pois");
        let filters = FilterState::new(&pois);
        assert!(!filters.rows.is_empty());
        for row in &filters.rows {
            assert!(!row.label.is_empty());
            assert!(
                !row.label_en.is_empty(),
                "Missing EN row label for {} ({:?})",
                row.cat,
                row.sf
            );
        }
    }
}
