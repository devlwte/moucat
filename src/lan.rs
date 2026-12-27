//! Mundo local: los equipos de la red que comparten un código. Cada uno tiene su gato, y los gatos se visitan.
use crate::{brain::Edge, settings::{self, Note, DOOR_ANY, DOOR_NONE, IN, KEEP_OUT, Name, OUT, Pet}};
use std::{ffi::c_void, mem::size_of, net::{Ipv4Addr, SocketAddr, UdpSocket}, path::Path, ptr::{null, null_mut}, slice, sync::{Arc, Mutex, MutexGuard, atomic::{AtomicBool, Ordering::Relaxed}}, thread::JoinHandle, time::{Duration, Instant, SystemTime, UNIX_EPOCH}};
use windows_sys::Win32::{Foundation::{HWND, LocalFree}, NetworkManagement::IpHelper::*, Security::Cryptography::*, UI::WindowsAndMessaging::PostMessageW};

const PORT: u16 = 47632;
/// Segundos entre saludos, y sin saludar para dar a un equipo por apagado.
const HELLO: f64 = 2.;
const LOST: f64 = 7.;
/// Cada cuánto se repite el aviso de un cruce y cuándo se da por fallido.
const RETRY: f64 = 0.15;
const GIVE_UP: f64 = 2.;
/// Visitas a la vez en una pantalla.
pub const GUESTS: usize = 3;
/// Equipos que se recuerdan, contando los que no caben en el mundo.
const PEERS: usize = 32;

/// Lo más que se le cree a otro equipo sobre lo que jugó el gato en una visita.
const PLAYS: usize = 12;

/// Cambia si los mensajes dejan de entenderse con versiones anteriores.
const PROTOCOL: &str = "4";

/// Un gato: su dueño y cuál de los dos es.
pub type Who = (u64, usize);

#[derive(Debug, PartialEq)]
pub enum Event {
    /// Ese gato propio entra por ese lado: volvió, no lo recibieron o se perdió de visita.
    Enter(usize, Edge, f32),
    /// Viene de visita ese gato; `bool`: es de los que crecen.
    Arrive(Who, Edge, f32, Pet, bool),
    /// Esa visita ya no está aquí.
    Gone(Who),
    /// Su dueño le cambió el aspecto, el nombre o la edad a esa visita.
    Dress(Who, Pet, bool),
    /// Su dueño llama a esa visita.
    Call(Who),
    /// Uno de los gatos propios jugó tantas veces más con el de quien lo recibe.
    Played(u64, usize),
    /// Llegó el regalo `n` de esa persona. Se repite hasta contestar con `Lan::got`.
    Gift(u64, u64, usize),
    /// Esa visita trae la nota `n`. Se repite hasta contestar con `Lan::read`.
    Note(Who, u64, Note),
    /// La nota `n` ya se lee en la pantalla de esa persona.
    Read(u64, u64),
    /// Contestó por el regalo `n`; `false`: no los quiere.
    Settled(u64, u64, bool),
    /// Alguien nuevo quiere poder entrar.
    Ask(u64),
}

#[derive(Clone, Copy, PartialEq)]
pub struct Seen {
    pub id: u64,
    /// Nombre de su gato.
    pub pet: Name,
    /// Deja entrar al gato de aquí.
    pub open: bool,
}

/// Lo que muestran la ventana y la bandeja.
#[derive(Clone, PartialEq, Default)]
pub struct Status {
    pub me: u64,
    pub online: Vec<Seen>,
    /// Equipo que está visitando cada gato propio.
    pub cats: [Option<u64>; 2],
    /// Dueños de los gatos que están aquí de visita.
    pub guests: Vec<u64>,
    /// Windows no deja usar la red.
    pub blocked: bool,
}

static STATUS: Mutex<Status> = Mutex::new(Status { me: 0, online: vec![], cats: [None; 2], guests: vec![], blocked: false });

pub fn status() -> Status { STATUS.lock().unwrap().clone() }

struct Peer {
    id: u64,
    addr: SocketAddr,
    seen: f64,
    /// Número de su último mensaje: uno repetido por otro no vale.
    count: u64,
    pet: Name,
    open: bool,
}

/// Dónde está un gato propio. Cada viaje lleva un número que siempre sube.
#[derive(Clone, PartialEq, Debug)]
enum Place { Home, Going { host: u64, trip: u64, edge: Edge, at: f32, text: String, since: f64, sent: f64 }, Away { host: u64, trip: u64, games: usize } }

struct Guest {
    who: Who,
    trip: u64,
    /// Veces que ha jugado aquí con el gato de la casa.
    games: usize,
    /// Cómo es, tal como lo envía su dueño.
    dress: String,
    /// Ya salió de la pantalla y se le devuelve a su dueño: por qué lado, a qué altura, desde cuándo y último aviso.
    leaving: Option<(Edge, f32, f64, f64)>,
}

/// Cómo viaja un gato.
fn describe(pet: &Pet, grow: bool) -> String { format!("crecer={}\n{}", grow as u8, pet.to_text("")) }

/// Las reglas, sin red ni reloj propios para poder probarlas.
struct Club {
    me: u64,
    set: settings::Lan,
    /// Los gatos propios, y si son de los que crecen.
    pet: ([Pet; 2], bool),
    peers: Vec<Peer>,
    /// Se puede recibir visitas: ni en pausa ni a pantalla completa.
    open: bool,
    places: [Place; 2],
    trip: u64,
    /// A quién le pidieron visitar, y a qué gato.
    goal: Option<Who>,
    guests: Vec<Guest>,
    /// Por quiénes ya se preguntó.
    asked: Vec<u64>,
    hello_at: f64,
    events: Vec<Event>,
    /// Mensajes por enviar; sin destino, a toda la red.
    out: Vec<(Option<(SocketAddr, u64)>, String)>,
}

impl Club {
    /// `clock`: milisegundos desde 1970, para que tras reiniciarse los números de viaje superen a los anteriores.
    fn new(me: u64, set: settings::Lan, pet: ([Pet; 2], bool), clock: u64) -> Self {
        Club { me, set, pet, peers: vec![], open: true, places: [const { Place::Home }; 2], trip: clock, goal: None, guests: vec![], asked: vec![], hello_at: 0., events: vec![], out: vec![] }
    }

    fn rules(&self) -> bool { self.set.world.home == self.me }

    fn awake(&self, id: u64, now: f64) -> Option<&Peer> { self.peers.iter().find(|p| p.id == id && now - p.seen < LOST) }

    /// Su gato puede entrar en esta pantalla.
    fn welcome(&self, id: u64) -> bool {
        self.set.world.cell(id).is_some() && match self.set.known(id) { IN => self.set.door != DOOR_NONE, 0 => self.set.door == DOOR_ANY, _ => false }
    }

    fn room_for(&self, id: u64) -> bool { self.open && self.welcome(id) && self.guests.len() < GUESTS }

    /// Equipos adonde puede ir ahora ese gato y por qué lado quedan.
    fn hosts(&self, cat: usize, now: f64) -> Vec<(u64, Edge)> {
        if self.places[cat] != Place::Home { return vec![] }
        let all = self.peers.iter().filter(|p| p.open && now - p.seen < LOST).filter_map(|p| Some((p.id, self.set.world.toward(self.me, p.id)?)));
        all.filter(|h| self.goal.is_none_or(|g| g.1 != cat || g.0 == h.0)).collect()
    }

