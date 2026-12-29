//! Los 55 trofeos del juego. Se guardan junto a los lugares encontrados con la clave `trofeo:<id>`,
//! así viajan solos en el respaldo, la exportación y la sincronización con el celular.
//! El mod `leonida_trofeos` los avisa en `vise.log` con `LEONIDA_TROFEO <id>`.

use crate::i18n::Lang;
use std::collections::HashSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tier {
    Platinum,
    Gold,
    Silver,
    Bronze,
}

impl Tier {
    pub const ALL: [Tier; 4] = [Tier::Platinum, Tier::Gold, Tier::Silver, Tier::Bronze];

    pub fn name(self, lang: Lang) -> &'static str {
        let (es, en) = match self {
            Tier::Platinum => ("Platino", "Platinum"),
            Tier::Gold => ("Oro", "Gold"),
            Tier::Silver => ("Plata", "Silver"),
            Tier::Bronze => ("Bronce", "Bronze"),
        };
        if lang.is_en() { en } else { es }
    }
}

pub struct Trophy {
    pub id: &'static str,
    pub tier: Tier,
    /// Puntos G en Xbox
    pub g: u16,
    pub hidden: bool,
    name: [&'static str; 2],
    how: [&'static str; 2],
}

impl Trophy {
    pub fn name(&self, lang: Lang) -> &'static str {
        self.name[lang.is_en() as usize]
    }
    pub fn how(&self, lang: Lang) -> &'static str {
        self.how[lang.is_en() as usize]
    }
    pub fn key(&self) -> String {
        key(self.id)
    }
    pub fn got(&self, found: &HashSet<String>) -> bool {
        found.contains(&self.key())
    }
    /// Imagen, con las portadas (`portadas/trofeo_<id>.jpg`)
    pub fn image(&self) -> String {
        crate::photos::cover_key(&format!("trofeo_{}", self.id))
    }
    pub fn image_small(&self) -> String {
        crate::photos::small_cover_key(&format!("trofeo_{}", self.id))
    }
}

/// Estilo de cartel que avisa el mod.
pub fn parse_style_line(line: &str) -> Option<&str> {
    Some(line.split_once("leonida_trofeos: estilo ")?.1.trim())
}

/// Trofeo recién ganado, con su cartel en el juego.
pub fn parse_new_line(line: &str) -> Option<&'static str> {
    by_id(line.split_once("LEONIDA_TROFEO_NUEVO ")?.1.trim())
}

fn by_id(id: &str) -> Option<&'static str> {
    ALL.iter().find(|t| t.id == id).map(|t| t.id)
}

pub fn key(id: &str) -> String {
    format!("trofeo:{id}")
}

/// Cuántos hay ganados.
pub fn earned(found: &HashSet<String>) -> usize {
    ALL.iter().filter(|t| t.got(found)).count()
}

/// Trofeo de una línea del registro del juego.
pub fn parse_line(line: &str) -> Option<&'static str> {
    by_id(line.split_once("LEONIDA_TROFEO ")?.1.trim())
}

const fn t(id: &'static str, tier: Tier, g: u16, hidden: bool, name: [&'static str; 2], how: [&'static str; 2]) -> Trophy {
    Trophy { id, tier, g, hidden, name, how }
}

use Tier::{Bronze as B, Gold as O, Platinum as P, Silver as S};

