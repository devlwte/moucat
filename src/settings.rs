//! Lo que elige el usuario, guardado en un .ini junto al programa.
use crate::brain::{CELLS, Design, FLOORS, FULL, NEWBORN, Piece, Tastes};
use crate::house::PAINTS;
use crate::skins::{ACCESSORIES, COLLARS, FLOWER, Look, SKINS};
use std::{path::PathBuf, sync::Mutex, time::{SystemTime, UNIX_EPOCH}};

pub const SIZES: [(&str, f32); 3] = [("Pequeño", 0.75), ("Normal", 1.), ("Grande", 1.5)];

/// Tamaño del puntito, en tanto por ciento del más pequeño.
pub const DOTS: (usize, usize) = (100, 400);

/// Días que tarda en ser adulto.
const GROWS_IN: usize = 14;
/// Letras del nombre, en unidades de Windows.
pub const NAME: usize = 15;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Name([u16; NAME]);

impl Name {
    const NONE: Name = Name([0; NAME]);

    /// Lo que no quepa se corta por letras enteras.
    pub fn of(text: &str) -> Self {
        let (mut name, mut len) = ([0; NAME], 0);
        for c in text.trim().chars().filter(|c| !c.is_control()) {
            if len + c.len_utf16() > NAME { break }
            len += c.encode_utf16(&mut name[len..]).len();
        }
        Name(name)
    }

    pub fn text(&self) -> String {
        let s = String::from_utf16_lossy(&self.0);
        s.trim_end_matches('\0').to_string()
    }
}

/// Lo propio de cada gato.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Pet {
    pub look: Look,
    pub name: Name,
    /// Día en que llegó, contado desde 1970; 0 si aún no se ha anotado.
    pub born: usize,
    /// Lo que ha aprendido que te gusta.
    pub tastes: Tastes,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Settings {
    pub pets: [Pet; 2],
    /// Hay un segundo gato.
    pub friend: bool,
    pub size: usize,
    pub sound: bool,
    /// De los gatos, de 0 a 100. Con 50 suenan como están grabados.
    pub volume: usize,
    pub dot: bool,
    pub dot_size: usize,
    pub keys: bool,
    pub music: bool,
    pub rest: bool,
    pub climb: bool,
    pub night: bool,
    pub free: bool,
    pub grow: bool,
    pub ball: bool,
    pub bowl: bool,
    pub bed: bool,
    pub food: usize,
    /// Dónde dejó el usuario el plato y la cama, en píxeles.
    pub bowl_at: Option<(i32, i32)>,
    pub bed_at: Option<(i32, i32)>,
    pub house: bool,
    pub house_at: Option<(i32, i32)>,
    pub design: Design,
}

const DEFAULT: Settings = Settings {
    pets: [
        Pet { look: Look { skin: 0, accessory: 0, collar: 1 }, name: Name::NONE, born: 0, tastes: NEWBORN },
        Pet { look: Look { skin: 7, accessory: FLOWER, collar: 3 }, name: Name::NONE, born: 0, tastes: NEWBORN },
    ],
    friend: false,
    size: 1, sound: true, volume: 50, dot: false, dot_size: DOTS.0, keys: true, music: true, rest: true, climb: true, night: true, free: false,
    grow: true, ball: false, bowl: false, bed: false, food: FULL, bowl_at: None, bed_at: None,
    house: false, house_at: None,
    // con algo puesto para que se entienda qué es
    design: Design { floors: 2, paint: [0; 3], sign: true,
        cells: [Some(Piece::Carton), None, Some(Piece::Post), None, Some(Piece::Window), None, None, Some(Piece::Hammock), None, None, None, None] },
};
static CURRENT: Mutex<Settings> = Mutex::new(DEFAULT);

pub fn get() -> Settings { *CURRENT.lock().unwrap() }

pub fn change(f: impl FnOnce(&mut Settings)) -> std::io::Result<()> {
    let mut s = CURRENT.lock().unwrap();
    f(&mut s);
    std::fs::write(path()?, s.to_text())
}

pub fn load() {
    if let Ok(t) = path().and_then(std::fs::read_to_string) { *CURRENT.lock().unwrap() = Settings::parse(&t) }
}

impl Pet {
    fn days(&self) -> usize { if self.born == 0 { 0 } else { today().saturating_sub(self.born) } }
}

fn today() -> usize { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as usize / 86400) }

fn path() -> std::io::Result<PathBuf> { Ok(std::env::current_exe()?.with_extension("ini")) }

impl Settings {
    /// Anota el primer día de los gatos que ya están en casa.
    pub fn arrive(&mut self) {
        for p in &mut self.pets[..1 + self.friend as usize] { if p.born == 0 { p.born = today() } }
    }

