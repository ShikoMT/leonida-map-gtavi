// actualizar_claves_y_guias.js
// 1) Elimina 100% de las frases técnicas/robóticas ("Ubicación exacta extraída de los archivos del juego...",
//    "Entidad: ...", "(cmp_...)", etc.) y las reemplaza por guías claras y naturales de cómo conseguir cada cosa.
// 2) Agrega TODAS las claves oficiales de cajas fuertes, puertas con teclado, garajes y almacenes de GTA VI
//    tanto como subfiltro "🔑 Con Clave / Código" en cajas_fuertes como directamente en cada local/caja coincidente.
const fs = require('fs');
const path = require('path');

const MAP_DIR = __dirname;
const POIS_PATH = path.join(MAP_DIR, 'salida', 'mapa_3d_oficial', 'pois.json');
const VEHS_PATH = path.join(MAP_DIR, 'all_281_unique_vehicles_exact.json');

const data = JSON.parse(fs.readFileSync(POIS_PATH, 'utf8'));
const vehMetaList = fs.existsSync(VEHS_PATH) ? JSON.parse(fs.readFileSync(VEHS_PATH, 'utf8')) : [];
const vehMetaByName = new Map();
for (const v of vehMetaList) {
  if (v.nameEs) vehMetaByName.set(v.nameEs.toLowerCase(), v);
}

// =========================================================================
// 1. LIMPIAR TODAS LAS GUÍAS DE VEHÍCULOS ÚNICOS (191) SIN JERGA TÉCNICA
// =========================================================================
function buildNaturalVehicleGuide(item, meta) {
  const sf = item.sf || item.vm || 'garaje';
  const desc = (meta && meta.descEs) || item.d || '';
  const preset = ((meta && meta.preset) || item.id || '').toLowerCase();
  const dLo = desc.toLowerCase();

  // Check if any scenario spawn has a time-of-day window
  let todHint = '';
  if (meta && Array.isArray(meta.scenarioSpawns)) {
    const withTod = meta.scenarioSpawns.find(s => s.startHour !== undefined && s.endHour !== undefined && !(s.startHour === 0 && s.endHour === 24));
    if (withTod) {
      const sh = String(withTod.startHour).padStart(2, '0');
      const eh = String(withTod.endHour).padStart(2, '0');
      todHint = ` Suele aparecer entre las ${sh}:00 y las ${eh}:00 (si no está, pasá en esa franja horaria).`;
    }
  }

  // Special vehicles with specific codes or prerequisites
  if (/1010/.test(item.n)) {
    return 'Completá los rompecabezas de murales del artista 1010 sacándoles foto con Snapmatic y después usá la clave 61484 en Southside Storage para retirarlo.';
  }
  if (/nancy/i.test(item.n)) {
    return 'Explorá la casa de Nancy Buchanan en Moreau e ingresá la clave 6156 en el teclado del garaje para sacarlo y registrarlo en tu compendio.';
  }
  if (/vanessa/i.test(item.n)) {
    return 'Acercate al almacén de La Perle junto a Auntie\'s Place e ingresá el código 92665 en el teclado para abrir el depósito y subirte al vehículo.';
  }
  if (/ultimate edition/i.test(desc)) {
    return 'Se encuentra estacionado en este punto (disponible con el contenido de Ultimate Edition). Acercate y subite para registrarlo en tu compendio.' + todHint;
  }

  if (sf === 'guarida') {
    return 'Entrá a la zona amarilla de esta guarida enemiga, despejá o esquivá a los guardias y subite al vehículo estacionado adentro para llevártelo y registrarlo.' + todHint;
  }

  if (sf === 'mision') {
    if (/races|carrera|demolici|mudclub|mobilityscooter/i.test(preset + ' ' + dLo)) {
      return 'Participá o completá las carreras y desafíos locales de esta zona para que aparezca disponible; subite para registrarlo en tu compendio.' + todHint;
    }
    if (/police|polic|swat|fib|patrol/i.test(preset + ' ' + dLo)) {
      return 'Aparece en una escena o encargo policial en esta zona (tené cuidado con la policía al llevártelo). Si todavía no está, avanzá un poco la historia y volvé a pasar.' + todHint;
    }
    return 'Aparece durante la misión o encargo secundario asociado a este lugar. Asegurate de avanzar la historia o el encargo correspondiente y subite para registrarlo en tu compendio.' + todHint;
  }

  if (sf === 'zona') {
    if (/garage|garaje/i.test(dLo + ' ' + preset)) {
      return 'Se activa como un encuentro o evento en este garaje. Acercate a pie y revisá el portón o los alrededores; si no aparece enseguida, alejate unas cuadras y volvé más tarde.' + todHint;
    }
    return 'Aparece en un encuentro o evento aleatorio de esta zona. Explorá bien los alrededores al llegar; si no se activa a la primera, alejate y volvé más tarde.' + todHint;
  }

  // sf === 'garaje' (punto fijo / garaje / estacionamiento / hangar / muelle / almacén / contenedor)
  if (/contenedor/i.test(dLo)) {
    return 'Revisá los contenedores abiertos o entreabiertos en este punto y subite al vehículo para sumarlo a tu compendio.' + todHint;
  }
  if (/hangar|aeropuerto|pista/i.test(dLo)) {
    return 'Entrá al hangar o zona de pista indicada (cuidado con la seguridad del aeropuerto) y subite para registrarlo en tu compendio.' + todHint;
  }
  if (/muelle|embarcadero|puerto|marina|lago|pantano|agua|playa/i.test(dLo)) {
    return 'Acercate al muelle o a la orilla indicada y subite a la embarcación o vehículo para desbloquearlo en tu compendio.' + todHint;
  }
  if (/almac[eé]n|galp[oó]n|dep[oó]sito|b[uú]nker|deshuesadero/i.test(dLo)) {
    return 'Entrá al almacén, depósito o galpón marcado (revisá entradas laterales o teclados si el portón está cerrado) y subite para registrarlo.' + todHint;
  }
  if (/estacionamiento|parking|playa/i.test(dLo)) {
    return 'Buscalo en este estacionamiento y subite para registrarlo en tu compendio. Si no aparece enseguida, alejate unas cuadras y volvé.' + todHint;
  }
  if (/garage|garaje|taller/i.test(dLo)) {
    return 'Acercate al garaje indicado, abrí o revisá el acceso del portón y subite al vehículo para registrarlo en tu compendio.' + todHint;
  }
  if (/residencia|mansi[oó]n|villa|casa|penthouse|hotel/i.test(dLo)) {
    return 'Entrá al predio o entrada de vehículos de esta residencia (revisá el garaje o patio delantero) y subite para registrarlo en tu compendio.' + todHint;
  }
  return 'Acercate al lugar marcado y subite al vehículo para desbloquearlo en tu compendio. Si no aparece al llegar, alejate un poco y volvé más tarde.' + todHint;
}