    /// A quién le apetece visitar entre `hosts`: más a menudo a los amigos. Cambia cada minuto, por si un sitio no se puede alcanzar.
    fn fancy(&self, hosts: &[(u64, Edge)], now: f64) -> Option<(u64, Edge)> {
        let weight = |h: &(u64, Edge)| 1 + 2 * self.set.friendship(h.0);
        let seed = self.trip.wrapping_add((now / 60.) as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 33;
        let mut left = seed as usize % hosts.iter().map(weight).sum::<usize>().max(1);
        hosts.iter().find(|h| { let w = weight(h); let here = left < w; left = left.saturating_sub(w); here }).copied()
    }

    /// La visita jugó con un gato de aquí.
    fn played(&mut self, who: Who) {
        let Some(g) = self.guests.iter_mut().find(|g| g.who == who) else { return };
        g.games += 1;
        self.set.played(who.0, 1);
        self.hello_at = 0.;
    }

    fn status(&self, now: f64) -> Status {
        let online = self.peers.iter().filter(|p| now - p.seen < LOST).map(|p| Seen { id: p.id, pet: p.pet, open: p.open }).collect();
        let cats = [0, 1].map(|i| if let Place::Away { host, .. } = self.places[i] { Some(host) } else { None });
        Status { me: self.me, online, cats, guests: self.guests.iter().filter(|g| g.leaving.is_none()).map(|g| g.who.0).collect(), blocked: false }
    }

    fn hello(&self, to: Option<u64>) -> String {
        let private = to.map_or("- - - - -".into(), |id| {
            let [a, b] = [0, 1].map(|i| self.guests.iter().find(|g| g.who == (id, i)).map_or((0, 0), |g| (g.trip, g.games)));
            format!("{} {} {} {} {}", self.room_for(id) as u8, a.0, a.1, b.0, b.1)
        });
        format!("hola {private}\n{}\n{}\n{}", self.set.name.text(), self.pet.0[0].name.text(), if self.rules() { self.set.world.to_text() } else { String::new() })
    }

    fn tell(&mut self, id: u64, text: String) {
        if let Some(p) = self.peers.iter().find(|p| p.id == id) { self.out.push((Some((p.addr, id)), text)) }
    }

    /// Cambiaron los ajustes.
    fn update(&mut self, mut set: settings::Lan, pet: ([Pet; 2], bool), open: bool) {
        if self.set.world.version > set.world.version { set.world = self.set.world }
        let old = (self.set, self.pet, self.open);
        (self.set, self.pet, self.open) = (set, pet, open);
        if self.rules() { self.seat(self.me, self.set.name) }
        if old != (self.set, self.pet, self.open) { self.hello_at = 0. }
    }

    /// Solo el padre coloca a la gente.
    fn seat(&mut self, id: u64, name: Name) {
        if self.set.known(id) != OUT && self.set.world.seat(id, name) {
            self.set.world.version += 1;
            self.hello_at = 0.;
        }
    }

    /// El gato `cat` salió de la pantalla por `edge`.
    fn cross(&mut self, cat: usize, edge: Edge, at: f32, pet: &Pet, grow: bool, now: f64) {
        let hosts = self.hosts(cat, now);
        let side: Vec<_> = hosts.iter().filter(|h| h.1 == edge).copied().collect();
        // si otro monitor tapa el lado que toca, a quien le pidieron visitar se llega por cualquiera
        let host = if hosts.len() == 1 { hosts.first().copied() } else { self.fancy(&side, now) };
        let Some((host, _)) = host else { return self.events.push(Event::Enter(cat, edge, at)) };
        self.trip += 1;
        if self.goal.is_some_and(|g| g.1 == cat) { self.goal = None }
        let text = format!("cruza {} {} {at} {cat}\n{}", self.trip, edge as usize, describe(pet, grow));
        self.places[cat] = Place::Going { host, trip: self.trip, edge, at, text, since: now, sent: f64::MIN };
    }

    /// La visita salió de la pantalla por `edge`.
    fn dismiss(&mut self, who: Who, edge: Edge, at: f32, now: f64) {
        if let Some(g) = self.guests.iter_mut().find(|g| g.who == who) { g.leaving = Some((edge, at, now, f64::MIN)) }
    }

    /// Hay un gato propio con `id` o, con `going`, de camino.
    fn bound(&self, id: u64, going: bool) -> bool {
        self.places.iter().any(|p| match p { Place::Away { host, .. } => *host == id, Place::Going { host, .. } => going && *host == id, Place::Home => false })
    }

    /// Llama a un gato para que vuelva.
    fn call(&mut self, cat: usize) { if let Place::Away { host, trip, .. } = self.places[cat] { self.tell(host, format!("ven {trip}")) } }

    fn lose(&mut self, cat: usize) {
        self.places[cat] = Place::Home;
        self.events.push(Event::Enter(cat, Edge::Bottom, 0.5));
    }

    fn drop_guest(&mut self, i: usize) {
        let g = self.guests.remove(i);
        if g.leaving.is_none() { self.events.push(Event::Gone(g.who)) }
        self.hello_at = 0.;
    }

    /// `id`: quien firma el mensaje. `count`: su número de mensaje.
    fn hear(&mut self, from: SocketAddr, id: u64, count: u64, text: &str, now: f64) -> Option<()> {
        // la difusión también le llega a quien la envía
        if id == self.me { return None }
        let known = self.peers.iter().position(|p| p.id == id);
        // de uno que lleva rato callado se acepta cualquier número: pudo atrasarse su reloj
        if known.is_some_and(|i| now - self.peers[i].seen < LOST && count <= self.peers[i].count) { return None }
        let (head, body) = text.split_once('\n').unwrap_or((text, ""));
        let mut words = head.split(' ');
        let kind = words.next()?;
        if kind == "hola" { return self.greeted(from, id, count, [words.next()?, words.next()?, words.next()?, words.next()?, words.next()?], body, now) }
        let p = &mut self.peers[known?];
        p.count = count;
        // cualquier mensaje prueba que sigue ahí; si ya se le dio por apagado, primero tiene que saludar
        if now - p.seen < LOST { p.seen = now }
        if kind == "adios" {
            self.peers[known?].seen = f64::MIN;
            return Some(());
        }
        let trip: u64 = words.next()?.parse().ok()?;
        let mut side = || Some((*Edge::ALL.get(words.next()?.parse::<usize>().ok()?)?, words.next()?.parse::<f32>().ok().filter(|v| (0.0..=1.).contains(v))?));
        // de un regalo o una nota, ese número es el suyo
        match kind {
            "regalo" => {
                let gift = words.next()?.parse().ok().filter(|k| *k < crate::brain::PRESENTS)?;
                self.set.world.cell(id)?;
                if matches!(self.set.known(id), KEEP_OUT | OUT) { self.tell(id, format!("devuelto {trip}")) }
                else if !self.events.contains(&Event::Gift(id, trip, gift)) { self.events.push(Event::Gift(id, trip, gift)) }
                return Some(());
            }
            "nota" => {
                let who = self.guests.iter().find(|g| g.who.0 == id && g.leaving.is_none())?.who;
                let e = Event::Note(who, trip, Note::of(body));
                if !self.events.contains(&e) { self.events.push(e) }
                return Some(());
            }
            "leida" => {
                if self.set.delivered(id, trip) { self.events.push(Event::Read(id, trip)) }
                return Some(());
            }
            "guardado" | "devuelto" => {
                if self.set.settled(id, trip).is_some() { self.events.push(Event::Settled(id, trip, kind == "guardado")) }
                return Some(());
            }
            _ => {}
        }
        // qué gato propio hizo ese viaje
        let mine = self.places.iter().position(|p| matches!(p, Place::Away { host, trip: t, .. } | Place::Going { host, trip: t, .. } if (*host, *t) == (id, trip)));
        let away = mine.filter(|i| matches!(self.places[*i], Place::Away { .. }));
        let visit = self.guests.iter().position(|g| (g.who.0, g.trip) == (id, trip));
        match kind {
            "cruza" => {
                let (edge, at) = side()?;
                let who = (id, words.next()?.parse().ok().filter(|c| *c < 2)?);
                if visit.is_none() {
                    // puede quedar uno de un viaje anterior: no ocupa sitio
                    if let Some(i) = self.guests.iter().position(|g| g.who == who) { self.drop_guest(i) }
                    if !self.room_for(id) {
                        self.tell(id, format!("no {trip}"));
                        return Some(());
                    }
                    let (pet, grow) = settings::pet_in(body);
                    self.guests.push(Guest { who, trip, games: 0, dress: body.into(), leaving: None });
                    self.hello_at = 0.;
                    self.events.push(Event::Arrive(who, edge.opposite(), at, pet, grow));
                }
                self.tell(id, format!("llego {trip}"));
            }
            "aspecto" => if let Some(g) = visit.map(|i| &mut self.guests[i]) && g.dress != body {
                g.dress = body.into();
                let (pet, grow) = settings::pet_in(body);
                self.events.push(Event::Dress(g.who, pet, grow));
            },
            "llego" => self.landed(id, trip),
            "no" => if let Some(cat) = mine && let Place::Going { edge, at, .. } = self.places[cat] {
                self.places[cat] = Place::Home;
                self.events.push(Event::Enter(cat, edge, at));
            },
            "vuelve" => {
                let (edge, at) = side()?;
                if let Some(cat) = away {
                    self.places[cat] = Place::Home;
                    self.events.push(Event::Enter(cat, edge.opposite(), at));
                }
                self.tell(id, format!("recibido {trip}"));
            }
            "recibido" | "fuera" => if let Some(i) = visit { self.drop_guest(i) },
            "ven" => if let Some(i) = visit { self.events.push(Event::Call(self.guests[i].who)) },
            _ => {}
        }
        Some(())
    }

    fn landed(&mut self, id: u64, trip: u64) {
        for p in &mut self.places {
            if matches!(*p, Place::Going { host, trip: t, .. } if (host, t) == (id, trip)) {
                *p = Place::Away { host: id, trip, games: 0 };
                // si lleva una nota, que no espere al siguiente saludo
                self.hello_at = 0.;
            }
        }
    }

    /// `private`: si deja entrar a los gatos de aquí y, de cada uno, qué viaje suyo tiene y cuánto ha jugado en él. Guiones si el saludo es para todos.
    fn greeted(&mut self, addr: SocketAddr, id: u64, count: u64, private: [&str; 5], body: &str, now: f64) -> Option<()> {
        let mut lines = body.splitn(3, '\n');
        let (name, pet, world) = (Name::of(lines.next()?), Name::of(lines.next()?), settings::world_in(lines.next()?));
        let i = match self.peers.iter().position(|p| p.id == id) {
            Some(i) => i,
            None => {
                if self.peers.len() >= PEERS { self.peers.retain(|p| now - p.seen < LOST) }
                if self.peers.len() >= PEERS { return None }
                self.peers.push(Peer { id, addr, seen: f64::MIN, count, pet, open: false });
                self.peers.len() - 1
            }
        };
        let p = &mut self.peers[i];
        if now - p.seen >= LOST { (p.open, self.hello_at) = (false, 0.) }
        (p.addr, p.seen, p.count, p.pet) = (addr, now, count, pet);
        // del mundo solo se cree al padre; el primero es quien ya estaba en él cuando se escribió el código
        if world.home == id && (self.set.world.home == 0 || self.set.world.home == id && world.version > self.set.world.version) { self.set.world = world }
        if self.rules() { self.seat(id, name) }
        if self.set.door != DOOR_ANY && self.set.door != DOOR_NONE && self.set.known(id) == 0 && self.set.world.cell(id).is_some() && !self.asked.contains(&id) {
            self.asked.push(id);
            self.events.push(Event::Ask(id));
        }
        let Ok(open) = private[0].parse::<u8>() else { return Some(()) };
        self.peers[i].open = open == 1;
        for cat in 0..2 {
            let (Ok(hosted), Ok(played)) = (private[1 + 2 * cat].parse::<u64>(), private[2 + 2 * cat].parse::<usize>()) else { return Some(()) };
            if hosted != 0 { self.landed(id, hosted) }
            match self.places[cat] {
                Place::Away { host, trip, .. } if host == id && hosted != trip => self.lose(cat),
                Place::Away { host, ref mut games, .. } if host == id => {
                    let more = played.min(PLAYS).saturating_sub(*games);
                    *games += more;
                    if more > 0 {
                        self.set.played(id, more);
                        self.events.push(Event::Played(id, more));
                    }
                }
                // un viaje viejo: aquí manda el dueño, y su gato no está allí
                _ if hosted != 0 => self.tell(id, format!("fuera {hosted}")),
                _ => {}
            }
        }
        Some(())
    }

    /// Hace lo que toque ya y devuelve los segundos hasta lo siguiente.
    fn step(&mut self, now: f64) -> f64 {
        let mut busy = false;
        // le cerraron la puerta antes de salir
        if let Some((_, cat)) = self.goal && self.places[cat] == Place::Home && self.hosts(cat, now).is_empty() { self.goal = None }
        for cat in 0..2 {
            match &mut self.places[cat] {
                Place::Going { edge, at, since, .. } if now - *since > GIVE_UP => {
                    self.events.push(Event::Enter(cat, *edge, *at));
                    self.places[cat] = Place::Home;
                }
                Place::Going { host, sent, text, .. } => {
                    busy = true;
                    if now - *sent >= RETRY {
                        *sent = now;
                        let (host, text) = (*host, text.clone());
                        self.tell(host, text);
                    }
                }
                Place::Away { host, .. } => {
                    let host = *host;
                    if self.awake(host, now).is_none() { self.lose(cat) }
                }
                Place::Home => {}
            }
        }
        for i in (0..self.guests.len()).rev() {
            let (who @ (owner, _), trip) = (self.guests[i].who, self.guests[i].trip);
            if self.awake(owner, now).is_none() { self.drop_guest(i); continue }
            if self.guests[i].leaving.is_none() && !(self.open && self.welcome(owner)) {
                let edge = self.set.world.toward(self.me, owner).unwrap_or(Edge::Bottom);
                self.events.push(Event::Gone(who));
                self.guests[i].leaving = Some((edge, 0.5, now, f64::MIN));
            }
            let Some((edge, at, since, sent)) = &mut self.guests[i].leaving else { continue };
            // si no contesta, al dejar de tenerlo aquí su dueño lo recupera
            if now - *since > GIVE_UP { self.drop_guest(i); continue }
            busy = true;
            if now - *sent >= RETRY {
                *sent = now;
                let text = format!("vuelve {trip} {} {at}", *edge as usize);
                self.tell(owner, text);
            }
        }
        if now >= self.hello_at {
            self.hello_at = now + HELLO;
            let near: Vec<u64> = self.peers.iter().filter(|p| now - p.seen < LOST).map(|p| p.id).collect();
            for id in near {
                self.tell(id, self.hello(Some(id)));
                if let Some((n, gift)) = self.set.next_gift(id) { self.tell(id, format!("regalo {n} {gift}")) }
                // la lleva un gato: no sale de aquí hasta que hay uno allí
                if self.bound(id, false) && let Some((n, note)) = self.set.note_for(id) { self.tell(id, format!("nota {n}\n{}", note.text())) }
            }
            self.out.push((None, self.hello(None)));
            // se repite con cada saludo, por si se pierde alguno
            for cat in 0..2 {
                if let Place::Away { host, trip, .. } = self.places[cat] { self.tell(host, format!("aspecto {trip}\n{}", describe(&self.pet.0[cat], self.pet.1))) }
            }
        }
        let next = (self.hello_at - now).max(0.01);
        if busy { next.min(RETRY) } else { next }
    }
}

/// Clave propia de este equipo. Firma lo que envía, y su identificador sale de ella: nadie puede hacerse pasar por otro.
struct Identity { key: BCRYPT_KEY_HANDLE, public: [u8; PUBLIC], id: u64 }

unsafe impl Send for Identity {}

const PUBLIC: usize = 64;
const SIGNATURE: usize = 64;
/// Lo que Windows pone delante de los números de una clave.
const HEAD: usize = 8;

fn hash(data: &[u8]) -> [u8; 32] {
    let mut out = [0; 32];
    unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, null(), 0, data.as_ptr(), data.len() as u32, out.as_mut_ptr(), 32) };
    out
}

