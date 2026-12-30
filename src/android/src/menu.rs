use crate::icons::PinShape;
use crate::pois::{PoiCategory, PoiDatabase, PoiItem, parse_hex_rgb};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Copy)]
pub struct LmGroupDef {
    pub id: &'static str,
    pub name_es: &'static str,
    pub name_en: &'static str,
    pub icon: &'static str,
}

pub const LM_GROUPS: &[LmGroupDef] = &[
    LmGroupDef { id: "story", name_es: "Historia", name_en: "Story", icon: "blip_index_story.png" },
    LmGroupDef { id: "activities", name_es: "Actividades", name_en: "Activities", icon: "blip_index_activities.png" },
    LmGroupDef { id: "mysteries", name_es: "Misterios", name_en: "Mysteries", icon: "blip_secret.png" },
    LmGroupDef { id: "exploration", name_es: "Exploración", name_en: "Exploration", icon: "blip_index_exploration.png" },
    LmGroupDef { id: "opportunities", name_es: "Oportunidades", name_en: "Opportunities", icon: "blip_index_opportunities.png" },
    LmGroupDef { id: "vehicles", name_es: "Vehículos", name_en: "Vehicles", icon: "blip_index_vehicles.png" },
    LmGroupDef { id: "weapons", name_es: "Armas", name_en: "Weapons", icon: "blip_index_weapons.png" },
    LmGroupDef { id: "customization", name_es: "Personalización", name_en: "Customization", icon: "blip_index_customization.png" },
    LmGroupDef { id: "food", name_es: "Comida y tiendas", name_en: "Food & Shops", icon: "blip_index_food.png" },
    LmGroupDef { id: "personal", name_es: "Personal", name_en: "Personal", icon: "blip_index_personal.png" },
];

/// Colores de los pines. Los de iconos del juego son los del mapa del propio juego; los demás son nuestros.
pub fn gta_pin_fill_hex(cat_id: &str) -> Option<&'static str> {
    match cat_id {
        "portal" => Some("#ff5ca8"),
        "misterios" => Some("#8fb8ff"),
        "perdibles" => Some("#ff7a8a"),
        "armas_unicas" => Some("#fcd462"),
        "saltos" => Some("#f5f6fa"),
        "vuelo" => Some("#f5f6fa"),
        "saltos_base" => Some("#f5f6fa"),
        "secretos" => Some("#b99aff"),
        "submarino" => Some("#f5f6fa"),
        "pistas" => Some("#f5f6fa"),
        "cajas_fuertes" => Some("#f5d15c"),
        "guaridas" => Some("#fcd462"),
        "veh_raros" => Some("#fcd462"),
        "pesca_caza" => Some("#c5a0f5"),
        "atms" => Some("#f5f6fa"),
        "arcades" => Some("#f5f6fa"),
        "armerias" => Some("#fcd8d3"),
        "bancos" => Some("#7ad676"),
        "empeno" => Some("#fcd8d3"),
        "talleres" => Some("#fcd8d3"),
        "propiedades" => Some("#22e6ca"),
        "ropa" => Some("#fcd8d3"),
        "barberias" => Some("#fcd8d3"),
        "tatuajes" => Some("#fcd8d3"),
        "gimnasios" => Some("#9eb5f5"),
        "bares_comida" => Some("#dae5f9"),
        "comercios" => Some("#dae5f9"),
        "combustible" => Some("#dae5f9"),
        "botes" => Some("#dae5f9"),
        "clubes" => Some("#9eb5f5"),
        "misiones" => Some("#f5cf47"),
        "lugares" => Some("#dae5f9"),
        "zonas_poi" => Some("#dde2f0"),
        "cartas" => Some("#fcd462"),
        "doblones" => Some("#fcd462"),
        "listas" => Some("#f5f6fa"),
        "libros" => Some("#f5f6fa"),
        "revistas" => Some("#fcd462"),
        "estilo" => Some("#fcd462"),
        "relojes" => Some("#fcd462"),
        "flamencos" => Some("#ff6fb5"),
        "ahol" => Some("#f5f6fa"),
        "scoop_contenedor" => Some("#facc15"),
        "scoop_cajon" => Some("#c98b4b"),
        "laboratorios" | "wyman" | "pedidos" => Some("#c5a0f5"),
        "botellas" | "atuendos" => Some("#fcd462"),
        "aparicion" => Some("#f5f6fa"),
        _ => None,
    }
}

/// Filas que en el juego llevan otro color que el resto de su categoría.
pub fn subfilter_pin_fill_hex(cat_id: &str, sf: &str) -> Option<&'static str> {
    match (cat_id, sf) {
        ("cajas_fuertes", "claves") => Some("#34d399"),
        ("cajas_fuertes", "grandes") => Some("#f5f6fa"),
        ("submarino", "buceo") => Some("#c5a0f5"),
        ("submarino", "kenton") => Some("#fcd462"),
        ("pistas", "meteoritos") => Some("#fcd462"),
        ("atms", "remolcable") => Some("#7ad676"),
        ("empeno", "joyeria") => Some("#7ad676"),
        ("talleres", "lavado") => Some("#dae5f9"),
        ("combustible", "ev") => Some("#f5f6fa"),
        ("bares_comida", "callejera") => Some("#f5f6fa"),
        ("comercios", "electronica") => Some("#fcd8d3"),
        ("comercios", "recuerdos") => Some("#fcd8d3"),
        ("waink", "curiosidades") => Some("#40d6c6"),
        ("waink", "emblematicos") => Some("#fc5fa2"),
        ("waink", "esculturas") => Some("#fcda49"),
        ("waink", "peewees") => Some("#a17afc"),
        ("waink", "etiquetas") => Some("#fc8f3d"),
        _ => None,
    }
}