const SUB_LABELS_CLEAN = {
  garaje: '🔒 Garaje / Punto Fijo',
  guarida: '🟡 Guarida Enemiga',
  zona: '🔵 Evento / Encuentro',
  mision: '🏁 Misión / Recompensa',
  scoop: '📦 Contenedor SCOOP',
};

let cleanedVehs = 0;
let cleanedPortal = 0;
let cleanedGuaridas = 0;
let cleanedSecretos = 0;

for (const it of data.items) {
  if (it.c === 'veh_raros') {
    if (it.sf !== 'scoop') {
      const meta = vehMetaByName.get((it.n || '').toLowerCase());
      it.h = buildNaturalVehicleGuide(it, meta);
    }
    if (it.sf && SUB_LABELS_CLEAN[it.sf]) it.sub = SUB_LABELS_CLEAN[it.sf];
    delete it.vp;
    cleanedVehs++;
  } else if (it.c === 'portal') {
    if (it.d && it.d.includes('Entidad:')) {
      it.d = it.d.replace(/\s*Entidad:\s*\S+/g, '').trim();
      cleanedPortal++;
    }
  } else if (it.c === 'guaridas') {
    if (it.d && /\(cmp_[a-z0-9_]+\)/i.test(it.d)) {
      it.d = `Guarida o complejo criminal en ${it.r || 'Leonida'}. Despejá la zona amarilla para saquear efectivo, armas únicas y vehículos especiales.`;
      cleanedGuaridas++;
    }
  } else if (it.c === 'secretos') {
    if (it.d && /Ubicación secreta \/ evento ambiental \([a-z0-9_]+\)/i.test(it.d)) {
      it.d = `Escena oculta o evento ambiental en ${it.r || 'Leonida'}. Acercate a pie y explorá bien los alrededores.`;
      cleanedSecretos++;
    }
  }
}