fn id_of(public: &[u8]) -> u64 { u64::from_be_bytes(hash(public)[..8].try_into().unwrap()).max(1) }

impl Identity {
    /// La guardada en `path` o, si no hay o es de otro usuario de Windows, una nueva.
    fn load(path: &Path) -> Option<Self> {
        if let Some(blob) = std::fs::read(path).ok().and_then(|b| protect(&b, false)) && let Some(i) = Self::from_blob(&blob) { return Some(i) }
        let blob = Self::create()?;
        // sin poder guardarla, vale hasta cerrar
        if let Some(b) = protect(&blob, true) { let _ = std::fs::write(path, b); }
        Self::from_blob(&blob)
    }

    fn create() -> Option<Vec<u8>> {
        let (mut key, mut blob, mut size) = (null_mut(), vec![0; HEAD + PUBLIC + 32], 0);
        unsafe {
            if BCryptGenerateKeyPair(BCRYPT_ECDSA_P256_ALG_HANDLE, &mut key, 256, 0) != 0 { return None }
            let ok = BCryptFinalizeKeyPair(key, 0) == 0 && BCryptExportKey(key, null_mut(), BCRYPT_ECCPRIVATE_BLOB, blob.as_mut_ptr(), blob.len() as u32, &mut size, 0) == 0;
            BCryptDestroyKey(key);
            (ok && size as usize == blob.len()).then_some(blob)
        }
    }

