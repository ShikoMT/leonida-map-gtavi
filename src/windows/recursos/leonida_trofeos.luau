-- leonida_trofeos.luau
-- Detector de trofeos en tiempo real y avisos estilo consola para GTA VI 1.0.2.1 (VISE).
--
-- Caracteristicas:
--   * SOLO LECTURA: usa unicamente natives de consulta (nunca escribe stats ni desbloquea logros).
--   * Detecta los 55 trofeos comprobados leyendo el estado real del sistema de desafios del juego:
--       - 54 trofeos individuales: STATS::_CHAL_IS_GOAL_COMPLETE(0x348D4BE2, goal_hash)
--       - Trofeo Platino ("Vice Got a Price!"): cuando los 54 objetivos anteriores estan completos.
--   * Cartel con tres estilos, cada uno donde y como sale en su plataforma:
--       PS5 (arriba a la derecha), Xbox (abajo al centro, circulo que se abre), Steam (sube desde abajo a la derecha).
--       SHIFT + FIN cambia de estilo y muestra un ejemplo; la eleccion queda guardada.
--   * Textos en espanol latinoamericano y en ingles (deteccion automatica del idioma del juego).
--   * Persistencia por partida en vise.storage y linea de registro "LEONIDA_TROFEO <id>" para Leonida Map.
--   * Partidas avanzadas y cambios de partida: captura linea base silenciosa sin disparar carteles viejos.
--   * Trucos activos: detecta el bit de trucos de la sesion y pausa avisos/registro.
--   * Modo de prueba apagado por defecto (MODO_PRUEBA = false).
--
-- Instalacion:
--   Copiar "leonida_trofeos.luau" y la carpeta "leonida_trofeos/" dentro de "vodka-win64/scripts/".
--   Opcional: colocar imagenes PNG individuales en "scripts/leonida_trofeos/<slug>.png";
--   si no existen, se usa "scripts/leonida_trofeos/trofeo_placeholder.png".

local GameUI = require("game_ui")
local Draw = require("ui_kit_draw")

-- ---------------------------------------------------------------------------
-- Configuracion
-- ---------------------------------------------------------------------------

local MODO_PRUEBA = false          -- Apagado por defecto. En true, muestra un cartel de prueba al entrar y habilita FIN.
local TECLA = "END"                -- SHIFT + FIN cambia de estilo; FIN sola muestra un ejemplo (solo en MODO_PRUEBA).
local ESTILO_INICIAL = "ps5"       -- "ps5", "xbox" o "steam" (la primera vez; despues manda lo elegido).
local IDIOMA = "auto"              -- "auto" (detecta idioma del juego), "es" (espanol latino) o "en" (ingles).

local POLL_INTERVAL_SEC = 1.0      -- 1 lectura completa por segundo (< 0.3 ms; sin caida de FPS).
local SETTLE_SEC = 2.5             -- Espera tras terminar la pantalla de carga antes de fijar linea base.
local SILENCIO_SEC = 45            -- Tras cargar, el juego tarda en marcar trofeos viejos (visto: 17 s): se anotan sin cartel.
local LOG_MAX_POR_TICK = 4         -- Limite seguro por tick (VISE admite hasta 16 lineas/tick).
local SALTO_CAMBIO_PARTIDA = 5     -- Si >= 5 trofeos no-platino pasan a true en un solo ciclo, se trata como cambio de partida.

-- Tiempos del cartel (segundos)
local FADE_IN_SEC = 0.45
local HOLD_SEC = 5.00
local FADE_OUT_SEC = 0.45
local PAUSA_COLA_SEC = 0.35

-- Rutas de imagen (relativas a vodka-win64/scripts/)
local CARPETA_IMAGENES = "leonida_trofeos/"

-- Claves de almacenamiento en vise.storage
local STORAGE_VERSION = "lt_v1"
local STORAGE_KEY_VER = "lt_ver"
local STORAGE_KEY_SAVES = "lt_saves"
local STORAGE_KEY_ESTILO = "lt_estilo"
local MAX_SAVES_GUARDADAS = 16

-- ---------------------------------------------------------------------------
-- Natives de SOLO LECTURA (hashes verificados en profiles/natives.1.0.2.1.json)
-- ---------------------------------------------------------------------------

local N_CHAL_IS_GOAL_COMPLETE = "0x964F8E147088502A"    -- STATS::_CHAL_IS_GOAL_COMPLETE(u32, u32) -> bool
local N_TELEMETRY_SCRIPT_FLAGS = "0x2538D1A96F333EA8"   -- MISC::_TELEMETRY_CONTEXT_GET_SCRIPT_FLAGS() -> u32
local N_IS_LOADING_SCREEN = "0x6F9A64F38E2B40A7"        -- DLC::GET_IS_LOADING_SCREEN_ACTIVE() -> bool
local N_SAVEGAME_LOAD_PENDING = "0x91C7DC428878E14F"    -- SCRIPT::_SAVEGAME_IS_LOAD_PENDING() -> bool
-- NO usar SCRIPT::_SAVEGAME_IS_RESTORE_PENDING (0x32F9620FEFF5CD24): escribe en dos punteros que hay que
-- pasarle; llamada sin ellos deja trabado el juego (cierre del 28/12/2026).
local N_PLAYER_PED_ID = "0x6471F11FF69D8A77"            -- PLAYER::PLAYER_PED_ID() -> handle
local N_GET_CURRENT_LANGUAGE = "0x397CA033246E825A"     -- LOCALIZATION::GET_CURRENT_LANGUAGE() -> u32

-- Categoria maestra de logros en g_ChallengeMgr (pack/story000/story000.rpf@3e3077000)
local CAT_LOGROS = 0x348D4BE2