    /// De cachorro, 0, a adulto, 1. Cambia una vez al día. `i`: qué gato.
    pub fn grown(&self, i: usize) -> f32 { if self.grow { (self.pets[i].days() as f32 / GROWS_IN as f32).min(1.) } else { 1. } }

    pub fn called(&self, i: usize) -> String {
        let name = self.pets[i].name.text();
        if name.is_empty() { ["Moucat", "Su compañero"][i].into() } else { name }
    }

    /// Nombres para el letrero de la casa; vacío el que no tenga.
    pub fn sign(&self) -> [Name; 2] { [self.pets[0].name, if self.friend { self.pets[1].name } else { Name::NONE }] }

    pub fn age(&self, i: usize) -> String {
        let stage = match self.grown(i) { g if g < 0.5 => "Cachorro", g if g < 1. => "Jovencito", _ => "Adulto" };
        match self.pets[i].days() {
            0 => format!("{stage}, llegó hoy"),
            1 => format!("{stage}, 1 día contigo"),
            d => format!("{stage}, {d} días contigo"),
        }
    }

    fn to_text(self) -> String {
        let at = |key: &str, p: Option<(i32, i32)>| p.map_or(String::new(), |p| format!("{key}={} {}\n", p.0, p.1));
        // el segundo gato usa las mismas claves terminadas en 2
        let pet = |p: &Pet, n: &str| format!("nombre{n}={}\nnacio{n}={}\ngato{n}={}\naccesorio{n}={}\ncollar{n}={}\ngustos{n}={}\nrincones{n}={}\n",
            p.name.text(), p.born, p.look.skin, p.look.accessory, p.look.collar, p.tastes.wants.map(|t| t.to_string()).join(" "), p.tastes.corners.map(|t| t.to_string()).join(" "));
        let things = format!("segundo={}\ncrecer={}\nbola={}\nplato={}\ncama={}\ncomida={}\n{}{}",
            self.friend as u8, self.grow as u8, self.ball as u8, self.bowl as u8, self.bed as u8, self.food, at("plato_en", self.bowl_at), at("cama_en", self.bed_at));
        let d = &self.design;
        let house = format!("casa={}\ncasa_pisos={}\ncasa_letrero={}\ncasa_colores={}\ncasa_piezas={}\n{}", self.house as u8, d.floors, d.sign as u8,
            d.paint.map(|p| p.to_string()).join(" "), d.cells.map(|c| c.map_or(0, |p| p as usize + 1).to_string()).join(" "), at("casa_en", self.house_at));
        pet(&self.pets[0], "") + &pet(&self.pets[1], "2") + &things + &house + &format!("tamano={}\nsonidos={}\nvolumen={}\npuntito={}\npuntito_tamano={}\nteclado={}\nmusica={}\ndescansos={}\nventanas={}\nnoche={}\nlibre={}\n",
            self.size, self.sound as u8, self.volume, self.dot as u8, self.dot_size,
            self.keys as u8, self.music as u8, self.rest as u8, self.climb as u8, self.night as u8, self.free as u8)
    }