    fn from_blob(blob: &[u8]) -> Option<Self> {
        let public: [u8; PUBLIC] = blob.get(HEAD..HEAD + PUBLIC)?.try_into().ok()?;
        let mut key = null_mut();
        let ok = unsafe { BCryptImportKeyPair(BCRYPT_ECDSA_P256_ALG_HANDLE, null_mut(), BCRYPT_ECCPRIVATE_BLOB, &mut key, blob.as_ptr(), blob.len() as u32, 0) } == 0;
        ok.then(|| Identity { key, id: id_of(&public), public })
    }

    fn sign(&self, text: &[u8]) -> Option<[u8; SIGNATURE]> {
        let (hash, mut out, mut size) = (hash(text), [0; SIGNATURE], 0);
        let ok = unsafe { BCryptSignHash(self.key, null(), hash.as_ptr(), 32, out.as_mut_ptr(), SIGNATURE as u32, &mut size, 0) } == 0;
        ok.then_some(out)
    }
}

impl Drop for Identity {
    fn drop(&mut self) { unsafe { BCryptDestroyKey(self.key) }; }
}

/// Quién firmó `text`, si la firma es buena.
fn signer(public: &[u8], signature: &[u8], text: &[u8]) -> Option<u64> {
    let mut blob = BCRYPT_ECDSA_PUBLIC_P256_MAGIC.to_le_bytes().to_vec();
    blob.extend(32u32.to_le_bytes());
    blob.extend(public);
    let (mut key, hash) = (null_mut(), hash(text));
    unsafe {
        if BCryptImportKeyPair(BCRYPT_ECDSA_P256_ALG_HANDLE, null_mut(), BCRYPT_ECCPUBLIC_BLOB, &mut key, blob.as_ptr(), blob.len() as u32, 0) != 0 { return None }
        let ok = BCryptVerifySignature(key, null(), hash.as_ptr(), 32, signature.as_ptr(), signature.len() as u32, 0) == 0;
        BCryptDestroyKey(key);
        ok.then(|| id_of(public))
    }
}

/// Cifra o descifra para que solo lo lea este usuario de Windows.
fn protect(data: &[u8], lock: bool) -> Option<Vec<u8>> {
    let from = CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr().cast_mut() };
    let mut to = CRYPT_INTEGER_BLOB { cbData: 0, pbData: null_mut() };
    unsafe {
        let ok = if lock { CryptProtectData(&from, null(), null(), null(), null(), CRYPTPROTECT_UI_FORBIDDEN, &mut to) }
            else { CryptUnprotectData(&from, null_mut(), null(), null(), null(), CRYPTPROTECT_UI_FORBIDDEN, &mut to) };
        if ok == 0 { return None }
        let out = slice::from_raw_parts(to.pbData, to.cbData as usize).to_vec();
        LocalFree(to.pbData.cast::<c_void>());
        Some(out)
    }
}

/// Cifra los mensajes con una clave que sale del código: quien no lo tiene no puede leerlos ni entrar en el mundo.
struct Seal(BCRYPT_KEY_HANDLE);

unsafe impl Send for Seal {}

const NONCE: usize = 12;
const TAG: usize = 16;

impl Seal {
    fn new(code: &[u8]) -> Option<Self> {
        let (mut key, mut handle) = ([0u8; 32], null_mut());
        let salt = b"moucat";
        unsafe {
            // lento a propósito: el código es corto y así no se puede adivinar probando
            if BCryptDeriveKeyPBKDF2(BCRYPT_HMAC_SHA256_ALG_HANDLE, code.as_ptr(), code.len() as u32, salt.as_ptr(), salt.len() as u32, 600_000, key.as_mut_ptr(), 32, 0) != 0 { return None }
            (BCryptGenerateSymmetricKey(BCRYPT_AES_GCM_ALG_HANDLE, &mut handle, null_mut(), 0, key.as_ptr(), 32, 0) == 0).then_some(Seal(handle))
        }
    }

    fn info(nonce: &mut [u8], tag: &mut [u8]) -> BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO {
        BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO {
            cbSize: size_of::<BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO>() as u32, dwInfoVersion: BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO_VERSION,
            pbNonce: nonce.as_mut_ptr(), cbNonce: nonce.len() as u32, pbTag: tag.as_mut_ptr(), cbTag: tag.len() as u32, ..Default::default()
        }
    }

    fn close(&self, text: &[u8]) -> Option<Vec<u8>> {
        let mut packet = vec![0; NONCE + TAG + text.len()];
        let (nonce, rest) = packet.split_at_mut(NONCE);
        let (tag, body) = rest.split_at_mut(TAG);
        random(nonce)?;
        let (info, mut done) = (Self::info(nonce, tag), 0);
        let ok = unsafe { BCryptEncrypt(self.0, text.as_ptr(), text.len() as u32, (&raw const info).cast(), null_mut(), 0, body.as_mut_ptr(), body.len() as u32, &mut done, 0) } == 0;
        ok.then_some(packet)
    }