// =========================================================================
// 2. CLAVES OFICIALES DE CAJAS FUERTES, PUERTAS, GARAJES Y ALMACENES (GTA VI)
// =========================================================================
const OFFICIAL_CODES = [
  // --- Joyerías, Bancos y Empeños (Encargos de Yasmani / Robos) ---
  {
    id: 'code_rococo_rich_5853',
    code: '5853',
    kind: 'Caja fuerte con teclado',
    n: 'Clave 5853 · Rococo Rich (Caja Fuerte)',
    x: 1769.7, y: 677.0, z: 4.5, r: 'Ocean Beach',
    d: 'Caja fuerte con teclado en Rococo Rich (Ocean Beach). Contiene el reloj dorado Novak del encargo de Yasmani.',
    h: '🔑 CLAVE: 5853 — Entrá a Rococo Rich en Ocean Beach, buscá la caja fuerte con teclado en la parte trasera e ingresá 5853 para sacar el reloj dorado Novak y el botín.',
    matchIds: ['safe_1770_677', 'v_0xf9dbbf07_1763_656'],
  },
  {
    id: 'code_fleeca_oceanbeach_9283',
    code: '9283',
    kind: 'Caja fuerte de banco',
    n: 'Clave 9283 · Fleeca Ocean Beach (Sala Trasera)',
    x: 1710.2, y: 54.9, z: 4.5, r: 'Ocean Beach',
    d: 'Caja fuerte de la sala trasera en la sucursal Fleeca de Ocean Beach (encargo de Yasmani).',
    h: '🔑 CLAVE: 9283 — Entrá al banco Fleeca de Ocean Beach (sucursal sur), pasá a la sala trasera (suele haber un guardia) e ingresá 9283 en la caja fuerte.',
    matchIds: ['safe_1710_55', 'v_0x6f955edd_1680_57'],
  },
  {
    id: 'code_richardson_jewelry_6815',
    code: '6815',
    kind: 'Caja fuerte de joyería',
    n: 'Clave 6815 · Joyería Richardson (Caja Fuerte)',
    x: -700.0, y: -96.7, z: 5.0, r: 'Centro',
    d: 'Caja fuerte de Joyas y Diamantes Richardson en el Centro. Guarda el anillo de diamantes Vangelico para Yasmani.',
    h: '🔑 CLAVE: 6815 — Entrá a Joyas y Diamantes Richardson en el Centro, buscá la caja fuerte trasera e ingresá 6815 para llevarte el anillo de diamantes Vangelico.',
    matchIds: ['safe_-700_-97', 'v_0x6a9ef610_-680_-100'],
  },
  {
    id: 'code_icegem_2532',
    code: '2532',
    kind: 'Caja fuerte de joyería',
    n: 'Clave 2532 · ICEGEM en East Royale (Caja Fuerte)',
    x: -622.1, y: -182.7, z: 16.4, r: 'Centro',
    d: 'Caja fuerte de Diamantes y Relojes ICEGEM (Centro / East Royale). Contiene el collar Fuego de Yasmani.',
    h: '🔑 CLAVE: 2532 — Andá a Diamantes y Relojes ICEGEM en East Royale (Centro), abrí la caja fuerte con el código 2532 y llevate el collar Fuego.',
    matchIds: ['v_0xb349f375_-622_-183'],
  },
  {
    id: 'code_covgari_0502',
    code: '0502',
    kind: 'Caja fuerte de joyería',
    n: 'Clave 0502 · Covgari (Caja Fuerte)',
    x: -306.8, y: 2307.9, z: 19.0, r: 'Distrito de Decor',
    d: 'Caja fuerte de la boutique Covgari (Distrito de Decor). Parte del golpe en cadena de Yasmani por su reloj Crowex.',
    h: '🔑 CLAVE: 0502 — Ingresá 0502 en la caja fuerte de Covgari. Conviene asaltar Covgari (0502), Roval (7256) y Blanc & Giroux (1632) seguidas antes de que refuercen la seguridad.',
    matchIds: ['v_0x89602855_-307_2308'],
  },
  {
    id: 'code_roval_7256',
    code: '7256',
    kind: 'Caja fuerte de joyería',
    n: 'Clave 7256 · Joyería Roval (Caja Fuerte)',
    x: -332.6, y: 2278.1, z: 19.2, r: 'Distrito de Decor',
    d: 'Caja fuerte de Joyería Roval (Distrito de Decor). Parte del golpe en cadena de Yasmani junto a Covgari y Blanc & Giroux.',
    h: '🔑 CLAVE: 7256 — Buscá la caja fuerte trasera en Joyería Roval e ingresá 7256. Podés combinarlo de inmediato con Covgari (0502) y Blanc & Giroux (1632) a pocos metros.',
    matchIds: ['safe_-333_2278', 'v_0x428c8127_-333_2255'],
  },
  {
    id: 'code_blanc_giroux_1632',
    code: '1632',
    kind: 'Caja fuerte de joyería',
    n: 'Clave 1632 · Blanc & Giroux (Caja Fuerte)',
    x: -289.0, y: 2214.2, z: 24.7, r: 'Distrito de Decor',
    d: 'Caja fuerte de Blanc & Giroux (Distrito de Decor). Parte del golpe en cadena de Yasmani por el reloj Crowex.',
    h: '🔑 CLAVE: 1632 — Ingresá 1632 en la caja fuerte de Blanc & Giroux para abrirla rápido antes de que llegue refuerzo policial.',
    matchIds: ['safe_-289_2214', 'v_0x0179139d_-287_2235'],
  },
  {
    id: 'code_kowalski_1282',
    code: '1282',
    kind: 'Caja fuerte de joyería',
    n: 'Clave 1282 · Joyería Kowalski (Evergreen Mall)',
    x: -197.5, y: 4077.9, z: 13.6, r: 'Waning Sands',
    d: 'Caja fuerte de la joyería Kowalski en Evergreen Mall (Waning Sands). Uno de los dos objetivos por el anillo Vangelico.',
    h: '🔑 CLAVE: 1282 — Entrá a la joyería Kowalski en Evergreen Mall (Waning Sands) e ingresá 1282 en la caja fuerte. A metros tenés Skala (2407) para hacer las dos de una vez.',
    matchIds: ['safe_-197_4078', 'v_0x16ac21b3_-202_4058'],
  },
  {
    id: 'code_skala_2407',
    code: '2407',
    kind: 'Caja fuerte de joyería',
    n: 'Clave 2407 · Joyería Skala (Evergreen Mall)',
    x: -126.3, y: 3979.6, z: 13.6, r: 'Waning Sands',
    d: 'Caja fuerte de la joyería Skala en Evergreen Mall (Waning Sands). Segundo objetivo del golpe doble de Yasmani.',
    h: '🔑 CLAVE: 2407 — Entrá a la joyería Skala en Evergreen Mall (Waning Sands) e ingresá 2407 en la caja fuerte para llevarte el botín y el anillo Vangelico.',
    matchIds: ['safe_-126_3980', 'v_0x827f773c_-132_3963'],
  },
  {
    id: 'code_donovan_0104',
    code: '0104',
    kind: 'Caja fuerte de joyería',
    n: 'Clave 0104 · Donovan Banks & Co. (Caja Fuerte)',
    x: -1203.7, y: -1708.2, z: 21.9, r: 'Peacock Bay',
    d: 'Caja fuerte de Donovan Banks & Co. en Peacock Bay. Guarda el collar de amatista de Bianca.',
    h: '🔑 CLAVE: 0104 — Buscá la caja fuerte de Donovan Banks & Co. en Peacock Bay e ingresá 0104 para llevarte el collar de amatista de Bianca.',
    matchIds: ['safe_-1204_-1708', 'v_0xcbac4a98_-1215_-1715'],
  },
  {
    id: 'code_casa_empeno_1680',
    code: '1680',
    kind: 'Caja fuerte de empeño',
    n: 'Clave 1680 · Casa De Empeño Ocean Beach (Caja Fuerte)',
    x: 1773.5, y: 1007.8, z: 4.6, r: 'Ocean Beach',
    d: 'Caja fuerte de Casa De Empeño en Ocean Beach. Contiene el medallón de oro y diamante de Vankhov (cabeza de búfalo).',
    h: '🔑 CLAVE: 1680 — Entrá a la Casa De Empeño de Ocean Beach, pasá a la oficina trasera e ingresá 1680 en la caja fuerte para sacar el medallón de Vankhov.',
    matchIds: ['safe_1774_1008', 'v_0x76ec4459_1770_1021'],
  },
  {
    id: 'code_shady_grove_mall_0161',
    code: '0161',
    kind: 'Caja fuerte (Centro Comercial)',
    n: 'Clave 0161 · Centro Comercial Shady Grove Mall',
    x: -791.7, y: -253.3, z: 10.0, r: 'Centro',
    d: 'Caja fuerte dentro del centro comercial (encargo de Yasmani).',
    h: '🔑 CLAVE: 0161 — Entrá al centro comercial, ubicá el local del encargo de Yasmani e ingresá 0161 en la caja fuerte con teclado.',
    matchIds: [],
  },
  {
    id: 'code_legendary_jewelry_7468',
    code: '7468',
    kind: 'Caja fuerte trasera (2 cajas)',
    n: 'Clave 7468 · Joyería de Dos Cajas (Sala Trasera)',
    x: 1557.6, y: 230.4, z: 4.5, r: 'Ocean Beach',
    d: 'Joyería de alto valor en Ocean Beach con dos cajas fuertes; la del cuarto trasero usa teclado (encargo de Yasmani).',
    h: '🔑 CLAVE: 7468 — Este local tiene dos cajas fuertes: no pases de largo la de la sala trasera, que es la que lleva código (cuidado con el guardia). Ingresá 7468.',
    matchIds: ['safe_1558_230'],
  },

  // --- Puertas con Teclado, Garajes, Almacenes y Escondites ---
  {
    id: 'code_brian_lockup_hamlet_7700',
    code: '7700',
    kind: 'Puerta de almacén (Brian)',
    n: 'Clave 7700 · Almacén de Brian en Hamlet (Puerta)',
    x: -2507.0, y: -3600.9, z: 10.0, r: 'Hamlet',
    d: 'Depósito / almacén de Brian en Hamlet. Abrís la puerta con teclado para entregar mercancía de valor.',
    h: '🔑 CLAVE DE PUERTA: 7700 — Ingresá 7700 en el teclado de la puerta del almacén de Brian en Hamlet para entrar y entregar objetos o encargos a cambio de pago.',
    matchIds: [],
  },
  {
    id: 'code_brian_lockup_isla_tropical_7700',
    code: '7700',
    kind: 'Puerta de almacén (Brian)',
    n: 'Clave 7700 · Almacén de Brian (Club Isla Tropical)',
    x: -3253.4, y: -6553.1, z: 2.0, r: 'Key Lento',
    d: 'Almacén de Brian junto al club privado Isla Tropical en Key Lento (teclado junto a la puerta).',
    h: '🔑 CLAVE DE PUERTA: 7700 — Buscá el depósito pegado al club privado Isla Tropical en Key Lento e ingresá 7700 en el teclado de la puerta para entregar mercancía a Brian.',
    matchIds: [],
  },
  {
    id: 'code_savannah_waxman_2404',
    code: '2404#',
    kind: 'Puerta de escondite (V12)',
    n: 'Clave 2404# · Escondite de Savannah (Waxman Island)',
    x: 435.6, y: 204.2, z: 2.0, r: 'Waxman Island',
    d: 'Puerta con teclado del escondite de Savannah en Waxman Island, junto a The Savannah Restaurant & Bar.',
    h: '🔑 CLAVE DE PUERTA: 2404# — Ingresá 2404# en el teclado de la puerta para abrir el escondite, sacar el deportivo V12 y llevarlo sin daños a Ocean Beach.',
    matchIds: [],
  },
  {
    id: 'code_vcpd_parking_5270',
    code: '5270',
    kind: 'Puerta de estacionamiento policial',
    n: 'Clave 5270 · Estacionamiento Policial (Infernus)',
    x: -1245.8, y: -1432.4, z: 3.1, r: 'Tequesta',
    d: 'Teclado del estacionamiento de la comisaría de Vice City (esquina 8th y 2nd Street). Guarda un Pegassi Infernus encubierto.',
    h: '🔑 CLAVE DE PUERTA: 5270 — Ingresá 5270 en el teclado del estacionamiento de la estación policial para acceder al Pegassi Infernus encubierto (ojo que es de la policía).',
    matchIds: [],
  },
  {
    id: 'code_vanessa_lockup_92665',
    code: '92665',
    kind: 'Puerta de almacén (Auto Único)',
    n: 'Clave 92665 · Almacén del Regalo de Vanessa (La Perle)',
    x: -985.6, y: 1343.6, z: 8.0, r: 'La Perle',
    d: 'Almacén en La Perle junto a Auntie\'s Place / Aunt Zola\'s. Oculta el vehículo único Growler de Vanessa.',
    h: '🔑 CLAVE DE PUERTA: 92665 — Acercate al almacén de La Perle al lado de Auntie\'s Place e ingresá 92665 en el teclado para abrir la unidad y quedarte con el Growler de Vanessa.',
    matchIds: [],
  },
  {
    id: 'code_1010_storage_61484',
    code: '61484',
    kind: 'Puerta de almacén (Recompensa 1010)',
    n: 'Clave 61484 · Almacén de Recompensa de 1010',
    x: -1413.4, y: -1280.2, z: 2.5, r: 'Tequesta',
    d: 'Puerta con teclado en Southside Storage vinculada al desafío de murales Snapmatic del artista 1010.',
    h: '🔑 CLAVE DE PUERTA: 61484 — Paso previo: encontrá y fotografiá con Snapmatic los murales del artista 1010 por Vice City. Después usá el código 61484 en este depósito para retirar el Cheetah de 1010.',
    matchIds: [],
  },
  {
    id: 'code_franks_waffles_000002',
    code: '00-00-02',
    kind: 'Clave secreta ("No le jales")',
    n: 'Clave 00-00-02 · Frank\'s Waffles (Vice City)',
    x: -1210.3, y: -1216.9, z: 5.0, r: 'Tequesta',
    d: 'Código secreto "No le jales" (No Flusher) usado en el encuentro de Frank\'s Waffles en Vice City.',
    h: '🔑 CLAVE SECRETA: 00-00-02 — Si te piden el código de "No le jales" durante el encuentro en Frank\'s Waffles (trama contra los agentes de Node), ingresá o respondé 00-00-02.',
    matchIds: [],
  },
  {
    id: 'code_nancy_garage_6156',
    code: '6156',
    kind: 'Puerta de garaje (Auto Único)',
    n: 'Clave 6156 · Garaje de Nancy Buchanan (Moreau)',
    x: -3519.8, y: 7559.4, z: 12.0, r: 'Moreau',
    d: 'Código nuevo del cierre del garaje de la casa de la podcaster Nancy Buchanan en Moreau (Crawler de Nancy).',
    h: '🔑 CLAVE DE GARAJE: 6156 — Encontrá la residencia de Nancy en la zona de Moreau e ingresá 6156 en el teclado del garaje (código que cambió antes de irse) para conseguir el Crawler de Nancy.',
    matchIds: [],
  },

  // --- Cajas Fuertes y Notas Secretas del Mundo ---
  {
    id: 'code_burg_sub_80085',
    code: '80085',
    kind: 'Caja fuerte (Burg Industries)',
    n: 'Clave 80085 · Estación Submarina Burg Industries',
    x: -8779.0, y: -6756.4, z: -20.0, r: 'Riquezas Keys',
    d: 'Caja fuerte dentro de las instalaciones de investigación submarina de Burg Industries (Instalación 1 / 5).',
    h: '🔑 CLAVE: 80085 — Llevá equipo de buceo a la estación submarina de Burg Industries en Riquezas Keys e ingresá 80085 en la caja fuerte.',
    matchIds: ['safe_-8779_-6756'],
  },
  {
    id: 'code_burg_pelican_80085',
    code: '80085',
    kind: 'Caja fuerte (Burg Industries)',
    n: 'Clave 80085 · Instalación Burg Industries (Pelican Valley)',
    x: -3953.0, y: -4096.8, z: 4.0, r: 'Pelican Valley',
    d: 'Caja fuerte en la instalación de investigación de Burg Industries en Pelican Valley.',
    h: '🔑 CLAVE: 80085 — Entrá a la instalación de investigación en Pelican Valley y probá el código maestro de Burg Industries: 80085.',
    matchIds: ['safe_-3953_-4097'],
  },
  {
    id: 'code_kingfishers_dock_6769',
    code: '6769',
    kind: 'Caja fuerte del muelle (Rhett)',
    n: 'Clave 6769 · Caja Fuerte del Muelle (Nota de Rhett)',
    x: -3475.7, y: -4563.7, z: 3.0, r: 'Lago Cottonmouth',
    d: 'Caja fuerte del muelle de los Kingfishers en el pantano (pista de Rhett: año de la tía Angie + edad de Kenny).',
    h: '🔑 CLAVE: 6769 — Despejá o infiltrá el muelle en Lago Cottonmouth y abrí la caja fuerte del embarcadero con el código 6769.',
    matchIds: ['safe_-3476_-4564'],
  },
  {
    id: 'code_belpoint_dock_1578',
    code: '1578 / 8120 / 7654',
    kind: 'Caja fuerte con códigos del muelle',
    n: 'Claves 1578 · 8120 · 7654 · Bote y Muelle (Belpoint)',
    x: -8353.8, y: -327.4, z: 3.0, r: 'Belpoint',
    d: 'Caja fuerte junto al bote abandonado con código en Belpoint (lista de claves tachadas de Jevon / Kade en el muelle).',
    h: '🔑 CLAVES: 1578 / 8120 / 7654 — Inspeccioná el bote abandonado y la caja fuerte cercana en el muelle de Belpoint; la última clave vigente de la nota de Jevon y Kade es 7654 (probá también 1578 o 8120).',
    matchIds: ['safe_-8354_-327'],
  },
];