    /// Lo que falte o esté fuera de rango se queda como viene de fábrica.
    fn parse(text: &str) -> Self {
        let mut s = DEFAULT;
        for (key, value) in text.lines().filter_map(|l| l.split_once('=')) {
            let key = key.trim();
            let (key, pet) = match key.strip_suffix('2') { Some(k) => (k, &mut s.pets[1]), None => (key, &mut s.pets[0]) };
            let point = || value.trim().split_once(' ').and_then(|(x, y)| Some((x.parse().ok()?, y.parse().ok()?)));
            let numbers = |top: usize| value.split_whitespace().map(|v| v.parse().ok().filter(|v| *v < top)).collect::<Option<Vec<usize>>>().unwrap_or_default();
            match key {
                "casa_colores" => { if let Ok(p) = numbers(PAINTS).try_into() { s.design.paint = p } continue }
                "casa_piezas" => {
                    // los pisos que no conocía una versión anterior quedan vacíos
                    let list = numbers(Piece::ALL.len() + 1);
                    if (1..=CELLS).contains(&list.len()) {
                        s.design.cells = [None; CELLS];
                        for (cell, c) in s.design.cells.iter_mut().zip(list) { *cell = c.checked_sub(1).map(|i| Piece::ALL[i]) }
                    }
                    continue;
                }
                "casa_en" => { s.house_at = point(); continue }
                "gustos" | "rincones" => {
                    let to: &mut [usize] = if key == "gustos" { &mut pet.tastes.wants } else { &mut pet.tastes.corners };
                    // una versión anterior pudo guardar menos
                    let list: Option<Vec<usize>> = value.split_whitespace().map(|v| v.parse().ok().filter(|v| (50..=200).contains(v))).collect();
                    if let Some(list) = list.filter(|l| l.len() <= to.len()) { to[..list.len()].copy_from_slice(&list) }
                    continue;
                }
                "nombre" => { pet.name = Name::of(value); continue }
                "plato_en" => { s.bowl_at = point(); continue }
                "cama_en" => { s.bed_at = point(); continue }
                _ => {}
            }
            let Ok(v) = value.trim().parse::<usize>() else { continue };
            match key {
                "gato" if v < SKINS.len() => pet.look.skin = v,
                "accesorio" if v < ACCESSORIES.len() => pet.look.accessory = v,
                "collar" if v < COLLARS.len() => pet.look.collar = v,
                "nacio" => pet.born = v,
                "segundo" => s.friend = v != 0,
                "tamano" if v < SIZES.len() => s.size = v,
                "sonidos" => s.sound = v != 0,
                "volumen" => s.volume = v.min(100),
                "puntito" => s.dot = v != 0,
                "puntito_tamano" => s.dot_size = v.clamp(DOTS.0, DOTS.1),
                "teclado" => s.keys = v != 0,
                "musica" => s.music = v != 0,
                "descansos" => s.rest = v != 0,
                "ventanas" => s.climb = v != 0,
                "noche" => s.night = v != 0,
                "libre" => s.free = v != 0,
                "crecer" => s.grow = v != 0,
                "bola" => s.ball = v != 0,
                "plato" => s.bowl = v != 0,
                "cama" => s.bed = v != 0,
                "casa" => s.house = v != 0,
                "casa_letrero" => s.design.sign = v != 0,
                "casa_pisos" if (1..=FLOORS).contains(&v) => s.design.floors = v,
                "comida" => s.food = v.min(FULL),
                _ => {}
            }
        }
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn survives_saving_and_bad_files() {
        let s = Settings { pets: [
                Pet { look: Look { skin: 9, accessory: 3, collar: 0 }, name: Name::of("Ñoño = 1"), born: 20000, tastes: Tastes { wants: [150; _], corners: [70; _] } },
                Pet { look: Look { skin: 2, accessory: 1, collar: 4 }, name: Name::of("Dos"), born: 20001, tastes: Tastes { wants: [60; _], corners: [130; _] } },
            ], friend: true, size: 2, sound: false, volume: 35, dot: true, dot_size: 250, keys: false, music: false, rest: false, climb: false, night: false, free: true,
            grow: false, ball: true, bowl: true, bed: true, food: 1, bowl_at: Some((-300, 40)), bed_at: Some((5, 6)),
            house: true, house_at: Some((9, -8)), design: Design { floors: 1, paint: [4, 0, 2], sign: false,
                cells: [Some(Piece::Lamp), None, Some(Piece::Post), None, None, Some(Piece::Tower), None, None, Some(Piece::Frame), None, None, Some(Piece::Tank)] } };
        assert_eq!(Settings::parse(&s.to_text()), s);
        assert_eq!(Settings::parse("gato=99\ncollar=-1\ncasa_pisos=4\ncasa_colores=1 9 1\ncasa_piezas=1 99\ntamano=x\ngustos=1 2 900\nbasura\n=\n"), DEFAULT);
        let old = Settings::parse("gustos=120 80\ncasa_piezas=4 0 1 0 5 0 0 3\n");
        assert_eq!(old.pets[0].tastes.wants[..3], [120, 80, 100]);
        assert_eq!(old.design, DEFAULT.design);
        assert_eq!(Name::of("  Michi Pérez García el Grande").text(), "Michi Pérez Gar");
        assert_eq!(Name::of("aaaaaaaaaaaaaa\u{1F431}").text(), "aaaaaaaaaaaaaa");
    }

    #[test]
    fn grows_up_in_two_weeks() {
        let aged = |days| { let mut s = DEFAULT; s.pets[0].born = today() - days; s };
        assert_eq!((aged(0).grown(0), aged(7).grown(0), aged(40).grown(0)), (0., 0.5, 1.));
        assert_eq!((Settings { grow: false, ..aged(0) }).grown(0), 1.);
        assert_eq!((aged(1).age(0), aged(9).age(0)), ("Cachorro, 1 día contigo".into(), "Jovencito, 9 días contigo".into()));
        // un reloj atrasado no lo rompe
        assert_eq!(Pet { born: today() + 5, ..DEFAULT.pets[0] }.days(), 0);
    }
}