/// Exact port of `pinFillForItem(it, fallback)` (lines 3175-3184).
/// Priority: subfilter (`cat::sf`) -> category (`GTA_PIN_FILL`) -> fallback -> `#f5f6fa`.
pub fn pin_fill_hex_for_item<'a>(item: &PoiItem, fallback: Option<&'a str>) -> &'a str {
    if let Some(sf) = item.sf.as_deref() {
        if let Some(hex) = subfilter_pin_fill_hex(&item.c, sf) {
            return hex;
        }
    }
    if let Some(hex) = gta_pin_fill_hex(&item.c) {
        return hex;
    }
    fallback.filter(|s| !s.is_empty()).unwrap_or("#f5f6fa")
}

pub fn pin_fill_rgb_for_item(item: &PoiItem, fallback: Option<&str>) -> [f32; 3] {
    parse_hex_rgb(pin_fill_hex_for_item(item, fallback))
}

pub fn pin_fill_hex_for_row<'a>(
    cat_id: &str,
    sf: Option<&str>,
    fallback: Option<&'a str>,
) -> &'a str {
    if let Some(s) = sf {
        if let Some(hex) = subfilter_pin_fill_hex(cat_id, s) {
            return hex;
        }
    }
    if let Some(hex) = gta_pin_fill_hex(cat_id) {
        return hex;
    }
    fallback.filter(|s| !s.is_empty()).unwrap_or("#f5f6fa")
}

pub fn is_dense_category(cat_id: &str) -> bool {
    matches!(cat_id, "cajas_fuertes" | "lugares" | "bares_comida" | "atms" | "colectivo" | "puentes" | "aros" | "aparicion")
}

#[derive(Debug, Clone)]
pub struct MenuRow {
    pub key: String,
    pub cat: String,
    pub sf: Option<String>,
    pub group: String,
    pub shape: PinShape,
    pub icon: String,
    pub label: String,
    pub label_en: String,
    pub force_icon: bool,
    pub count: usize,
    pub found: usize,
    pub color_rgb: [f32; 3],
}