// Index existing items by id for instant enrichment
const itemById = new Map();
for (const it of data.items) itemById.set(it.id, it);

// Remove any previous generated code_* items so script is 100% idempotent
data.items = data.items.filter(it => !String(it.id || '').startsWith('code_'));

let enrichedExisting = 0;
for (const entry of OFFICIAL_CODES) {
  // 1) Enrich existing matching POIs (shops, banks, reinforced safes) so clicking them directly ALSO shows the code!
  for (const mid of (entry.matchIds || [])) {
    const target = itemById.get(mid);
    if (target) {
      target.code = entry.code;
      const prefix = `🔑 CLAVE / CÓDIGO: ${entry.code}. `;
      if (!target.h || !target.h.includes(entry.code)) {
        target.h = prefix + (target.h ? target.h.replace(/^🔑 CLAVE[^.]*\.\s*/i, '') : entry.d);
      }
      enrichedExisting++;
    }
  }
  // Also enrich Frank's Waffles, Hamlet Storage, Southside Storage, VCPD if matched by coords
  // 2) Add dedicated pin inside `cajas_fuertes` under subfilter `claves`
  data.items.push({
    id: entry.id,
    c: 'cajas_fuertes',
    sf: 'claves',
    n: entry.n,
    x: entry.x,
    y: entry.y,
    z: entry.z,
    r: entry.r,
    d: entry.d,
    h: entry.h,
    code: entry.code,
    sub: `🔑 ${entry.kind}`,
  });
}

