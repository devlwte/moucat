//! Lo que elige el usuario, guardado en un .ini junto al programa.
use crate::brain::{CELLS as ROOMS, Design, Edge, FLOORS, FULL, NEWBORN, PRESENTS, Piece, SHELVED, Tastes};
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
/// Letras de una nota.
pub const NOTE: usize = 60;
/// Letras del código que comparten los equipos, y las que puede llevar: sin las que se confunden al copiarlo.
pub const CODE: usize = 8;
const LETTERS: &[u8; 32] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
/// Cuadrícula donde se colocan los equipos.
pub const COLUMNS: usize = 5;
pub const CELLS: usize = COLUMNS * 3;

/// Texto corto que cabe en los ajustes.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Text<const N: usize>([u16; N]);
pub type Name = Text<NAME>;
pub type Note = Text<NOTE>;

impl<const N: usize> Text<N> {
    pub const NONE: Self = Text([0; N]);

    /// Lo que no quepa se corta por letras enteras.
    pub fn of(text: &str) -> Self {
        let (mut name, mut len) = ([0; N], 0);
        for c in text.trim().chars().filter(|c| !c.is_control()) {
            if len + c.len_utf16() > N { break }
            len += c.encode_utf16(&mut name[len..]).len();
        }
        Text(name)
    }

    pub fn text(&self) -> String {
        let s = String::from_utf16_lossy(&self.0);
        s.trim_end_matches('\0').to_string()
    }
}

/// La gente del mundo y dónde está cada uno. Solo lo cambia el padre, que es quien lo creó.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct World {
    pub version: u64,
    /// Identificador del padre; 0 mientras no se conoce.
    pub home: u64,
    pub name: Name,
    pub grid: [Option<(u64, Name)>; CELLS],
}

impl World {
    pub const EMPTY: World = World { version: 0, home: 0, name: Name::NONE, grid: [None; CELLS] };

    pub fn new(id: u64, name: Name) -> Self {
        let mut grid = [None; CELLS];
        grid[CELLS / 2] = Some((id, name));
        World { version: 1, home: id, name: Name::of("Mi mundo"), grid }
    }

    pub fn cell(&self, id: u64) -> Option<usize> { self.grid.iter().position(|c| c.is_some_and(|c| c.0 == id)) }

    pub fn person(&self, id: u64) -> Option<String> { self.cell(id).and_then(|c| Some(self.grid[c]?.1.text())) }

    pub fn remove(&mut self, id: u64) { if let Some(c) = self.cell(id) { self.grid[c] = None } }

    /// Le busca sitio a uno nuevo: a la derecha del padre y, si no hay, donde sea. `false` si ya lo tenía o no cabe.
    pub fn seat(&mut self, id: u64, name: Name) -> bool {
        if let Some(cell) = self.cell(id) {
            let old = self.grid[cell].replace((id, name));
            return old != self.grid[cell];
        }
        let home = self.cell(self.home).unwrap_or(CELLS / 2);
        let row = home / COLUMNS * COLUMNS;
        let free = (home..row + COLUMNS).chain((row..home).rev()).chain(0..CELLS).find(|c| self.grid[*c].is_none());
        let Some(free) = free else { return false };
        self.grid[free] = Some((id, name));
        true
    }

    /// Lado por el que se va de `id` a `to`.
    pub fn toward(&self, id: u64, to: u64) -> Option<Edge> {
        let at = |id| self.cell(id).map(|c| ((c % COLUMNS) as i32, (c / COLUMNS) as i32));
        let (from, to) = (at(id)?, at(to)?);
        let (dx, dy) = (to.0 - from.0, to.1 - from.1);
        Some(if dx.abs() >= dy.abs() { if dx > 0 { Edge::Right } else { Edge::Left } } else if dy > 0 { Edge::Bottom } else { Edge::Top })
    }

    pub fn to_text(self) -> String {
        if self.home == 0 { return String::new() }
        let places: String = self.grid.iter().enumerate().filter_map(|(i, c)| c.map(|(id, name)| format!("lugar={i} {id:x} {}\n", name.text()))).collect();
        format!("mundo={} {:x} {}\n{places}", self.version, self.home, self.name.text())
    }
}