fn raw_rows() -> Vec<(
    &'static str,
    &'static str,
    PinShape,
    &'static str,
    &'static str,
    &'static str,
    bool,
)> {
    use PinShape::{Loose as Li, Octagon as Oc, Round as Ro, Square as Sq};
    vec![
        ("misiones", "story", Ro, "index_story", "Misiones e historia", "Missions & story", false),
        ("perdibles", "story", Ro, "mission_unknown", "Perdibles por capítulo", "Missables by chapter", false),
        ("saltos", "activities", Li, "activity_stunt_jump", "Saltos acrobáticos", "Stunt jumps", false),
        ("vuelo", "activities", Li, "ambient_knife_flight", "Vuelos de cuchillo", "Knife flights", true),
        ("puentes", "activities", Li, "ambient_bridge_flight", "Bajo el puente", "Under the bridge", true),
        ("saltos_base", "activities", Li, "ambient_base_jump", "Saltos BASE", "Base jumps", false),
        ("carreras::carrera", "activities", Sq, "activity_racing", "Carreras", "Races", true),
        ("carreras::prueba", "activities", Sq, "activity_racing_challenge", "Pruebas de manejo", "Driving challenges", true),
        ("drones", "activities", Sq, "activity_racing_drone", "Carreras de drones", "Drone races", true),
        ("pesca_caza::pesca", "activities", Li, "activity_fishing", "Pesca", "Fishing", true),
        ("pesca_caza::caza", "activities", Ro, "activity_hunting", "Caza", "Hunting", true),
        ("pesca_caza::encargos", "activities", Ro, "activity_hunting_small", "Encargos de caza", "Hunting requests", true),
        ("pesca_caza::legendario", "activities", Ro, "activity_hunting_big", "Animales legendarios", "Legendary animals", true),
        ("tiro::galeria", "activities", Sq, "activity_shooting_range", "Galerías de tiro", "Shooting ranges", true),
        ("tiro::desafio", "activities", Sq, "activity_shooting_range", "Desafíos de tiro", "Shooting challenges", true),
        ("aros", "activities", Li, "ambient_basketball_hoops", "Aros de básquet", "Basketball hoops", true),
        ("golf::golf", "activities", Sq, "activity_golf", "Golf", "Golf", true),
        ("golf::minigolf", "activities", Sq, "activity_golf", "Minigolf", "Mini golf", true),
        ("billar", "activities", Li, "ambient_activity_pool", "Mesas de billar", "Pool tables", true),
        ("meditacion", "activities", Ro, "activity_meditation", "Meditación", "Meditation", true),
        ("gimnasios", "activities", Sq, "activity_gym", "Gimnasios y pesas", "Gyms & weights", false),
        ("arcades", "activities", Li, "ambient_arcade", "Máquinas arcade", "Arcade machines", false),
        ("clubes", "activities", Sq, "location_nightclub", "Clubes y vida nocturna", "Clubs & nightlife", false),
        ("portal", "mysteries", Sq, "custom_portal.svg", "Portal de Vice City", "Vice City Portal", false),
        ("misterios::desaparecidos", "mysteries", Sq, "secret", "Turistas desaparecidos", "Missing tourists", true),
        ("misterios::aliens", "mysteries", Sq, "custom_ufo.svg", "Abducción alienígena", "Alien abduction", true),
        ("misterios::karen", "mysteries", Sq, "location_police_station", "Karen, la asesina", "Killer Karen", true),
        ("misterios::skunkape", "mysteries", Sq, "activity_hunting", "El mono zorrillo", "Skunk Ape", true),
        ("misterios::cabana", "mysteries", Sq, "ambient_house", "Cabaña del lago Tallaloko", "Lake Tallaloko cabin", true),
        ("misterios::barco", "mysteries", Sq, "location_dock", "Barco fantasma", "Ghost ship", true),
        ("misterios::volador", "mysteries", Sq, "location_monument", "El hombre que planea", "The Gliding Man", true),
        ("misterios::llorona", "mysteries", Sq, "car", "La Llorona y el auto embrujado", "La Llorona and the haunted car", true),
        ("misterios::flush", "mysteries", Sq, "store_food", "La última jalada", "The Final Flush", true),
        ("misterios::infierno", "mysteries", Sq, "location_gang_hideout", "Círculos del Infierno", "Circles of Hell", true),
        ("misterios::hyde", "mysteries", Sq, "activity_hunting_big", "La cacería de la isla Hyde", "The Hyde Island hunt", true),
        ("misterios::pentagrama", "mysteries", Sq, "marker_diamond", "El pentagrama de Capri", "The Capri pentagram", true),
        ("cartas", "exploration", Li, "ambient_collectible_card", "Cartas coleccionables", "Trading cards", true),
        ("doblones", "exploration", Li, "ambient_collectible_doubloons", "Doblones de oro", "Gold doubloons", true),
        ("listas", "exploration", Li, "ambient_collectible_playlist", "Listas de reproducción únicas", "Unique playlists", true),
        ("libros", "exploration", Li, "ambient_collectible_magazine", "Intercambios de libros", "Book swaps", true),
        ("revistas", "exploration", Li, "ambient_collectible_magazine", "Revistas", "Magazines", true),
        ("estilo", "exploration", Sq, "store_barber", "Revistas de estilo", "Style magazines", true),
        ("relojes", "exploration", Li, "ambient_watch", "Relojes de lujo", "Luxury watches", true),
        ("botellas", "exploration", Li, "ambient_collectible_bottle_message", "Mensajes en botellas", "Messages in bottles", true),
        ("wyman", "exploration", Li, "collectible_wyman", "Piezas de Wyman", "Wyman's car parts", true),
        ("flamencos", "exploration", Li, "custom_flamingo.svg", "Flamencos con cocaína", "Cocaine flamingos", true),
        ("ahol", "exploration", Li, "ambient_ahol", "Grafitis de Ahol", "Ahol street art", true),
        ("pistas::snapmatic", "exploration", Li, "ambient_1010", "Murales de 1010", "1010 murals", true),
        ("pistas::meteoritos", "exploration", Li, "ambient_collectible_meteorite", "Meteoritos", "Meteorites", true),
        ("submarino::kenton", "exploration", Li, "ambient_collectible_kentons_treasure", "Tesoros de Kenton", "Kenton's treasures", true),
        ("submarino::buceo", "exploration", Li, "ambient_collectible_kentons_treasure", "Puntos de buceo de Kenton", "Kenton's dive spots", true),
        ("submarino::naufragios", "exploration", Li, "ambient_collectible_underwater", "Naufragios", "Shipwrecks", false),
        ("submarino::criaturas", "exploration", Li, "ambient_collectible_underwater", "Criaturas marinas", "Sea creatures", false),
        ("submarino::estaciones", "exploration", Li, "ambient_collectible_underwater", "Ruinas y estaciones", "Ruins & stations", false),
        ("waink::curiosidades", "exploration", Ro, "ambient_ai_assistant", "WAiNK: Curiosidades", "WAiNK: Oddities", true),
        ("waink::emblematicos", "exploration", Ro, "ambient_ai_assistant", "WAiNK: Lugares emblemáticos", "WAiNK: Landmarks", true),
        ("waink::esculturas", "exploration", Ro, "ambient_ai_assistant", "WAiNK: Esculturas", "WAiNK: Sculptures", true),
        ("waink::peewees", "exploration", Ro, "ambient_ai_assistant", "WAiNK: Vallas de Peewees", "WAiNK: Peewees billboards", true),
        ("waink::etiquetas", "exploration", Ro, "ambient_ai_assistant", "WAiNK: No Dumping", "WAiNK: No Dumping tags", true),
        ("pistas::acertijos", "exploration", Li, "ambient_collectible", "Acertijos", "Riddles", false),
        ("pistas::alijos", "exploration", Li, "ambient_collectible", "Alijos y carteles", "Stashes & billboards", false),
        ("secretos", "exploration", Ro, "custom_egg.svg", "Secretos y easter eggs", "Secrets & easter eggs", true),
        ("lugares", "exploration", Sq, "location_monument", "Lugares y edificios", "Landmarks & buildings", false),
        ("hospitales", "exploration", Sq, "custom_hospital.svg", "Hospitales", "Hospitals", true),
        ("bomberos", "exploration", Sq, "custom_fire.svg", "Bomberos", "Fire stations", true),
        ("policia", "exploration", Sq, "location_police_station", "Comisarías", "Police stations", true),
        ("zonas_poi", "exploration", Sq, "marker_diamond", "Zonas y barrios", "Areas & neighborhoods", false),
        ("atms::comun", "opportunities", Li, "ambient_atm", "Cajeros automáticos", "ATMs", true),
        ("atms::remolcable", "opportunities", Li, "ambient_atm", "Cajeros remolcables", "Towable ATMs", true),
        ("bancos::banco", "opportunities", Oc, "location_bank", "Bancos", "Banks", true),
        ("bancos::prestamos", "opportunities", Oc, "store_loans", "Casas de préstamos", "Loan offices", true),
        ("peristas", "opportunities", Sq, "location_lock_up", "Peristas", "Fences", true),
        ("empeno::joyeria", "opportunities", Oc, "store_jewelry", "Joyerías", "Jewelry stores", false),
        ("empeno::empeno", "opportunities", Sq, "store_pawn", "Casas de empeño", "Pawn shops", false),
        ("cajas_fuertes::claves", "opportunities", Li, "ambient_safe", "Cajas y puertas con clave", "Coded safes & doors", true),
        ("cajas_fuertes::grandes", "opportunities", Li, "ambient_safe", "Cajas fuertes grandes", "Large safes", true),
        ("cajas_fuertes::cofres", "opportunities", Li, "ambient_treasure_chest", "Cofres", "Chests", true),
        ("scoop_contenedor", "opportunities", Li, "custom_scoop.svg", "Contenedores SCOOP", "SCOOP containers", true),
        ("scoop_cajon", "opportunities", Li, "custom_scoop.svg", "Cajones SCOOP", "SCOOP crates", true),
        ("laboratorios", "opportunities", Ro, "location_synthetic_lab", "Laboratorios de piedritas", "Kitty Litter labs", true),
        ("pedidos", "opportunities", Ro, "tips_car", "Pedidos de vehículos", "Vehicle requests", true),
        ("guaridas", "opportunities", Oc, "location_gang_hideout", "Guaridas y bandas", "Gang hideouts", false),
        ("veh_raros", "vehicles", Li, "car", "Vehículos únicos", "Unique vehicles", true),
        ("aparicion::autos", "vehicles", Li, "car", "Autos", "Cars", true),
        ("aparicion::motos", "vehicles", Li, "motorcycle", "Motos y bicis", "Motorcycles & bikes", true),
        ("aparicion::barcos", "vehicles", Li, "boat", "Barcos", "Boats", true),
        ("aparicion::aviones", "vehicles", Li, "plane", "Aviones", "Planes", true),
        ("aparicion::helicopteros", "vehicles", Li, "heli", "Helicópteros", "Helicopters", true),
        ("aparicion::servicio", "vehicles", Li, "vehicle_key", "De servicio y especiales", "Service & special", true),
        ("talleres::modshop", "vehicles", Sq, "store_mod_vehicle", "Talleres de modificación", "Mod shops", false),
        ("talleres::motos", "vehicles", Sq, "store_mod_bike", "Talleres de motos", "Motorcycle shops", false),
        ("talleres::paynspray", "vehicles", Sq, "store_paynspray", "Pay 'n' Spray", "Pay 'n' Spray", false),
        ("talleres::lavado", "vehicles", Sq, "store_car_wash", "Lavaderos", "Car washes", true),
        ("concesionarios", "vehicles", Sq, "store_car_showroom", "Concesionarios", "Car dealerships", true),
        ("alquiler", "vehicles", Li, "ambient_car_rental", "Alquiler de vehículos", "Vehicle rentals", true),
        ("estacionamientos", "vehicles", Sq, "custom_parking.svg", "Estacionamientos cubiertos", "Covered parking", true),
        ("combustible::nafta", "vehicles", Sq, "store_gas_station", "Estaciones de servicio", "Gas stations", false),
        ("combustible::ev", "vehicles", Li, "ambient_charge_station", "Cargadores eléctricos", "EV chargers", false),
        ("botes::muelle", "vehicles", Sq, "location_dock", "Muelles", "Docks", false),
        ("aeropuertos", "vehicles", Sq, "tips_plane", "Aeropuertos y aeródromos", "Airports & airfields", true),
        ("helipuertos", "vehicles", Sq, "location_helipad", "Helipuertos", "Helipads", true),
        ("trenes", "vehicles", Sq, "location_train_station", "Trenes y metro", "Train & metro stations", true),
        ("colectivo", "vehicles", Li, "ambient_bus_stop", "Paradas de colectivo", "Bus stops", true),
        ("ferry", "vehicles", Li, "ambient_ferry", "Ferry", "Ferry terminals", true),
        ("botes::deposito", "vehicles", Sq, "impounded", "Depósitos policiales", "Police impounds", false),
        ("armas_unicas", "weapons", Li, "ambient_store_gun", "Armas únicas", "Unique weapons", true),
        ("armerias", "weapons", Sq, "store_gun", "Armerías", "Gun shops", false),
        ("chalecos", "weapons", Sq, "custom_vest.svg", "Chalecos antibalas", "Body armor", true),
        ("paracaidas", "weapons", Li, "ambient_parachute", "Paracaídas", "Parachutes", true),
        ("atuendos", "customization", Li, "ambient_store_clothes", "Ropa para encontrar", "Clothing pickups", true),
        ("ropa::urbana", "customization", Sq, "store_clothes", "Ropa urbana", "Casual & street wear", true),
        ("ropa::deportiva", "customization", Sq, "store_clothes_sports", "Ropa deportiva", "Sportswear", true),
        ("ropa::formal", "customization", Sq, "store_clothes_formal", "Ropa formal", "Formal wear", true),
        ("ropa::usada", "customization", Sq, "store_clothes_thrift", "Ropa de segunda mano", "Thrift stores", true),
        ("ropa::zapatos", "customization", Sq, "store_shoe", "Zapaterías", "Shoe stores", true),
        ("comercios::recuerdos", "customization", Sq, "store_clothes_souvenir", "Recuerdos y playa", "Souvenirs & swimwear", true),
        ("comercios::electronica", "customization", Sq, "store_electronics", "Electrónica", "Electronics", true),
        ("barberias", "customization", Sq, "store_barber", "Peluquerías", "Barber shops", false),
        ("tatuajes", "customization", Sq, "store_tattoo", "Tatuajes", "Tattoo parlors", false),
        ("bares_comida::restaurante", "food", Sq, "store_food", "Restaurantes", "Restaurants", false),
        ("bares_comida::rapida", "food", Sq, "store_food_takeaway", "Comida rápida", "Fast food", false),
        ("bares_comida::cafe", "food", Sq, "store_snack", "Cafés y dulces", "Cafés & sweets", false),
        ("bares_comida::bar", "food", Sq, "store_bar", "Bares", "Bars", false),
        ("bares_comida::licoreria", "food", Sq, "store_liquor", "Licorerías", "Liquor stores", false),
        ("bares_comida::callejera", "food", Li, "ambient_store_kiosk", "Comida callejera", "Street food", true),
        ("comercios::minisuper", "food", Sq, "store_convenience", "Minisúpers", "Convenience stores", true),
        ("propiedades::casa", "personal", Sq, "house", "Refugios", "Safehouses", true),
        ("propiedades::garaje", "personal", Sq, "garage", "Garajes", "Garages", true),
    ]
}