// Update `cajas_fuertes` category metadata & subfilters cleanly
const cfCat = data.categories.find(c => c.id === 'cajas_fuertes');
if (cfCat) {
  const cfItems = data.items.filter(it => it.c === 'cajas_fuertes');
  const nClaves = cfItems.filter(it => it.sf === 'claves').length;
  const nGrandes = cfItems.filter(it => it.sf === 'grandes').length;
  const nCofres = cfItems.filter(it => it.sf === 'cofres').length;
  cfCat.count = cfItems.length;
  cfCat.name = 'Cajas Fuertes, Claves y Puertas';
  cfCat.guide = 'Activá "🔑 Con Clave" para ver todas las cajas fuertes, puertas, garajes y almacenes con su código exacto. Otros códigos de notas/encargos: 3101 (Yasmani) · 6823 (nota de Jay Norris) · 4124 (casa al otro lado del callejón, arriba 3ra puerta der.) · 7869 (Tyson Kowalski) · 120113 (garaje La Vieja) · 2727 (garaje) · 0420 (código oculto).';
  cfCat.subfilters = [
    { id: 'claves',  label: '🔑 Con Clave',     color: '#34d399', count: nClaves },
    { id: 'grandes', label: '🔒 Cajas Grandes', color: '#fbbf24', count: nGrandes },
    { id: 'cofres',  label: '📦 Cofres',        color: '#fcd34d', count: nCofres },
  ];
}

