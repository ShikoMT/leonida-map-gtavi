-- leonida_coleccionables.luau
-- Coleccionables en el minimapa y deteccion automatica para GTA VI 1.0.2.1 (VISE 1.2.0).
-- Generado por generar_coleccionables.js (no editar a mano; editar plantilla_coleccionables.luau).
--
-- Que hace:
--   * Muestra en el minimapa los 20 coleccionables sin encontrar mas cercanos (hasta 300 m),
--     con el icono de su categoria y su nombre en espanol o ingles.
--   * Al agarrar uno, quita su marcador al instante, escribe "LEONIDA_FOUND 1 <id>" en vise.log
--     (para Leonida Map en PC y telefono). Sin carteles: el usuario los pidio afuera.
--   * Al entrar a la partida, revisa lo ya juntado (repartido en varios cuadros) y sincroniza
--     a un maximo de 5 lineas LEONIDA_FOUND por segundo.
--   * Escucha "leonida:sync" (pide sincronizacion con "leonida:sync_request"). Nunca desmarca
--     ni emite "LEONIDA_FOUND 0".
--   * Las categorias que se ocultan en los filtros de Leonida Map tampoco salen en el minimapa.
--   * SOLO LECTURA sobre el juego: nunca escribe stats, coleccionables ni inventario.
--
-- Credito:
--   Tecnicas de consulta por categoria (_COLLECTABLE_CATEGORY_GET_NUM_FOUND), lectura de
--   estadisticas completionstate (STAT_ID_IS_VALID / STAT_ID_GET_INT) y verificacion de blips
--   entre scripts adaptadas de dimouch-design/Leonida-Map-Tracker (licencia MIT).
--   Todos los puntos, textos, iconos y hashes provienen de Leonida Map y de los archivos del juego.

local GameUI = require("game_ui")

-- ---------------------------------------------------------------------------
-- Configuracion y natives de SOLO LECTURA (verificadas en natives.1.0.2.1.json)
-- ---------------------------------------------------------------------------

local CFG = {
    MAX_BLIPS = 20,
    RADIO_M = 300.0,
    RADIO_CERCANIA_M = 6.0,
    ALTAS_POR_TICK = 4,
    BAJAS_POR_TICK = 8,
    REPASO_BLIPS_SEG = 1.0,
    DIST_REPASO_M = 12.0,
    SETTLE_SEG = 1.0,
    POLL_CATS_SEG = 0.25,
    POLL_LENTO_SEG = 0.25,
    POLL_STATS_SEG = 0.25,
    POLL_OBJ_SEG = 0.5,
    OBJ_CERCA_M = 12.0,        -- desde aca se fija si el objeto esta
    OBJ_AGARRE_M = 4.0,        -- y si desaparece con el jugador asi de cerca, lo agarro
    OBJ_RADIO_M = 1.5,
    BASELINE_POR_TICK = 16,
    RAPIDO_POR_TICK = 16,
    LENTO_POR_TICK = 8,
    STATS_POR_TICK = 8,
    LOG_INTERVALO_SEG = 0.20,  -- maximo 5 lineas LEONIDA_FOUND por segundo
    SALTO_PARTIDA = 5,         -- >= 5 hallazgos de golpe tras pausa = otra partida
    STAT_BASE_COMPLETION = 0x9164BFEF, -- joaat("completionstate")
    STAT_OWNER_STORY = 0x5B5EEFFE,     -- joaat("story000")
    STAT_OWNER_ALT = 0xD609028B,       -- scope usado por script 17ca1d94
    LANG_ES_MX = 0xA39448F0,
    LANG_ES = 0xC15B10C4,
    KEY_REP = "lc_rep",
    KEY_VISTOS = "lc_vistos",
    AUSENTE_VECES = 6,         -- controles seguidos sin ver el objeto para darlo por agarrado
    KEY_PART = "lc_partidas",
    MARCAS_MAX = 12,           -- fechas que se guardan para reconocer cada partida
    PARTIDAS_MAX = 24,
    FALTA_ESPERA_SEG = 20.0,
    MAX_TEXTOS = 500,          -- VISE guarda 1024 textos por sesion, entre todos los mods
}

local NAT = {
    LOADING_SCREEN = "0x6F9A64F38E2B40A7", -- DLC::GET_IS_LOADING_SCREEN_ACTIVE ()->b
    SAVE_LOAD_PEND = "0x91C7DC428878E14F", -- SCRIPT::_SAVEGAME_IS_LOAD_PENDING ()->b
    SCREEN_FADED   = "0x20D007B80AB8D37F", -- CAMERA::IS_SCREEN_FADED_OUT ()->b
    CUTSCENE_PLAY  = "0x5729033625EDA6F2", -- ANIMSCENE::_IS_CUTSCENE_PLAYING ()->b
    PLAYER_PED     = "0x6471F11FF69D8A77", -- PLAYER::PLAYER_PED_ID ()->h
    ENTITY_COORDS  = "0x6C660BB25792A0F9", -- ENTITY::GET_ENTITY_COORDS (h,b->v3)
    GET_LANG       = "0x397CA033246E825A", -- LOCALIZATION::GET_CURRENT_LANGUAGE ()->u32
    CLOSEST_OBJ    = "0xB6C9BC961EBC05DD", -- OBJECT::GET_CLOSEST_OBJECT_OF_TYPE (v3,f32,u64,u64,b->h)
    ENTITY_MODEL   = "0x6DEF2C9A2589560C", -- ENTITY::GET_ENTITY_MODEL (h->u64)
    COL_TIME_FOUND = "0x6D7D3C8D8C395577", -- COLLECTABLE::_COLLECTABLE_GET_TIME_FOUND (u32->u32), fecha real
    BLIP_COORDS    = "0x684259FCDFE3CE68", -- MAP::GET_BLIP_COORDS (i32->v3)
    COL_NUM_FOUND  = "0xB2C37E9607C2C225", -- COLLECTABLE::_COLLECTABLE_GET_NUM_FOUND (u32->i32)
    COL_CAT_FOUND  = "0x2FF01EA5AB9E37DE", -- COLLECTABLE::_COLLECTABLE_CATEGORY_GET_NUM_FOUND (u32,u32->i32)
    STAT_IS_VALID  = "0xE368BC003B701E68", -- STATS::STAT_ID_IS_VALID (buf->b)
    STAT_GET_INT   = "0x37FD10C1898043D5", -- STATS::STAT_ID_GET_INT (buf,buf->b)
}

-- { clave, es, en, sing_es, sing_en, total_real, total_puntos }
local CATEGORIAS = {
    { "cartas", "Cartas", "Cards", "Carta", "Card", 480, 487 },
    { "doblones", "Doblones", "Doubloons", "Doblón", "Doubloon", 99, 99 },
    { "flamencos", "Flamencos", "Flamingos", "Flamenco", "Flamingo", 125, 125 },
    { "revistas", "Revistas", "Magazines", "Revista", "Magazine", 27, 27 },
    { "estilo", "Revistas de estilo", "Style Magazines", "Revista de estilo", "Style Magazine", 45, 45 },
    { "relojes", "Relojes", "Watches", "Reloj", "Watch", 35, 35 },
    { "libros", "Libros", "Books", "Libro", "Book", 7, 7 },
    { "listas", "Listas", "Playlists", "Lista", "Playlist", 7, 7 },
    { "ahol", "Grafitis de Ahol", "Ahol Art", "Grafiti", "Ahol Art", 112, 112 },
    { "botellas", "Botellas", "Bottles", "Botella", "Bottle", 6, 6 },
    { "waink", "WAiNK", "WAiNK", "WAiNK", "WAiNK", 108, 108 },
    { "wyman", "Piezas de Wyman", "Wyman Parts", "Pieza de Wyman", "Wyman Part", 15, 15 },
    { "atuendos", "Atuendos", "Outfits", "Atuendo", "Outfit", 5, 5 },
    { "armas_unicas", "Armas únicas", "Unique Weapons", "Arma única", "Unique Weapon", 74, 74 },
    { "saltos", "Saltos", "Stunt Jumps", "Salto", "Stunt Jump", 154, 154 },
    { "vuelo", "Vuelos de cuchillo", "Knife Flights", "Vuelo", "Knife Flight", 40, 40 },
    { "puentes", "Bajo el puente", "Under the Bridge", "Puente", "Bridge", 202, 202 },
    { "aros", "Aros de básquet", "Basketball Hoops", "Aro", "Hoop", 100, 100 },
}

-- { id, ci, x, y, z, es, en_or_nil, det, hash, catHash }
local PUNTOS = (function()
    local t = {}
    for _, m in ipairs({ require("leonida_col_datos_1"), require("leonida_col_datos_2") }) do
        for i = 1, #m do t[#t + 1] = m[i] end
    end
    return t
end)()