/// Quién puede entrar: todos, solo los que se aceptan uno a uno o nadie.
pub const DOOR_ANY: usize = 0;
pub const DOOR_ASK: usize = 1;
pub const DOOR_NONE: usize = 2;
/// Lo decidido con cada persona; 0 es nada todavía. `OUT`: además, el padre la sacó del mundo.
pub const IN: u8 = 1;
pub const KEEP_OUT: u8 = 2;
pub const OUT: u8 = 3;
const KNOWN: usize = 32;
/// Regalos que se guardan a la vez, y los que pueden esperar para una misma persona.
const GIFTS: usize = 8;
const EACH: usize = 3;

/// El mundo de la red local.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Lan {
    pub on: bool,
    /// De la persona, no de su gato.
    pub name: Name,
    pub code: [u8; CODE],
    pub door: usize,
    known: [(u64, u8); KNOWN],
    /// Cómo se llamaban los que se sacó del mundo, para poder readmitirlos.
    removed: [(u64, Name); KNOWN],
    /// Veces que han jugado el gato de aquí y el de cada persona.
    games: [(u64, usize); KNOWN],
    /// Regalos por entregar: a quién, su número y cuál es. Con 0, el hueco está libre.
    sent: [(u64, u64, usize); GIFTS],
    /// Notas que un gato de aquí tiene que llevar: a quién y su número. Una por persona.
    notes: [(u64, u64, Note); GIFTS],
    /// Número del último regalo o nota; siempre sube.
    last_sent: u64,
    /// Regalos que el gato aún no ha abierto: de quién y cuál.
    inbox: [(u64, usize); GIFTS],
    /// Último regalo que llegó de cada persona, para no repetirlo.
    got: [(u64, u64); KNOWN],
    /// Los últimos que abrió el gato, para la repisa: el más nuevo va primero.
    pub mementos: [Option<usize>; SHELVED],
    pub world: World,
}

impl Lan {
    /// Pone nombre a la persona y, si no se ha unido a ningún mundo, crea el suyo.
    pub fn prepare(&mut self, id: u64) {
        if self.name == Name::NONE { self.name = Name::of(&std::env::var("USERNAME").unwrap_or("Alguien".into())) }
        if self.code != [0; CODE] { return }
        crate::lan::random(&mut self.code);
        for c in &mut self.code { *c = LETTERS[*c as usize % LETTERS.len()] }
        self.world = World::new(id, self.name);
    }

    pub fn code_text(&self) -> String {
        let code = String::from_utf8_lossy(&self.code);
        if self.code == [0; CODE] { String::new() } else { format!("{}-{}", &code[..CODE / 2], &code[CODE / 2..]) }
    }

    /// Escribió el código de otro mundo. `false` si está a medias o es el que ya tenía.
    pub fn join(&mut self, text: &str) -> bool {
        let Some(code) = code_in(text).filter(|c| *c != self.code) else { return false };
        self.leave();
        self.code = code;
        true
    }

    /// Deja el mundo en el que está; al conectarse otra vez crea uno propio.
    pub fn leave(&mut self) {
        (self.code, self.world, self.sent, self.notes) = ([0; CODE], World::EMPTY, [(0, 0, 0); GIFTS], [(0, 0, Note::NONE); GIFTS]);
        // haberlos sacado de un mundo no vale para otro
        for id in self.expelled().map(|p| p.0).collect::<Vec<_>>() { self.readmit(id) }
    }

    /// El padre saca a alguien del mundo.
    pub fn expel(&mut self, id: u64) {
        let Some(cell) = self.world.cell(id) else { return };
        if let Some((_, name)) = self.world.grid[cell] { note(&mut self.removed, id, name) }
        self.judge(id, OUT);
        self.arrange(|w| w.remove(id));
    }

    /// Vuelve a entrar en cuanto salude.
    pub fn readmit(&mut self, id: u64) { self.judge(id, 0) }

    pub fn expelled(&self) -> impl Iterator<Item = (u64, String)> {
        let name = |id| self.removed.iter().find(|r| r.0 == id).map_or("Alguien".into(), |r| r.1.text());
        self.known.iter().filter(|k| k.0 != 0 && k.1 == OUT).map(move |k| (k.0, name(k.0)))
    }