// Upsert secret SCOOP container vehicles + Andrew Node's Thrax inside `veh_raros`
const SCOOP_VEHICLES = [
  {
    id: 'uveh_cuban_hermes_scoop_draper_-7605_4695',
    c: 'veh_raros',
    n: 'Albany Cuban Hermes',
    x: -7605.0, y: 4695.0, z: 13.6,
    r: 'Draper Island',
    d: 'Clásico hot-rod negro con llamas estilo Vice City (Throwback #02), escondido dentro de un contenedor amarillo SCOOP en el muelle suroeste de Draper Island.',
    h: '1) Usá el autoelevador naranja HVY TH42 Telehandler del patio para correr el contenedor que bloquea las puertas. 2) Cortá el candado del contenedor amarillo SCOOP con la Herramienta de Corte (Cap. 3 "Meet the Heders"). 3) Sacalo y registralo en Pay \'n\' Spray ($21.650).',
    vm: 'scoop', sf: 'scoop', sub: '📦 Contenedor SCOOP',
  },
  {
    id: 'uveh_pixel_elegy_scoop_capri_-6780_-110',
    c: 'veh_raros',
    n: 'Annis Pixel Elegy',
    x: -6780.0, y: -110.0, z: 14.0,
    r: 'Capri',
    d: 'Coupé deportivo \'90s con pintura pixelada (Street Racer #12), dentro de un contenedor amarillo SCOOP en la obra restringida frente a la playa (South Cunningham Dr, Capri).',
    h: '1) Usá un vehículo cercano para correr los objetos que bloquean la puerta del contenedor. 2) Cortá el candado con la Herramienta de Corte (Cap. 3 "Meet the Heders"). 3) Registralo en Pay \'n\' Spray ($4.250).',
    vm: 'scoop', sf: 'scoop', sub: '📦 Contenedor SCOOP',
  },
  {
    id: 'uveh_lagoon_schafter_scoop_oceanbeach_1750_1220',
    c: 'veh_raros',
    n: 'Benefactor Lagoon Schafter',
    x: 1750.0, y: 1220.0, z: 4.0,
    r: 'Ocean Beach',
    d: 'Sedán deportivo personalizado (Street Racer #08) dentro de un contenedor amarillo SCOOP justo al norte del campo de béisbol en Ocean Beach.',
    h: 'Cortá el candado del contenedor amarillo SCOOP con la Herramienta de Corte (Cap. 3 "Meet the Heders"). Tiene rastreador estándar: registralo en Pay \'n\' Spray ($12.150).',
    vm: 'scoop', sf: 'scoop', sub: '📦 Contenedor SCOOP',
  },
  {
    id: 'uveh_muckspreader_bandito_scoop_hamlet_-2680_-3610',
    c: 'veh_raros',
    n: 'BF Muckspreader Bandito',
    x: -2680.0, y: -3610.0, z: 12.0,
    r: 'Hamlet',
    d: 'Buggy todoterreno \'70s (All-Terrain #10) dentro de un contenedor amarillo SCOOP en el deshuesadero del sur de Hamlet.',
    h: 'Cortá el candado del contenedor amarillo SCOOP con la Herramienta de Corte (Cap. 3 "Meet the Heders") y registralo en Pay \'n\' Spray ($4.750).',
    vm: 'scoop', sf: 'scoop', sub: '📦 Contenedor SCOOP',
  },
  {
    id: 'uveh_bullion_gauntlet_scoop_millport_-1150_6780',
    c: 'veh_raros',
    n: 'Bravado Bullion Gauntlet',
    x: -1150.0, y: 6780.0, z: 25.0,
    r: 'Millport',
    d: 'Muscle clásico \'60s (Ripped & Shredded #04) dentro de un contenedor amarillo SCOOP en la playa portuaria restringida al norte de Millport.',
    h: '1) Empujá los escombros frente al contenedor con un vehículo cercano. 2) Abrilo con la Herramienta de Corte (Cap. 3 "Meet the Heders"). 3) Registralo en Pay \'n\' Spray ($7.100).',
    vm: 'scoop', sf: 'scoop', sub: '📦 Contenedor SCOOP',
  },
  {
    id: 'uveh_flipside_enduro_scoop_kalaga_-4030_6880',
    c: 'veh_raros',
    n: 'Dinka Flipside Enduro',
    x: -4030.0, y: 6880.0, z: 100.0,
    r: 'Reserva Natural Monte Kalaga',
    d: 'Moto de enduro clásica \'70s (All-Terrain #06) dentro de un contenedor amarillo SCOOP en la zona de obra del noroeste de Mount Kalaga National Park.',
    h: 'Cortá el candado del contenedor amarillo SCOOP con la Herramienta de Corte (Cap. 3 "Meet the Heders") y registrala en Pay \'n\' Spray ($2.400).',
    vm: 'scoop', sf: 'scoop', sub: '📦 Contenedor SCOOP',
  },
  {
    id: 'uveh_oubliette_coquette_scoop_laperle_-1060_1450',
    c: 'veh_raros',
    n: 'Invetero Oubliette Coquette',
    x: -1060.0, y: 1450.0, z: 11.0,
    r: 'La Perle',
    d: 'Muscle clásico \'60s (Retro #11) cerrado dentro de un contenedor amarillo SCOOP en el estacionamiento detrás de Ricardo\'s Auto & Tires en La Perle.',
    h: 'Cortá el candado del contenedor amarillo SCOOP con la Herramienta de Corte (Cap. 3 "Meet the Heders"). Tiene rastreador estándar: registralo en Pay \'n\' Spray ($29.150).',
    vm: 'scoop', sf: 'scoop', sub: '📦 Contenedor SCOOP',
  },
  {
    id: 'uveh_royal_sanchez_scoop_mariana_-3120_-1280',
    c: 'veh_raros',
    n: 'Maibatsu Royal Sanchez',
    x: -3120.0, y: -1280.0, z: 5.0,
    r: 'Breakwater Quarry',
    d: 'Moto cross personalizada (Race Bikes #9) dentro de un contenedor amarillo SCOOP junto al edificio de ladrillos en Seabell Ave (North Mariana County, al SE de Breakwater Quarry).',
    h: 'Cortá el candado del contenedor amarillo SCOOP con la Herramienta de Corte (Cap. 3 "Meet the Heders") y registrala en Pay \'n\' Spray ($3.950).',
    vm: 'scoop', sf: 'scoop', sub: '📦 Contenedor SCOOP',
  },
  {
    id: 'uveh_monster_futo_scoop_gellhorn_-6160_3760',
    c: 'veh_raros',
    n: 'Monster Futo',
    x: -6160.0, y: 3760.0, z: 18.0,
    r: 'Port Gellhorn',
    d: 'Coupé \'80s modificado (Leonida Man #19) dentro de un contenedor amarillo SCOOP detrás de la casa en el cul-de-sac de Cavalry St (borde este de Port Gellhorn).',
    h: 'Cortá el candado del contenedor amarillo SCOOP con la Herramienta de Corte (Cap. 3 "Meet the Heders") y registralo en Pay \'n\' Spray ($4.750).',
    vm: 'scoop', sf: 'scoop', sub: '📦 Contenedor SCOOP',
  },
  {
    id: 'uveh_chrome_street_blazer_scoop_kelly_-5370_3570',
    c: 'veh_raros',
    n: 'Nagasaki Chrome Street Blazer',
    x: -5370.0, y: 3570.0, z: 72.0,
    r: 'Condado de Kelly',
    d: 'Cuatriciclo cromado (All-Terrain #3) dentro de un contenedor amarillo SCOOP en la obra justo al norte del Starlet Motel (este de Port Gellhorn).',
    h: 'Cortá el candado del contenedor amarillo SCOOP con la Herramienta de Corte (Cap. 3 "Meet the Heders") y registralo en Pay \'n\' Spray ($4.650).',
    vm: 'scoop', sf: 'scoop', sub: '📦 Contenedor SCOOP',
  },
  {
    id: 'uveh_obsidian_sovereign_scoop_draper_-7510_4990',
    c: 'veh_raros',
    n: 'Western Obsidian Sovereign',
    x: -7510.0, y: 4990.0, z: 12.0,
    r: 'Draper Island',
    d: 'Chopper negra (Retro #10) dentro de un contenedor amarillo SCOOP apilado en altura sobre contenedores azules cerca de las vías del tren en el centro de Draper Island.',
    h: '1) Posicioná un camión grande para trepar hasta el contenedor elevado. 2) Cortá el candado con la Herramienta de Corte (Cap. 3 "Meet the Heders"). 3) Registrala en Pay \'n\' Spray ($6.150).',
    vm: 'scoop', sf: 'scoop', sub: '📦 Contenedor SCOOP',
  },
  {
    id: 'uveh_caliente_picador_scoop_quarry_-3780_-1430',
    c: 'veh_raros',
    n: 'Declasse Caliente Picador',
    x: -3780.0, y: -1430.0, z: 55.0,
    r: 'Breakwater Quarry',
    d: 'Muscle \'70s (Hot Rods #05) dentro de un contenedor amarillo rodeado de otros contenedores en la obra de la esquina sur de Breakwater Quarry.',
    h: 'Cortá el candado del contenedor amarillo con la Herramienta de Corte (Cap. 3 "Meet the Heders") y registralo en Pay \'n\' Spray ($2.950).',
    vm: 'scoop', sf: 'scoop', sub: '📦 Contenedor SCOOP',
  },
  {
    id: 'uveh_andrew_node_thrax_starfish_780_300',
    c: 'veh_raros',
    n: 'Truffade Thrax de Andrew Node',
    x: 780.0, y: 300.0, z: 8.0,
    r: 'Starfish Island',
    d: 'Superdeportivo Ultra-Luxe #02 guardado dentro del garaje de la gran mansión sobre Sabal Cir en el lado sur de Starfish Island.',
    h: 'Entrá al garaje de la mansión sobre Sabal Cir al sur de Starfish Island (seguridad desactivada, sin rastreador). Registralo en Pay \'n\' Spray ($70.000).',
    vm: 'garaje', sf: 'garaje', sub: '🔒 Garaje / Punto Fijo',
  },
];