fn normalize_icon_file(raw: &str) -> String {
    if raw.ends_with(".svg") || raw.ends_with(".png") {
        raw.to_string()
    } else {
        format!("blip_{raw}.png")
    }
}

pub struct FilterState {
    pub rows: Vec<MenuRow>,
    pub row_by_key: HashMap<String, usize>,
    pub split_cats: HashSet<String>,
    pub enabled_cats: HashSet<String>,
    /// Disabled split rows of an enabled category (`cat::sf`)
    pub off_sf: HashSet<String>,
    /// Active single subfilter selection for non-split categories that have `subfilters`
    pub active_subfilter: HashMap<String, HashSet<String>>,
    pub collapsed_groups: HashSet<String>,
    pub trackable_found: usize,
    pub trackable_total: usize,
}

impl FilterState {
    pub fn new(pois: &PoiDatabase) -> Self {
        let mut rows = Vec::new();
        let mut row_by_key = HashMap::new();
        let mut split_cats = HashSet::new();

        for (key, group, shape, icon_raw, label, label_en, force_icon) in raw_rows() {
            let (cat, sf) = match key.split_once("::") {
                Some((c, s)) => {
                    split_cats.insert(c.to_string());
                    (c.to_string(), Some(s.to_string()))
                }
                None => (key.to_string(), None),
            };
            let cat_fallback = pois
                .cat_index
                .get(&cat)
                .map(|&ci| pois.categories[ci].color.as_str());
            let hex = pin_fill_hex_for_row(&cat, sf.as_deref(), cat_fallback);
            let color_rgb = parse_hex_rgb(hex);

            let idx = rows.len();
            row_by_key.insert(key.to_string(), idx);
            rows.push(MenuRow {
                key: key.to_string(),
                cat,
                sf,
                group: group.to_string(),
                shape,
                icon: normalize_icon_file(icon_raw),
                label: label.to_string(),
                label_en: label_en.to_string(),
                force_icon,
                count: 0,
                found: 0,
                color_rgb,
            });
        }

        // Any extra category from pois.json not covered by LM_ROWS goes into "exploration"
        for c in &pois.categories {
            if !split_cats.contains(&c.id) && !row_by_key.contains_key(&c.id) {
                let hex = pin_fill_hex_for_row(&c.id, None, Some(c.color.as_str()));
                let idx = rows.len();
                row_by_key.insert(c.id.clone(), idx);
                rows.push(MenuRow {
                    key: c.id.clone(),
                    cat: c.id.clone(),
                    sf: None,
                    group: "exploration".to_string(),
                    shape: PinShape::Loose,
                    icon: c.icon.clone(),
                    label: c.name.clone(),
                    label_en: c.name.clone(),
                    force_icon: false,
                    count: 0,
                    found: 0,
                    color_rgb: parse_hex_rgb(hex),
                });
            }
        }

        let mut enabled_cats = HashSet::new();
        for c in &pois.categories {
            if c.default_on {
                enabled_cats.insert(c.id.clone());
            }
        }

        let mut state = Self {
            rows,
            row_by_key,
            split_cats,
            enabled_cats,
            off_sf: HashSet::new(),
            active_subfilter: HashMap::new(),
            collapsed_groups: HashSet::new(),
            trackable_found: 0,
            trackable_total: 0,
        };
        state.recount(pois, &HashSet::new());
        state
    }