    /// Cambia el mundo; solo tiene efecto si lo hace el padre.
    pub fn arrange(&mut self, f: impl FnOnce(&mut World)) {
        let old = self.world;
        f(&mut self.world);
        if self.world != old { self.world.version = old.version + 1 }
    }

    pub fn known(&self, id: u64) -> u8 { self.known.iter().find(|k| k.0 == id && id != 0).map_or(0, |k| k.1) }

    pub fn judge(&mut self, id: u64, what: u8) {
        note(&mut self.known, id, what);
        if what != IN { for g in self.inbox.iter_mut().filter(|g| g.0 == id) { *g = (0, 0) } }
    }

    /// Regalos que esperan a que `id` se conecte.
    pub fn pending(&self, id: u64) -> usize { self.sent.iter().filter(|g| g.0 == id && id != 0).count() }

    pub fn can_give(&self, id: u64) -> bool { self.pending(id) < EACH && self.sent.iter().any(|g| g.0 == 0 || self.world.cell(g.0).is_none()) }

    pub fn give(&mut self, id: u64, gift: usize, clock: u64) {
        if !self.can_give(id) { return }
        // los de quien ya no está en el mundo no se pueden entregar
        let Some(i) = self.sent.iter().position(|g| g.0 == 0 || self.world.cell(g.0).is_none()) else { return };
        self.last_sent = clock.max(self.last_sent + 1);
        self.sent[i] = (id, self.last_sent, gift);
    }

    /// El regalo que toca entregar a `id`: de uno en uno y en orden.
    pub fn next_gift(&self, id: u64) -> Option<(u64, usize)> { self.sent.iter().filter(|g| g.0 == id && id != 0).map(|g| (g.1, g.2)).min_by_key(|g| g.0) }

    /// `id` contestó por el regalo `n`. Devuelve cuál era.
    pub fn settled(&mut self, id: u64, n: u64) -> Option<usize> {
        let g = self.sent.iter_mut().find(|g| (g.0, g.1) == (id, n) && id != 0)?;
        Some(std::mem::replace(g, (0, 0, 0)).2)
    }

    fn note_slot(&self) -> Option<usize> { self.notes.iter().position(|g| g.0 == 0 || self.world.cell(g.0).is_none()) }

    pub fn can_write(&self, id: u64) -> bool { self.note_for(id).is_none() && self.note_slot().is_some() }

    pub fn write(&mut self, id: u64, note: Note, clock: u64) {
        if !self.can_write(id) || note == Note::NONE { return }
        let Some(i) = self.note_slot() else { return };
        self.last_sent = clock.max(self.last_sent + 1);
        self.notes[i] = (id, self.last_sent, note);
    }

    /// La nota que espera a que un gato se la lleve a `id`.
    pub fn note_for(&self, id: u64) -> Option<(u64, Note)> { self.notes.iter().find(|g| g.0 == id && id != 0).map(|g| (g.1, g.2)) }

    /// A quiénes hay que llevarles una, la más antigua primero.
    pub fn addressees(&self) -> Vec<u64> {
        let mut all: Vec<_> = self.notes.iter().filter(|g| g.0 != 0 && self.world.cell(g.0).is_some()).map(|g| (g.1, g.0)).collect();
        all.sort();
        all.into_iter().map(|g| g.1).collect()
    }

    /// La nota `n` ya salió en la pantalla de `id`.
    pub fn delivered(&mut self, id: u64, n: u64) -> bool {
        let g = self.notes.iter_mut().find(|g| (g.0, g.1) == (id, n) && id != 0);
        g.map(|g| *g = (0, 0, Note::NONE)).is_some()
    }

    /// Guarda el regalo `n` de `id`. `None` si no cabe; `false` si ya había llegado.
    pub fn receive(&mut self, id: u64, n: u64, gift: usize) -> Option<bool> {
        if self.got.iter().any(|g| g.0 == id && g.1 >= n) { return Some(false) }
        let free = self.inbox.iter().position(|g| g.0 == 0)?;
        self.inbox[free] = (id, gift);
        note(&mut self.got, id, n);
        Some(true)
    }