#[rustfmt::skip]
pub const ALL: [Trophy; 55] = [
    t("vice-got-a-price", P, 0, false, ["¡El vicio tiene un precio!", "Vice Got a Price!"], ["Conseguí los otros 54 trofeos.", "Get the other 54 trophies."]),
    t("just-like-paradise", B, 5, true, ["Just Like Paradise", "Just Like Paradise"], ["Terminá la misión Vamos de pesca.", "Finish the mission Gone Fishing."]),
    t("paradise-lost", B, 20, true, ["El paraíso perdido", "Paradise Lost"], ["Terminá el capítulo 1.", "Finish Chapter 1."]),
    t("t-s-ass-drug-money", B, 20, true, ["T***s, culos y dinero de las drogas", "T**s Ass Drug Money"], ["Terminá el capítulo 2.", "Finish Chapter 2."]),
    t("vice-city-baby", B, 20, true, ["¡Vice City, baby!", "Vice City, Baby!"], ["Terminá el capítulo 3.", "Finish Chapter 3."]),
    t("top-of-the-world-ma", B, 20, true, ["En la cima del mundo, mamá", "Top Of The World, Ma"], ["Terminá el capítulo 4.", "Finish Chapter 4."]),
    t("you-gotta-know-when-to-get-off", O, 50, true, ["Hay que saber cuándo dejarlo", "You Gotta Know When to Get Off"], ["Terminá la última misión de la historia.", "Finish the last story mission."]),
    t("trust", B, 10, true, ["¿Confías en mí?", "Trust"], ["Terminá la misión Desayuno para llevar.", "Finish the mission Breakfast Run."]),
    t("break-the-bank", B, 25, true, ["La banca no siempre gana", "Break the Bank"], ["Terminá el Golpe del cartel.", "Finish The Cartel Heist."]),
    t("family-matters", B, 15, true, ["Cosas de casa", "Family Matters"], ["Terminá la misión Juego de niños.", "Finish the mission Child's Play."]),
    t("dwnfall", B, 15, true, ["DWN NADIE", "DWNFALL"], ["Terminá la misión Estrellas del show.", "Finish the mission Headliners."]),
    t("hi-jacked", B, 25, true, ["Un golpe de altos vuelos", "Hi-Jacked"], ["Terminá el golpe al aeropuerto de Vice City.", "Finish the heist at Vice City's airport."]),
    t("snow-storm", B, 25, true, ["Tormenta de nieve", "Snow Storm"], ["Terminá la Operación Gloria Salvaje.", "Finish Operation Savage Glory."]),
    t("a-long-road", O, 100, false, ["A Long Road", "A Long Road"], ["Llegá al 100 % del juego.", "Reach 100% in the game."]),
    t("cunning-stunts", S, 40, false, ["Cunning Stunts", "Cunning Stunts"], ["Hacé 250 acrobacias.", "Pull off 250 stunts."]),
    t("master-of-none", B, 20, false, ["Quien mucho abarca...", "Master of None"], ["Probá cada tipo de actividad al menos una vez.", "Try every type of activity at least once."]),
    t("the-shootist", S, 40, false, ["Puntería fina", "The Shootist"], ["Ganá el oro en todos los desafíos de la galería de tiro.", "Get gold in every Shooting Range challenge."]),
    t("top-fun", B, 15, false, ["Top Fun", "Top Fun"], ["Ganá una carrera de drones Top Fun en cada lugar donde se corren.", "Win a Top Fun drone race at each of its locations."]),
    t("earn-cash-not-kudos", B, 20, false, ["Gana pasta, no kudos", "Earn Cash, Not Kudos"], ["Ganá 20 carreras distintas.", "Win 20 different races."]),
    t("baited-my-tackle", B, 10, false, ["Muérdeme el anzuelo", "Baited My Tackle"], ["Ganale a Cal en un desafío de pesca.", "Beat Cal at a fishing challenge."]),
    t("stick-fiddler", B, 10, false, ["Toquetea la palanca", "Stick Fiddler"], ["Completá un juego en una maquinita.", "Finish a game on an arcade machine."]),
    t("road-to-rehabilitation", B, 15, true, ["Camino a la rehabilitación", "Road to Rehabilitation"], ["Terminá la última misión de Andy.", "Finish Andy's last mission."]),
    t("this-was-no-boat-accident", B, 15, true, ["No fue un accidente de navegación", "This Was No Boat Accident"], ["Terminá la última misión de Kenton.", "Finish Kenton's last mission."]),
    t("the-lone-rider", B, 15, true, ["A solas por el asfalto", "The Lone Rider"], ["Terminá la última misión de Billy.", "Finish Billy's last mission."]),
    t("strangers-freaks", S, 30, false, ["Extraños y locos", "Strangers & Freaks"], ["Completá 8 historias de desconocidos en cualquier parte de Leonida.", "Complete 8 stranger storylines anywhere in Leonida."]),
    t("supply-demand", B, 20, true, ["Oferta y demanda", "Supply & Demand"], ["Terminá la última misión de Randy.", "Finish Randy's last mission."]),
    t("spin-on-this", B, 15, true, ["Spin On This!", "Spin On This!"], ["Terminá la última misión de Tyrone.", "Finish Tyrone's last mission."]),
    t("positive-mental-attitude", B, 10, false, ["Actitud mental positiva", "Positive Mental Attitude"], ["Meditá en todos los puntos de meditación de Leonida.", "Meditate at all of Leonida's meditation spots."]),
    t("fair-game", B, 15, true, ["Caza mayor", "Fair Game"], ["Cazá uno de los animales únicos que te pide Bret.", "Hunt one of the unique animals Bret asks for."]),
    t("don-t-touch-my-deck", S, 30, false, ["No me toques la baraja", "Don't Touch My Deck"], ["Completá 3 mazos de tarjetas coleccionables.", "Complete 3 decks of collectible cards."]),
    t("you-wainker", S, 30, false, ["¡WAiNKea!", "You WAiNKer!"], ["Usá WAiNK It en 100 lugares.", "Use WAiNK It at 100 places."]),
    t("one-last-thing", B, 5, false, ["Una cosa más", "One Last Thing"], ["Completá 50 desafíos.", "Complete 50 challenges."]),
    t("hot-together", B, 20, false, ["Hot Together", "Hot Together"], ["Con tu pareja, perdé a la policía teniendo 4 estrellas y salí de la zona.", "With your partner, shake off a 4-star wanted level and get clear."]),
    t("retail-therapy", B, 20, false, ["Terapia de cheque", "Retail Therapy"], ["Con tu pareja, asaltá 3 negocios seguidos sin perder las estrellas de búsqueda.", "With your partner, rob 3 shops in a row while still wanted."]),
    t("whip-it-good", B, 20, false, ["Whip It Good", "Whip It Good"], ["Descubrí 100 vehículos distintos.", "Discover 100 different vehicles."]),
    t("gunslinger", B, 10, false, ["En el blanco", "Gunslinger"], ["Bajá a 5 enemigos usando una sola vez la Concentración de combate.", "Take out 5 enemies with a single use of Combat Focus."]),
    t("catch-me-if-you-can", B, 10, true, ["Atrápame si puedes", "Catch Me If You Can"], ["Andate en avión sin permiso desde el aeropuerto de Vice City.", "Take off without permission from Vice City's airport."]),
    t("challenging-tank", B, 10, true, ["Al atanque", "Challenging Tank"], ["Tiene que ver con el tanque Rhino. El juego no aclara qué hay que hacer.", "It has to do with the Rhino tank. The game does not say what to do."]),
    t("sneakthief", B, 10, false, ["De guante blanco", "Sneakthief"], ["Robá una joyería sin que nadie te descubra.", "Rob a jewelry store without anyone noticing."]),
    t("maximum-withdrawal", S, 40, false, ["Pánico bancario", "Maximum Withdrawal"], ["Robá 5 bóvedas de banco y escapá.", "Rob 5 bank vaults and get away."]),
    t("a-classic-blitz-play", B, 10, false, ["El típico golpe por sorpresa", "A Classic Blitz Play"], ["Robá un camión blindado y escapá.", "Rob an armored truck and get away."]),
    t("the-goodtime-state", B, 20, false, ["El estado de la diversión", "The Goodtime State"], ["Explorá todo el estado de Leonida.", "Explore the whole state of Leonida."]),
    t("pest-control", B, 20, false, ["Control de plagas", "Pest Control"], ["Robá una operación ilegal de cada banda.", "Rob one illegal operation from every gang."]),
    t("in-the-beginning", B, 5, true, ["Al principio...", "In The Beginning..."], ["Tomate un trago con vista en Ocean Beach.", "Have a drink with a view on Ocean Beach."]),
    t("capital-offense", B, 5, true, ["Pecado Capital", "Capital Offense"], ["Salí de una concesionaria rompiendo la vidriera con un auto.", "Drive a car out through a showroom window."]),
    t("let-s-go-bowling", B, 5, true, ["¿Unos bolos?", "Let's Go Bowling"], ["Está en la bolera de Kolt & Associates. El juego no aclara qué hay que hacer.", "It is at the Kolt & Associates bowling alley. The game does not say what to do."]),
    t("personal-best", B, 5, true, ["Plusmarca personal", "Personal Best"], ["El juego no lo explica: solo habla de una pareja que atrae multitudes.", "The game does not explain it: it only hints at a couple who draw a crowd."]),
    t("actions-speak-louder", B, 5, true, ["Los actos pesan más que las palabras", "Actions Speak Louder"], ["Depende de las decisiones que tomás, buenas o malas.", "It depends on the choices you make, good or bad."]),
    t("bad-luck-i-guess", B, 5, true, ["Mala suerte, supongo", "Bad Luck, I Guess"], ["El juego no lo explica: solo insinúa que sale en el segundo intento.", "The game does not explain it: it only hints that it takes a second try."]),
    t("the-truth-is-out-there", B, 5, true, ["La verdad está ahí fuera", "The Truth Is Out There"], ["El juego no lo explica: solo insinúa que vas a ver algo muy raro.", "The game does not explain it: it only hints at seeing something very strange."]),
    t("ten-pin", B, 5, true, ["Pleno", "Ten Pin"], ["Desde un vehículo en marcha, tirá gente al piso con un arma cuerpo a cuerpo.", "From a moving vehicle, knock people down with a melee weapon."]),
    t("dime-on-the-dollar", B, 20, false, ["Dinero nuevecito", "Dime on the Dollar"], ["Ganá $250.000 lavando billetes marcados con tus contactos.", "Make $250,000 laundering marked bills through your contacts."]),
    t("treat-yo-self", B, 15, false, ["Date un capricho", "Treat Yo Self"], ["Gastá $100.000 en total entre todos los negocios.", "Spend $100,000 in total across all shops."]),
    t("little-boxes", B, 15, false, ["Colección a resguardo", "Little Boxes"], ["Comprá todos los garages.", "Buy every garage."]),
    t("on-the-spot", B, 15, false, ["Siempre a tu disposición", "On the Spot"], ["Registrá 10 vehículos en la app Scooter Bros.", "Register 10 vehicles in the Scooter Bros app."]),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_is_complete() {
        let ids: HashSet<_> = ALL.iter().map(|t| t.id).collect();
        assert_eq!(ids.len(), 55);
        assert_eq!(ALL.iter().map(|t| t.g as u32).sum::<u32>(), 1000);
        assert_eq!(Tier::ALL.map(|k| ALL.iter().filter(|t| t.tier == k).count()), [1, 2, 6, 46]);
        assert!(ALL.iter().all(|t| t.name.iter().chain(&t.how).all(|s| !s.is_empty())));
    }

    #[test]
    fn reads_the_log_line() {
        assert_eq!(parse_line("[INFO] LEONIDA_TROFEO trust\r"), Some("trust"));
        assert_eq!(parse_line("[INFO] LEONIDA_TROFEO otra-cosa"), None);
        assert_eq!(parse_line("[INFO] leonida_trofeos: estilo xbox"), None);
        assert_eq!(parse_line("[INFO] LEONIDA_TROFEO_NUEVO trust"), None);
        assert_eq!(parse_new_line("[INFO] LEONIDA_TROFEO_NUEVO trust\r"), Some("trust"));
        assert_eq!(parse_new_line("[INFO] LEONIDA_TROFEO trust"), None);
        assert_eq!(parse_style_line("[INFO] leonida_trofeos: estilo xbox\r"), Some("xbox"));
        let found = HashSet::from([key("trust"), "portal_01".to_owned()]);
        assert_eq!(earned(&found), 1);
    }
}