    pub fn collect_all_row_icons(&self) -> Vec<String> {
        let mut set = HashSet::new();
        let mut out = Vec::new();
        for r in &self.rows {
            if !r.icon.is_empty() && set.insert(r.icon.clone()) {
                out.push(r.icon.clone());
            }
        }
        for g in LM_GROUPS {
            if set.insert(g.icon.to_string()) {
                out.push(g.icon.to_string());
            }
        }
        out
    }

    pub fn row_index_of(&self, item: &PoiItem) -> Option<usize> {
        if let Some(ref sf) = item.sf {
            let key = format!("{}::{}", item.c, sf);
            if let Some(&idx) = self.row_by_key.get(&key) {
                return Some(idx);
            }
        }
        self.row_by_key.get(&item.c).copied()
    }

    pub fn row_of(&self, item: &PoiItem) -> Option<&MenuRow> {
        self.row_index_of(item).map(|i| &self.rows[i])
    }

    /// Icon selection matching `lmIconOf(it, cat)` in visor_gtavi.html (lines 3376-3380).
    /// Always prioritizes `LM_ROWS`; uses item's own `ic` only when allowed by `lmIconOf`.
    pub fn icon_of<'a>(&'a self, item: &'a PoiItem, cat: Option<&'a PoiCategory>) -> &'a str {
        let row = self.row_of(item);
        if let Some(own) = item.ic.as_deref() {
            let forced = row.map(|r| r.force_icon).unwrap_or(false);
            let same_as_cat = cat.map(|c| own == c.icon).unwrap_or(false);
            // Los de la Ultimate Edition llevan su etiqueta siempre
            if own.starts_with("ue_") || (!own.is_empty() && !forced && !same_as_cat) {
                return own;
            }
        }
        if let Some(r) = row {
            return r.icon.as_str();
        }
        if let Some(own) = item.ic.as_deref() {
            if !own.is_empty() {
                return own;
            }
        }
        cat.map(|c| c.icon.as_str()).unwrap_or("")
    }

    pub fn shape_of(&self, item: &PoiItem) -> PinShape {
        self.row_of(item).map(|r| r.shape).unwrap_or(PinShape::Loose)
    }

    /// Matches `lmRowOn(row)` in visor_gtavi.html (line 3382).
    pub fn is_row_on(&self, row_idx: usize) -> bool {
        let row = &self.rows[row_idx];
        self.enabled_cats.contains(&row.cat)
            && !(row.sf.is_some() && self.off_sf.contains(&row.key))
    }

    /// Matches `lmSetRow(row, on)` in visor_gtavi.html (lines 3383-3393).
    pub fn set_row(&mut self, row_idx: usize, on: bool) {
        let cat = self.rows[row_idx].cat.clone();
        let key = self.rows[row_idx].key.clone();
        let has_sf = self.rows[row_idx].sf.is_some();

        let siblings: Vec<String> = if has_sf {
            self.rows
                .iter()
                .filter(|r| r.cat == cat && r.sf.is_some())
                .map(|r| r.key.clone())
                .collect()
        } else {
            Vec::new()
        };

        if on {
            if !self.enabled_cats.contains(&cat) {
                for sk in &siblings {
                    self.off_sf.insert(sk.clone());
                }
                self.enabled_cats.insert(cat);
            }
            self.off_sf.remove(&key);
        } else if has_sf {
            self.off_sf.insert(key);
            if siblings.iter().all(|sk| self.off_sf.contains(sk)) {
                self.enabled_cats.remove(&cat);
                for sk in &siblings {
                    self.off_sf.remove(sk);
                }
            }
        } else {
            self.enabled_cats.remove(&cat);
            self.active_subfilter.remove(&cat);
        }
    }

    /// Ensures a specific POI's row and subfilter are visible (`lmShowPoi`).
    pub fn show_poi(&mut self, item: &PoiItem) {
        if let Some(ridx) = self.row_index_of(item) {
            if !self.is_row_on(ridx) {
                self.set_row(ridx, true);
            }
        } else {
            self.enabled_cats.insert(item.c.clone());
        }
        if let Some(active_sf) = self.active_subfilter.get(&item.c) {
            if !item.sf.as_ref().is_some_and(|s| active_sf.contains(s)) {
                self.active_subfilter.remove(&item.c);
            }
        }
    }

    pub fn is_item_visible(&self, item: &PoiItem) -> bool {
        if !self.enabled_cats.contains(&item.c) {
            return false;
        }
        if let Some(ridx) = self.row_index_of(item) {
            if !self.is_row_on(ridx) {
                return false;
            }
        }
        if let Some(active_sf) = self.active_subfilter.get(&item.c) {
            if !item.sf.as_ref().is_some_and(|s| active_sf.contains(s)) {
                return false;
            }
        }
        true
    }

    /// Subcategoría elegida a mano (con "Todas" no hay ninguna elegida).
    pub fn sub_on(&self, cat: &str, sub: &str) -> bool {
        self.active_subfilter.get(cat).is_some_and(|s| s.contains(sub))
    }

    /// Botones de subcategoría: el primer toque deja solo esa, los siguientes suman o quitan.
    /// Al quitar la última se oculta la categoría. `None` es "Todas", que también se apaga.
    pub fn toggle_sub(&mut self, cat: &PoiCategory, sub: Option<&str>) {
        let was_on = self.enabled_cats.contains(&cat.id);
        if !was_on {
            self.active_subfilter.remove(&cat.id);
        }
        self.enabled_cats.insert(cat.id.clone());
        let Some(sub) = sub else {
            if self.active_subfilter.remove(&cat.id).is_none() && was_on {
                self.enabled_cats.remove(&cat.id);
            }
            return;
        };
        let set = self.active_subfilter.entry(cat.id.clone()).or_default();
        if !set.remove(sub) {
            set.insert(sub.to_owned());
        }
        if set.is_empty() {
            self.active_subfilter.remove(&cat.id);
            self.enabled_cats.remove(&cat.id);
        } else if cat.subfilters.iter().all(|f| set.contains(&f.id)) {
            self.active_subfilter.remove(&cat.id);
        }
    }

    pub fn collectibles_on(&self) -> bool {
        COLLECTIBLES.iter().all(|c| {
            self.enabled_cats.contains(*c)
                && !self.active_subfilter.contains_key(*c)
                && !self.off_sf.iter().any(|k| k.split_once("::").is_some_and(|(cat, _)| cat == *c))
        })
    }

    /// Turns every collectible on or off and leaves the other filters alone.
    pub fn toggle_collectibles(&mut self) {
        let on = !self.collectibles_on();
        for c in COLLECTIBLES {
            self.active_subfilter.remove(*c);
            self.off_sf.retain(|k| k.split_once("::").is_none_or(|(cat, _)| cat != *c));
            if on {
                self.enabled_cats.insert((*c).to_owned());
            } else {
                self.enabled_cats.remove(*c);
            }
        }
    }

    /// Con algo a la vista oculta todo; sin nada a la vista muestra todo.
    pub fn toggle_hide_all(&mut self, pois: &PoiDatabase) {
        self.set_all(pois, !self.any_on());
    }

    pub fn set_all(&mut self, pois: &PoiDatabase, on: bool) {
        self.off_sf.clear();
        self.active_subfilter.clear();
        self.enabled_cats.clear();
        if on {
            for c in &pois.categories {
                self.enabled_cats.insert(c.id.clone());
            }
        }
    }

    pub fn reset_defaults(&mut self, pois: &PoiDatabase) {
        self.off_sf.clear();
        self.active_subfilter.clear();
        self.enabled_cats.clear();
        for c in &pois.categories {
            if c.default_on {
                self.enabled_cats.insert(c.id.clone());
            }
        }
    }

    pub fn any_on(&self) -> bool {
        !self.enabled_cats.is_empty()
    }

    pub fn recount(&mut self, pois: &PoiDatabase, found_ids: &HashSet<String>) {
        for r in &mut self.rows {
            r.count = 0;
            r.found = 0;
        }
        let mut t_tot = 0usize;
        let mut t_fnd = 0usize;
        for item in &pois.items {
            let is_found = found_ids.contains(&item.id);
            if let Some(idx) = self.row_index_of(item) {
                self.rows[idx].count += 1;
                if is_found {
                    self.rows[idx].found += 1;
                }
            }
            if pois
                .cat_index
                .get(&item.c)
                .is_some_and(|&ci| pois.categories[ci].trackable)
            {
                t_tot += 1;
                if is_found {
                    t_fnd += 1;
                }
            }
        }
        self.trackable_found = t_fnd;
        self.trackable_total = t_tot;
    }

    pub fn active_nonsplit_subfilter_cats(&self, pois: &PoiDatabase) -> Vec<usize> {
        let mut out = Vec::new();
        for (ci, cat) in pois.categories.iter().enumerate() {
            if !cat.subfilters.is_empty()
                && !self.split_cats.contains(&cat.id)
                && self.enabled_cats.contains(&cat.id)
            {
                out.push(ci);
            }
        }
        out
    }
}