    /// El primero sin abrir.
    pub fn unopened(&self) -> Option<(u64, usize)> { self.inbox.iter().find(|g| g.0 != 0).copied() }

    pub fn opened(&mut self, gift: (u64, usize)) {
        let Some(i) = self.inbox.iter().position(|g| *g == gift) else { return };
        self.inbox[i] = (0, 0);
        self.inbox[i..].rotate_left(1);
        self.mementos.rotate_right(1);
        self.mementos[0] = Some(gift.1);
    }

    pub fn games(&self, id: u64) -> usize { self.games.iter().find(|k| k.0 == id && id != 0).map_or(0, |k| k.1) }

    pub fn played(&mut self, id: u64, times: usize) {
        let all = self.games(id).saturating_add(times);
        note(&mut self.games, id, all);
    }

    /// De 0, aún no han jugado, a 3, mejores amigos.
    pub fn friendship(&self, id: u64) -> usize { FRIENDS.iter().filter(|n| self.games(id) >= **n).count() }
}

/// Juegos que hacen falta para conocerse, ser amigos y ser mejores amigos.
const FRIENDS: [usize; 3] = [1, 5, 15];

/// Anota algo sobre `id`. Si no caben más, olvida a quien lleva más tiempo sin cambios.
fn note<T>(list: &mut [(u64, T); KNOWN], id: u64, what: T) {
    let i = list.iter().position(|k| k.0 == id).unwrap_or(KNOWN - 1);
    list[..=i].rotate_right(1);
    list[0] = (id, what);
}

fn code_in(text: &str) -> Option<[u8; CODE]> {
    let code: Vec<u8> = text.bytes().filter(|b| !b" -".contains(b)).map(|b| b.to_ascii_uppercase()).collect();
    code.try_into().ok().filter(|c: &[u8; CODE]| c.iter().all(|b| LETTERS.contains(b)))
}

/// Lo que mandan otros equipos se lee como los ajustes: lo que esté fuera de rango se ignora.
pub fn world_in(text: &str) -> World { Settings::parse(text).lan.world }

pub fn pet_in(text: &str) -> (Pet, bool) {
    let s = Settings::parse(text);
    (s.pets[0], s.grow)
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
    /// Preguntar por versiones nuevas, que usa internet.
    pub news: bool,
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
    pub lan: Lan,
    /// Dónde quedó la ventana de personalización: x, y, ancho y alto en píxeles, y si estaba maximizada.
    pub panel: Option<([i32; 4], bool)>,
}