for (const sv of SCOOP_VEHICLES) {
  const existing = data.items.find(it => it.id === sv.id);
  if (existing) Object.assign(existing, sv);
  else data.items.push(sv);
}

const vehCat = data.categories.find(c => c.id === 'veh_raros');
if (vehCat && Array.isArray(vehCat.subfilters) && !vehCat.subfilters.some(s => s.id === 'scoop')) {
  vehCat.subfilters.push({ id: 'scoop', label: '📦 Contenedor SCOOP', color: '#fb923c', count: 0 });
}

// Update total counts across all categories to be 100% exact
for (const cat of data.categories) {
  const list = data.items.filter(it => it.c === cat.id);
  cat.count = list.length;
  if (Array.isArray(cat.subfilters)) {
    for (const sf of cat.subfilters) {
      sf.count = list.filter(it => it.sf === sf.id).length;
    }
  }
}
data.total = data.items.length;

// Verify zero remaining robotic phrasing
const badCheck = data.items.filter(it => /archivos del juego|escenario de veh[ií]culo|escena de misi[oó]n\/encuentro|\(cmp_|Entidad:/i.test((it.d || '') + ' ' + (it.h || '')));
console.log('Cleaned veh_raros:', cleanedVehs);
console.log('Cleaned portal:', cleanedPortal, 'guaridas:', cleanedGuaridas, 'secretos:', cleanedSecretos);
console.log('Added official code pins:', OFFICIAL_CODES.length, 'Enriched existing POIs:', enrichedExisting);
console.log('Remaining technical jargon items:', badCheck.length);
if (badCheck.length) console.log('Sample remaining:', badCheck.slice(0, 3));

fs.writeFileSync(POIS_PATH, JSON.stringify(data), 'utf8');
console.log('Saved updated pois.json -> total POIs:', data.total);