/// What counts for the collection (same list as the PC app).
pub const COLLECTIBLES: &[&str] = &[
    "cartas", "doblones", "listas", "libros", "revistas", "estilo", "relojes", "flamencos", "ahol", "botellas", "wyman",
    "armas_unicas", "atuendos", "perdibles", "waink",
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pois::PoiSubfilter;

    fn sample_db() -> PoiDatabase {
        let cats = vec![
            PoiCategory {
                id: "misterios".into(),
                group: "secretos".into(),
                name: "Misterios".into(),
                color: "#8fb8ff".into(),
                icon: "blip_secret.png".into(),
                default_on: false,
                trackable: true,
                count: 2,
                guide: String::new(),
                subfilters: vec![],
            },
            PoiCategory {
                id: "cartas".into(),
                group: "secretos".into(),
                name: "Cartas".into(),
                color: "#ffcf56".into(),
                icon: "blip_ambient_collectible_card.png".into(),
                default_on: false,
                trackable: true,
                count: 2,
                guide: String::new(),
                subfilters: vec![
                    PoiSubfilter { id: "deportes".into(), label: "Deportes".into(), count: 1 },
                    PoiSubfilter { id: "comics".into(), label: "Cómics".into(), count: 1 },
                ],
            },
        ];
        let items = vec![
            PoiItem {
                id: "m1".into(),
                c: "misterios".into(),
                sf: Some("karen".into()),
                n: "Karen 1".into(),
                x: 0.0, y: 0.0, z: 0.0,
                r: String::new(), d: String::new(), h: String::new(),
                ic: None, sub: None, alias: vec![], img: None, code: None, ch: None, step: None,
                vm: None, gz: None, spo: 0, tier: None, inc: vec![], ty: None,
            },
            PoiItem {
                id: "m2".into(),
                c: "misterios".into(),
                sf: Some("aliens".into()),
                n: "Alien 1".into(),
                x: 10.0, y: 0.0, z: 0.0,
                r: String::new(), d: String::new(), h: String::new(),
                ic: None, sub: None, alias: vec![], img: None, code: None, ch: None, step: None,
                vm: None, gz: None, spo: 0, tier: None, inc: vec![], ty: None,
            },
            PoiItem {
                id: "c1".into(),
                c: "cartas".into(),
                sf: Some("deportes".into()),
                n: "Carta Deportes".into(),
                x: 20.0, y: 0.0, z: 0.0,
                r: String::new(), d: String::new(), h: String::new(),
                ic: None, sub: None, alias: vec![], img: None, code: None, ch: None, step: None,
                vm: None, gz: None, spo: 0, tier: None, inc: vec![], ty: None,
            },
            PoiItem {
                id: "c2".into(),
                c: "cartas".into(),
                sf: Some("comics".into()),
                n: "Carta Comics".into(),
                x: 30.0, y: 0.0, z: 0.0,
                r: String::new(), d: String::new(), h: String::new(),
                ic: None, sub: None, alias: vec![], img: None, code: None, ch: None, step: None,
                vm: None, gz: None, spo: 0, tier: None, inc: vec![], ty: None,
            },
        ];
        let mut cat_index = HashMap::new();
        cat_index.insert("misterios".into(), 0);
        cat_index.insert("cartas".into(), 1);
        PoiDatabase {
            groups: vec![],
            categories: cats,
            items,
            cat_index,
            cat_colors_rgb: vec![[0.5, 0.7, 1.0], [1.0, 0.8, 0.3]],
            enabled: vec![false, false],
        }
    }

    #[test]
    fn split_subfilter_toggle_enables_only_chosen_row_and_cleans_up_on_disable() {
        let db = sample_db();
        let mut fs = FilterState::new(&db);

        let idx_karen = *fs.row_by_key.get("misterios::karen").unwrap();
        let idx_aliens = *fs.row_by_key.get("misterios::aliens").unwrap();

        assert!(!fs.is_row_on(idx_karen));
        assert!(!fs.is_row_on(idx_aliens));

        fs.set_row(idx_karen, true);
        assert!(fs.is_row_on(idx_karen));
        assert!(!fs.is_row_on(idx_aliens));
        assert!(fs.is_item_visible(&db.items[0]));
        assert!(!fs.is_item_visible(&db.items[1]));

        fs.set_row(idx_karen, false);
        assert!(!fs.enabled_cats.contains("misterios"));
        assert!(!fs.off_sf.contains("misterios::karen"));
        assert!(!fs.off_sf.contains("misterios::aliens"));
    }

    #[test]
    fn nonsplit_category_subfilters_filter_items_accurately() {
        let db = sample_db();
        let mut fs = FilterState::new(&db);
        let idx_cartas = *fs.row_by_key.get("cartas").unwrap();

        fs.set_row(idx_cartas, true);
        assert_eq!(fs.active_nonsplit_subfilter_cats(&db), vec![1]);
        assert!(fs.is_item_visible(&db.items[2]));
        assert!(fs.is_item_visible(&db.items[3]));

        fs.active_subfilter
            .insert("cartas".into(), HashSet::from(["deportes".to_string()]));
        assert!(fs.is_item_visible(&db.items[2]));
        assert!(!fs.is_item_visible(&db.items[3]));

        // Tocar de nuevo la única prendida la oculta; "Todas" las trae de vuelta
        fs.toggle_sub(&db.categories[1], Some("deportes"));
        assert!(!fs.is_item_visible(&db.items[2]) && !fs.is_item_visible(&db.items[3]));
        fs.toggle_sub(&db.categories[1], None);
        assert!(fs.is_item_visible(&db.items[2]) && fs.is_item_visible(&db.items[3]));
    }

    /// Parses a single JS array literal line from `LM_ROWS` in `referencia/visor_gtavi.html`.
    fn parse_js_row_line(line: &str) -> Option<(String, String, String, String, String, String, bool)> {
        let trimmed = line.trim();
        if !trimmed.starts_with('[') {
            return None;
        }
        let end = trimmed.rfind(']')?;
        let inner = &trimmed[1..end];
        let mut tokens: Vec<String> = Vec::new();
        let mut chars = inner.chars().peekable();
        while let Some(&ch) = chars.peek() {
            if ch.is_whitespace() || ch == ',' {
                chars.next();
                continue;
            }
            if ch == '\'' || ch == '"' {
                let quote = ch;
                chars.next();
                let mut s = String::new();
                while let Some(c) = chars.next() {
                    if c == '\\' {
                        if let Some(esc) = chars.next() {
                            s.push(esc);
                        }
                    } else if c == quote {
                        break;
                    } else {
                        s.push(c);
                    }
                }
                tokens.push(s);
            } else {
                let mut s = String::new();
                while let Some(&c) = chars.peek() {
                    if c == ',' {
                        break;
                    }
                    s.push(c);
                    chars.next();
                }
                tokens.push(s.trim().to_string());
            }
        }
        if tokens.len() < 6 {
            return None;
        }
        let force = tokens.get(6).map(|t| t == "1").unwrap_or(false);
        Some((
            tokens[0].clone(),
            tokens[1].clone(),
            tokens[2].clone(),
            tokens[3].clone(),
            tokens[4].clone(),
            tokens[5].clone(),
            force,
        ))
    }

    #[test]
    fn no_row_of_the_old_menu_was_lost() {
        let visor = std::fs::read_to_string("referencia/app_android_actual/index.html")
            .expect("Debe existir referencia/app_android_actual/index.html");
        let start = visor
            .find("const LM_ROWS = [")
            .expect("No se encontro LM_ROWS en visor_gtavi.html");
        let rest = &visor[start..];
        let end = rest
            .find("].map(")
            .expect("No se encontro fin de LM_ROWS");
        let block = &rest[..end];

        let mut ref_rows = Vec::new();
        for line in block.lines().skip(1) {
            if let Some(parsed) = parse_js_row_line(line) {
                ref_rows.push(parsed);
            }
        }

        // Las filas crecieron con las categorías del juego: ninguna de las viejas se puede perder.
        let ours: Vec<&str> = raw_rows().iter().map(|r| r.0).collect();
        for (k, ..) in &ref_rows {
            let split = format!("{k}::");
            assert!(
                k == "ropa::ropa" || ours.iter().any(|o| *o == k.as_str() || o.starts_with(&split)),
                "Falta la fila {k}"
            );
        }
        let unique: HashSet<&&str> = ours.iter().collect();
        assert_eq!(unique.len(), ours.len(), "Hay filas repetidas");
    }

    #[test]
    fn every_place_has_its_row_and_icon() {
        let raw = std::fs::read_to_string("datos/pois.json").unwrap();
        let v: serde_json::Value = serde_json::from_str(&raw).unwrap();
        let keys: HashSet<&str> = raw_rows().iter().map(|r| r.0).collect();
        for it in v["items"].as_array().unwrap() {
            let c = it["c"].as_str().unwrap();
            let ok = keys.contains(c) || it["sf"].as_str().is_some_and(|sf| keys.contains(format!("{c}::{sf}").as_str()));
            assert!(ok, "Sin fila en el menú: {} ({c})", it["id"]);
        }
        for r in raw_rows() {
            let icon = normalize_icon_file(r.3);
            assert!(std::path::Path::new("datos/icons").join(&icon).exists(), "Falta el icono {icon}");
        }
    }

    #[test]
    fn pin_fill_priority_matches_spec() {
        let mut item = PoiItem {
            id: "v1".into(),
            c: "veh_raros".into(),
            sf: None,
            n: "Auto".into(),
            x: 0.0, y: 0.0, z: 0.0,
            r: String::new(), d: String::new(), h: String::new(),
            ic: None, sub: None, alias: vec![], img: None, code: None, ch: None, step: None,
            vm: Some("garaje".into()), gz: None, spo: 0, tier: None, inc: vec![], ty: None,
        };
        // Category fallback when no sf/vm matches
        assert_eq!(pin_fill_hex_for_item(&item, Some("#111111")), "#fcd462");
        // Subfilter wins over category
        item.c = "submarino".into();
        item.sf = Some("buceo".into());
        assert_eq!(pin_fill_hex_for_item(&item, Some("#111111")), "#c5a0f5");
        item.c = "veh_raros".into();
        // Without sf or vm, GTA_PIN_FILL wins over pois.json color
        item.sf = None;
        item.vm = None;
        assert_eq!(pin_fill_hex_for_item(&item, Some("#eab308")), "#fcd462");
    }
}