    fn open(&self, packet: &mut [u8]) -> Option<Vec<u8>> {
        let (nonce, rest) = packet.split_at_mut_checked(NONCE)?;
        let (tag, body) = rest.split_at_mut_checked(TAG)?;
        let (info, mut done, mut text) = (Self::info(nonce, tag), 0, vec![0; body.len()]);
        let ok = unsafe { BCryptDecrypt(self.0, body.as_ptr(), body.len() as u32, (&raw const info).cast(), null_mut(), 0, text.as_mut_ptr(), text.len() as u32, &mut done, 0) } == 0;
        ok.then_some(text)
    }
}

impl Drop for Seal {
    fn drop(&mut self) { unsafe { BCryptDestroyKey(self.0) }; }
}

/// Prepara un mensaje de `who` para el equipo `to`, o para todos si es 0.
fn pack(seal: &Seal, who: &Identity, to: u64, count: u64, text: &str) -> Option<Vec<u8>> {
    let text = format!("{PROTOCOL} {to:x} {count} {text}");
    let mut plain = who.public.to_vec();
    plain.extend(who.sign(text.as_bytes())?);
    plain.extend(text.as_bytes());
    seal.close(&plain)
}

/// Quién lo envía, su número y el texto. Solo si es para `me` o para todos.
fn unpack(seal: &Seal, me: u64, packet: &mut [u8]) -> Option<(u64, u64, String)> {
    let plain = seal.open(packet)?;
    let (public, rest) = plain.split_at_checked(PUBLIC)?;
    let (signature, text) = rest.split_at_checked(SIGNATURE)?;
    let id = signer(public, signature, text)?;
    let mut parts = std::str::from_utf8(text).ok()?.splitn(4, ' ');
    if parts.next()? != PROTOCOL { return None }
    let to = u64::from_str_radix(parts.next()?, 16).ok()?;
    let count = parts.next()?.parse().ok()?;
    (to == 0 || to == me).then_some((id, count, parts.next()?.into()))
}

pub fn clock() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64) }

pub fn random(to: &mut [u8]) -> Option<()> {
    (unsafe { BCryptGenRandom(null_mut(), to.as_mut_ptr(), to.len() as u32, BCRYPT_USE_SYSTEM_PREFERRED_RNG) } == 0).then_some(())
}

/// Dirección de difusión de cada red a la que está conectado el equipo: la general solo sale por una.
fn everyone() -> Vec<Ipv4Addr> {
    let mut size = 0;
    unsafe {
        GetIpAddrTable(null_mut(), &mut size, 0);
        let mut table = vec![0u32; (size as usize).div_ceil(4) + 1];
        if GetIpAddrTable(table.as_mut_ptr().cast(), &mut size, 0) != 0 { return vec![] }
        let rows = (&raw const (*table.as_ptr().cast::<MIB_IPADDRTABLE>()).table).cast::<MIB_IPADDRROW_XP>();
        (0..table[0] as usize).map(|i| rows.add(i).read_unaligned())
            .filter(|r| r.dwMask != 0 && r.dwMask != !0 && !Ipv4Addr::from(r.dwAddr.to_ne_bytes()).is_loopback())
            .map(|r| Ipv4Addr::from((r.dwAddr | !r.dwMask).to_ne_bytes())).collect()
    }
}

/// Puerto propio y adónde se envía la difusión.
fn route() -> (u16, Vec<SocketAddr>) {
    #[cfg(debug_assertions)]
    if let Some(ports) = simulated() { return (ports[0], ports[1..].iter().map(|p| (Ipv4Addr::LOCALHOST, *p).into()).collect()) }
    (PORT, vec![])
}

/// Para probar varios equipos en uno: MOUCAT_PUERTOS="el propio,los de los demás".
#[cfg(debug_assertions)]
pub fn simulated() -> Option<Vec<u16>> {
    let ports: Vec<u16> = std::env::var("MOUCAT_PUERTOS").ok()?.split(',').map(|p| p.trim().parse().ok()).collect::<Option<_>>()?;
    (ports.len() > 1).then_some(ports)
}

struct Shared { club: Mutex<Club>, stop: AtomicBool, start: Instant }

impl Shared {
    fn now(&self) -> f64 { self.start.elapsed().as_secs_f64() }
}

pub struct Lan { shared: Arc<Shared>, thread: Option<JoinHandle<()>>, code: [u8; settings::CODE] }

impl Lan {
    /// Avisa con `msg` a `cat` de cada cambio. `None` si Windows no puede crear la clave.
    pub fn start(cat: HWND, msg: u32) -> Option<Self> {
        let who = Identity::load(&std::env::current_exe().ok()?.with_extension("key"))?;
        // sin poder guardarlos, valen hasta cerrar
        let _ = settings::change(|s| s.lan.prepare(who.id));
        let set = settings::get();
        let shared = Arc::new(Shared { club: Mutex::new(Club::new(who.id, set.lan, (set.pets, set.grow), clock())), stop: AtomicBool::new(false), start: Instant::now() });
        let (theirs, cat) = (shared.clone(), cat as isize);
        let thread = Some(std::thread::spawn(move || serve(&theirs, &who, &set.lan.code, cat, msg)));
        Some(Lan { shared, thread, code: set.lan.code })
    }

    /// Cambió el código: hay que empezar de nuevo.
    pub fn stale(&self) -> bool { self.code != settings::get().lan.code }

    fn club(&self) -> MutexGuard<'_, Club> { self.shared.club.lock().unwrap() }

    /// Despierta al hilo de red, que duerme hasta que llega algo.
    fn wake(&self) {
        if let Ok(s) = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)) { let _ = s.send_to(&[0], (Ipv4Addr::LOCALHOST, route().0)); }
    }

    pub fn update(&self, open: bool) {
        let set = settings::get();
        self.club().update(set.lan, (set.pets, set.grow), open);
        self.wake();
    }

    pub fn cross(&self, cat: usize, edge: Edge, at: f32, pet: &Pet, grow: bool) {
        self.club().cross(cat, edge, at, pet, grow, self.shared.now());
        self.wake();
    }

    pub fn dismiss(&self, who: Who, edge: Edge, at: f32) {
        self.club().dismiss(who, edge, at, self.shared.now());
        self.wake();
    }

    pub fn played(&self, who: Who) {
        self.club().played(who);
        self.wake();
    }

    /// El regalo `n` de `id` ya está guardado.
    pub fn got(&self, id: u64, n: u64) {
        self.club().tell(id, format!("guardado {n}"));
        self.wake();
    }

    /// La nota `n` de `id` ya se ve aquí.
    pub fn read(&self, id: u64, n: u64) {
        self.club().tell(id, format!("leida {n}"));
        self.wake();
    }

    /// Puede ir un gato a esa pantalla, y no hay ninguno allí ni de camino.
    pub fn awaits(&self, id: u64) -> bool {
        let club = self.club();
        club.awake(id, self.shared.now()).is_some_and(|p| p.open) && !club.bound(id, true)
    }

    pub fn call(&self, cat: usize) {
        self.club().call(cat);
        self.wake();
    }

    pub fn visit(&self, id: u64, cat: usize) { self.club().goal = Some((id, cat)) }

    /// Lados por los que puede irse de visita, y si le pidieron ir con alguien en concreto.
    pub fn exits(&self, cat: usize) -> ([bool; 4], bool) {
        let club = self.club();
        let now = self.shared.now();
        let hosts = club.hosts(cat, now);
        let to = club.fancy(&hosts, now).map(|h| h.1);
        (Edge::ALL.map(|e| Some(e) == to), club.goal.is_some_and(|g| g.1 == cat && hosts.iter().any(|h| h.0 == g.0)))
    }

    /// Lado por el que vuelve a su casa el gato de `owner`.
    pub fn way_home(&self, owner: u64) -> [bool; 4] {
        let club = self.club();
        let way = club.set.world.toward(club.me, owner);
        Edge::ALL.map(|e| Some(e) == way)
    }

    pub fn events(&self) -> Vec<Event> { std::mem::take(&mut self.club().events) }
}