-- Hashes JOAAT32 devueltos por LOCALIZATION::GET_CURRENT_LANGUAGE en GTA VI 1.0.2.1
local LANG_HASH_ES_MX = 0xA39448F0 -- joaat("es-mx")
local LANG_HASH_ES = 0xC15B10C4    -- joaat("es")

-- Bit de trucos activos en MISC::_TELEMETRY_CONTEXT_GET_SCRIPT_FLAGS (script c3607fd5@0x9c9eb)
local TELEMETRY_FLAG_CHEATS = 0x08

-- ---------------------------------------------------------------------------
-- Textos (espanol latinoamericano e ingles, sin emojis)
-- ---------------------------------------------------------------------------

local TEXTOS = {
    es = {
        obtenido = "Trofeo obtenido",
        logro = "Logro desbloqueado",
        logro_steam = "¡Logro desbloqueado!",
        niveles = {
            Bronze = "Bronce",
            Silver = "Plata",
            Gold = "Oro",
            Platinum = "Platino",
        },
    },
    en = {
        obtenido = "Trophy earned",
        logro = "Achievement unlocked",
        logro_steam = "Achievement unlocked!",
        niveles = {
            Bronze = "Bronze",
            Silver = "Silver",
            Gold = "Gold",
            Platinum = "Platinum",
        },
    },
}

local COLORES_NIVEL = {
    Bronze = { 205, 127, 50, 1 },
    Silver = { 204, 214, 224, 1 },
    Gold = { 245, 197, 66, 1 },
    Platinum = { 128, 208, 255, 1 },
}

-- ---------------------------------------------------------------------------
-- Catalogo de los 55 trofeos COMPROBADOS
-- Indice 1..54 = tabla de CAchievementMgr (0x147134028) y 3e3077000.pso.
-- Indice 55    = Platino (xbl_id 1000, se cumple cuando 1..54 estan completos).
-- { bit_idx, xbl_id, goal_hash, slug, nombre, nivel, g }
-- ---------------------------------------------------------------------------

local TROFEOS = {
    { 1,   1,     0xAF850E8D, "just-like-paradise",               "Just Like Paradise",               "Bronze",   5 },
    { 2,   2,     0xBD49AA16, "paradise-lost",                    "Paradise Lost",                    "Bronze",   20 },
    { 3,   3,     0x21257204, "t-s-ass-drug-money",               "T**s Ass Drug Money",              "Bronze",   20 },
    { 4,   4,     0x13A0D6FB, "vice-city-baby",                   "Vice City, Baby!",                 "Bronze",   20 },
    { 5,   5,     0x45CB3B4F, "top-of-the-world-ma",              "Top Of The World, Ma",             "Bronze",   20 },
    { 6,   6,     0x36399C2C, "you-gotta-know-when-to-get-off",   "You Gotta Know When to Get Off",   "Gold",     50 },
    { 7,   7,     0xD88DE0DA, "trust",                            "Trust",                            "Bronze",   10 },
    { 8,   8,     0xCADB4575, "break-the-bank",                   "Break the Bank",                   "Bronze",   25 },
    { 9,   9,     0xFD1BA9F1, "family-matters",                   "Family Matters",                   "Bronze",   15 },
    { 10,  10,    0x3C690B8E, "dwnfall",                          "DWNFALL",                          "Bronze",   15 },
    { 11,  11,    0x2241D73C, "hi-jacked",                        "Hi-Jacked",                        "Bronze",   25 },
    { 12,  12,    0xCABD2838, "snow-storm",                       "Snow Storm",                       "Bronze",   25 },
    { 13,  13,    0x8B8E2C87, "a-long-road",                      "A Long Road",                      "Gold",     100 },
    { 14,  14,    0xBF719465, "cunning-stunts",                   "Cunning Stunts",                   "Silver",   40 },
    { 15,  15,    0x2778E472, "master-of-none",                   "Master of None",                   "Bronze",   20 },
    { 16,  16,    0x15884091, "the-shootist",                     "The Shootist",                     "Silver",   40 },
    { 17,  17,    0x62EBDB5B, "top-fun",                          "Top Fun",                          "Bronze",   15 },
    { 18,  18,    0xF92507CB, "earn-cash-not-kudos",              "Earn Cash, Not Kudos",             "Bronze",   20 },
    { 19,  19,    0x44AE9EE1, "baited-my-tackle",                 "Baited My Tackle",                 "Bronze",   10 },
    { 20,  20,    0x71DF7942, "stick-fiddler",                    "Stick Fiddler",                    "Bronze",   10 },
    { 21,  21,    0xD6A01A0D, "road-to-rehabilitation",           "Road to Rehabilitation",           "Bronze",   15 },
    { 22,  22,    0x0918FEFE, "this-was-no-boat-accident",        "This Was No Boat Accident",        "Bronze",   15 },
    { 23,  23,    0xEA51C170, "the-lone-rider",                   "The Lone Rider",                   "Bronze",   15 },
    { 24,  24,    0x69DC408B, "strangers-freaks",                 "Strangers & Freaks",               "Silver",   30 },
    { 25,  25,    0x9C9825FE, "supply-demand",                    "Supply & Demand",                  "Bronze",   20 },
    { 26,  26,    0x8DFF08CC, "spin-on-this",                     "Spin On This!",                    "Bronze",   15 },
    { 27,  27,    0x8450C383, "positive-mental-attitude",         "Positive Mental Attitude",         "Bronze",   10 },
    { 28,  28,    0xCBE6D2AE, "fair-game",                        "Fair Game",                        "Bronze",   15 },
    { 29,  29,    0x6A1D0F1C, "don-t-touch-my-deck",              "Don't Touch My Deck",              "Silver",   30 },
    { 30,  30,    0xAD7995D4, "you-wainker",                      "You WAiNKer!",                     "Silver",   30 },
    { 31,  31,    0xDDA87631, "one-last-thing",                   "One Last Thing",                   "Bronze",   5 },
    { 32,  32,    0xDCAA0171, "hot-together",                     "Hot Together",                     "Bronze",   20 },
    { 33,  33,    0x4BE1DFE3, "retail-therapy",                   "Retail Therapy",                   "Bronze",   20 },
    { 34,  34,    0x39C83BB0, "whip-it-good",                     "Whip It Good",                     "Bronze",   20 },
    { 35,  35,    0xB56D32F8, "gunslinger",                       "Gunslinger",                       "Bronze",   10 },
    { 36,  36,    0xA3730F04, "catch-me-if-you-can",              "Catch Me If You Can",              "Bronze",   10 },
    { 37,  37,    0x12EA6DF1, "challenging-tank",                 "Challenging Tank",                 "Bronze",   10 },
    { 38,  38,    0x008AC932, "sneakthief",                       "Sneakthief",                       "Bronze",   10 },
    { 39,  39,    0x5C818122, "maximum-withdrawal",               "Maximum Withdrawal",               "Silver",   40 },
    { 40,  40,    0xCA205C52, "a-classic-blitz-play",             "A Classic Blitz Play",             "Bronze",   10 },
    { 41,  41,    0x713A950B, "the-goodtime-state",               "The Goodtime State",               "Bronze",   20 },
    { 42,  42,    0xAA5D8750, "pest-control",                     "Pest Control",                     "Bronze",   20 },
    { 43,  43,    0xB8672363, "in-the-beginning",                 "In The Beginning...",              "Bronze",   5 },
    { 44,  44,    0xD5005C95, "capital-offense",                  "Capital Offense",                  "Bronze",   5 },
    { 45,  45,    0xE2C2F81A, "let-s-go-bowling",                 "Let's Go Bowling",                 "Bronze",   5 },
    { 46,  46,    0xD51B5CC7, "personal-best",                    "Personal Best",                    "Bronze",   5 },
    { 47,  47,    0xE37DF98C, "actions-speak-louder",             "Actions Speak Louder",             "Bronze",   5 },
    { 48,  48,    0xF13A1508, "bad-luck-i-guess",                 "Bad Luck, I Guess",                "Bronze",   5 },
    { 49,  49,    0x01F9B687, "the-truth-is-out-there",           "The Truth Is Out There",           "Bronze",   5 },
    { 50,  50,    0x37BCA20C, "ten-pin",                          "Ten Pin",                          "Bronze",   5 },
    { 51,  51,    0xBF0895B1, "dime-on-the-dollar",               "Dime on the Dollar",               "Bronze",   20 },
    { 52,  52,    0x04A5A0CE, "treat-yo-self",                    "Treat Yo Self",                    "Bronze",   15 },
    { 53,  53,    0x72CDFD39, "little-boxes",                     "Little Boxes",                     "Bronze",   15 },
    { 54,  54,    0x25E86353, "on-the-spot",                      "On the Spot",                      "Bronze",   15 },
    { 55,  1000,  0x00000000, "vice-got-a-price",                 "Vice Got a Price!",                "Platinum", 0 },
}