const DEFAULT: Settings = Settings {
    pets: [
        Pet { look: Look { skin: 0, accessory: 0, collar: 1 }, name: Name::NONE, born: 0, tastes: NEWBORN },
        Pet { look: Look { skin: 7, accessory: FLOWER, collar: 3 }, name: Name::NONE, born: 0, tastes: NEWBORN },
    ],
    friend: false,
    size: 1, sound: true, volume: 50, dot: false, dot_size: DOTS.0, keys: true, music: true, rest: true, climb: true, night: true, free: false, news: false,
    grow: true, ball: false, bowl: false, bed: false, food: FULL, bowl_at: None, bed_at: None,
    house: false, house_at: None,
    // con algo puesto para que se entienda qué es
    design: Design { floors: 2, paint: [0; 3], sign: true,
        cells: [Some(Piece::Carton), None, Some(Piece::Post), None, Some(Piece::Window), None, None, Some(Piece::Hammock), None, None, None, None] },
    lan: Lan { on: false, name: Name::NONE, code: [0; CODE], door: DOOR_ASK, known: [(0, 0); KNOWN], removed: [(0, Name::NONE); KNOWN], games: [(0, 0); KNOWN], sent: [(0, 0, 0); GIFTS], notes: [(0, 0, Note::NONE); GIFTS], last_sent: 0, inbox: [(0, 0); GIFTS], got: [(0, 0); KNOWN], mementos: [None; SHELVED], world: World::EMPTY },
    panel: None,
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
    /// El segundo gato usa las mismas claves terminadas en 2: `n`.
    pub fn to_text(&self, n: &str) -> String {
        format!("nombre{n}={}\nnacio{n}={}\ngato{n}={}\naccesorio{n}={}\ncollar{n}={}\ngustos{n}={}\nrincones{n}={}\n",
            self.name.text(), self.born, self.look.skin, self.look.accessory, self.look.collar, self.tastes.wants.map(|t| t.to_string()).join(" "), self.tastes.corners.map(|t| t.to_string()).join(" "))
    }

    /// De 0, recién llegado, a 1, adulto.
    pub fn grown(&self, grow: bool) -> f32 { if grow { (self.days() as f32 / GROWS_IN as f32).min(1.) } else { 1. } }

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
    pub fn grown(&self, i: usize) -> f32 { self.pets[i].grown(self.grow) }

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
        let things = format!("segundo={}\ncrecer={}\nbola={}\nplato={}\ncama={}\ncomida={}\n{}{}",
            self.friend as u8, self.grow as u8, self.ball as u8, self.bowl as u8, self.bed as u8, self.food, at("plato_en", self.bowl_at), at("cama_en", self.bed_at));
        let d = &self.design;
        let house = format!("casa={}\ncasa_pisos={}\ncasa_letrero={}\ncasa_colores={}\ncasa_piezas={}\n{}", self.house as u8, d.floors, d.sign as u8,
            d.paint.map(|p| p.to_string()).join(" "), d.cells.map(|c| c.map_or(0, |p| p as usize + 1).to_string()).join(" "), at("casa_en", self.house_at));
        let l = &self.lan;
        let known: String = l.known.iter().rev().filter(|k| k.0 != 0 && k.1 != 0).map(|(id, what)| format!("trato={id:x} {what}\n")).collect();
        let removed: String = l.removed.iter().rev().filter(|r| r.0 != 0 && l.known(r.0) == OUT).map(|(id, name)| format!("sacado={id:x} {}\n", name.text())).collect();
        let games: String = l.games.iter().rev().filter(|k| k.0 != 0).map(|(id, n)| format!("amigo={id:x} {n}\n")).collect();
        let mut gifts = if l.last_sent == 0 { String::new() } else { format!("regalos={}\n", l.last_sent) };
        for (id, n, g) in l.sent.iter().filter(|g| g.0 != 0) { gifts += &format!("regalo_para={id:x} {n} {g}\n") }
        for (id, n, note) in l.notes.iter().filter(|g| g.0 != 0) { gifts += &format!("nota_para={id:x} {n} {}\n", note.text()) }
        for (id, g) in l.inbox.iter().filter(|g| g.0 != 0) { gifts += &format!("regalo_de={id:x} {g}\n") }
        for (id, n) in l.got.iter().rev().filter(|g| g.0 != 0) { gifts += &format!("regalo_visto={id:x} {n}\n") }
        if l.mementos[0].is_some() { gifts += &format!("recuerdos={}\n", l.mementos.iter().flatten().map(|k| k.to_string()).collect::<Vec<_>>().join(" ")) }
        let lan = if l.name == Name::NONE { String::new() } else {
            format!("red={}\npersona={}\nmundo_codigo={}\npuerta={}\n{known}{removed}{games}{gifts}{}", l.on as u8, l.name.text(), l.code_text(), l.door, l.world.to_text())
        };
        self.pets[0].to_text("") + &self.pets[1].to_text("2") + &lan + &things + &house + &format!("tamano={}\nsonidos={}\nvolumen={}\npuntito={}\npuntito_tamano={}\nteclado={}\nmusica={}\ndescansos={}\nventanas={}\nnoche={}\nlibre={}\nversiones={}\n",
            self.size, self.sound as u8, self.volume, self.dot as u8, self.dot_size,
            self.keys as u8, self.music as u8, self.rest as u8, self.climb as u8, self.night as u8, self.free as u8, self.news as u8)
            + &self.panel.map_or(String::new(), |([x, y, w, h], max)| format!("ventana={x} {y} {w} {h} {}\n", max as u8))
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
                "persona" => { s.lan.name = Name::of(value); continue }
                "mundo_codigo" => { if let Some(c) = code_in(value.trim()) { s.lan.code = c } continue }
                "mundo" => {
                    let mut parts = value.trim().splitn(3, ' ');
                    if let (Some(Ok(v)), Some(Ok(home))) = (parts.next().map(str::parse), parts.next().map(|v| u64::from_str_radix(v, 16))) {
                        (s.lan.world.version, s.lan.world.home, s.lan.world.name) = (v, home, Name::of(parts.next().unwrap_or("")));
                    }
                    continue;
                }
                "trato" => {
                    if let Some((id, what)) = value.trim().split_once(' ') && let (Ok(id @ 1..), Ok(what @ IN..=OUT)) = (u64::from_str_radix(id, 16), what.parse()) { s.lan.judge(id, what) }
                    continue;
                }
                "sacado" => {
                    if let Some((id, name)) = value.trim().split_once(' ') && let Ok(id @ 1..) = u64::from_str_radix(id, 16) { note(&mut s.lan.removed, id, Name::of(name)) }
                    continue;
                }
                "amigo" => {
                    if let Some((id, n)) = value.trim().split_once(' ') && let (Ok(id @ 1..), Ok(n)) = (u64::from_str_radix(id, 16), n.parse()) { note(&mut s.lan.games, id, n) }
                    continue;
                }
                "regalos" => { s.lan.last_sent = value.trim().parse().unwrap_or(0); continue }
                "nota_para" => {
                    let mut parts = value.trim().splitn(3, ' ');
                    if let (Some(Ok(id @ 1..)), Some(Ok(n)), Some(text)) = (parts.next().map(|v| u64::from_str_radix(v, 16)), parts.next().map(str::parse), parts.next())
                        && let Some(g) = s.lan.notes.iter_mut().find(|g| g.0 == 0) { *g = (id, n, Note::of(text)) }
                    continue;
                }
                "regalo_para" | "regalo_de" | "regalo_visto" => {
                    let mut parts = value.trim().split(' ');
                    let Some(id) = parts.next().and_then(|v| u64::from_str_radix(v, 16).ok()).filter(|id| *id != 0) else { continue };
                    let mut number = || parts.next().and_then(|v| v.parse::<u64>().ok());
                    let n = if key == "regalo_de" { Some(0) } else { number() };
                    let Some(n) = n else { continue };
                    if key == "regalo_visto" { note(&mut s.lan.got, id, n); continue }
                    let Some(gift) = number().map(|k| k as usize).filter(|k| *k < PRESENTS) else { continue };
                    if key == "regalo_para" {
                        if let Some(g) = s.lan.sent.iter_mut().find(|g| g.0 == 0) { *g = (id, n, gift) }
                    } else if let Some(g) = s.lan.inbox.iter_mut().find(|g| g.0 == 0) { *g = (id, gift) }
                    continue;
                }
                "recuerdos" => { for (to, k) in s.lan.mementos.iter_mut().zip(value.split_whitespace().filter_map(|v| v.parse().ok()).filter(|k| *k < PRESENTS)) { *to = Some(k) } continue }
                "lugar" => {
                    let mut parts = value.trim().splitn(3, ' ');
                    let (cell, id) = (parts.next().and_then(|v| v.parse::<usize>().ok()), parts.next().and_then(|v| u64::from_str_radix(v, 16).ok()));
                    if let (Some(cell @ 0..CELLS), Some(id @ 1..)) = (cell, id) && s.lan.world.cell(id).is_none() { s.lan.world.grid[cell] = Some((id, Name::of(parts.next().unwrap_or("")))) }
                    continue;
                }
                "casa_colores" => { if let Ok(p) = numbers(PAINTS).try_into() { s.design.paint = p } continue }
                "casa_piezas" => {
                    // los pisos que no conocía una versión anterior quedan vacíos
                    let list = numbers(Piece::ALL.len() + 1);
                    if (1..=ROOMS).contains(&list.len()) {
                        s.design.cells = [None; ROOMS];
                        for (cell, c) in s.design.cells.iter_mut().zip(list) { *cell = c.checked_sub(1).map(|i| Piece::ALL[i]) }
                    }
                    continue;
                }
                "ventana" => {
                    let list: Vec<i32> = value.split_whitespace().filter_map(|v| v.parse().ok().filter(|v| (-100_000..100_000).contains(v))).collect();
                    if let [x, y, w, h, max] = list[..] && w > 0 && h > 0 { s.panel = Some(([x, y, w, h], max != 0)) }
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
                "versiones" => s.news = v != 0,
                "red" => s.lan.on = v != 0,
                "puerta" if v <= DOOR_NONE => s.lan.door = v,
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
        let mut lan = Lan { on: true, name: Name::of("Sala de estar"), code: *b"K7QF29MD", door: DOOR_NONE, known: [(0, 0); KNOWN], removed: [(0, Name::NONE); KNOWN], games: [(0, 0); KNOWN], sent: [(0, 0, 0); GIFTS], notes: [(0, 0, Note::NONE); GIFTS], last_sent: 0, inbox: [(0, 0); GIFTS], got: [(0, 0); KNOWN], mementos: [None; SHELVED], world: World::new(0xab, Name::of("Sala de estar")) };
        lan.world.seat(0xcd, Name::of("Otro = 2"));
        for (id, what) in [(0xcd, IN), (0xef, KEEP_OUT)] { lan.judge(id, what) }
        lan.world.seat(0x11, Name::of("La de al lado"));
        lan.expel(0x11);
        for (id, n) in [(0xcd, 4), (0xef, 20)] { lan.played(id, n) }
        for (i, gift) in [0, 1, 2, 3].into_iter().enumerate() { lan.give(0xcd, gift, 1000); lan.receive(0xcd, 5 + i as u64, gift); }
        lan.opened((0xcd, 1));
        lan.write(0xcd, Note::of("¿Vienes = 2 hoy?"), 1000);
        let s = Settings { pets: [
                Pet { look: Look { skin: 9, accessory: 3, collar: 0 }, name: Name::of("Ñoño = 1"), born: 20000, tastes: Tastes { wants: [150; _], corners: [70; _] } },
                Pet { look: Look { skin: 2, accessory: 1, collar: 4 }, name: Name::of("Dos"), born: 20001, tastes: Tastes { wants: [60; _], corners: [130; _] } },
            ], friend: true, size: 2, sound: false, volume: 35, dot: true, dot_size: 250, keys: false, music: false, rest: false, climb: false, night: false, free: true, news: true,
            grow: false, ball: true, bowl: true, bed: true, food: 1, bowl_at: Some((-300, 40)), bed_at: Some((5, 6)),
            house: true, house_at: Some((9, -8)), design: Design { floors: 1, paint: [4, 0, 2], sign: false,
                cells: [Some(Piece::Lamp), None, Some(Piece::Post), None, None, Some(Piece::Tower), None, None, Some(Piece::Frame), None, None, Some(Piece::Tank)] }, lan, panel: Some(([-900, 20, 844, 677], true)) };
        assert_eq!(Settings::parse(&s.to_text()), s);
        assert_eq!(Settings::parse("gato=99\ncollar=-1\ncasa_pisos=4\ncasa_colores=1 9 1\ncasa_piezas=1 99\ntamano=x\ngustos=1 2 900\nventana=1 2 0 4 1\nbasura\n=\n"), DEFAULT);
        let old = Settings::parse("gustos=120 80\ncasa_piezas=4 0 1 0 5 0 0 3\n");
        assert_eq!(old.pets[0].tastes.wants[..3], [120, 80, 100]);
        assert_eq!(old.design, DEFAULT.design);
        assert_eq!(Name::of("  Michi Pérez García el Grande").text(), "Michi Pérez Gar");
        assert_eq!(Name::of("aaaaaaaaaaaaaa\u{1F431}").text(), "aaaaaaaaaaaaaa");
    }

    #[test]
    fn worlds_are_made_and_joined() {
        let mut a = DEFAULT.lan;
        a.prepare(5);
        let made = a;
        a.prepare(5);
        assert!(a == made && a.world.home == 5 && a.world.cell(5).is_some() && a.code_text().len() == CODE + 1);
        for bad in ["", "K7QF-29M", "K7QF-29M0", "K7QF-29MDD", "ñññññ", &made.code_text()] { assert!(!a.join(bad), "{bad}") }
        assert!(a.join(" k7qf-29md ") && a.code_text() == "K7QF-29MD");
        a.prepare(5);
        assert_eq!(a.world, World::EMPTY, "espera a su padre");
        a.leave();
        a.prepare(5);
        assert!(a.world.home == 5 && a.code != made.code);
    }

    #[test]
    fn everyone_finds_a_seat() {
        let mut w = World::new(1, Name::NONE);
        for id in 2..=CELLS as u64 { assert!(w.seat(id, Name::NONE) && !w.seat(id, Name::NONE)) }
        assert!(!w.seat(99, Name::NONE) && (1..=CELLS as u64).all(|id| w.cell(id).is_some()));
        assert_eq!((w.cell(2), w.cell(3)), (w.cell(1).map(|c| c + 1), w.cell(1).map(|c| c + 2)));
        assert!(w.seat(2, Name::of("Nuevo")), "cambió de nombre");
    }

    #[test]
    fn remembers_what_was_decided() {
        let mut l = DEFAULT.lan;
        for id in 1..=KNOWN as u64 + 1 { l.judge(id, IN) }
        assert_eq!((l.known(1), l.known(2), l.known(0)), (0, IN, 0));
        l.judge(2, KEEP_OUT);
        l.judge(99, IN);
        assert_eq!((l.known(2), l.known(3), l.known(99)), (KEEP_OUT, 0, IN));
        let levels: Vec<usize> = (0..16).map(|_| { l.played(7, 1); l.friendship(7) }).collect();
        assert_eq!((levels[0], levels[3], levels[4], levels[14], l.friendship(8), l.games(7)), (1, 1, 2, 3, 0, 16));
    }

    #[test]
    fn expelled_people_can_come_back() {
        let mut l = DEFAULT.lan;
        l.world = World::new(1, Name::of("a"));
        for id in [2, 3] { l.world.seat(id, Name::of("Ana")); l.expel(id) }
        assert_eq!((l.world.cell(2), l.expelled().count(), l.expelled().find(|p| p.0 == 2)), (None, 2, Some((2, "Ana".into()))));
        l.readmit(2);
        assert_eq!((l.known(2), l.expelled().count()), (0, 1));
        l.leave();
        assert_eq!((l.known(3), l.expelled().count()), (0, 0), "en otro mundo empieza de cero");
    }

    #[test]
    fn gifts_wait_their_turn() {
        let mut l = DEFAULT.lan;
        l.world = World::new(1, Name::of("a"));
        for id in 2..6 { l.world.seat(id, Name::of("b")); }
        // aunque el reloj se atrase, el número sube
        for clock in [100, 50, 50, 200] { l.give(2, 1, clock) }
        assert_eq!((l.pending(2), l.can_give(2), l.next_gift(2)), (EACH, false, Some((100, 1))));
        assert_eq!((l.settled(2, 100), l.settled(2, 100), l.next_gift(2)), (Some(1), None, Some((101, 1))));
        for id in [3, 3, 3, 4, 4, 4] { l.give(id, 0, 0) }
        assert!(!l.can_give(5), "no caben más");
        l.world.remove(3);
        assert!(l.can_give(5));
        for n in 1..=GIFTS as u64 { assert_eq!(l.receive(2, n, n as usize % 4), Some(true)) }
        assert_eq!((l.receive(2, 3, 0), l.receive(2, 99, 0), l.unopened()), (Some(false), None, Some((2, 1))));
        l.opened((2, 1));
        assert_eq!((l.unopened(), l.receive(2, 99, 0), l.mementos), (Some((2, 2)), Some(true), [Some(1), None, None, None]));
        l.write(2, Note::of(" \n "), 0);
        assert!(l.can_write(2) && l.addressees().is_empty(), "vacía no es una nota");
        l.write(4, Note::of("a"), 0);
        l.write(2, Note::of("b"), 0);
        let (n, note) = l.note_for(2).unwrap();
        l.write(2, Note::of("c"), 0);
        assert_eq!((l.addressees(), l.note_for(2), l.can_write(2)), (vec![4, 2], Some((n, note)), false), "una por persona");
        assert_eq!((l.delivered(2, n + 1), l.delivered(2, n), l.delivered(2, n), l.addressees()), (false, true, false, vec![4]));
        l.judge(2, KEEP_OUT);
        assert_eq!(l.unopened(), None, "los de alguien bloqueado se tiran");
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