-- Revistas: cada copia tiene su propio id; el de la revista no sube nunca
local PARTES = {
    [0x4B05CAAD] = { 0xF4B87D75, 0xC6062011, 0x93CABB9B },
    [0xB99AE042] = { 0x88F0CAC1, 0x9739E753, 0xF8FCAAD3 },
    [0x082AEF7E] = { 0xCCC6C25E, 0xEB6EFFAE },
    [0x9BC2E95D] = { 0xD4B6F9A5, 0xE67C9D30, 0x1CB18999 },
    [0x1740A366] = { 0xC994E301, 0xB862409C, 0xA5321A3C },
    [0x8BFD8FEF] = { 0x62C89449, 0x743E3734, 0x87735D9E },
    [0xF0FAD292] = { 0xC6D2AF85 },
    [0x05063356] = { 0xB6640127, 0x2AD86A0A },
    [0x34C31CDA] = { 0xAE66B8C6, 0x0011DC23, 0x83F8E3EB },
    [0x84C90081] = { 0x8BEBF003, 0x7DA9537E, 0xD878091A },
    [0xDBBB16B1] = { 0x18E781C6, 0x2AA2253B, 0xF747BE87 },
}

local PARTE_LUGAR = { [0xF4B87D75] = "revistas_-2347_-5522_3", [0xD4B6F9A5] = "revistas_-2353_-5518_6" }

-- Revistas de estilo: el id de cada una y su lugar (salen de los archivos del juego)
local ID_LUGAR = {
    [0x1227A854] = "estilo_-6973_3743_5",
    [0x009A853A] = "estilo_-1871_-5418_13",
    [0x2F5562AF] = "estilo_-1832_-2444_8",
    [0xB3C1EB86] = "estilo_1700_1045_25",
    [0xA133C66A] = "estilo_-343_-2583_2",
    [0x5E1FABD5] = "estilo_-1228_-1442_148",
    [0xF288D4AD] = "estilo_-244_2186_2",
    [0xE219F40F] = "estilo_-2177_-5281_4",
    [0xADBF8B5B] = "estilo_-4931_-2989_7",
    [0xB0E1C5A9] = "estilo_-233_2031_2",
    [0xF9A7D734] = "estilo_1946_1829_40",
    [0x0B71FAC8] = "estilo_-976_1508_4",
    [0x79AC573F] = "estilo_-5310_3469_66",
    [0x75E0E07E] = "estilo_-1625_456_4",
    [0x40F2F6A3] = "estilo_-6134_4379_16",
    [0x1B29AB11] = "estilo_-1572_2947_17",
    [0xDE373129] = "estilo_1487_77_110",
    [0x308755CC] = "estilo_-2744_-6078_6",
    [0x01E9F88E] = "estilo_-2627_-3472_9",
    [0x9785A3C7] = "estilo_-5235_-7273_1",
    [0xD4281D0B] = "estilo_-458_1815_8",
    [0x7B5B708D] = "estilo_-6337_4368_12",
    [0xEE0755FF] = "estilo_1293_2730_2",
    [0x981CAA2B] = "estilo_-5708_6790_6",
    [0x8A720ED6] = "estilo_-5090_3890_2",
    [0x25A44538] = "estilo_-4249_6546_297",
    [0x1666A6BD] = "estilo_189_-1651_3",
    [0xE1D23D95] = "estilo_-6001_3321_48",
    [0x33FBE1E7] = "estilo_-9090_1821_1",
    [0x410B7ADE] = "estilo_-2820_-3353_5",
    [0x32B6DE35] = "estilo_-3203_4092_28",
    [0xDD543371] = "estilo_-5929_-6149_2",
    [0xCF8A97DE] = "estilo_-5434_6511_85",
    [0x7810E8E8] = "estilo_-2682_6542_173",
    [0x5D7EB3C4] = "estilo_-4497_3842_21",
    [0x143BA13F] = "estilo_-5304_8094_1",
    [0x05FC04C0] = "estilo_-3981_8450_10",
    [0xFBB8F162] = "estilo_-4428_5361_169",
}

-- ---------------------------------------------------------------------------
-- Indices en memoria (armados una sola vez al cargar)
-- ---------------------------------------------------------------------------

local IDX = {
    por_id = {},          -- id -> indice en PUNTOS
    por_cat = {},         -- ci -> lista de indices en PUNTOS
    col_unicos = {},      -- lista de indices con det == 1
    col_por_cath = {},    -- catHash -> lista de indices det == 1 o det == 2
    col_cats = {},        -- lista de { catHash, ci_ref, es_contador } (categorias unicas a vigilar)
    rep_items = {},       -- lista de { hash, catHash, indices = {...} } para det == 2
    rep_cats = {},        -- lista de { catHash, itemHash, ci } para det == 3 (flamencos, doblones)
    stat_items = {},      -- lista de indices con det == 4
    objetos = {},         -- lista de indices con det == 5 (objeto que desaparece al agarrarlo)
    rep_por_hash = {},
    con_id = {},          -- lista de { id del juego, indice } de ID_LUGAR
    con_modelo = {},      -- lista de { indice, grupo }: repetidos con el modelo que se ve en el lugar
}