-- Nombres en espanol, tal como salen en PlayStation (los que faltan quedan en ingles alla tambien)
local NOMBRES_ES = {
    ["just-like-paradise"] = "Just Like Paradise",
    ["paradise-lost"] = "El paraíso perdido",
    ["t-s-ass-drug-money"] = "T***s, culos y dinero de las drogas",
    ["vice-city-baby"] = "¡Vice City, baby!",
    ["top-of-the-world-ma"] = "En la cima del mundo, mamá",
    ["you-gotta-know-when-to-get-off"] = "Hay que saber cuándo dejarlo",
    ["trust"] = "¿Confías en mí?",
    ["break-the-bank"] = "La banca no siempre gana",
    ["family-matters"] = "Cosas de casa",
    ["dwnfall"] = "DWN NADIE",
    ["hi-jacked"] = "Un golpe de altos vuelos",
    ["snow-storm"] = "Tormenta de nieve",
    ["a-long-road"] = "A Long Road",
    ["cunning-stunts"] = "Cunning Stunts",
    ["master-of-none"] = "Quien mucho abarca...",
    ["the-shootist"] = "Puntería fina",
    ["top-fun"] = "Top Fun",
    ["earn-cash-not-kudos"] = "Gana pasta, no kudos",
    ["baited-my-tackle"] = "Muérdeme el anzuelo",
    ["stick-fiddler"] = "Toquetea la palanca",
    ["road-to-rehabilitation"] = "Camino a la rehabilitación",
    ["this-was-no-boat-accident"] = "No fue un accidente de navegación",
    ["the-lone-rider"] = "A solas por el asfalto",
    ["strangers-freaks"] = "Extraños y locos",
    ["supply-demand"] = "Oferta y demanda",
    ["spin-on-this"] = "Spin On This!",
    ["positive-mental-attitude"] = "Actitud mental positiva",
    ["fair-game"] = "Caza mayor",
    ["don-t-touch-my-deck"] = "No me toques la baraja",
    ["you-wainker"] = "¡WAiNKea!",
    ["one-last-thing"] = "Una cosa más",
    ["hot-together"] = "Hot Together",
    ["retail-therapy"] = "Terapia de cheque",
    ["whip-it-good"] = "Whip It Good",
    ["gunslinger"] = "En el blanco",
    ["catch-me-if-you-can"] = "Atrápame si puedes",
    ["challenging-tank"] = "Al atanque",
    ["sneakthief"] = "De guante blanco",
    ["maximum-withdrawal"] = "Pánico bancario",
    ["a-classic-blitz-play"] = "El típico golpe por sorpresa",
    ["the-goodtime-state"] = "El estado de la diversión",
    ["pest-control"] = "Control de plagas",
    ["in-the-beginning"] = "Al principio...",
    ["capital-offense"] = "Pecado Capital",
    ["let-s-go-bowling"] = "¿Unos bolos?",
    ["personal-best"] = "Plusmarca personal",
    ["actions-speak-louder"] = "Los actos pesan más que las palabras",
    ["bad-luck-i-guess"] = "Mala suerte, supongo",
    ["the-truth-is-out-there"] = "La verdad está ahí fuera",
    ["ten-pin"] = "Pleno",
    ["dime-on-the-dollar"] = "Dinero nuevecito",
    ["treat-yo-self"] = "Date un capricho",
    ["little-boxes"] = "Colección a resguardo",
    ["on-the-spot"] = "Siempre a tu disposición",
    ["vice-got-a-price"] = "¡El vicio tiene un precio!",
}