impl Drop for Lan {
    fn drop(&mut self) {
        self.shared.stop.store(true, Relaxed);
        self.wake();
        // hay que esperarlo: se despide de los demás y deja libre el puerto
        if let Some(t) = self.thread.take() {
            t.thread().unpark();
            let _ = t.join();
        }
        *STATUS.lock().unwrap() = Status::default();
    }
}

fn serve(shared: &Shared, who: &Identity, code: &[u8], cat: isize, msg: u32) {
    let Some(seal) = Seal::new(code) else { return };
    let (port, only) = route();
    let (mut buf, mut count) = ([0; 4096], 0);
    let show = |status: Status, events: bool| {
        // al apagarse, el estado ya lo deja en blanco `drop`
        if shared.stop.load(Relaxed) { return }
        let mut old = STATUS.lock().unwrap();
        if *old == status && !events { return }
        *old = status;
        unsafe { PostMessageW(cat as HWND, msg, 0, 0) };
    };
    while !shared.stop.load(Relaxed) {
        let socket = UdpSocket::bind((if only.is_empty() { Ipv4Addr::UNSPECIFIED } else { Ipv4Addr::LOCALHOST }, port)).and_then(|s| s.set_broadcast(true).map(|_| s));
        let Ok(socket) = socket else {
            show(Status { me: who.id, blocked: true, ..Default::default() }, false);
            std::thread::park_timeout(Duration::from_secs(2));
            continue;
        };
        let mut send = |to: Option<(SocketAddr, u64)>, text: &str| {
            count = clock().max(count + 1);
            let Some(packet) = pack(&seal, who, to.map_or(0, |t| t.1), count, text) else { return };
            let to = match to {
                Some((addr, _)) => vec![addr],
                None if only.is_empty() => everyone().into_iter().map(|ip| (ip, port).into()).collect(),
                None => only.clone(),
            };
            // si no sale, lo repite el siguiente saludo o el siguiente intento
            for to in to { let _ = socket.send_to(&packet, to); }
        };
        while !shared.stop.load(Relaxed) {
            let (wait, world, out, status, events) = {
                let mut club = shared.club.lock().unwrap();
                let now = shared.now();
                let wait = club.step(now);
                (wait, club.set.world, std::mem::take(&mut club.out), club.status(now), !club.events.is_empty())
            };
            for (to, text) in out { send(to, &text) }
            if world.version > settings::get().lan.world.version { let _ = settings::change(|s| if world.version > s.lan.world.version { s.lan.world = world }); }
            show(status, events);
            if socket.set_read_timeout(Some(Duration::from_secs_f64(wait))).is_err() { break }
            // un equipo que se apaga devuelve un error al recibir, igual que la espera agotada: ninguno importa
            if let Ok((n, from)) = socket.recv_from(&mut buf) && let Some((id, count, text)) = unpack(&seal, who.id, &mut buf[..n]) {
                shared.club.lock().unwrap().hear(from, id, count, &text, shared.now());
            }
        }
        send(None, "adios");
        let peers: Vec<_> = shared.club.lock().unwrap().peers.iter().map(|p| (p.addr, p.id)).collect();
        for p in peers { send(Some(p), "adios") }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{CELLS, COLUMNS, DOOR_ASK, World};

    /// Equipos simulados en una red que pierde mensajes. El primero es el padre.
    struct Net { clubs: Vec<Club>, on: Vec<bool>, now: f64, loss: u32, seed: u32, count: u64, events: Vec<(u64, Event)> }

    fn addr(i: usize) -> SocketAddr { (Ipv4Addr::LOCALHOST, i as u16 + 1).into() }

    impl Net {
        fn new(n: u64, loss: u32) -> Self {
            let clubs = (1..=n).map(|id| {
                let mut set = settings::get().lan;
                (set.name, set.door) = (Name::of(&format!("Persona {id}")), DOOR_ANY);
                if id == 1 { set.world = World::new(1, set.name) }
                Club::new(id, set, ([Pet { name: Name::of(&format!("Gato {id}")), ..settings::get().pets[0] }; 2], true), 1000)
            }).collect();
            Net { clubs, on: vec![true; n as usize], now: 0., loss, seed: 7, count: 0, events: vec![] }
        }

        fn run(&mut self, secs: f64) {
            let end = self.now + secs;
            while self.now < end {
                self.now += 0.05;
                for i in 0..self.clubs.len() {
                    if !self.on[i] { continue }
                    self.clubs[i].step(self.now);
                    for (to, text) in std::mem::take(&mut self.clubs[i].out) {
                        self.count += 1;
                        for j in 0..self.clubs.len() {
                            self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
                            if !self.on[j] || to.is_some_and(|t| t.0 != addr(j)) || self.seed >> 16 & 0xff < self.loss { continue }
                            self.clubs[j].hear(addr(i), i as u64 + 1, self.count, &text, self.now);
                        }
                    }
                    let me = i as u64 + 1;
                    for e in std::mem::take(&mut self.clubs[i].events) {
                        let c = &mut self.clubs[i];
                        // lo que hace el programa: guardarlo y contestar
                        if let Event::Gift(id, n, kind) = e && let Some(new) = c.set.receive(id, n, kind) {
                            c.tell(id, format!("guardado {n}"));
                            if !new { continue }
                        }
                        self.events.push((me, e));
                    }
                }
            }
        }

        /// En qué pantallas se ve al primer gato de `id`.
        fn seen(&self, id: u64) -> Vec<u64> { self.find(id, 0) }

        fn find(&self, id: u64, cat: usize) -> Vec<u64> {
            let there = |c: &Club| if c.me == id { c.places[cat] == Place::Home } else { c.guests.iter().any(|g| g.who == (id, cat) && g.leaving.is_none()) };
            self.clubs.iter().zip(&self.on).filter(|(c, on)| **on && there(c)).map(|(c, _)| c.me).collect()
        }

        fn visit(&mut self, from: usize, to: u64) { self.send(from, 0, to) }

        fn send(&mut self, from: usize, cat: usize, to: u64) {
            let now = self.now;
            let c = &mut self.clubs[from];
            c.goal = Some((to, cat));
            let edge = c.hosts(cat, now).first().map_or(Edge::Left, |h| h.1);
            c.cross(cat, edge, 0.25, &settings::get().pets[0], true, now);
        }

        fn change(&mut self, i: usize, f: impl FnOnce(&mut settings::Lan)) {
            let c = &mut self.clubs[i];
            let mut set = c.set;
            f(&mut set);
            c.update(set, c.pet, c.open);
        }
    }

    #[test]
    fn everyone_keeps_their_own_cat() {
        for loss in [0, 90] {
            let mut n = Net::new(4, loss);
            n.run(20.);
            assert!((1..=4).all(|id| n.seen(id) == [id]), "cada uno en su casa");
            assert!(n.clubs.iter().all(|c| c.set.world == n.clubs[0].set.world && c.set.world.home == 1), "todos ven el mismo mundo");
            assert!((1..=4).all(|id| n.clubs[0].set.world.cell(id).is_some()));
            // todos visitan al segundo a la vez, y él al padre
            for id in [1, 3, 4] { for _ in 0..20 { if n.seen(id) == [2] { break } n.visit(id as usize - 1, 2); n.run(5.); assert!(n.seen(id).len() == 1, "ni perdido ni repetido") } }
            for _ in 0..20 { if n.seen(2) == [1] { break } n.visit(1, 1); n.run(5.) }
            assert_eq!([1, 2, 3, 4].map(|id| n.seen(id)), [[2], [1], [2], [2]]);
            // el dueño lo llama y sale por su lado
            n.events.clear();
            for _ in 0..10 { n.clubs[2].call(0); n.run(0.5) }
            assert!(n.events.iter().any(|e| matches!(e, (2, Event::Call((3, 0))))));
            let now = n.now;
            n.clubs[1].dismiss((3, 0), Edge::Right, 0.75, now);
            n.run(LOST + 3.);
            assert_eq!(n.seen(3), [3]);
            if loss == 0 { assert!(n.events.iter().any(|e| matches!(e, (3, Event::Enter(0, Edge::Left, 0.75))))) }
        }
    }

    #[test]
    fn a_visit_ends_when_either_computer_goes_off() {
        let mut n = Net::new(3, 0);
        n.run(6.);
        n.visit(1, 3);
        n.run(1.);
        assert_eq!(n.seen(2), [3]);
        n.on[2] = false;
        n.run(LOST + 1.);
        assert_eq!(n.seen(2), [2], "se apagó quien lo recibía");
        n.on[2] = true;
        n.run(5.);
        assert_eq!(n.seen(2), [2], "al volver la red con el gato todavía puesto, no quedan dos");
        n.visit(1, 3);
        n.run(1.);
        n.on[1] = false;
        n.run(LOST + 1.);
        assert_eq!((n.seen(2), n.seen(3)), (vec![], vec![3]), "se apagó su dueño");
        // sin el padre los demás siguen
        n.on = vec![false, true, true];
        n.run(LOST + 3.);
        n.visit(2, 2);
        n.run(1.);
        assert_eq!(n.seen(3), [2]);
    }

    #[test]
    fn each_one_minds_their_door() {
        let mut n = Net::new(5, 0);
        n.change(1, |s| s.door = DOOR_ASK);
        n.run(6.);
        assert_eq!(n.events.iter().filter(|e| matches!(e, (2, Event::Ask(_)))).count(), 4, "pregunta una vez por cada uno");
        n.visit(0, 2);
        n.run(1.);
        assert_eq!(n.seen(1), [1], "sin permiso no entra");
        assert!(n.clubs[0].hosts(0, n.now).iter().all(|h| h.0 != 2), "ni lo intenta");
        // aunque su programa haga trampa
        let text = "cruza 9999 2 0.5 0\n";
        n.count += 1;
        n.clubs[1].hear(addr(0), 1, n.count, text, n.now);
        assert!(n.clubs[1].guests.is_empty());
        for id in [1, 3, 4, 5] { n.change(1, |s| s.judge(id, IN)) }
        n.run(3.);
        for i in [0, 2, 3, 4] { n.visit(i, 2); n.run(3.) }
        assert_eq!(n.clubs[1].guests.len(), GUESTS, "no caben más");
        assert_eq!(n.seen(5), [5]);
        n.change(1, |s| s.judge(1, KEEP_OUT));
        n.run(3.);
        assert_eq!((n.seen(1), n.seen(3)), (vec![1], vec![2]), "bloquearlo lo manda a su casa");
        n.change(1, |s| s.door = DOOR_NONE);
        n.run(3.);
        assert_eq!((n.seen(3), n.seen(4)), (vec![3], vec![4]));
        // en pausa tampoco recibe
        let c = &mut n.clubs[2];
        c.update(c.set, c.pet, false);
        n.run(3.);
        assert!(n.clubs[0].hosts(0, n.now).iter().all(|h| h.0 != 3));
    }

    #[test]
    fn only_the_first_one_rules() {
        let mut n = Net::new(3, 0);
        n.run(6.);
        // otro intenta cambiar el mundo
        n.change(1, |s| { s.world.version += 50; s.world.home = 2; });
        n.run(6.);
        assert!(n.clubs[0].set.world.home == 1 && n.clubs[2].set.world.home == 1);
        // el padre saca a alguien: deja de estar para todos y no vuelve a entrar
        n.visit(2, 1);
        n.run(1.);
        n.change(0, |s| s.expel(3));
        n.run(6.);
        assert!(n.clubs[0].set.world.cell(3).is_none() && n.clubs[2].set.world.cell(3).is_none());
        assert_eq!(n.seen(3), [3]);
        n.change(0, |s| s.readmit(3));
        n.run(6.);
        assert!(n.clubs.iter().all(|c| c.set.world.cell(3).is_some()), "lo readmitió");
        n.visit(2, 1);
        n.run(1.);
        assert_eq!(n.seen(3), [1]);
    }

    /// Los mensajes solo se leen con el mismo código, y nadie puede retocarlos, firmar por otro ni romper el programa.
    #[test]
    fn strangers_are_ignored() {
        let (ours, theirs) = (Seal::new(b"K7QF29MD").unwrap(), Seal::new(b"K7QF29ME").unwrap());
        let [a, b] = [(); 2].map(|_| Identity::from_blob(&Identity::create().unwrap()).unwrap());
        let packet = pack(&ours, &a, b.id, 7, "hola ñandú").unwrap();
        assert_eq!(unpack(&ours, b.id, &mut packet.clone()), Some((a.id, 7, "hola ñandú".into())));
        assert!(unpack(&ours, a.id, &mut packet.clone()).is_none(), "no era para él");
        assert!(unpack(&theirs, b.id, &mut packet.clone()).is_none());
        for i in 0..packet.len() {
            let mut bad = packet.clone();
            bad[i] ^= 1;
            assert!(ours.open(&mut bad).is_none() && unpack(&ours, b.id, &mut packet[..i].to_vec()).is_none());
        }
        // uno del mundo cambia el texto y conserva la firma de otro
        let mut plain = ours.open(&mut packet.clone()).unwrap();
        *plain.last_mut().unwrap() ^= 1;
        assert!(unpack(&ours, b.id, &mut ours.close(&plain).unwrap()).is_none());
        let mut n = Net::new(2, 0);
        n.run(6.);
        n.count += 9;
        for bad in ["", "hola", "hola 1", "hola 1 1", "hola x x x\n\n", "hola 1 1 -1 0 0\na\nb\n", "cruza 9999 9 0.5 0", "cruza 9999 1 NaN 0", "cruza 9999 1 7 0", "cruza 9999 1 0.5 2", "cruza 9999 1 0.5", "cruza -1 1 0 0", "llego", "regalo 5", "regalo 5 9", "regalo 5 4", "regalo 5 4\n\n", "regalo x 1", "guardado 5", "llego 1001", "vuelve 5 1 1", "ven 4", "adios 3 3"] {
            n.count += 1;
            n.clubs[0].hear(addr(1), 2, n.count, bad, n.now);
        }
        assert!(n.clubs[0].guests.is_empty() && n.seen(1) == [1]);
        let (count, now) = (n.count, n.now);
        assert!(n.clubs[1].hear(addr(0), 1, count, "hola 1 0 0 0 0\na\nb\n", now).is_some() && n.clubs[1].hear(addr(0), 1, count, "hola 1 0 0 0 0\na\nb\n", now).is_none(), "repetido");
    }

    #[test]
    fn the_key_stays_with_this_user() {
        let path = std::env::temp_dir().join(format!("moucat-{}.key", std::process::id()));
        let id = Identity::load(&path).unwrap().id;
        let same = Identity::load(&path).unwrap().id;
        std::fs::write(&path, b"nada").unwrap();
        let other = Identity::load(&path).unwrap().id;
        std::fs::remove_file(&path).unwrap();
        assert!(id == same && id != other);
    }

    #[test]
    fn it_changes_wherever_it_is() {
        for loss in [0, 90] {
            let mut n = Net::new(2, loss);
            n.run(20.);
            while n.seen(1) != [2] { n.visit(0, 2); n.run(5.) }
            n.run(10.);
            n.events.clear();
            let c = &mut n.clubs[0];
            let (mut pets, grow) = c.pet;
            (pets[0].look.skin, pets[0].name) = (5, Name::of("Otro"));
            let pet = pets[0];
            c.update(c.set, (pets, grow), true);
            n.run(if loss == 0 { 0.2 } else { 20. });
            let told: Vec<_> = n.events.iter().filter(|e| matches!(e.1, Event::Dress(..))).collect();
            assert_eq!(told, [&(2, Event::Dress((1, 0), pet, grow))], "una sola vez, y enseguida; pérdida {loss}, está en {:?}", n.seen(1));
        }
    }

    /// Los dos gatos de una persona viajan cada uno por su cuenta.
    #[test]
    fn the_second_cat_travels_too() {
        for loss in [0, 60] {
            let mut n = Net::new(3, loss);
            n.run(20.);
            while n.find(1, 0) != [2] { n.send(0, 0, 2); n.run(4.) }
            while n.find(1, 1) != [2] { n.send(0, 1, 2); n.run(4.) }
            assert_eq!((n.find(1, 0), n.find(1, 1), n.clubs[1].guests.len()), (vec![2], vec![2], 2), "los dos en la misma casa");
            let now = n.now;
            n.clubs[1].dismiss((1, 0), Edge::Left, 0.5, now);
            n.run(LOST + 3.);
            assert_eq!((n.find(1, 0), n.find(1, 1)), (vec![1], vec![2]), "vuelve solo uno");
            while n.find(1, 0) != [3] { n.send(0, 0, 3); n.run(4.) }
            assert_eq!(n.find(1, 1), [2], "cada uno en una casa");
            n.on[0] = false;
            n.run(LOST + 1.);
            assert!(n.clubs[1].guests.is_empty() && n.clubs[2].guests.is_empty());
        }
    }

    #[test]
    fn both_remember_the_games() {
        for loss in [0, 90] {
            let mut n = Net::new(2, loss);
            n.run(20.);
            while n.seen(1) != [2] { n.visit(0, 2); n.run(5.) }
            for _ in 0..3 { n.clubs[1].played((1, 0)); n.run(4.) }
            n.run(6.);
            let told = |n: &Net| n.events.iter().map(|e| if let (1, Event::Played(2, more)) = e { *more } else { 0 }).sum::<usize>();
            assert_eq!(told(&n), 3, "se cuenta una vez cada juego; pérdida {loss}, está en {:?}", n.seen(1));
            // un programa con trampa no hace mejores amigos de golpe
            n.clubs[1].guests[0].games = usize::MAX;
            n.run(10.);
            assert_eq!(told(&n), PLAYS);
        }
    }

    #[test]
    fn gifts_arrive_once() {
        for loss in [0, 90] {
            let mut n = Net::new(3, loss);
            n.run(20.);
            n.change(2, |s| s.judge(1, KEEP_OUT));
            // el segundo está apagado: le esperan; el tercero no los quiere
            n.on[1] = false;
            n.run(LOST + 1.);
            n.events.clear();
            let gifts = [2, 1, 3];
            n.change(0, |s| { for g in gifts { s.give(2, g, 500) } s.give(3, gifts[0], 500) });
            n.run(20.);
            assert_eq!((n.clubs[0].set.pending(2), n.clubs[0].set.pending(3)), (3, 0));
            assert!(n.events.iter().any(|e| matches!(e, (1, Event::Settled(3, _, false)))) && n.clubs[2].set.unopened().is_none());
            // los regalos no dependen del padre ni de la puerta
            n.change(1, |s| s.door = DOOR_NONE);
            n.on[1] = true;
            n.run(40.);
            let got: Vec<usize> = n.events.iter().filter_map(|e| if let (2, Event::Gift(1, _, k)) = e { Some(*k) } else { None }).collect();
            assert_eq!((got, n.clubs[0].set.pending(2)), (gifts.to_vec(), 0), "en orden y sin repetir");
            assert_eq!(n.events.iter().filter(|e| matches!(e, (1, Event::Settled(2, _, true)))).count(), 3);
        }
    }

    #[test]
    fn the_cat_carries_the_note() {
        for loss in [0, 90] {
            let mut n = Net::new(3, loss);
            n.run(20.);
            let note = Note::of("Nos vemos, ñandú");
            n.change(0, |s| s.write(2, note, 500));
            n.run(10.);
            assert!(!n.events.iter().any(|e| matches!(e.1, Event::Note(..))), "sin gato no llega");
            while n.find(1, 1) != [2] { n.send(0, 1, 2); n.run(5.) }
            n.run(20.);
            assert!(n.events.iter().any(|e| *e == (2, Event::Note((1, 1), 500, note))), "la trae el segundo gato");
            assert!(!n.events.iter().any(|e| matches!(e, (3, Event::Note(..)))) && n.clubs[0].set.note_for(2).is_some());
            // hasta que se ve, la sigue enviando
            for _ in 0..10 {
                n.clubs[1].tell(1, "leida 500".into());
                n.run(1.);
            }
            assert_eq!((n.events.iter().filter(|e| **e == (1, Event::Read(2, 500))).count(), n.clubs[0].set.note_for(2)), (1, None));
        }
    }

    #[test]
    fn friends_are_visited_more() {
        let mut n = Net::new(3, 0);
        n.run(6.);
        n.change(0, |s| s.played(3, 50));
        let c = &n.clubs[0];
        let hosts = c.hosts(0, n.now);
        let to = |id| (0..700).filter(|m| c.fancy(&hosts, *m as f64 * 60.).unwrap().0 == id).count();
        assert!(to(3) > 3 * to(2) && to(2) > 30, "{} {}", to(3), to(2));
        assert!(c.fancy(&[], 0.).is_none());
    }

    /// Lo que viaja llega igual al otro lado.
    #[test]
    fn the_cat_travels_whole() {
        let mut n = Net::new(2, 0);
        n.run(6.);
        let mut pet = settings::get().pets[0];
        (pet.name, pet.born, pet.look.skin) = (Name::of("Kyra"), 20000, 6);
        pet.tastes.wants[2] = 150;
        let now = n.now;
        n.clubs[0].cross(1, Edge::Right, 0.25, &pet, false, now);
        n.run(0.5);
        assert!(n.events.iter().any(|e| matches!(e, (2, Event::Arrive((1, 1), Edge::Left, 0.25, p, false)) if *p == pet)), "{:?}", n.events);
    }

    #[test]
    fn everyone_is_somewhere() {
        let mut w = World::new(1, Name::of("a"));
        w.grid = [None; CELLS];
        for (cell, id) in [(COLUMNS, 1), (COLUMNS + 3, 2), (0, 3), (2 * COLUMNS, 4), (4, 5)] { w.grid[cell] = Some((id, Name::of("x"))) }
        assert_eq!([2, 3, 4, 5, 9].map(|id| w.toward(1, id)), [Some(Edge::Right), Some(Edge::Top), Some(Edge::Bottom), Some(Edge::Right), None]);
        assert_eq!((w.toward(2, 1), w.toward(9, 1)), (Some(Edge::Left), None));
    }

    #[test]
    fn broadcasts_stay_in_the_local_network() { assert!(everyone().iter().all(|ip| !ip.is_loopback() && !ip.is_unspecified())) }
}