do
    for ci = 1, #CATEGORIAS do
        IDX.por_cat[ci] = {}
    end
    local cat_seen = {}
    local rep_map = {}
    local rep_cat_seen = {}

    for i = 1, #PUNTOS do
        local p = PUNTOS[i]
        IDX.por_id[p[1]] = i
        local lst = IDX.por_cat[p[2]]
        lst[#lst + 1] = i

        local det = p[8]
        local h = p[9]
        local ch = p[10]

        if det == 1 and h ~= 0 then
            IDX.col_unicos[#IDX.col_unicos + 1] = i
            if ch ~= 0 then
                if IDX.col_por_cath[ch] == nil then
                    IDX.col_por_cath[ch] = {}
                end
                local cl = IDX.col_por_cath[ch]
                cl[#cl + 1] = i
                if not cat_seen[ch] then
                    cat_seen[ch] = true
                    IDX.col_cats[#IDX.col_cats + 1] = { ch, p[2], false }
                end
            end
        elseif det == 2 and h ~= 0 then
            local entry = rep_map[h]
            if entry == nil then
                entry = { hash = h, catHash = ch, indices = {} }
                entry.partes = PARTES[h]
                rep_map[h] = entry
                IDX.rep_por_hash[h] = entry
                IDX.rep_items[#IDX.rep_items + 1] = entry
            end
            entry.indices[#entry.indices + 1] = i
            if p[11] ~= nil then
                IDX.con_modelo[#IDX.con_modelo + 1] = { i, entry }
                -- Otra copia de una revista que ya tenes no suma en el juego: se mira si desaparece
                IDX.objetos[#IDX.objetos + 1] = i
            end
            if ch ~= 0 then
                if IDX.col_por_cath[ch] == nil then
                    IDX.col_por_cath[ch] = {}
                end
                local cl = IDX.col_por_cath[ch]
                cl[#cl + 1] = i
                if not cat_seen[ch] then
                    cat_seen[ch] = true
                    IDX.col_cats[#IDX.col_cats + 1] = { ch, p[2], false }
                end
            end
        elseif det == 3 and ch ~= 0 then
            if not rep_cat_seen[ch] then
                rep_cat_seen[ch] = { catHash = ch, itemHash = h, ci = p[2], indices = {} }
                IDX.rep_cats[#IDX.rep_cats + 1] = rep_cat_seen[ch]
            end
            local il = rep_cat_seen[ch].indices
            il[#il + 1] = i
            if p[11] ~= nil then
                IDX.con_modelo[#IDX.con_modelo + 1] = { i, rep_cat_seen[ch] }
            end
        elseif det == 4 and h ~= 0 then
            IDX.stat_items[#IDX.stat_items + 1] = i
        elseif det == 5 then
            IDX.objetos[#IDX.objetos + 1] = i
        end
    end
    for h, id in pairs(ID_LUGAR) do
        if IDX.por_id[id] ~= nil then
            IDX.con_id[#IDX.con_id + 1] = { h, IDX.por_id[id] }
        end
    end
end

-- ---------------------------------------------------------------------------
-- Estado general, blips y deteccion (agrupado en tablas para respetar 200 locales)
-- ---------------------------------------------------------------------------

local ST = {
    ocultas = {},          -- ci -> true: categorias apagadas en los filtros de la PC
    lang = "es",
    lang_fijado_sync = false,
    sync_pedido = false,
    reloj = 0.0,
    tiene_pos = false,
    px = 0.0,
    py = 0.0,
    pz = 0.0,
    ult_repaso_x = 0.0,
    ult_repaso_y = 0.0,
    reloj_blips = 999.0,
    necesita_repaso = true,
    encontrados_pc = {},   -- ids marcados en PC (leonida:sync)
    encontrados_juego = {},-- ids detectados por el juego (nunca se desmarcan hacia PC)
    emitidos = {},         -- id -> reloj del ultimo LEONIDA_FOUND 1 enviado
    cola_log = {},         -- ids por avisar
    en_cola = {},
    cola_falta = {},       -- ids que la app tiene marcados y esta partida no
    partida = nil,         -- partida cargada, o nil mientras no se sabe
    partidas = {},         -- lista de { id, marcas = { [hash] = fecha } }
    aviso_partida = -999.0,
    sync = nil,            -- lo ultimo que mando la app
    sync_ok = false,       -- es de la partida cargada
    prox_log = 0.0,        -- reloj minimo para emitir la siguiente linea LEONIDA_FOUND
    repetidos = {},        -- flamencos, doblones, revistas y cartas repetidas ya marcados (se guardan)
    errores_vistos = {},   -- evita repetir el mismo error de native en vise.log
}

local BLIPS = {
    puestos = {},          -- indice punto -> blip id
    puestos_n = 0,
    quiero = {},           -- indice punto -> true
    cola = {},             -- indices ordenados de mas cerca a mas lejos
    estilos = {},          -- ci -> style hash (reutilizado toda la sesion)
    fila = nil,            -- row hash en mapa de pausa (nil=no probado, false=no disponible)
    textos = {},           -- nombres ya usados en marcadores (cada uno ocupa un lugar en VISE)
    textos_n = 0,
    fallos = 0,
    tope = false,
    cursor_rev = nil,      -- cursor para verificar 1 blip/tick con GET_BLIP_COORDS
}

local DET = {
    fase = "espera",       -- "espera" | "estabilizar" | "baseline" | "activo"
    espera_seg = 0.0,
    pausado = false,
    pausa_motivo = nil,
    tras_pausa = false,    -- true justo al volver de pantalla/escena/sin ped
    -- cursores de baseline
    base_u = 1,
    base_r = 1,
    base_c = 1,
    base_s = 1,
    -- estado conocido del juego (linea base actual)
    unico_visto = {},      -- indice punto -> boolean
    stat_visto = {},       -- indice punto -> boolean
    rep_item_cnt = {},     -- hash -> ultimo count leido
    rep_cat_cnt = {},      -- catHash -> ultimo count leido
    cat_watch_cnt = {},    -- catHash -> ultimo count leido (para disparar escaneo rapido)
    -- escaneo en vivo
    cola_rapida = {},      -- indices pendientes tras subir una categoria
    rapida_en_cola = {},
    cursor_lento = 1,
    cursor_rep = 1,
    cursor_stat = 1,
    t_cats = 0.0,
    t_lento = 0.08,
    t_stats = 0.16,
    t_obj = 0.0,
    huella = {},           -- hash -> fecha en que se encontro
    base_t = 1,
    perfil = nil,
    faltas_hechas = false,
    activo_seg = 0.0,
    t_marcas = 0.0,
    obj = {},              -- indice -> { visto, falta }
    obj_modelo = {},
    base_i = 1,
    vistos = {},           -- modelos que alguna vez se vieron en su lugar (se guardan)
    ausente = {},          -- indice -> controles seguidos sin ver el objeto
    -- verificacion post-pausa para distinguir carga de otra partida vs pickup en transicion
    post_pendiente = false,
    post_cursor_u = 1,
    post_cursor_s = 1,
    post_nuevos_u = {},
    post_nuevos_s = {},
    post_regresion = false,
    -- buffers reutilizables para STATS::STAT_ID_*
    stat_buf = nil,
    out_buf = nil,
}

-- ---------------------------------------------------------------------------
-- Utilidades de texto, idioma, storage y log
-- ---------------------------------------------------------------------------

local function log_info(msg)
    pcall(vise.log, "leonida_coleccionables: " .. msg)
end

local function log_error_una_vez(clave, msg)
    if ST.errores_vistos[clave] then
        return
    end
    ST.errores_vistos[clave] = true
    log_info("aviso (" .. clave .. "): " .. msg)
end

local function esta_encontrado(id)
    return ST.encontrados_pc[id] == true or ST.encontrados_juego[id] == true
end

local function nombre_punto(p)
    if ST.lang == "en" and p[7] ~= nil then
        return p[7]
    end
    return p[6]
end

local function nombre_categoria(ci)
    local c = CATEGORIAS[ci]
    if c == nil then
        return "?"
    end
    if ST.lang == "en" then
        return c[3]
    end
    return c[2]
end

local function cargar_preferencias()
    if type(vise.storage) ~= "table" or type(vise.storage.get) ~= "function" then
        return
    end
    pcall(function()
        local txt = vise.storage.get(CFG.KEY_PART)
        if type(txt) == "string" then
            for id, lista in string.gmatch(txt, "([^;|]+);([^|]*)") do
                local marcas = {}
                for h, t in string.gmatch(lista, "(%d+)=(%d+)") do
                    marcas[tonumber(h)] = tonumber(t)
                end
                ST.partidas[#ST.partidas + 1] = { id = id, marcas = marcas }
            end
        end
        local vistos = vise.storage.get(CFG.KEY_VISTOS)
        if type(vistos) == "string" then
            for m in string.gmatch(vistos, "[^,]+") do
                DET.vistos[m] = true
            end
        end
    end)
end

-- Cola de LEONIDA_FOUND: maximo 5 por segundo, nunca emite 0 ni duplica en la sesion
local function encolar_found(id)
    if ST.en_cola[id] then
        return
    end
    ST.en_cola[id] = true
    ST.cola_log[#ST.cola_log + 1] = id
end

local function avisar_partida()
    ST.aviso_partida = ST.reloj
    ST.prox_log = ST.reloj + 1.5 -- la app cambia de lista y contesta
    pcall(vise.log, "LEONIDA_PARTIDA " .. ST.partida)
end

-- Todo lo que se escribe es de la partida cargada: hasta saber cual es, no sale nada
local function drenar_log()
    if ST.partida == nil or ST.reloj < ST.prox_log then
        return
    end
    while #ST.cola_log > 0 do
        local id = table.remove(ST.cola_log, 1)
        ST.en_cola[id] = nil
        if not ST.encontrados_pc[id] then
            ST.emitidos[id] = ST.reloj
            ST.prox_log = ST.reloj + CFG.LOG_INTERVALO_SEG
            pcall(vise.log, "LEONIDA_FOUND 1 " .. id)
            return
        end
    end
    if #ST.cola_falta > 0 then
        ST.prox_log = ST.reloj + CFG.LOG_INTERVALO_SEG
        pcall(vise.log, "LEONIDA_FALTA " .. table.remove(ST.cola_falta, 1))
    end
end

-- Lo que el juego da por encontrado y la app no tiene
local function reconciliar()
    for id in pairs(ST.encontrados_juego) do
        if not ST.encontrados_pc[id] and ST.reloj - (ST.emitidos[id] or -999.0) > 15.0 then
            encolar_found(id)
        end
    end
end


local function safe_bool(hash, sig, ...)
    local ok, val = pcall(vise.native.call, hash, sig, ...)
    if ok then
        return val == true, true
    end
    log_error_una_vez("nat_" .. hash, tostring(val))
    return false, false
end

local function safe_int(hash, sig, ...)
    local ok, val = pcall(vise.native.call, hash, sig, ...)
    if ok and type(val) == "number" then
        return val, true
    end
    if not ok then
        log_error_una_vez("nat_" .. hash, tostring(val))
    end
    return 0, false
end

local function detectar_idioma_juego()
    if ST.lang_fijado_sync then
        return
    end
    local h, ok = safe_int(NAT.GET_LANG, "->u32")
    if not ok then
        return
    end
    if h == CFG.LANG_ES_MX or h == CFG.LANG_ES then
        ST.lang = "es"
    else
        ST.lang = "en"
    end
end

local function leer_posicion()
    local ok, ped = pcall(vise.native.call, NAT.PLAYER_PED, "->h")
    if not ok or not vise.native.handle_valid(ped) then
        return false
    end
    local ok2, x, y, z = pcall(vise.native.call, NAT.ENTITY_COORDS, "h,b->v3", ped, true)
    if not ok2 or type(x) ~= "number" or type(y) ~= "number" or type(z) ~= "number" then
        if not ok2 then
            log_error_una_vez("coords", tostring(x))
        end
        return false
    end
    if x == 0 and y == 0 and z == 0 then
        return false
    end
    ST.px, ST.py, ST.pz = x, y, z
    ST.tiene_pos = true
    return true
end

local function motivo_pausa()
    local pend, ok_p = safe_bool(NAT.SAVE_LOAD_PEND, "->b")
    if ok_p and pend then
        return "partida"
    end
    local load_s, ok_l = safe_bool(NAT.LOADING_SCREEN, "->b")
    if ok_l and load_s then
        return "pantalla"
    end
    local fade, ok_f = safe_bool(NAT.SCREEN_FADED, "->b")
    if ok_f and fade then
        return "fade"
    end
    local cut, ok_c = safe_bool(NAT.CUTSCENE_PLAY, "->b")
    if ok_c and cut then
        return "escena"
    end
    if not leer_posicion() then
        return "sin_jugador"
    end
    return nil
end

local function leer_collectable_found(hash)
    return safe_int(NAT.COL_NUM_FOUND, "u32->i32", hash)
end

-- Cuantas copias de un repetido estan encontradas
local function leer_repetido(entry)
    if entry.partes == nil then
        return leer_collectable_found(entry.hash)
    end
    local n = 0
    for k = 1, #entry.partes do
        local c, ok = leer_collectable_found(entry.partes[k])
        if not ok then
            return 0, false
        end
        if c > 0 then
            n = n + 1
        end
    end
    return n, true
end

-- true / false si el objeto del punto esta o no; nil si no se pudo preguntar
local function objeto_presente(p)
    local nombre = p[11] or p[9]
    local modelo = DET.obj_modelo[nombre]
    if modelo == nil then
        local okm, m = pcall(vise.mm3_64, nombre)
        if not okm or type(m) ~= "string" then
            log_error_una_vez("modelo", tostring(m))
            return nil
        end
        modelo = m
        DET.obj_modelo[nombre] = m
    end
    for v = 1, 2 do
        local ok, h = pcall(vise.native.call, NAT.CLOSEST_OBJ, "v3,f32,u64,u64,b->h", p[3], p[4], p[5], CFG.OBJ_RADIO_M, modelo, 0, v == 1)
        if not ok then
            log_error_una_vez("objeto", tostring(h))
            return nil
        end
        if vise.native.handle_valid(h) then
            local ok2, m = pcall(vise.native.call, NAT.ENTITY_MODEL, "h->u64", h)
            if ok2 and string.upper(tostring(m)) == string.upper(modelo) then
                return true
            end
        end
    end
    return false
end

local function leer_categoria_found(cat_hash)
    return safe_int(NAT.COL_CAT_FOUND, "u32,u32->i32", cat_hash, 0)
end

local function preparar_buffers_stat()
    if type(buffer) ~= "table" or type(buffer.create) ~= "function" then
        return false
    end
    if DET.stat_buf == nil then
        DET.stat_buf = buffer.create(32)
        DET.out_buf = buffer.create(8)
    end
    return true
end

local function leer_stat_con_owner(base, qual, owner)
    if not preparar_buffers_stat() then
        return false, false
    end
    buffer.writeu32(DET.stat_buf, 0, base)
    buffer.writeu32(DET.stat_buf, 4, qual)
    buffer.writeu32(DET.stat_buf, 8, owner)
    buffer.writeu32(DET.stat_buf, 12, 0)
    local valid, ok_v = safe_bool(NAT.STAT_IS_VALID, "buf->b", DET.stat_buf)
    if not ok_v then
        return false, false
    end
    if not valid then
        return false, nil -- stat no valida con este owner
    end
    buffer.writei32(DET.out_buf, 0, 0)
    local got, ok_g = safe_bool(NAT.STAT_GET_INT, "buf,buf->b", DET.stat_buf, DET.out_buf)
    if not ok_g then
        return false, false
    end
    if not got then
        return false, true
    end
    local val = buffer.readi32(DET.out_buf, 0)
    return val > 0, true
end

local function leer_stat_completion(qual)
    local done, ok = leer_stat_con_owner(CFG.STAT_BASE_COMPLETION, qual, CFG.STAT_OWNER_STORY)
    if ok == true then
        return done, true
    end
    if ok == nil then
        local done2, ok2 = leer_stat_con_owner(CFG.STAT_BASE_COMPLETION, qual, CFG.STAT_OWNER_ALT)
        if ok2 == true then
            return done2, true
        end
        return false, ok2 == nil
    end
    return false, false
end

-- ---------------------------------------------------------------------------
-- Blips en el minimapa (GameUI.map; hasta 20 cercanos <= 300 m; estilos reusados)
-- ---------------------------------------------------------------------------

local function obtener_estilo(ci)
    if BLIPS.estilos[ci] ~= nil then
        if BLIPS.estilos[ci] == false then
            return nil
        end
        return BLIPS.estilos[ci]
    end
    local c = CATEGORIAS[ci]
    if c == nil then
        return nil
    end
    if BLIPS.fila == nil then
        local ok_r, id, err = pcall(GameUI.map.row, "leonida_coleccionables", {
            label = "Leonida Map",
            image = "leonida_map/col_icon.png",
        })
        if ok_r and id ~= nil and id ~= false then
            BLIPS.fila = id
        else
            log_error_una_vez("map_row", "sin fila en los filtros: " .. tostring(err or id))
            BLIPS.fila = false
        end
    end
    local ok_s, spr, err_s = pcall(GameUI.map.sprite, "leonida_col_" .. c[1], {
        image = "leonida_map/col_" .. c[1] .. ".png",
        shape = "rounded",
        fit = "cover",
        rim = 4,
        rim_color = 0x161822,
    })
    if not ok_s or spr == nil or spr == false then
        log_error_una_vez("spr_" .. c[1], "sin icono " .. c[1] .. ": " .. tostring(err_s or spr))
        BLIPS.estilos[ci] = false
        return nil
    end
    local opts = { sprite = spr }
    if BLIPS.fila then
        opts.category = BLIPS.fila
    end
    local ok_st, estilo, err_st = pcall(GameUI.map.style, "leonida_col_" .. c[1], opts)
    if not ok_st or estilo == nil or estilo == false then
        log_error_una_vez("sty_" .. c[1], "sin estilo " .. c[1] .. ": " .. tostring(err_st or estilo))
        BLIPS.estilos[ci] = false
        return nil
    end
    BLIPS.estilos[ci] = estilo
    return estilo
end

local function sacar_blip_inmediato(idx)
    local id = BLIPS.puestos[idx]
    if id ~= nil then
        pcall(GameUI.map.remove_blip, id)
        BLIPS.puestos[idx] = nil
        BLIPS.puestos_n = BLIPS.puestos_n - 1
    end
    BLIPS.quiero[idx] = nil
end

local function repasar_blips()
    BLIPS.quiero = {}
    BLIPS.cola = {}
    if not ST.tiene_pos then
        return
    end
    local r2 = CFG.RADIO_M * CFG.RADIO_M
    local cand = {}
    for i = 1, #PUNTOS do
        local p = PUNTOS[i]
        if not ST.ocultas[p[2]] and not esta_encontrado(p[1]) then
            local dx = p[3] - ST.px
            if dx >= -CFG.RADIO_M and dx <= CFG.RADIO_M then
                local dy = p[4] - ST.py
                if dy >= -CFG.RADIO_M and dy <= CFG.RADIO_M then
                    local d2 = dx * dx + dy * dy
                    if d2 <= r2 then
                        cand[#cand + 1] = { i, d2 }
                    end
                end
            end
        end
    end

    if #cand > 1 then
        table.sort(cand, function(a, b)
            return a[2] < b[2]
        end)
    end
    local limite = #cand
    if limite > CFG.MAX_BLIPS then
        limite = CFG.MAX_BLIPS
    end
    for k = 1, limite do
        local idx = cand[k][1]
        BLIPS.quiero[idx] = true
        BLIPS.cola[#BLIPS.cola + 1] = idx
    end
    ST.ult_repaso_x = ST.px
    ST.ult_repaso_y = ST.py
    ST.necesita_repaso = false
end

local function sacar_sobrantes()
    local fuera = {}
    for idx in pairs(BLIPS.puestos) do
        if not BLIPS.quiero[idx] then
            fuera[#fuera + 1] = idx
            if #fuera >= CFG.BAJAS_POR_TICK then
                break
            end
        end
    end
    for k = 1, #fuera do
        local idx = fuera[k]
        pcall(GameUI.map.remove_blip, BLIPS.puestos[idx])
        BLIPS.puestos[idx] = nil
        BLIPS.puestos_n = BLIPS.puestos_n - 1
    end
    return #fuera
end

-- Pasado el limite de textos, los lugares nuevos muestran el nombre de su categoria
local function texto_marcador(p)
    local t = nombre_punto(p)
    if BLIPS.textos[t] then
        return t
    end
    if BLIPS.textos_n >= CFG.MAX_TEXTOS then
        return nombre_categoria(p[2])
    end
    BLIPS.textos[t] = true
    BLIPS.textos_n = BLIPS.textos_n + 1
    return t
end

local function poner_faltantes()
    if BLIPS.tope then
        return 0
    end
    local hechas = 0
    for k = 1, #BLIPS.cola do
        local idx = BLIPS.cola[k]
        if BLIPS.puestos[idx] == nil then
            local p = PUNTOS[idx]
            local estilo = obtener_estilo(p[2])
            if estilo ~= nil then
                local ok, id, err = pcall(GameUI.map.blip, { x = p[3], y = p[4], z = p[5] }, {
                    style = estilo,
                    text = texto_marcador(p),
                })
                if not ok or id == nil or id == false then
                    ok, id, err = pcall(GameUI.map.blip, { x = p[3], y = p[4], z = p[5] }, { style = estilo })
                end
                if not ok or id == nil or id == false then
                    BLIPS.fallos = BLIPS.fallos + 1
                    log_error_una_vez("blip_fail", "no entro el marcador " .. p[1] .. ": " .. tostring(err or id))
                    if BLIPS.fallos >= 3 then
                        BLIPS.tope = true
                    end
                    return hechas + 1
                end
                BLIPS.fallos = 0
                BLIPS.puestos[idx] = id
                BLIPS.puestos_n = BLIPS.puestos_n + 1
                hechas = hechas + 1
                if hechas >= CFG.ALTAS_POR_TICK then
                    break
                end
            end
        end
    end
    return hechas
end

-- Verifica 1 blip por tick: si el juego lo perdio (ej. carga de partida), lo repone
local function revisar_un_blip()
    if BLIPS.puestos_n <= 0 then
        BLIPS.cursor_rev = nil
        return
    end
    if BLIPS.cursor_rev ~= nil and BLIPS.puestos[BLIPS.cursor_rev] == nil then
        BLIPS.cursor_rev = nil
    end
    local idx, bid = next(BLIPS.puestos, BLIPS.cursor_rev)
    BLIPS.cursor_rev = idx
    if idx == nil then
        return
    end
    local ok, x, y = pcall(vise.native.call, NAT.BLIP_COORDS, "i32->v3", bid)
    if not ok or type(x) ~= "number" or type(y) ~= "number" then
        return
    end
    local p = PUNTOS[idx]
    if math.abs(x - p[3]) > 2.0 or math.abs(y - p[4]) > 2.0 then
        BLIPS.puestos[idx] = nil
        BLIPS.puestos_n = BLIPS.puestos_n - 1
        BLIPS.cursor_rev = nil
    end
end

-- ---------------------------------------------------------------------------
-- Registro de hallazgos (en vivo o en baseline) y emparejamiento por cercania
-- ---------------------------------------------------------------------------

local function marcar_encontrado(idx, es_baseline)
    local p = PUNTOS[idx]
    if p == nil then
        return
    end
    local id = p[1]
    ST.encontrados_juego[id] = true
    sacar_blip_inmediato(idx)
    ST.necesita_repaso = true
    if not es_baseline or ST.partida ~= nil then
        encolar_found(id)
    end
end

local function buscar_mas_cercano(indices, radio_m)
    if not ST.tiene_pos then
        return nil, math.huge
    end
    local best_idx = nil
    local best_d2 = radio_m * radio_m
    for k = 1, #indices do
        local idx = indices[k]
        local p = PUNTOS[idx]
        if not esta_encontrado(p[1]) then
            local dx = p[3] - ST.px
            local dy = p[4] - ST.py
            local dz = p[5] - ST.pz
            local d2 = dx * dx + dy * dy + dz * dz
            if d2 < best_d2 then
                best_d2 = d2
                best_idx = idx
            end
        end
    end
    if best_idx == nil then
        return nil, math.huge
    end
    return best_idx, math.sqrt(best_d2)
end

local function guardar_repetido(id)
    ST.repetidos[id] = true
    local l = {}
    for k in pairs(ST.repetidos) do
        l[#l + 1] = k
    end
    if type(vise.storage) == "table" and type(vise.storage.set) == "function" then
        pcall(vise.storage.set, CFG.KEY_REP .. "_" .. tostring(ST.partida), table.concat(l, ","))
    end
end

local function recuperar_repetidos()
    ST.repetidos = {}
    if type(vise.storage) ~= "table" or type(vise.storage.get) ~= "function" then
        return
    end
    local ok, rep = pcall(vise.storage.get, CFG.KEY_REP .. "_" .. ST.partida)
    if not ok or type(rep) ~= "string" then
        return
    end
    for id in string.gmatch(rep, "[^,]+") do
        ST.repetidos[id] = true
        local idx = IDX.por_id[id]
        if idx ~= nil and not esta_encontrado(id) then
            marcar_encontrado(idx, true)
        end
    end
end

-- La app manda lo encontrado de la partida que ella cree cargada
local function usar_sync()
    local datos = ST.sync
    if datos == nil or ST.partida == nil then
        return
    end
    local suya = datos.partida
    -- nil: app anterior, sin partidas. "": todavia no conocio ninguna y su lista pasa a ser de esta
    ST.sync_ok = suya == nil or suya == ST.partida
    local pc = {}
    if ST.sync_ok or suya == "" then
        for id in string.gmatch(datos.found, "[^,]+") do
            local idx = IDX.por_id[id]
            if idx ~= nil then
                pc[id] = true
                if BLIPS.puestos[idx] ~= nil then
                    sacar_blip_inmediato(idx)
                end
            end
        end
    end
    ST.encontrados_pc = pc
    ST.necesita_repaso = true
    if not ST.sync_ok and ST.reloj - ST.aviso_partida > 5.0 then
        avisar_partida()
    end
    reconciliar()
end

local function guardar_partidas()
    local filas = {}
    for k = 1, #ST.partidas do
        local p = ST.partidas[k]
        local l = {}
        for h, t in pairs(p.marcas) do
            l[#l + 1] = string.format("%.0f=%.0f", h, t)
        end
        filas[k] = p.id .. ";" .. table.concat(l, ",")
    end
    if type(vise.storage) == "table" and type(vise.storage.set) == "function" then
        pcall(vise.storage.set, CFG.KEY_PART, table.concat(filas, "|"))
    end
end

-- Se quedan las fechas mas viejas: estan en cualquier guardado posterior de la misma partida
local function sumar_marcas(p, huella)
    local todas, vistas, cambio = {}, {}, false
    for _, origen in ipairs({ p.marcas, huella }) do
        for h, t in pairs(origen) do
            if not vistas[h] then
                vistas[h] = true
                todas[#todas + 1] = { h, t }
            end
        end
    end
    table.sort(todas, function(a, b)
        return a[2] < b[2] or (a[2] == b[2] and a[1] < b[1])
    end)
    local nuevas = {}
    for k = 1, math.min(#todas, CFG.MARCAS_MAX) do
        nuevas[todas[k][1]] = todas[k][2]
        if p.marcas[todas[k][1]] == nil then
            cambio = true
        end
    end
    p.marcas = nuevas
    return cambio
end

local function elegir_partida()
    local huella = DET.huella
    local mejor, mejor_n = nil, 0
    for k = 1, #ST.partidas do
        local p = ST.partidas[k]
        local iguales, distintas = 0, 0
        for h, t in pairs(p.marcas) do
            if huella[h] == t then
                iguales = iguales + 1
            elseif huella[h] ~= nil then
                distintas = distintas + 1
            end
        end
        if iguales > distintas and iguales > mejor_n then
            mejor, mejor_n = p, iguales
        elseif next(huella) == nil and next(p.marcas) == nil then
            mejor = p -- partida recien empezada
        end
    end
    if mejor == nil then
        local id
        repeat
            id = string.format("p%06x", math.random(0, 0xFFFFFF))
            local repetido = false
            for k = 1, #ST.partidas do
                repetido = repetido or ST.partidas[k].id == id
            end
        until not repetido
        mejor = { id = id, marcas = {} }
        if #ST.partidas >= CFG.PARTIDAS_MAX then
            table.remove(ST.partidas, 1)
        end
        ST.partidas[#ST.partidas + 1] = mejor
        sumar_marcas(mejor, huella)
        guardar_partidas()
    elseif sumar_marcas(mejor, huella) then
        guardar_partidas()
    end
    ST.partida = mejor.id
    DET.perfil = mejor
    log_info("partida " .. mejor.id .. " (fechas iguales: " .. mejor_n .. ")")
    recuperar_repetidos()
    avisar_partida()
    if ST.sync ~= nil then
        usar_sync()
    else
        ST.encontrados_pc = {}
        reconciliar()
    end
end

-- Una fecha por cuadro alcanza: son para reconocer la partida la proxima vez
local function anotar_fecha(idx)
    local h = PUNTOS[idx][9]
    local t, ok = safe_int(NAT.COL_TIME_FOUND, "u32->u32", h)
    if ok and t > 0 then
        DET.huella[h] = t
        return true
    end
    return false
end

-- Una sola vez por carga: lo que la app trae marcado y esta partida no tiene
local function revisar_faltas()
    DET.faltas_hechas = true
    for k = 1, #IDX.col_unicos do
        local idx = IDX.col_unicos[k]
        local p = PUNTOS[idx]
        if ST.encontrados_pc[p[1]] and not DET.unico_visto[idx] then
            local cnt, ok = leer_collectable_found(p[9])
            if ok and cnt == 0 then
                ST.encontrados_pc[p[1]] = nil
                ST.cola_falta[#ST.cola_falta + 1] = p[1]
                ST.necesita_repaso = true
            end
        end
    end
    if #ST.cola_falta > 0 then
        log_info("marcados en la app que esta partida no tiene: " .. #ST.cola_falta)
    end
end

-- Las que tienen id propio se leen una por una. Devuelve cuantas marco
local function marcar_por_id(ci, es_baseline)
    local n = 0
    for k = 1, #IDX.con_id do
        local h, idx = IDX.con_id[k][1], IDX.con_id[k][2]
        local id = PUNTOS[idx][1]
        if PUNTOS[idx][2] == ci and not ST.encontrados_juego[id] then
            local cnt, ok = leer_collectable_found(h)
            if ok and cnt > 0 then
                marcar_encontrado(idx, es_baseline)
                n = n + 1
            end
        end
    end
    return n
end

local function resolver_repetido_cercano(etiqueta, indices, veces)
    local marcados = 0
    if indices[1] ~= nil and CATEGORIAS[PUNTOS[indices[1]][2]][1] == "estilo" then
        marcados = marcar_por_id(PUNTOS[indices[1]][2])
    end
    for _ = marcados + 1, veces do
        local idx, dist = buscar_mas_cercano(indices, CFG.RADIO_CERCANIA_M)
        if idx ~= nil then
            marcar_encontrado(idx)
            guardar_repetido(PUNTOS[idx][1])
            marcados = marcados + 1
            log_info(string.format("detectado por cercania (%s): %s a %.2f m", etiqueta, PUNTOS[idx][1], dist))
        else
            log_info(string.format("contador subio (%s) pero no hay punto sin encontrar a menos de %.0f m; no se marca nada", etiqueta, CFG.RADIO_CERCANIA_M))
        end
    end
    return marcados
end

-- ---------------------------------------------------------------------------
-- Maquina de deteccion: baseline repartido + monitoreo en vivo + cambios de partida
-- ---------------------------------------------------------------------------

local function reiniciar_linea_base(motivo)
    log_info("tomando nueva linea base (" .. motivo .. ")")
    DET.fase = "espera"
    DET.espera_seg = 0.0
    DET.base_u = 1
    DET.base_r = 1
    DET.base_c = 1
    DET.base_s = 1
    DET.base_i = 1
    DET.ausente = {}
    DET.unico_visto = {}
    DET.stat_visto = {}
    DET.rep_item_cnt = {}
    DET.rep_cat_cnt = {}
    DET.cat_watch_cnt = {}
    DET.cola_rapida = {}
    DET.rapida_en_cola = {}
    DET.post_pendiente = false
    DET.tras_pausa = false
    -- Al cambiar de partida, lo que estaba marcado a mano en PC sigue oculto,
    -- y nunca emitimos LEONIDA_FOUND 0. Los blips reflejan la partida actual.
    ST.encontrados_juego = {}
    ST.partida = nil
    ST.sync_ok = false
    ST.cola_log = {}
    ST.en_cola = {}
    ST.cola_falta = {}
    ST.emitidos = {}
    DET.huella = {}
    DET.base_t = 1
    DET.faltas_hechas = false
    DET.activo_seg = 0.0
    DET.t_marcas = 0.0
    ST.necesita_repaso = true
end

-- Repetidos agarrados antes de tener el mod: el juego dice cuantos, no cuales. Si faltan ubicar y
-- al lado del jugador hay un lugar sin su objeto, es uno de esos.
local function sin_ubicar(g)
    local n
    if g.itemHash ~= nil then
        n = DET.rep_cat_cnt[g.catHash]
    else
        n = DET.rep_item_cnt[g.hash]
    end
    if n == nil or n <= 0 then
        return 0
    end
    for k = 1, #g.indices do
        if esta_encontrado(PUNTOS[g.indices[k]][1]) then
            n = n - 1
        end
    end
    return n
end

local function paso_baseline()
    local presupuesto = CFG.BASELINE_POR_TICK
    -- 1) Coleccionables unicos (det == 1)
    while presupuesto > 0 and DET.base_u <= #IDX.col_unicos do
        local idx = IDX.col_unicos[DET.base_u]
        local p = PUNTOS[idx]
        local cnt, ok = leer_collectable_found(p[9])
        if ok and cnt > 0 then
            DET.unico_visto[idx] = true
            marcar_encontrado(idx, true)
        else
            DET.unico_visto[idx] = false
        end
        DET.base_u = DET.base_u + 1
        presupuesto = presupuesto - 1
    end
    -- 2) Coleccionables repetidos por item (det == 2): solo tomar count inicial, NO marcar
    while presupuesto > 0 and DET.base_r <= #IDX.rep_items do
        local entry = IDX.rep_items[DET.base_r]
        local cnt, ok = leer_repetido(entry)
        if ok then
            DET.rep_item_cnt[entry.hash] = cnt
            if entry.partes ~= nil and cnt > 0 then
                if cnt >= #entry.indices then
                    for k = 1, #entry.indices do
                        marcar_encontrado(entry.indices[k], true)
                    end
                else
                    for k = 1, #entry.partes do
                        local idx = IDX.por_id[PARTE_LUGAR[entry.partes[k]] or ""]
                        if idx ~= nil and leer_collectable_found(entry.partes[k]) > 0 then
                            marcar_encontrado(idx, true)
                        end
                    end
                end
            end
        end
        DET.base_r = DET.base_r + 1
        presupuesto = presupuesto - 1
    end
    -- 3) Contadores de categoria (det == 3 y vigilancia barata de det == 1/2)
    while presupuesto > 0 and DET.base_c <= (#IDX.rep_cats + #IDX.col_cats) do
        if DET.base_c <= #IDX.rep_cats then
            local rc = IDX.rep_cats[DET.base_c]
            local cnt, ok = leer_categoria_found(rc.catHash)
            if ok then
                DET.rep_cat_cnt[rc.catHash] = cnt
            end
        else
            local cc = IDX.col_cats[DET.base_c - #IDX.rep_cats]
            local cnt, ok = leer_categoria_found(cc[1])
            if ok then
                DET.cat_watch_cnt[cc[1]] = cnt
            end
        end
        DET.base_c = DET.base_c + 1
        presupuesto = presupuesto - 1
    end
    -- 4) Estadisticas completionstate (det == 4: vuelo, puentes)
    while presupuesto > 0 and DET.base_s <= #IDX.stat_items do
        local idx = IDX.stat_items[DET.base_s]
        local p = PUNTOS[idx]
        local done, ok = leer_stat_completion(p[9])
        if ok and done then
            DET.stat_visto[idx] = true
            marcar_encontrado(idx, true)
        else
            DET.stat_visto[idx] = false
        end
        DET.base_s = DET.base_s + 1
        presupuesto = presupuesto - 1
    end

    while presupuesto > 0 and DET.base_i <= #IDX.con_id do
        local cid = IDX.con_id[DET.base_i]
        local cnt, ok = leer_collectable_found(cid[1])
        if ok and cnt > 0 then
            marcar_encontrado(cid[2], true)
        end
        DET.base_i = DET.base_i + 1
        presupuesto = presupuesto - 1
    end

    while presupuesto > 0 and DET.base_s > #IDX.stat_items and DET.base_t <= #IDX.col_unicos do
        local idx = IDX.col_unicos[DET.base_t]
        if DET.unico_visto[idx] then
            anotar_fecha(idx)
            presupuesto = presupuesto - 1
        end
        DET.base_t = DET.base_t + 1
    end

    if DET.base_u > #IDX.col_unicos
        and DET.base_r > #IDX.rep_items
        and DET.base_c > (#IDX.rep_cats + #IDX.col_cats)
        and DET.base_s > #IDX.stat_items
        and DET.base_i > #IDX.con_id
        and DET.base_t > #IDX.col_unicos then
        DET.fase = "activo"
        elegir_partida()
        DET.cursor_lento = 1
        DET.cursor_rep = 1
        DET.cursor_stat = 1
        ST.necesita_repaso = true
        detectar_idioma_juego()
        for k = 1, #IDX.rep_items do
            local g = IDX.rep_items[k]
            if g.partes ~= nil and sin_ubicar(g) > 0 then
                log_info("sin ubicar: " .. sin_ubicar(g) .. " de " .. PUNTOS[g.indices[1]][6])
            end
        end
        for k = 1, #IDX.rep_cats do
            local g = IDX.rep_cats[k]
            if sin_ubicar(g) > 0 then
                log_info("sin ubicar: " .. sin_ubicar(g) .. " de " .. PUNTOS[g.indices[1]][6])
            end
        end
        log_info("linea base lista (" .. tostring(#PUNTOS) .. " puntos, idioma=" .. ST.lang .. ")")
    end
end

local function encolar_categoria_rapida(cat_hash)
    local lista = IDX.col_por_cath[cat_hash]
    if lista == nil then
        return
    end
    for k = 1, #lista do
        local idx = lista[k]
        if not DET.rapida_en_cola[idx] then
            DET.rapida_en_cola[idx] = true
            DET.cola_rapida[#DET.cola_rapida + 1] = idx
        end
    end
end

-- Al volver de una pantalla de carga o cinematica, chequea si hubo regresion o salto masivo
-- (otra partida) o si el jugador agarro 1..4 cosas justo en la transicion (NO se pierden).
local function iniciar_chequeo_post_pausa()
    DET.post_pendiente = true
    DET.post_cursor_u = 1
    DET.post_cursor_s = 1
    DET.post_nuevos_u = {}
    DET.post_nuevos_s = {}
    DET.post_regresion = false
end

local function paso_chequeo_post_pausa()
    local presupuesto = CFG.BASELINE_POR_TICK
    while presupuesto > 0 and DET.post_cursor_u <= #IDX.col_unicos do
        local idx = IDX.col_unicos[DET.post_cursor_u]
        local p = PUNTOS[idx]
        local cnt, ok = leer_collectable_found(p[9])
        if ok then
            local era = DET.unico_visto[idx] == true
            local es = cnt > 0
            if era and not es then
                DET.post_regresion = true
                break
            elseif (not era) and es then
                DET.post_nuevos_u[#DET.post_nuevos_u + 1] = idx
            end
        end
        DET.post_cursor_u = DET.post_cursor_u + 1
        presupuesto = presupuesto - 1
    end
    if not DET.post_regresion then
        while presupuesto > 0 and DET.post_cursor_s <= #IDX.stat_items do
            local idx = IDX.stat_items[DET.post_cursor_s]
            local p = PUNTOS[idx]
            local done, ok = leer_stat_completion(p[9])
            if ok then
                local era = DET.stat_visto[idx] == true
                if era and not done then
                    DET.post_regresion = true
                    break
                elseif (not era) and done then
                    DET.post_nuevos_s[#DET.post_nuevos_s + 1] = idx
                end
            end
            DET.post_cursor_s = DET.post_cursor_s + 1
            presupuesto = presupuesto - 1
        end
    end

    if DET.post_regresion then
        reiniciar_linea_base("regresion tras pausa: otra partida")
        return
    end
    if DET.post_cursor_u > #IDX.col_unicos and DET.post_cursor_s > #IDX.stat_items then
        -- Comprobar tambien regresion o salto masivo en contadores repetidos
        local salto_rep = 0
        for k = 1, #IDX.rep_cats do
            local rc = IDX.rep_cats[k]
            local cnt, ok = leer_categoria_found(rc.catHash)
            local prev = DET.rep_cat_cnt[rc.catHash]
            if ok and prev ~= nil then
                if cnt < prev then
                    reiniciar_linea_base("regresion en contador tras pausa: otra partida")
                    return
                elseif cnt > prev then
                    salto_rep = salto_rep + (cnt - prev)
                end
            end
        end
        for k = 1, #IDX.rep_items do
            local entry = IDX.rep_items[k]
            local cnt, ok = leer_repetido(entry)
            local prev = DET.rep_item_cnt[entry.hash]
            if ok and prev ~= nil then
                if cnt < prev then
                    reiniciar_linea_base("regresion en item repetido tras pausa: otra partida")
                    return
                elseif cnt > prev then
                    salto_rep = salto_rep + (cnt - prev)
                end
            end
        end
        DET.post_pendiente = false
        local total_nuevos = #DET.post_nuevos_u + #DET.post_nuevos_s + salto_rep
        if total_nuevos >= CFG.SALTO_PARTIDA then
            reiniciar_linea_base("salto de " .. tostring(total_nuevos) .. " coleccionables tras pausa: otra partida")
            return
        end
        for k = 1, #DET.post_nuevos_u do
            local idx = DET.post_nuevos_u[k]
            DET.unico_visto[idx] = true
            marcar_encontrado(idx)
        end
        for k = 1, #DET.post_nuevos_s do
            local idx = DET.post_nuevos_s[k]
            DET.stat_visto[idx] = true
            marcar_encontrado(idx)
        end
    end
end

-- Ropa, relojes, botellas y revistas: el juego no dice si los tenes, pero el objeto deja de estar
local function vigilar_objetos()
    local lejos2 = CFG.OBJ_CERCA_M * CFG.OBJ_CERCA_M
    local cerca2 = CFG.OBJ_AGARRE_M * CFG.OBJ_AGARRE_M
    for k = 1, #IDX.objetos do
        local idx = IDX.objetos[k]
        local p = PUNTOS[idx]
        local dx, dy, dz = p[3] - ST.px, p[4] - ST.py, p[5] - ST.pz
        local d2 = dx * dx + dy * dy + dz * dz
        if d2 > lejos2 then
            DET.obj[idx] = nil
        elseif not esta_encontrado(p[1]) then
            local e = DET.obj[idx]
            if e == nil then
                e = { visto = false, falta = 0 }
                DET.obj[idx] = e
            end
            local hay = objeto_presente(p)
            if hay then
                if not e.visto then
                    log_info("objeto a la vista: " .. p[1])
                end
                e.visto = true
                e.falta = 0
            elseif hay == false and e.visto and d2 <= cerca2 then
                e.falta = e.falta + 1
                if e.falta >= 2 then
                    log_info("el objeto ya no esta: " .. p[1])
                    marcar_encontrado(idx)
                    guardar_repetido(p[1])
                end
            elseif hay == false and d2 <= cerca2 and not e.avisado then
                e.avisado = true
                log_info("cerca de " .. p[1] .. " y el objeto no se ve")
            end
        end
    end
end

local function vigilar_ausentes()
    local cerca2 = CFG.OBJ_AGARRE_M * CFG.OBJ_AGARRE_M
    for k = 1, #IDX.con_modelo do
        local idx, g = IDX.con_modelo[k][1], IDX.con_modelo[k][2]
        local p = PUNTOS[idx]
        local dx, dy, dz = p[3] - ST.px, p[4] - ST.py, p[5] - ST.pz
        if dx * dx + dy * dy + dz * dz > cerca2 then
            DET.ausente[idx] = nil
        elseif not esta_encontrado(p[1]) then
            local hay = objeto_presente(p)
            if hay then
                DET.ausente[idx] = nil
                if not DET.vistos[p[11]] then
                    DET.vistos[p[11]] = true
                    local l = {}
                    for m in pairs(DET.vistos) do
                        l[#l + 1] = m
                    end
                    if type(vise.storage) == "table" and type(vise.storage.set) == "function" then
                        pcall(vise.storage.set, CFG.KEY_VISTOS, table.concat(l, ","))
                    end
                end
            elseif hay == false then
                local n = (DET.ausente[idx] or 0) + 1
                DET.ausente[idx] = n
                -- Sin haber visto nunca ese modelo no se puede asegurar que falte
                if n == CFG.AUSENTE_VECES then
                    local quedan = sin_ubicar(g)
                    log_info("no esta " .. p[1] .. " (sin ubicar: " .. quedan .. ", modelo visto: " .. tostring(DET.vistos[p[11]] == true) .. ")")
                    if quedan > 0 and DET.vistos[p[11]] then
                        marcar_encontrado(idx)
                        guardar_repetido(p[1])
                    end
                end
            end
        end
    end
end

local function paso_vigilancia_vivo(dt)
    if DET.post_pendiente then
        paso_chequeo_post_pausa()
        return
    end

    -- 1) Escaneo rapido de categorias que acaban de subir
    local presupuesto = CFG.RAPIDO_POR_TICK
    while presupuesto > 0 and #DET.cola_rapida > 0 do
        local idx = table.remove(DET.cola_rapida, 1)
        DET.rapida_en_cola[idx] = nil
        local p = PUNTOS[idx]
        if p[8] == 1 then
            local cnt, ok = leer_collectable_found(p[9])
            if ok then
                if cnt > 0 and not DET.unico_visto[idx] then
                    DET.unico_visto[idx] = true
                    marcar_encontrado(idx)
                elseif cnt == 0 and DET.unico_visto[idx] then
                    reiniciar_linea_base("regresion en coleccionable unico")
                    return
                end
            end
        elseif p[8] == 2 then
            local cnt, ok = leer_repetido(IDX.rep_por_hash[p[9]])
            if ok then
                local prev = DET.rep_item_cnt[p[9]]
                if prev ~= nil then
                    if cnt < prev then
                        reiniciar_linea_base("regresion en coleccionable repetido")
                        return
                    elseif cnt > prev then
                        local delta = cnt - prev
                        DET.rep_item_cnt[p[9]] = cnt
                        if delta >= CFG.SALTO_PARTIDA then
                            reiniciar_linea_base("salto en coleccionable repetido")
                            return
                        end
                        -- Buscar el grupo de puntos con este hash
                        for r = 1, #IDX.rep_items do
                            if IDX.rep_items[r].hash == p[9] then
                                resolver_repetido_cercano(string.format("hash=0x%08X", p[9]), IDX.rep_items[r].indices, delta)
                                break
                            end
                        end
                    end
                else
                    DET.rep_item_cnt[p[9]] = cnt
                end
            end
        end
        presupuesto = presupuesto - 1
    end

    -- 2) Vigilancia barata de contadores de categoria (32 categorias + 2 de contador = 34 llamadas)
    DET.t_cats = DET.t_cats + dt
    if DET.t_cats >= CFG.POLL_CATS_SEG then
        DET.t_cats = 0.0
        for k = 1, #IDX.rep_cats do
            local rc = IDX.rep_cats[k]
            local cnt, ok = leer_categoria_found(rc.catHash)
            if ok then
                local prev = DET.rep_cat_cnt[rc.catHash]
                if prev == nil then
                    DET.rep_cat_cnt[rc.catHash] = cnt
                elseif cnt < prev then
                    reiniciar_linea_base("regresion en contador " .. CATEGORIAS[rc.ci][1])
                    return
                elseif cnt > prev then
                    local delta = cnt - prev
                    DET.rep_cat_cnt[rc.catHash] = cnt
                    if delta >= CFG.SALTO_PARTIDA then
                        reiniciar_linea_base("salto de " .. tostring(delta) .. " en " .. CATEGORIAS[rc.ci][1])
                        return
                    end
                    resolver_repetido_cercano(CATEGORIAS[rc.ci][1], rc.indices, delta)
                end
            end
        end
        for k = 1, #IDX.col_cats do
            local cc = IDX.col_cats[k]
            local ch = cc[1]
            local cnt, ok = leer_categoria_found(ch)
            if ok then
                local prev = DET.cat_watch_cnt[ch]
                if prev == nil then
                    DET.cat_watch_cnt[ch] = cnt
                elseif cnt < prev then
                    reiniciar_linea_base("regresion en categoria " .. string.format("0x%08X", ch))
                    return
                elseif cnt > prev then
                    local delta = cnt - prev
                    DET.cat_watch_cnt[ch] = cnt
                    if delta >= CFG.SALTO_PARTIDA then
                        reiniciar_linea_base("salto en categoria " .. string.format("0x%08X", ch))
                        return
                    end
                    encolar_categoria_rapida(ch)
                end
            end
        end
    end

    -- 3) Barrido lento de respaldo (unicos + repetidos por item)
    DET.activo_seg = DET.activo_seg + dt
    if not DET.faltas_hechas and ST.sync_ok and ST.sync.partida ~= nil and DET.activo_seg > CFG.FALTA_ESPERA_SEG then
        revisar_faltas()
    end
    -- Las primeras fechas de una partida nueva se guardan a medida que aparecen
    DET.t_marcas = DET.t_marcas + dt
    if DET.t_marcas >= 2.0 then
        DET.t_marcas = 0.0
        local n = 0
        for _ in pairs(DET.perfil.marcas) do
            n = n + 1
        end
        if n < CFG.MARCAS_MAX then
            local nueva = false
            for idx, visto in pairs(DET.unico_visto) do
                if visto and DET.huella[PUNTOS[idx][9]] == nil and anotar_fecha(idx) then
                    nueva = true
                    break
                end
            end
            if nueva and sumar_marcas(DET.perfil, DET.huella) then
                guardar_partidas()
            end
        end
    end

    DET.t_obj = DET.t_obj + dt
    if DET.t_obj >= CFG.POLL_OBJ_SEG then
        DET.t_obj = 0.0
        vigilar_objetos()
        vigilar_ausentes()
    end

    DET.t_lento = DET.t_lento + dt
    if DET.t_lento >= CFG.POLL_LENTO_SEG then
        DET.t_lento = 0.0
        local n_u = #IDX.col_unicos
        if n_u > 0 then
            local b = CFG.LENTO_POR_TICK
            while b > 0 do
                local idx = IDX.col_unicos[DET.cursor_lento]
                DET.cursor_lento = (DET.cursor_lento % n_u) + 1
                local p = PUNTOS[idx]
                local cnt, ok = leer_collectable_found(p[9])
                if ok then
                    if cnt > 0 and not DET.unico_visto[idx] then
                        DET.unico_visto[idx] = true
                        marcar_encontrado(idx)
                    elseif cnt == 0 and DET.unico_visto[idx] then
                        reiniciar_linea_base("regresion en barrido lento")
                        return
                    end
                end
                b = b - 1
            end
        end
        local n_r = #IDX.rep_items
        if n_r > 0 then
            local entry = IDX.rep_items[DET.cursor_rep]
            DET.cursor_rep = (DET.cursor_rep % n_r) + 1
            local cnt, ok = leer_repetido(entry)
            if ok then
                local prev = DET.rep_item_cnt[entry.hash]
                if prev == nil then
                    DET.rep_item_cnt[entry.hash] = cnt
                elseif cnt < prev then
                    reiniciar_linea_base("regresion en item repetido")
                    return
                elseif cnt > prev then
                    local delta = cnt - prev
                    DET.rep_item_cnt[entry.hash] = cnt
                    if delta >= CFG.SALTO_PARTIDA then
                        reiniciar_linea_base("salto en item repetido")
                        return
                    end
                    resolver_repetido_cercano(string.format("hash=0x%08X", entry.hash), entry.indices, delta)
                end
            end
        end
    end

    -- 4) Barrido de estadisticas completionstate (vuelo, puentes)
    DET.t_stats = DET.t_stats + dt
    if DET.t_stats >= CFG.POLL_STATS_SEG and #IDX.stat_items > 0 then
        DET.t_stats = 0.0
        local n_s = #IDX.stat_items
        local b = CFG.STATS_POR_TICK
        if b > n_s then
            b = n_s
        end
        while b > 0 do
            local idx = IDX.stat_items[DET.cursor_stat]
            DET.cursor_stat = (DET.cursor_stat % n_s) + 1
            local p = PUNTOS[idx]
            local done, ok = leer_stat_completion(p[9])
            if ok then
                if done and not DET.stat_visto[idx] then
                    DET.stat_visto[idx] = true
                    marcar_encontrado(idx)
                elseif (not done) and DET.stat_visto[idx] then
                    reiniciar_linea_base("regresion en stat")
                    return
                end
            end
            b = b - 1
        end
    end
end

-- ---------------------------------------------------------------------------
-- Sincronizacion con la PC (leonida:sync / leonida:sync_request)
-- ---------------------------------------------------------------------------

local function aplicar_sync(datos)
    if type(datos) ~= "table" then
        return
    end
    if datos.lang == "es" or datos.lang == "en" then
        local cambio_lang = (ST.lang ~= datos.lang)
        ST.lang = datos.lang
        ST.lang_fijado_sync = true
        if cambio_lang then
            -- Reponer blips con el texto en el nuevo idioma
            for idx, bid in pairs(BLIPS.puestos) do
                pcall(GameUI.map.remove_blip, bid)
                BLIPS.puestos[idx] = nil
            end
            BLIPS.puestos_n = 0
            ST.necesita_repaso = true
        end
    end
    if type(datos.hide) == "string" then
        local ocultas = {}
        for clave in string.gmatch(datos.hide, "[^,]+") do
            for ci = 1, #CATEGORIAS do
                if CATEGORIAS[ci][1] == clave then
                    ocultas[ci] = true
                end
            end
        end
        ST.ocultas = ocultas
        ST.necesita_repaso = true
    end
    if type(datos.found) == "string" then
        ST.sync = datos
        usar_sync()
    end
end

if type(vise.events) == "table" and type(vise.events.on) == "function" then
    vise.events.on("leonida:sync", aplicar_sync)
end

cargar_preferencias()

vise.on_tick(function(dt)
    local step = 1 / 60
    if type(dt) == "number" and dt > 0 and dt < 0.5 then
        step = dt
    end
    ST.reloj = ST.reloj + step

    drenar_log()

    if not vise.native.available() then
        return
    end

    if not ST.sync_pedido then
        ST.sync_pedido = true
        if type(vise.events) == "table" and type(vise.events.emit) == "function" then
            pcall(vise.events.emit, "leonida:sync_request", {})
        end
    end

    pcall(GameUI.update)

    -- Control de pantallas de carga, escenas y cambios de partida
    local pausa = motivo_pausa()
    if pausa ~= nil then
        if pausa == "partida" then
            if DET.fase ~= "espera" then
                reiniciar_linea_base("carga de partida")
            end
        else
            if not DET.pausado then
                DET.pausado = true
                DET.pausa_motivo = pausa
            end
        end
        return
    end

    if DET.pausado then
        DET.pausado = false
        if DET.fase == "activo" then
            iniciar_chequeo_post_pausa()
        end
        DET.pausa_motivo = nil
        ST.necesita_repaso = true
    end

    -- Fase de deteccion
    if DET.fase == "espera" then
        DET.fase = "estabilizar"
        DET.espera_seg = 0.0
    elseif DET.fase == "estabilizar" then
        DET.espera_seg = DET.espera_seg + step
        if DET.espera_seg >= CFG.SETTLE_SEG then
            DET.fase = "baseline"
        end
    elseif DET.fase == "baseline" then
        paso_baseline()
    else
        paso_vigilancia_vivo(step)
    end

    -- Blips en el minimapa (si esta apagado y ya no quedan puestos, no hace trabajo)
    ST.reloj_blips = ST.reloj_blips + step
    local dxm = ST.px - ST.ult_repaso_x
    local dym = ST.py - ST.ult_repaso_y
    local movio = (dxm * dxm + dym * dym) >= (CFG.DIST_REPASO_M * CFG.DIST_REPASO_M)
    if ST.necesita_repaso or movio or ST.reloj_blips >= CFG.REPASO_BLIPS_SEG then
        ST.reloj_blips = 0.0
        repasar_blips()
    end

    if sacar_sobrantes() == 0 then
        poner_faltantes()
    end
    revisar_un_blip()
end)

vise.on_unload(function()
    pcall(GameUI.close_all)
end)

log_info("cargado (" .. tostring(#PUNTOS) .. " puntos en " .. tostring(#CATEGORIAS) .. " categorias)")