local IDX_PLATINO = 55
local TOTAL_NO_PLATINO = 54

-- ---------------------------------------------------------------------------
-- Utilidades de mascara de 55 bits (exactas en Luau: dos bloques de 28 bits)
-- ---------------------------------------------------------------------------

local function mask_new(lo, hi)
    return { lo = lo or 0, hi = hi or 0 }
end

local function mask_get(m, idx)
    if idx <= 28 then
        return bit32.btest(m.lo, bit32.lshift(1, idx - 1))
    end
    return bit32.btest(m.hi, bit32.lshift(1, idx - 29))
end

local function mask_set(m, idx)
    if idx <= 28 then
        m.lo = bit32.bor(m.lo, bit32.lshift(1, idx - 1))
    else
        m.hi = bit32.bor(m.hi, bit32.lshift(1, idx - 29))
    end
end

local function mask_to_hex(m)
    return string.format("%07x%07x", m.hi, m.lo)
end

local function mask_from_hex(s)
    if type(s) ~= "string" or #s ~= 14 then
        return mask_new(0, 0)
    end
    local hi = tonumber(string.sub(s, 1, 7), 16) or 0
    local lo = tonumber(string.sub(s, 8, 14), 16) or 0
    return mask_new(lo, hi)
end

local function mask_is_subset(sub, sup)
    return bit32.band(sub.lo, sup.lo) == sub.lo and bit32.band(sub.hi, sup.hi) == sub.hi
end

local function mask_union(dst, src)
    dst.lo = bit32.bor(dst.lo, src.lo)
    dst.hi = bit32.bor(dst.hi, src.hi)
end

local function mask_popcount(m)
    local n = 0
    for i = 1, IDX_PLATINO do
        if mask_get(m, i) then
            n += 1
        end
    end
    return n
end

-- ---------------------------------------------------------------------------
-- Persistencia por partida (vise.storage)
-- ---------------------------------------------------------------------------

-- Lista de partidas conocidas: { id = "s1", seen = mask, shown = mask, logged = mask }
local saved_profiles = {}
local active_profile = nil

local function serialize_profiles()
    local parts = {}
    for i = 1, #saved_profiles do
        local p = saved_profiles[i]
        parts[#parts + 1] = p.id .. ":" .. mask_to_hex(p.seen) .. ":" .. mask_to_hex(p.shown) .. ":" .. mask_to_hex(p.logged)
    end
    return table.concat(parts, ";")
end

local function persist_profiles()
    pcall(function()
        vise.storage.set(STORAGE_KEY_VER, STORAGE_VERSION)
        vise.storage.set(STORAGE_KEY_SAVES, serialize_profiles())
    end)
end

local function load_profiles()
    saved_profiles = {}
    pcall(function()
        if vise.storage.get(STORAGE_KEY_VER) ~= STORAGE_VERSION then
            return
        end
        local raw = vise.storage.get(STORAGE_KEY_SAVES)
        if type(raw) ~= "string" or raw == "" then
            return
        end
        for entry in string.gmatch(raw, "[^;]+") do
            local id, seen_h, shown_h, logged_h = string.match(entry, "^([^:]+):(%x+):(%x+):(%x+)$")
            if id ~= nil and seen_h ~= nil and shown_h ~= nil and logged_h ~= nil then
                saved_profiles[#saved_profiles + 1] = {
                    id = id,
                    seen = mask_from_hex(seen_h),
                    shown = mask_from_hex(shown_h),
                    logged = mask_from_hex(logged_h),
                }
            end
        end
    end)
end

-- Empareja una linea base con la partida compatible mas cercana (o crea una nueva).
local function select_profile_for_baseline(base_mask)
    local best = nil
    local best_score = -1

    for i = 1, #saved_profiles do
        local p = saved_profiles[i]
        -- Coincidencia exacta o continuacion monotona (la partida avanzo desde el ultimo registro)
        if p.seen.lo == base_mask.lo and p.seen.hi == base_mask.hi then
            best = p
            break
        end
        if mask_is_subset(p.seen, base_mask) then
            local c = mask_popcount(p.seen)
            if c > best_score then
                best_score = c
                best = p
            end
        end
    end

    if best ~= nil then
        mask_union(best.seen, base_mask)
        mask_union(best.shown, base_mask)
        return best
    end

    -- Partida distinta (por ejemplo, nueva partida o ranura con menos trofeos)
    local next_num = #saved_profiles + 1
    while #saved_profiles >= MAX_SAVES_GUARDADAS do
        table.remove(saved_profiles, 1)
    end
    local created = {
        id = "s" .. tostring(next_num),
        seen = mask_new(base_mask.lo, base_mask.hi),
        shown = mask_new(base_mask.lo, base_mask.hi),
        logged = mask_new(0, 0),
    }
    saved_profiles[#saved_profiles + 1] = created
    return created
end

-- ---------------------------------------------------------------------------
-- Cola de registro hacia vise.log (respetando el limite de lineas por tick)
-- ---------------------------------------------------------------------------

local log_queue = {}

local function queue_trophy_log(slug)
    log_queue[#log_queue + 1] = "LEONIDA_TROFEO " .. slug
end

-- Para la tarjeta de Leonida Map: solo los que tambien muestran cartel aca.
-- Va antes que la linea comun, asi la app no avisa dos veces.
local function queue_new_trophy_log(slug)
    log_queue[#log_queue + 1] = "LEONIDA_TROFEO_NUEVO " .. slug
end

local function flush_log_queue()
    local sent = 0
    while sent < LOG_MAX_POR_TICK and #log_queue > 0 do
        local line = table.remove(log_queue, 1)
        pcall(vise.log, line)
        sent += 1
    end
end

-- ---------------------------------------------------------------------------
-- Lectura segura de natives (solo lectura)
-- ---------------------------------------------------------------------------

local function safe_bool(hash, sig, ...)
    local ok, val = pcall(vise.native.call, hash, sig, ...)
    if ok then
        return val == true, true
    end
    return false, false
end

local function safe_u32(hash, sig, ...)
    local ok, val = pcall(vise.native.call, hash, sig, ...)
    if ok and type(val) == "number" then
        return val, true
    end
    return 0, false
end

-- Motivo por el que ahora no se puede leer, o nil: "partida" (se esta cargando un guardado),
-- "pantalla" (pantalla de carga) o "personaje" (no hay personaje: cinematica, cambio de personaje).
local function pause_reason()
    if safe_bool(N_SAVEGAME_LOAD_PENDING, "->b") then
        return "partida"
    end
    if safe_bool(N_IS_LOADING_SCREEN, "->b") then
        return "pantalla"
    end
    local ok, ped = pcall(vise.native.call, N_PLAYER_PED_ID, "->h")
    if not ok or not vise.native.handle_valid(ped) then
        return "personaje"
    end
    return nil
end

local function are_cheats_active()
    local flags, ok = safe_u32(N_TELEMETRY_SCRIPT_FLAGS, "->u32")
    if ok and bit32.btest(flags, TELEMETRY_FLAG_CHEATS) then
        return true
    end
    return false
end

local function detect_language()
    if IDIOMA == "es" or IDIOMA == "en" then
        return IDIOMA
    end
    local lang_hash, ok = safe_u32(N_GET_CURRENT_LANGUAGE, "->u32")
    if not ok then
        return "es"
    end
    if lang_hash == LANG_HASH_ES_MX or lang_hash == LANG_HASH_ES then
        return "es"
    end
    return "en"
end

-- Lee los 54 objetivos individuales y deriva el Platino (55).
-- Devuelve: mask, ok_count (cantidad de llamadas exitosas sobre 54).
local function read_all_trophies()
    local m = mask_new(0, 0)
    local ok_count = 0
    local completed_count = 0

    for i = 1, TOTAL_NO_PLATINO do
        local t = TROFEOS[i]
        local done, ok = safe_bool(N_CHAL_IS_GOAL_COMPLETE, "u32,u32->b", CAT_LOGROS, t[3])
        if ok then
            ok_count += 1
            if done then
                mask_set(m, i)
                completed_count += 1
            end
        end
    end

    if ok_count == TOTAL_NO_PLATINO and completed_count == TOTAL_NO_PLATINO then
        mask_set(m, IDX_PLATINO)
    end

    return m, ok_count
end

-- ---------------------------------------------------------------------------
-- Imagenes y cartel animado estilo consola (cola secuencial)
-- ---------------------------------------------------------------------------

-- Draw.picture ya guarda cada imagen, y la vuelve a cargar si el juego reinicia su interfaz.
local function get_picture(archivo)
    local nombre = string.gsub(archivo, "[^%w]", "_")
    local ok, p = pcall(Draw.picture, CARPETA_IMAGENES .. archivo .. ".png", "leonida_trofeo_" .. nombre)
    if ok then
        return p
    end
    return nil
end

local function get_trophy_picture(slug)
    return get_picture(slug) or get_picture("trofeo_placeholder")
end

-- Cola FIFO de carteles pendientes
local banner_queue = {}
local active_banner = nil
local queue_gap_timer = 0.0
local current_lang = "es"

local ESTILOS = { "ps5", "xbox", "steam" }
local estilo = ESTILO_INICIAL
pcall(function()
    local guardado = vise.storage.get(STORAGE_KEY_ESTILO)
    for i = 1, #ESTILOS do
        if guardado == ESTILOS[i] then
            estilo = guardado
        end
    end
end)

-- Leonida Map lee esta linea para usar el mismo estilo
local function log_style()
    pcall(vise.log, "leonida_trofeos: estilo " .. estilo)
end

local function enqueue_banner(trophy_entry, is_test)
    banner_queue[#banner_queue + 1] = {
        slug = trophy_entry[4],
        nombre = trophy_entry[5],
        nivel = trophy_entry[6],
        g = trophy_entry[7],
        is_test = is_test == true,
        elapsed = 0.0,
        fallback_sent = false,
    }
end

local function ease_out_cubic(t)
    local inv = 1.0 - math.clamp(t, 0.0, 1.0)
    return 1.0 - inv * inv * inv
end

local function ease_in_cubic(t)
    local c = math.clamp(t, 0.0, 1.0)
    return c * c * c
end

local function draw_fallback_cup(x, y, size, accent)
    -- Emblema geometrico limpio si el host no puede cargar PNG
    local bg = { 26, 26, 38, 0.96 }
    Draw.round_rect(x, y, size, size, 10, bg)
    Draw.frame(x, y, size, size, 2, accent)
    local cx = x + size * 0.5
    Draw.round_rect(cx - size * 0.24, y + size * 0.20, size * 0.48, size * 0.34, 6, accent)
    Draw.rect(cx - size * 0.07, y + size * 0.52, size * 0.14, size * 0.18, accent)
    Draw.round_rect(cx - size * 0.22, y + size * 0.68, size * 0.44, size * 0.11, 3, accent)
end

local BLANCO = { 255, 255, 255, 1 }

local function draw_cup(x, y, size, color)
    local p = get_picture("copa")
    if p ~= nil then
        Draw.image(p, x, y, size, size, color)
    end
end

-- PlayStation 5: tarjeta gris oscura arriba a la derecha; entra desde el borde.
local function draw_ps5(b, d)
    local w, h = 470, 104
    local x = d.sw - w - 40 + (1 - d.p) * 90
    local y = 40
    Draw.set_alpha(d.p)
    Draw.shadow(x, y, w, h, 18, { 0, 0, 0, 0.45 })
    Draw.round_rect(x, y, w, h, 10, { 35, 37, 41, 0.96 })
    local pic = get_trophy_picture(b.slug)
    if pic ~= nil then
        Draw.image(pic, x + 12, y + 12, 80, 80, BLANCO)
    else
        draw_fallback_cup(x + 12, y + 12, 80, d.accent)
    end
    local tx = x + 110
    local tw = w - 110 - 18
    Draw.text(d.nombre, tx, y + 13, { size = 25, face = "bold", color = { 245, 245, 247, 1 }, max_width = tw })
    draw_cup(tx, y + 45, 19, d.accent)
    Draw.text(d.nivel, tx + 28, y + 43, { size = 19, color = { 205, 207, 212, 1 }, max_width = tw - 28 })
    Draw.text(d.t.obtenido, tx, y + 69, { size = 18, color = { 160, 163, 170, 1 }, max_width = tw })
end

-- Xbox: abajo al centro. Aparece un circulo verde, se abre a los lados y al final se cierra.
local function draw_xbox(b, d)
    local h = 84
    local linea = tostring(b.g) .. " G  -  " .. d.nombre
    local full = 440
    local okm, ancho = pcall(Draw.measure, linea, 24, "bold")
    if okm and type(ancho) == "number" then
        full = math.clamp(ancho + h + 14 + 38, 340, 640)
    end
    local e = b.elapsed
    local pop = ease_out_cubic(e / 0.30)
    local open = ease_out_cubic((e - 0.55) / 0.45)
    local left = d.total - e
    if left < 0.95 then
        open = 1 - ease_in_cubic((0.95 - left) / 0.45)
    end
    if left < 0.35 then
        pop = 1 - ease_in_cubic((0.35 - left) / 0.35)
    end
    local s = h * pop
    if s < 2 then
        return
    end
    local w = s + (full - h) * open
    local cx = d.sw * 0.5
    local x = cx - w * 0.5
    local y = 1080 - 120 - h + (h - s) * 0.5
    Draw.set_alpha(math.min(1, pop * 1.5))
    if open > 0.01 then
        Draw.round_rect(x, y, w, s, s * 0.5, { 32, 34, 32, 0.96 })
    end
    Draw.shape("circle", x, y, s, s, { 16, 124, 16, 1 })
    -- Primero la copa; al abrirse aparece la imagen del logro.
    if open < 0.5 then
        draw_cup(x + s * 0.24, y + s * 0.24, s * 0.52, BLANCO)
    else
        local pic = get_picture("redondo_" .. b.slug)
        if pic ~= nil then
            Draw.image(pic, x + 4, y + 4, s - 8, s - 8, BLANCO)
        else
            draw_cup(x + s * 0.24, y + s * 0.24, s * 0.52, BLANCO)
        end
    end
    if open > 0.6 then
        Draw.set_alpha((open - 0.6) / 0.4)
        local tx = x + h + 14
        local tw = full - h - 14 - 34
        Draw.text(d.t.logro, tx, y + 14, { size = 21, color = { 214, 218, 214, 1 }, max_width = tw })
        Draw.text(linea, tx, y + 41, { size = 24, face = "bold", color = BLANCO, max_width = tw })
    end
end

-- Steam: sube desde el borde de abajo a la derecha y vuelve a bajar. Sin transparencia.
local function draw_steam(b, d)
    local w, h = 420, 100
    local x = d.sw - w
    local y = 1080 - h * d.p
    Draw.set_alpha(1)
    Draw.rect(x, y, w, h, { 23, 26, 33, 1 })
    Draw.shape("fade_down", x, y, w, h, { 42, 71, 94, 0.55 })
    Draw.frame(x, y, w, h, 1, { 61, 68, 80, 1 })
    local pic = get_trophy_picture(b.slug)
    if pic ~= nil then
        Draw.image(pic, x + 16, y + 16, 68, 68, BLANCO)
    else
        draw_fallback_cup(x + 16, y + 16, 68, d.accent)
    end
    local tx = x + 102
    local tw = w - 102 - 16
    Draw.text(d.t.logro_steam, tx, y + 24, { size = 21, color = BLANCO, max_width = tw })
    Draw.text(d.nombre, tx, y + 52, { size = 20, color = { 139, 147, 158, 1 }, max_width = tw })
end

local DIBUJAR = { ps5 = draw_ps5, xbox = draw_xbox, steam = draw_steam }

local function update_and_draw_banner(dt)
    if active_banner == nil then
        if queue_gap_timer > 0 then
            queue_gap_timer = math.max(0.0, queue_gap_timer - dt)
            return
        end
        if #banner_queue > 0 then
            active_banner = table.remove(banner_queue, 1)
            active_banner.elapsed = 0.0
            active_banner.estilo = estilo
            current_lang = detect_language()
        else
            return
        end
    end

    local b = active_banner
    local total_dur = FADE_IN_SEC + HOLD_SEC + FADE_OUT_SEC
    b.elapsed += dt
    if b.elapsed >= total_dur then
        active_banner = nil
        queue_gap_timer = PAUSA_COLA_SEC
        return
    end

    local lang = TEXTOS[current_lang] or TEXTOS.es
    local nombre = b.nombre
    if current_lang == "es" then
        nombre = NOMBRES_ES[b.slug] or nombre
    end
    local progress = 1.0
    if b.elapsed < FADE_IN_SEC then
        progress = ease_out_cubic(b.elapsed / FADE_IN_SEC)
    elseif b.elapsed > FADE_IN_SEC + HOLD_SEC then
        progress = 1.0 - ease_in_cubic((b.elapsed - FADE_IN_SEC - HOLD_SEC) / FADE_OUT_SEC)
    end

    local ok_draw = pcall(function()
        Draw.begin_frame(dt)
        if Draw.backend() == "record" or Draw.backend() == nil then
            Draw.end_frame()
            error("draw_unavailable")
        end
        local ok, err = pcall(DIBUJAR[b.estilo], b, {
            sw = Draw.width(),
            p = progress,
            total = total_dur,
            t = lang,
            nombre = nombre,
            nivel = lang.niveles[b.nivel] or b.nivel,
            accent = COLORES_NIVEL[b.nivel] or COLORES_NIVEL.Bronze,
        })
        Draw.set_alpha(1.0)
        Draw.end_frame()
        if not ok then
            error(err)
        end
    end)

    -- Respaldo opcional con GameUI.notice("toast", ...) si Draw no estuviera disponible
    if not ok_draw and not b.fallback_sent then
        b.fallback_sent = true
        pcall(GameUI.notice, "toast", lang.obtenido, nombre, { seconds = HOLD_SEC })
    end
end

-- ---------------------------------------------------------------------------
-- Maquina de estados: espera -> linea base -> monitoreo en vivo
-- ---------------------------------------------------------------------------

local state = "waiting" -- "waiting" | "settling" | "active"
local settle_elapsed = 0.0
local poll_elapsed = 0.0
local desde_carga = 0.0
local prev_mask = mask_new(0, 0)
local cheats_logged = false
local pausa = nil           -- motivo de la pausa actual
local pausa_seg = 0.0
local tras_pantalla = false -- hubo una pantalla de carga desde la ultima lectura
local test_auto_triggered = false
local test_index = 1

local function enter_loading_state(reason)
    if state ~= "waiting" then
        pcall(vise.log, "leonida_trofeos: reiniciando linea base (" .. reason .. ")")
    end
    state = "waiting"
    settle_elapsed = 0.0
    poll_elapsed = 0.0
    cheats_logged = false
end

local function capture_baseline()
    local m, ok_count = read_all_trophies()
    if ok_count < TOTAL_NO_PLATINO then
        return false
    end

    active_profile = select_profile_for_baseline(m)
    prev_mask = mask_new(m.lo, m.hi)

    local already_count = 0
    local newly_synced = 0
    for i = 1, IDX_PLATINO do
        if mask_get(m, i) then
            already_count += 1
            mask_set(active_profile.shown, i)
            -- Se anotan todos en cada carga: el registro empieza de cero al abrir el juego
            -- y Leonida Map puede haber estado cerrada la vez anterior.
            mask_set(active_profile.logged, i)
            queue_trophy_log(TROFEOS[i][4])
            newly_synced += 1
        end
    end

    persist_profiles()
    current_lang = detect_language()
    pcall(
        vise.log,
        string.format(
            "leonida_trofeos: linea base lista (partida=%s, ya_ganados=%d/55, sincronizados=%d, idioma=%s)",
            active_profile.id,
            already_count,
            newly_synced,
            current_lang
        )
    )
    return true
end

-- Una pantalla de carga sin aviso de guardado casi siempre es el fin de una mision o un viaje, y ahi el
-- trofeo ganado tiene que mostrar su cartel. Si en cambio lo que hay despues es justo otra partida conocida, no.
local function is_other_known_save(m)
    for i = 1, #saved_profiles do
        local p = saved_profiles[i]
        if p ~= active_profile and p.seen.lo == m.lo and p.seen.hi == m.hi then
            return true
        end
    end
    return false
end

local function poll_trophies()
    if are_cheats_active() then
        if not cheats_logged then
            cheats_logged = true
            pcall(vise.log, "leonida_trofeos: trucos activos en la sesion, deteccion pausada")
        end
        return
    end
    if cheats_logged then
        cheats_logged = false
        pcall(vise.log, "leonida_trofeos: trucos desactivados, reanudando deteccion")
    end

    local cur_mask, ok_count = read_all_trophies()
    if ok_count < TOTAL_NO_PLATINO then
        return
    end

    -- Red de seguridad 1: regresion (un logro que estaba en true paso a false -> se cargo otra partida)
    for i = 1, TOTAL_NO_PLATINO do
        if mask_get(prev_mask, i) and not mask_get(cur_mask, i) then
            pcall(vise.log, "leonida_trofeos: cambio de partida detectado por regresion, actualizando linea base")
            capture_baseline()
            desde_carga = 0.0
            return
        end
    end

    if tras_pantalla then
        tras_pantalla = false
        if (cur_mask.lo ~= prev_mask.lo or cur_mask.hi ~= prev_mask.hi) and is_other_known_save(cur_mask) then
            pcall(vise.log, "leonida_trofeos: se cargo otra partida conocida, actualizando linea base")
            capture_baseline()
            desde_carga = 0.0
            return
        end
    end

    -- Detectar transiciones false -> true
    local newly_earned = {}
    local newly_non_plat = 0
    for i = 1, IDX_PLATINO do
        if mask_get(cur_mask, i) and not mask_get(prev_mask, i) then
            newly_earned[#newly_earned + 1] = i
            if i <= TOTAL_NO_PLATINO then
                newly_non_plat += 1
            end
        end
    end

    -- Red de seguridad 2: salto masivo en un solo ciclo (>= 5 logros a la vez -> carga de partida avanzada)
    if newly_non_plat >= SALTO_CAMBIO_PARTIDA then
        pcall(
            vise.log,
            string.format(
                "leonida_trofeos: salto de %d trofeos en un ciclo, tratado como carga de partida sin carteles",
                newly_non_plat
            )
        )
        capture_baseline()
        desde_carga = 0.0
        return
    end

    prev_mask = mask_new(cur_mask.lo, cur_mask.hi)

    if #newly_earned == 0 or active_profile == nil then
        return
    end

    local dirty = false
    for k = 1, #newly_earned do
        local idx = newly_earned[k]
        local t = TROFEOS[idx]
        mask_set(active_profile.seen, idx)

        local con_cartel = not mask_get(active_profile.shown, idx) and desde_carga >= SILENCIO_SEC
        if con_cartel then
            queue_new_trophy_log(t[4])
        end

        if not mask_get(active_profile.logged, idx) then
            mask_set(active_profile.logged, idx)
            queue_trophy_log(t[4])
            dirty = true
        end

        if not mask_get(active_profile.shown, idx) then
            mask_set(active_profile.shown, idx)
            if con_cartel then
                enqueue_banner(t, false)
            end
            dirty = true
        end
    end

    if dirty then
        persist_profiles()
    end
end

-- ---------------------------------------------------------------------------
-- Bucle principal (vise.on_tick)
-- ---------------------------------------------------------------------------

load_profiles()

vise.on_tick(function(dt)
    local step = 1 / 60
    if type(dt) == "number" and dt > 0 and dt < 0.5 then
        step = dt
    end

    -- 1) Drenar cola de logs (respetando limite por tick)
    flush_log_queue()

    -- 2) Actualizar GameUI (por si se uso fallback) y dibujar cartel activo si corresponde
    pcall(GameUI.update)
    update_and_draw_banner(step)

    if not vise.native.available() then
        return
    end

    -- 3) SHIFT + FIN cambia de estilo; FIN sola muestra un ejemplo si MODO_PRUEBA esta activo.
    -- Los ejemplos nunca se guardan ni emiten LEONIDA_TROFEO.
    local ok_k, pressed = pcall(vise.input.just_pressed, TECLA)
    if ok_k and pressed then
        local ok_s, shift = pcall(vise.input.is_down, "SHIFT")
        if ok_s and shift then
            for i = 1, #ESTILOS do
                if ESTILOS[i] == estilo then
                    estilo = ESTILOS[i % #ESTILOS + 1]
                    break
                end
            end
            pcall(vise.storage.set, STORAGE_KEY_ESTILO, estilo)
            log_style()
            if active_banner ~= nil and active_banner.is_test then
                active_banner = nil
                queue_gap_timer = 0.0
            end
            enqueue_banner(TROFEOS[24], true) -- Extranos y locos
        elseif MODO_PRUEBA then
            local sample = TROFEOS[test_index]
            test_index = (test_index % #TROFEOS) + 1
            enqueue_banner(sample, true)
        end
    end

    -- 4) Control de pantallas de carga y cambios de partida
    local motivo = pause_reason()
    if motivo ~= nil then
        if pausa == nil then
            pausa_seg = 0.0
        end
        pausa = motivo
        pausa_seg += step
        if motivo == "partida" or state ~= "active" then
            enter_loading_state("carga de partida")
        elseif motivo == "pantalla" then
            tras_pantalla = true
        end
        return
    end
    if pausa ~= nil then
        if pausa_seg >= 1.0 then
            pcall(vise.log, string.format("leonida_trofeos: sigue despues de %.1f s (%s)", pausa_seg, pausa))
        end
        pausa = nil
    end

    if state == "waiting" then
        state = "settling"
        settle_elapsed = 0.0
        return
    end

    if state == "settling" then
        settle_elapsed += step
        if settle_elapsed >= SETTLE_SEC then
            if capture_baseline() then
                state = "active"
                poll_elapsed = 0.0
                desde_carga = 0.0
                if MODO_PRUEBA and not test_auto_triggered then
                    test_auto_triggered = true
                    -- Muestra dos carteles seguidos para probar la cola y niveles
                    enqueue_banner(TROFEOS[14], true) -- Cunning Stunts (Plata)
                    enqueue_banner(TROFEOS[55], true) -- Vice Got a Price! (Platino)
                end
            else
                settle_elapsed = 0.0
            end
        end
        return
    end

    -- 5) Monitoreo periodico de baja carga (cada 1.0 s)
    poll_elapsed += step
    desde_carga += step
    if poll_elapsed >= POLL_INTERVAL_SEC then
        poll_elapsed = 0.0
        poll_trophies()
    end
end)

vise.on_unload(function()
    banner_queue = {}
    active_banner = nil
    pcall(GameUI.close_all)
end)

pcall(
    vise.log,
    string.format(
        "leonida_trofeos: cargado (55 trofeos comprobados, intervalo=%.1fs, modo_prueba=%s)",
        POLL_INTERVAL_SEC,
        tostring(MODO_PRUEBA)
    )
)
log_style()
