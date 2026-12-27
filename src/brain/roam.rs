//! Modo libre: el gato no sigue al puntero. Pasea por las ventanas, curiosea y a veces caza el puntero quieto.
use super::{*, house::Piece::{self, Carton, Frame, Hammock, Lamp, Plant, Post, Shelf, Tank, Tower, Window}, mind::{Mind, Now, Tastes, Want}};

/// Borde superior visible de una ventana, o el de la barra de tareas, en unidades lógicas.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Spot { pub id: isize, pub left: f32, pub right: f32, pub y: f32 }

/// Lado de la pantalla.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Edge { Left, Top, Right, Bottom }

impl Edge {
    pub const ALL: [Edge; 4] = [Edge::Left, Edge::Top, Edge::Right, Edge::Bottom];

    pub fn opposite(self) -> Edge { Edge::ALL[(self as usize + 2) % 4] }

    /// Punto a la fracción `at` del lado, y `out` más afuera; en negativo, hacia dentro.
    fn point(self, at: f32, out: f32, a: Area) -> Point {
        let (x, y) = (a.0 + (a.2 - a.0) * at, a.1 + (a.3 - a.1) * at);
        match self { Edge::Left => (a.0 - out, y), Edge::Top => (x, a.1 - out), Edge::Right => (a.2 + out, y), Edge::Bottom => (x, a.3 + out) }
    }

    fn fraction(self, p: Point, a: Area) -> f32 {
        let f = match self { Edge::Left | Edge::Right => (p.1 - a.1) / (a.3 - a.1), _ => (p.0 - a.0) / (a.2 - a.0) };
        f.clamp(0., 1.)
    }
}

pub(super) type Point = (f32, f32);
pub(super) type Area = (f32, f32, f32, f32);

/// Del centro del cuadro a los pies.
pub(super) const FEET: f32 = 30.;
const LEAP_TIME: f32 = 0.45;
const LEAP_REACH: f32 = 130.;
/// Segundos seguidos tecleando o bailando, y descanso después: si no, con música nunca pasearía.
const MIMIC: f32 = 8.;
const MIMIC_REST: f32 = 45.;

#[derive(Clone, Copy, Debug)]
pub(super) enum Plan {
    /// Sentado, mirando alrededor.
    Idle(f32),
    /// Hasta un punto del suelo, o de una ventana y la fracción de su borde. Al llegar hace `then`.
    Go { spot: Option<(isize, f32)>, to: Point, then: Anim },
    /// Termina la animación puesta.
    Act,
    /// En el aire; al caer sigue con `Roam::next`.
    Leap { from: Point, to: Point, k: f32, onto: Option<isize> },
    Nap(f32),
    /// La caza: descubre el puntero, se acerca agachado, toma impulso, salta y le da con la pata.
    Notice,
    Creep(f32),
    Wiggle,
    Play(u32),
    /// Lo descubrieron cazando: hace como si nada, las veces que faltan, y se va a otra cosa.
    Feign(u32),
    /// Corre tras el puntero durante estos segundos: lo llamaron sacudiendo el mouse.
    Pursue(f32),
    /// Un rato de compañía: va con el puntero y se sienta a su lado.
    Follow(f32),
    /// Le lleva un pez de juguete al puntero.
    Gift(f32),
    /// Carreras locas: las que faltan y hasta dónde llega esta.
    Zoom(u32, Point),
    /// Escondido bajo el borde inferior, se asoma dos veces.
    Peek(f32),
    /// Juega con la bola: segundos que lleva y toques que le faltan.
    Fetch(f32, u32),
    /// Va a un hueco de la casa.
    Enter(usize),
    /// Usa la pieza de ese hueco: segundos que lleva y hasta cuándo.
    Use(usize, Piece, f32, f32),
    /// Sale por ese lado hacia otro equipo; `true` cuando ya está en el borde.
    Depart(Edge, bool),
    /// Abre un regalo; lo que ya ha hecho con él, o 0 de camino.
    Unwrap(usize),
    /// Está con el otro gato: lo lleva `Pair`.
    Together,
}
use Plan::{Act, Creep, Enter, Feign, Fetch, Follow, Gift, Go, Idle, Nap, Peek, Play, Pursue, Zoom};

/// Cuánto se hunde bajo la pantalla para no verse, y cuánto asoma: justo hasta los ojos.
const HIDDEN: f32 = 44.;
const PEEKING: f32 = -6.;
const AWAY: f32 = 300.;
/// Cuánto sale de la pantalla para que no se vea nada de él.
const OUT: f32 = 60.;
/// Un salto más largo que esto dura más, y cae acelerando.
const LONG_LEAP: f32 = 300.;
/// Lo que sube en la caja para que se le vean los ojos.
const PEEK_OUT: f32 = 9.;
/// Lo que sube de más al saltar a la caja o fuera de ella, para pasar las patas por encima del borde.
pub const HOP: f32 = 34.;
/// Dibujos por segundo de los peces: los mismos que refresca el gato sentado.
const FISH_STEPS: f32 = 8.;
/// Cada cuánto les da un toque al cristal.
const TAP: f32 = 6.;

pub struct Roam {
    pub(super) plan: Plan,
    next: Plan,
    spots: Vec<Spot>,
    /// Ventanas ya vistas; vacío hasta la primera mirada.
    seen: Option<Vec<isize>>,
    cur: Point,
    /// Ventana sobre la que está y dónde estaba su esquina la última vez.
    on: Option<isize>,
    corner: Option<Point>,
    random: u32,
    still: f32,
    still_at: Point,
    /// El puntero se movió desde la última caza. Sin esto, con el usuario ausente cazaría sin parar.
    fresh: bool,
    hunt_wait: f32,
    curious_wait: f32,
    follow_wait: f32,
    /// Lo que le queda de no querer saber nada del puntero.
    aloof: f32,
    visit_wait: f32,
    /// Le pidieron cruzar y aún no ha podido.
    called_out: bool,
    /// Velocidad del puntero, suavizada, para salirle al paso.
    speed: Point,
    pub(super) mind: Mind,
    mimic: f32,
    look: f32,
}

impl Roam {
    pub fn new(tastes: Tastes) -> Self {
        Roam { plan: Idle(1.), next: Idle(1.), spots: vec![], seen: None, cur: (0., 0.), on: None, corner: None, random: 0x2545_F491, still: 0., still_at: (0., 0.),
            fresh: true, hunt_wait: 6., curious_wait: 0., follow_wait: 20., aloof: 0., visit_wait: 60., called_out: false, speed: (0., 0.), mind: Mind::new(tastes), mimic: 0., look: 2. }
    }

    fn dice(&mut self) -> f32 {
        self.random = shuffle(self.random);
        fraction(self.random)
    }

    pub(super) fn between(&mut self, a: f32, b: f32) -> f32 { a + (b - a) * self.dice() }
    pub(super) fn pick<T: Copy>(&mut self, from: &[T]) -> T { from[(self.dice() * from.len() as f32) as usize] }
}

impl Brain {
    pub fn set_free(&mut self, on: bool, seed: u32) {
        if self.free == on { return }
        self.free = on;
        self.roam = Roam::new(self.tastes());
        self.roam.random ^= seed;
        (self.climbed, self.plays) = (None, 0);
    }

    pub fn tastes(&self) -> Tastes { self.roam.mind.tastes() }
    pub fn set_tastes(&mut self, t: Tastes) { self.roam.mind = Mind::new(t) }

    /// Pendiente del puntero: hay que mirar el monitor donde está este y no el del gato.
    pub fn after_cursor(&self) -> bool {
        self.free && matches!(self.roam.plan, Plan::Notice | Creep(_) | Plan::Wiggle | Play(_) | Pursue(_) | Follow(_) | Gift(_))
    }

    /// En plena caza, en el aire o escondido no se distrae.
    pub(super) fn engrossed(&self) -> bool {
        self.together() || self.unwrapping() || self.free && matches!(self.roam.plan, Plan::Notice | Creep(_) | Plan::Wiggle | Plan::Leap { .. } | Gift(_) | Peek(_) | Feign(_) | Plan::Depart(..))
    }

    /// Sentado a la vista sin nada que hacer, con el usuario delante.
    pub(super) fn idles(&self) -> bool {
        self.anim == Sit && matches!(self.roam.plan, Idle(_)) && self.roam.still < 120. && !self.carrying && self.perch.is_none()
            && self.hidden_in(self.home.house).is_none()
            // delante de la casa no hay suelo: antes tiene que bajar
            && (self.roam.on.is_some() || self.home.house.and_then(|h| h.below(self.pos)).is_none())
    }

    /// Ya tecleó o bailó bastante por ahora.
    pub(super) fn bored_of_mimic(&self) -> bool { self.free && self.roam.mimic < 0. }

    /// El puntero está a su alcance. Fuera del modo libre siempre lo está.
    pub(super) fn within_reach(&self) -> bool {
        !self.free || self.last_cur.is_some_and(|c| (c.0 - self.pos.0).hypot(c.1 - self.pos.1) < 80.)
    }

    /// Fuera del modo libre, algo que hacer antes de volver con el puntero.
    pub(super) fn on_errand(&self) -> bool { !self.free && !matches!(self.roam.plan, Idle(_)) }

    pub(super) fn has_playmate(&self) -> bool { matches!(self.roam.plan, Plan::Together | Fetch(..) | Plan::Use(..)) }

    pub(super) fn unwrapping(&self) -> bool { matches!(self.roam.plan, Plan::Unwrap(_)) }

    pub(super) fn together(&self) -> bool { matches!(self.roam.plan, Plan::Together) }

    /// Sentado sin nada que hacer. Acompañando al puntero, espera a que lleve un rato quieto.
    pub(super) fn ready(&self) -> bool {
        self.anim == Sit && matches!(self.roam.plan, Idle(_)) && self.since_key > 5. && (self.free || self.idle > 3.)
            && !self.carrying && self.perch.is_none() && self.climbed.is_none()
    }

    /// Se fue el otro gato, quizá a mitad de un juego.
    pub fn live_alone(&mut self) {
        self.body.seat = 0.;
        self.body.waits = false;
        self.stop_playing();
    }

    pub(super) fn stop_playing(&mut self) { if self.together() { self.start(Idle(1.)) } }

    pub(super) fn ball_calls(&self) -> bool { self.body.ball_calls(&self.home) }

    /// En la casa, por encima del suelo de abajo.
    pub(super) fn aloft(&self) -> bool { self.roam.on.is_none() && self.home.house.is_some_and(|h| h.aloft(self.pos)) }

    /// Aparta el hueco al que va. Hay que hacerlo al decidirlo: el otro gato elige en el mismo instante.
    fn claim(&mut self) {
        let who = self.who();
        let next = if let Plan::Leap { .. } = self.roam.plan { self.roam.next } else { self.roam.plan };
        let cell = match next { Enter(c) | Plan::Use(c, ..) => Some(c), _ => self.hidden_in(self.home.house) };
        if let Some(h) = &mut self.home.house { h.guests[who] = cell }
        if self.body.seat <= 0. { return }
        let to = if let Go { spot: None, to, .. } = next { to } else { self.pos };
        let bed = self.body.cushion(self.home.bed).is_some_and(|c| (c.0 - to.0).hypot(c.1 - to.1) < 5.);
        let bowl = matches!(next, Go { then: Munch | Hungry, .. }) || matches!(self.anim, Munch | Hungry);
        for (r, on) in self.home.right.iter_mut().zip([bed, bowl]) {
            if on && r.is_none() { *r = Some(who) } else if !on && *r == Some(who) { *r = None }
        }
    }

    /// Tiene sitio en la cama (0) o en el plato (1).
    pub(super) fn has_seat(&self, right: [Option<usize>; 2], thing: usize) -> bool { self.body.seat <= 0. || right[thing].is_none_or(|w| w == self.who()) }

    pub fn who(&self) -> usize { if self.body.guest > 0 { 1 + self.body.guest } else { (self.body.seat > 0.) as usize } }

    /// Llega de visita a esta casa, que ya tiene puesta en `home`.
    pub fn call_on(&mut self, guest: usize, seat: f32) { self.body.call_on(&self.home, guest, seat) }

    /// Hueco de la caja en la que está metido: hay que dibujarle el frente por delante.
    /// Al saltar, desde que o hasta que está en lo más alto: ahí el frente aparece y desaparece sin que se note.
    /// `house` viene de fuera porque la guarda el primer gato: el segundo solo la tiene mientras piensa.
    pub fn hidden_in(&self, house: Option<House>) -> Option<usize> {
        if let Plan::Leap { k, .. } = self.roam.plan { return self.hop(house).filter(|h| h.1 == (k >= 0.5)).map(|h| h.0) }
        // tras el puntero puede cruzar por delante de una caja sin entrar
        if self.after_cursor() { None } else { boxed(house, self.pos) }
    }

    /// Caja de la que sale o en la que entra (`true`) con el salto que está dando.
    fn hop(&self, house: Option<House>) -> Option<(usize, bool)> {
        let Plan::Leap { from, to, .. } = self.roam.plan else { return None };
        boxed(house, to).map(|c| (c, true)).or_else(|| boxed(house, from).map(|c| (c, false)))
    }

    /// Pecera que está mirando y por dónde van los peces.
    pub fn watching(&self) -> Option<(usize, u32)> { if let Plan::Use(cell, Tank, t, _) = self.roam.plan { Some((cell, (t * FISH_STEPS) as u32)) } else { None } }

    /// Si está en lo alto de la casa y va a salir, primero baja a saltos, piso por piso.
    fn come_down(&mut self) {
        let Some(h) = self.home.house.filter(|_| self.aloft()) else { return };
        match self.roam.plan {
            Go { spot: None, to, .. } if h.holds(to) => {}
            Go { .. } | Zoom(..) | Follow(_) | Gift(_) | Fetch(..) | Pursue(_) | Plan::Depart(..) | Plan::Unwrap(_) => {
                self.roam.next = self.roam.plan;
                self.leap(h.down(self.pos), None);
            }
            _ => {}
        }
    }

    /// Anda hacia `to` rodeando la casa, o por dentro si está ahí. `false` si ha tenido que saltar.
    pub(super) fn walk(&mut self, to: Point, speed: f32, dt: f32) -> bool {
        let Some(h) = self.home.house else {
            self.go(to, speed, dt);
            return true;
        };
        if !h.holds(to) {
            let to = h.around(self.pos, to);
            self.go(to, speed, dt);
            return true;
        }
        let (next, jump) = h.route(self.pos, to);
        if jump {
            self.roam.next = self.roam.plan;
            self.leap(next, None);
        } else {
            self.go(next, speed, dt);
        }
        !jump
    }

    /// Movieron la casa: quien está dentro va con ella.
    pub fn house_moved(&mut self, old: House, to: Point) {
        let (dx, dy) = (to.0 - old.at.0, to.1 - old.at.1);
        if !self.free || !old.holds(self.pos) { return }
        match &mut self.roam.plan {
            Plan::Leap { from, to, .. } => for p in [from, to] { *p = (p.0 + dx, p.1 + dy) },
            Idle(_) | Act | Plan::Use(..) => {}
            _ => return,
        }
        self.pos = (self.pos.0 + dx, self.pos.1 + dy);
    }

    pub(super) fn start(&mut self, plan: Plan) {
        (self.roam.on, self.roam.corner, self.climbed, self.stay) = (None, None, None, 0.);
        (self.roam.still, self.roam.still_at) = (0.01, self.last_cur.unwrap_or(self.pos));
        self.roam.plan = plan;
        if self.anim == Sleep { self.set(Stretch) }
        self.claim();
        self.come_down();
    }

    /// Atiende lo que no espera: que se la lancen, comer o pedir comida.
    pub(super) fn chores(&mut self, dt: f32) {
        self.body.live(dt);
        self.claim();
        if !self.free && (self.carrying || self.perch.is_some()) { return self.roam.plan = Idle(0.) }
        let playing = matches!(self.roam.plan, Fetch(..));
        let calm = (self.at_ease() || matches!(self.anim, Walk | Run)) && !self.engrossed();
        if self.ball_calls() && (playing || calm) {
            self.body.heard_ball(&self.home);
            self.roam.mind.start(Want::Ball);
            let hits = self.roam.pick(&[4, 5, 6]);
            return self.start(Fetch(0., hits));
        }
        // no deja el teclado ni la siesta por el plato
        if self.anim != Sit || !matches!(self.roam.plan, Idle(_)) || self.since_key < 5. { return }
        // los regalos son para el primero
        if self.home.present.is_some() && self.who() == 0 { return self.start(Plan::Unwrap(0)) }
        if !self.has_seat(self.home.right, 1) { return }
        if let Some((to, food)) = self.body.meal(&self.home) { self.start(Go { spot: None, to, then: if food { Munch } else { Hungry } }) }
    }

    pub(super) fn go_to_bed(&mut self) -> bool {
        let Some(plan) = self.bed_plan() else { return false };
        self.start(plan);
        true
    }

    /// A la cama o a una hamaca libre.
    fn bed_plan(&mut self) -> Option<Plan> {
        let hammock = self.home.house.and_then(|h| h.vacant(self.who()).into_iter().find(|v| v.1 == Hammock));
        if let Some((cell, _)) = hammock && (self.home.bed.is_none() || self.roam.dice() < 0.4) {
            return Some(Enter(cell));
        }
        self.body.cushion(self.home.bed).filter(|_| self.has_seat(self.home.right, 0)).map(|to| Go { spot: None, to, then: Sleep })
    }

    /// Mudaron la cama de sitio.
    pub fn bed_moved(&mut self, old: Point, to: Point) {
        let on_it = (self.pos.0 - self.body.seat - old.0).hypot(self.pos.1 + FEET - old.1) < 5.;
        match self.roam.plan {
            // sigue durmiendo mientras lo mudan
            Nap(_) if on_it => self.pos = (to.0 + self.body.seat, to.1 - FEET),
            Go { then: Sleep, .. } => self.roam.plan = Idle(1.),
            _ => {}
        }
    }

    pub fn bowl_moved(&mut self) {
        if matches!(self.roam.plan, Go { then: Munch | Hungry, .. }) || self.anim == Munch {
            self.roam.plan = Idle(1.);
            self.set(Sit);
        }
    }

    /// Sale hacia otro equipo, si lo hay. Si está a medias con algo, cuando termine.
    pub fn depart(&mut self) {
        if matches!(self.roam.plan, Plan::Depart(..)) { return }
        let ways: Vec<Edge> = Edge::ALL.into_iter().filter(|e| self.exits[*e as usize]).collect();
        self.roam.called_out = !ways.is_empty() && self.engrossed();
        if ways.is_empty() || self.roam.called_out { return }
        let edge = self.roam.pick(&ways);
        self.start(Plan::Depart(edge, false));
    }

    /// Entra en la pantalla por ese lado. Desde arriba cae sobre la primera ventana que encuentre.
    pub fn arrive(&mut self, edge: Edge, at: f32, area: Area) {
        self.start(Idle(2.));
        (self.left, self.carrying, self.perch) = (None, false, None);
        (self.roam.visit_wait, self.roam.called_out) = (self.roam.between(120., 300.), false);
        self.pos = edge.point(at, OUT, area);
        let inner = self.clear(inside(edge.point(at, -120., area), area));
        self.roam.next = Idle(2.);
        match edge {
            Edge::Left | Edge::Right => {
                self.pos.1 = inner.1;
                self.roam.plan = Go { spot: None, to: inner, then: Sit };
                self.set(Walk);
            }
            Edge::Bottom => {
                self.pos.0 = inner.0;
                self.leap(inner, None);
            }
            Edge::Top => {
                self.pos.0 = inner.0;
                let x = inner.0;
                let under = |s: &&Spot| (s.left + 20.0..s.right - 20.).contains(&x) && s.y - FEET > area.1 + 60.;
                let spot = self.roam.spots.iter().filter(under).min_by(|a, b| a.y.total_cmp(&b.y)).copied();
                let floor = self.clear((x, area.3 - 70.));
                self.leap(spot.map_or(floor, |s| (x, s.y - FEET)), spot.map(|s| s.id));
            }
        }
    }

    pub fn standing_on(&self) -> Option<isize> { self.roam.on }

    /// Lo que se ve ahora. Una ventana nueva despierta su curiosidad.
    pub fn see(&mut self, mut spots: Vec<Spot>, area: Area) {
        if let Some(h) = self.home.house { spots = spots.into_iter().filter_map(|s| h.uncover(s)).collect() }
        let r = &mut self.roam;
        let ids: Vec<isize> = spots.iter().map(|s| s.id).collect();
        let new = r.seen.as_ref().and_then(|seen| ids.iter().copied().find(|i| !seen.contains(i)));
        r.seen = Some(ids);
        r.spots = spots;
        if let Some(id) = r.on && !r.spots.iter().any(|s| s.id == id && (s.left - 25.0..s.right + 25.).contains(&self.pos.0)) {
            return self.fall(area);
        }
        if let Some(id) = new && r.curious_wait <= 0. && matches!(r.plan, Idle(_) | Go { .. }) {
            r.curious_wait = 15.;
            let at = r.between(0.2, 0.8);
            r.plan = Go { spot: Some((id, at)), to: (0., 0.), then: Sniff };
        }
    }

    /// Va montado en su ventana: `corner` es dónde está ahora su esquina; `None` si se cerró o minimizó.
    pub fn ride(&mut self, corner: Option<Point>, area: Area) {
        let Some(now) = corner else { return self.fall(area) };
        if let Some(old) = self.roam.corner.replace(now) {
            self.pos.0 += now.0 - old.0;
            self.pos.1 += now.1 - old.1;
        }
    }

    fn fall(&mut self, area: Area) {
        self.roam.next = Idle(2.);
        self.leap(self.landing(inside((self.pos.0, self.pos.1 + 110.), area)), None);
    }

    fn leap(&mut self, to: Point, onto: Option<isize>) {
        (self.roam.on, self.roam.corner) = (None, None);
        self.roam.plan = Plan::Leap { from: self.pos, to, k: 0., onto };
        let (dx, dy) = (to.0 - self.pos.0, to.1 - self.pos.1);
        if dx.hypot(dy) > 8. { self.head(dx, dy) }
        // de lado, la cola asomaría por fuera de la caja
        if self.hop(self.home.house).is_some() { self.dir = if dx > 8. { 1 } else if dx < -8. { 3 } else { 2 } }
        self.set(Leap);
        self.t = 0.;
    }

    fn end_hunt(&mut self) {
        self.roam.fresh = false;
        self.roam.hunt_wait = self.roam.between(60., 180.);
    }

    /// Con dos gatos, el primero va a la derecha del puntero y el segundo a la izquierda.
    fn keeps_left(&self, cur: Point) -> bool { if self.body.seat == 0. { self.pos.0 < cur.0 } else { self.body.seat > 0. } }

    /// Dónde ponerse para que la pata caiga sobre el puntero.
    fn beside(&self, cur: Point, area: Area) -> Point {
        let mut side = if self.keeps_left(cur) { -21. } else { 21. };
        if !(area.0 + 30.0..area.2 - 30.).contains(&(cur.0 + side)) { side = -side }
        inside((cur.0 + side, cur.1 - 14.), area)
    }

    pub(super) fn roam(&mut self, dt: f32, cur: Point, area: Area) {
        (self.carrying, self.perch) = (false, None);
        let r = &mut self.roam;
        r.hunt_wait -= dt;
        r.curious_wait -= dt;
        r.still += dt;
        let last = std::mem::replace(&mut r.cur, cur);
        let k = (dt / 0.12).min(1.);
        r.speed.0 += ((cur.0 - last.0) / dt - r.speed.0) * k;
        r.speed.1 += ((cur.1 - last.1) / dt - r.speed.1) * k;
        let back = r.still > AWAY;
        if (cur.0 - r.still_at.0).hypot(cur.1 - r.still_at.1) > 6. {
            (r.still, r.still_at, r.fresh) = (0., cur, true);
        }
        let still = r.still;
        r.follow_wait -= dt;
        r.aloof -= dt;
        r.visit_wait -= dt;
        if r.called_out { self.depart() }
        let r = &mut self.roam;
        r.mind.live(dt, matches!(r.plan, Nap(_) | Plan::Use(_, Hammock, ..)), self.sleepy);
        if !self.free && still == 0. && matches!(self.roam.plan, Nap(_) | Go { then: Sleep, .. } | Plan::Together | Enter(_) | Plan::Use(..)) {
            self.roam.plan = Idle(0.);
            if self.anim == Sleep { self.set(Stretch) }
            return;
        }
        if self.free && back && still == 0. && !self.engrossed() {
            // volvió después de un buen rato: sale a recibirlo
            self.roam.mind.miss_you();
            self.roam.mind.start(Want::Follow);
            self.roam.plan = Follow(12.);
            self.set(Meow);
            return self.come_down();
        }

        if let Some(s) = self.shake.feed(cur.0, dt) && self.anim != Dizzy && !self.engrossed() {
            // de cerca es un juego; de lejos, una llamada
            if self.within_reach() {
                if s == Dizzy { self.roam.mind.learn(false) }
                self.set(s);
                self.face(cur.0);
                return;
            }
            self.roam.plan = Pursue(5.);
            self.come_down();
        }
        if self.busy(dt, cur) { return }
        let mimics = self.anim == Type && self.since_key < TYPING_ENDS || self.anim == Dance && self.ear.playing();
        if mimics && !self.bored_of_mimic() {
            self.roam.mimic += dt;
            if self.roam.mimic < MIMIC { return }
            self.roam.mimic = -MIMIC_REST;
        } else if self.roam.mimic < 0. {
            self.roam.mimic = (self.roam.mimic + dt).min(0.);
        }

        let dur = self.anim.timing().1;
        match self.roam.plan {
            Idle(left) => {
                let in_bed = self.body.cushion(self.home.bed).is_some_and(|c| (c.0 - self.pos.0).hypot(c.1 - self.pos.1) < 1.);
                if self.roam.on.is_none() && !in_bed && let Some(to) = self.home.house.and_then(|h| h.below(self.pos)) {
                    self.roam.next = self.roam.plan;
                    return self.leap(to, None);
                }
                self.set(Sit);
                self.roam.plan = Idle(left - dt);
                self.roam.look -= dt;
                if self.roam.look < 0. {
                    self.roam.look = self.roam.between(1.2, 3.5);
                    self.dir = self.roam.pick(&[1, 3]);
                }
                let far = (cur.0 - self.pos.0).hypot(cur.1 - self.pos.1);
                let visible = holds(area, cur);
                // mientras se escribe, el puntero quieto está en medio del texto
                if still > 2. && self.roam.fresh && self.roam.hunt_wait < 0. && self.since_key > 5. && visible && (70.0..900.).contains(&far) && !self.aloft() {
                    self.roam.mind.start(Want::Hunt);
                    self.roam.plan = Plan::Notice;
                    self.set(Notice);
                    self.face(cur.0);
                } else if left < 0. {
                    self.roam.plan = self.choose(cur, area);
                    self.claim();
                    self.come_down();
                }
            }
            Go { spot, to, then } => {
                let to = match spot {
                    None => to,
                    Some((id, at)) => match self.roam.spots.iter().find(|s| s.id == id) {
                        Some(s) => (s.left + (s.right - s.left) * at, s.y - FEET),
                        None => return self.roam.plan = Idle(1.),
                    },
                };
                let (dx, dy) = (to.0 - self.pos.0, to.1 - self.pos.1);
                let dist = dx.hypot(dy);
                let onto = spot.map(|s| s.0);
                if onto != self.roam.on {
                    self.roam.next = self.roam.plan;
                    if onto.is_some() && dist < LEAP_REACH { return self.leap(to, onto) }
                    if self.roam.on.is_some() {
                        let k = (100. / dist.max(1.)).min(1.);
                        return self.leap(self.landing((self.pos.0 + dx * k, self.pos.1 + dy * k)), None);
                    }
                }
                if dist > 0.5 {
                    if self.walk(to, (dist * 0.4).clamp(90., 190.), dt) { self.set(Walk) }
                    return;
                }
                if then == Leap {
                    self.roam.next = Peek(0.);
                    return self.leap((self.pos.0, area.3 + HIDDEN), None);
                }
                self.roam.plan = match then {
                    Sleep => Nap(self.roam.between(40., 80.)),
                    Sit => Idle(self.roam.between(3., 7.)),
                    _ => Act,
                };
                let right = self.body.seat > 0.;
                if then == Munch { self.dir = if right { 4 } else { 0 } } else if then == Hungry { self.dir = if right { 3 } else { 1 } }
                if self.dir % 2 == 0 && !matches!(then, Sniff | Munch) { self.dir = self.roam.pick(&[1, 3]) }
                self.set(then);
            }
            Act => {
                let time = if self.anim == Chase { 2.4 } else { dur };
                if self.t < time && matches!(self.anim, Groom | Hunt | Chase | Yawn | Sniff | Topple | Offer | Munch | Hungry) {
                    if self.anim == Chase { self.dir = (self.t * 7.) as u8 % 8 }
                    return;
                }
                if self.anim == Munch {
                    self.home.eat();
                    self.body.sated();
                }
                self.face(cur.0);
                if self.anim == Yawn { return self.roam.plan = Nap(self.roam.between(40., 80.)) }
                self.roam.plan = Idle(self.roam.between(2., 5.));
                self.set(Sit);
            }
            Plan::Leap { from, to, k, onto } => {
                let far = (to.0 - from.0).hypot(to.1 - from.1) / LONG_LEAP;
                let k = (k + dt / (LEAP_TIME * far.sqrt().max(1.))).min(1.);
                let lift = if self.hop(self.home.house).is_some() { 4. * HOP * k * (1. - k) } else { 0. };
                self.pos = (from.0 + (to.0 - from.0) * k, from.1 + (to.1 - from.1) * if far > 1. { k * k } else { k } - lift);
                self.set(Leap);
                self.roam.plan = Plan::Leap { from, to, k, onto };
                if k == 1. {
                    self.roam.on = onto;
                    self.roam.plan = self.roam.next;
                    self.come_down();
                }
            }
            Nap(left) => {
                self.set(Sleep);
                self.roam.plan = Nap(left - dt);
                // si acompaña al puntero, duerme hasta que este se mueva
                if left < 0. && self.free {
                    self.roam.plan = Idle(2.);
                    self.set(Stretch);
                }
            }
            Plan::Notice => {
                if still < 0.1 { return self.caught(cur) }
                self.set(Notice);
                if self.t >= dur { self.roam.plan = Creep(0.) }
            }
            Creep(spent) => {
                let to = self.beside(cur, area);
                let (dx, dy) = (to.0 - self.pos.0, to.1 - self.pos.1);
                let dist = dx.hypot(dy);
                if still < 0.1 { return self.caught(cur) }
                if spent > 25. {
                    self.end_hunt();
                    return self.roam.plan = Idle(2.);
                }
                self.roam.plan = Creep(spent + dt);
                (self.roam.on, self.roam.corner) = (None, None);
                if dist > 280. {
                    self.go(to, 190., dt);
                    self.set(Walk);
                } else if dist > 95. {
                    self.set(Stalk);
                    // se detiene a ratos, sin apartar la vista
                    if spent % 1.5 < 1. { self.go(to, 60., dt) } else { self.t -= dt }
                } else {
                    self.head(cur.0 - self.pos.0, cur.1 - self.pos.1);
                    self.set(Wiggle);
                    self.roam.plan = Plan::Wiggle;
                }
            }
            Plan::Wiggle => {
                if still < 0.1 { return self.caught(cur) }
                self.set(Wiggle);
                if self.t > 1.2 {
                    self.roam.next = Play(self.roam.pick(&[3, 4, 5]));
                    let to = self.beside(cur, area);
                    self.leap(to, None);
                }
            }
            Play(left) => {
                let to = self.beside(cur, area);
                if (to.0 - self.pos.0).hypot(to.1 - self.pos.1) > 45. { return self.caught(cur) }
                if left == 0 {
                    self.end_hunt();
                    self.roam.plan = Act;
                    let then = self.roam.pick(&[Purr, Groom, Sit]);
                    return self.set(then);
                }
                self.roam.plan = Play(left - 1);
                let paw = if left == 1 { SwatBoth } else { self.roam.pick(&[SwatL, SwatR]) };
                self.set(paw);
                (self.t, self.cue) = (0., Some(paw));
                self.face(cur.0);
            }
            Feign(left) => {
                if self.t < if self.anim == Sit { 1. } else { dur } { return }
                if left == 0 { return self.roam.plan = Idle(0.) }
                self.roam.plan = Feign(left - 1);
                // se lame, huele el suelo, bosteza o mira una mariposa que no existe
                let act = self.roam.pick(&[Groom, Sniff, Yawn, Hunt]);
                self.set(act);
                (self.t, self.dir) = (0., self.away_from(cur));
            }
            Pursue(left) => {
                (self.roam.on, self.roam.corner) = (None, None);
                // corre hacia donde va a estar, no hacia donde está
                let ahead = |c: f32, v: f32| c + (v * 0.2).clamp(-120., 120.);
                let to = self.beside((ahead(cur.0, self.roam.speed.0), ahead(cur.1, self.roam.speed.1)), area);
                let dist = (to.0 - self.pos.0).hypot(to.1 - self.pos.1);
                if dist < 12. { return self.roam.plan = Play(3) }
                if left < 0. {
                    self.roam.hunt_wait = self.roam.between(8., 20.);
                    return self.roam.plan = Idle(3.);
                }
                self.roam.plan = Pursue(left - dt);
                self.go(to, (dist * 5.).clamp(200., 620.), dt);
                self.set(Run);
            }
            Follow(left) => {
                (self.roam.on, self.roam.corner) = (None, None);
                self.roam.plan = Follow(left - dt);
                // ya se sentó a su lado: si el puntero se va, no va detrás
                let gone = self.anim == Sit && (cur.0 - self.pos.0).hypot(cur.1 - self.pos.1) > 150.;
                if left < 0. || gone {
                    self.roam.follow_wait = self.roam.between(240., 600.);
                    return self.roam.plan = Idle(self.roam.between(2., 6.));
                }
                let dist = self.toward(cur, area, dt, if self.anim == Sit { 60. } else { 4. }, 480.);
                if dist.is_none() {
                    if self.anim != Sit { self.face(cur.0) }
                    self.set(Sit);
                }
            }
            Gift(spent) => {
                (self.roam.on, self.roam.corner) = (None, None);
                self.roam.plan = Gift(spent + dt);
                if spent > 20. { return self.roam.plan = Idle(2.) }
                if self.toward(cur, area, dt, 4., 210.).is_some() { return }
                self.roam.plan = Act;
                self.face(cur.0);
                self.set(Offer);
            }
            Zoom(left, to) => {
                (self.roam.on, self.roam.corner) = (None, None);
                let to = self.clear(to);
                self.go(self.home.house.map_or(to, |h| h.around(self.pos, to)), 560., dt);
                self.set(Run);
                if (to.0 - self.pos.0).hypot(to.1 - self.pos.1) > 4. { return }
                // de un lado a otro de la pantalla
                let middle = (area.0 + area.2) / 2.;
                let x = if self.pos.0 < middle { self.roam.between(middle + 100., area.2 - 60.) } else { self.roam.between(area.0 + 60., middle - 100.) };
                let y = self.pos.1 + self.roam.between(-120., 120.);
                self.roam.plan = if left == 0 { Idle(4.) } else { Zoom(left - 1, inside((x, y), area)) };
            }
            Plan::Together => {}
            Plan::Unwrap(done) => {
                let Some(gift) = &mut self.home.present else { return self.roam.plan = Idle(1.) };
                if done == 0 {
                    let to = (gift.pos.0 - 34. * self.body.stature, gift.pos.1 - FEET);
                    let dist = (to.0 - self.pos.0).hypot(to.1 - self.pos.1);
                    if dist > 0.5 {
                        if self.walk(to, (dist * 0.6).clamp(90., 240.), dt) { self.set(Walk) }
                        return;
                    }
                } else if self.t < dur {
                    return;
                } else if done == 2 {
                    gift.stage = 1;
                } else if self.anim == Munch {
                    gift.stage = 2;
                }
                // si algo lo interrumpió, la caja ya estaba abierta
                let next = if done == 0 && gift.stage > 0 { 2 } else { done };
                let Some(&act) = gift.plays().get(next) else {
                    self.home.present = None;
                    self.roam.plan = Idle(2.);
                    return self.set(Sit);
                };
                self.roam.plan = Plan::Unwrap(next + 1);
                self.dir = if matches!(act, Sniff | Munch) { 0 } else { 1 };
                self.set(act);
                (self.t, self.cue) = (0., Some(act));
            }
            Plan::Depart(edge, false) => {
                let at = edge.fraction(self.pos, area);
                let mut to = self.clear(inside(edge.point(at, -40., area), area));
                if edge == Edge::Bottom { to = self.beside_house(to.0, area) }
                self.roam.next = self.roam.plan;
                let (dx, dy) = (to.0 - self.pos.0, to.1 - self.pos.1);
                let dist = dx.hypot(dy);
                if self.roam.on.is_some() {
                    let k = (100. / dist.max(1.)).min(1.);
                    return self.leap(self.landing((self.pos.0 + dx * k, self.pos.1 + dy * k)), None);
                }
                if dist > 0.5 {
                    if self.walk(to, (dist * 0.4).clamp(90., 190.), dt) { self.set(Walk) }
                    return;
                }
                self.roam.plan = Plan::Depart(edge, true);
                if edge == Edge::Bottom {
                    self.roam.next = self.roam.plan;
                    self.leap((self.pos.0, area.3 + OUT), None);
                }
            }
            Plan::Depart(edge, true) => {
                let at = edge.fraction(self.pos, area);
                let to = edge.point(at, OUT, area);
                if (to.0 - self.pos.0).hypot(to.1 - self.pos.1) < 0.5 {
                    self.left = Some((edge, at));
                    self.roam.plan = Idle(1.);
                    return;
                }
                self.go(to, 150., dt);
                self.set(Walk);
            }
            Enter(cell) => {
                let Some((piece, to)) = self.home.house.and_then(|h| Some((h.piece(cell)?, h.stand(cell)?))) else { return self.roam.plan = Idle(1.) };
                let dist = (to.0 - self.pos.0).hypot(to.1 - self.pos.1);
                if dist > 0.5 {
                    if self.walk(to, (dist * 0.4).clamp(90., 190.), dt) { self.set(Walk) }
                    return;
                }
                let r = &mut self.roam;
                let time = match piece {
                    Post => 4.,
                    Lamp => 2.5,
                    Carton => 14.,
                    Tower | Window => r.between(12., 25.),
                    Hammock => r.between(45., 90.),
                    Tank => 3. * TAP,
                    Plant => 7.,
                    Frame => 5.,
                    Shelf => 8.,
                };
                r.mind.settle(piece);
                r.plan = Plan::Use(cell, piece, 0., time);
                self.dir = if matches!(piece, Post | Lamp | Tank | Frame | Shelf) { 1 } else if piece == Plant { 0 } else { r.pick(&[1, 3]) };
            }
            Plan::Use(cell, piece, t, end) => {
                let Some(to) = self.home.house.filter(|h| h.piece(cell) == Some(piece)).and_then(|h| h.stand(cell)) else {
                    // se la quitaron de debajo
                    self.roam.next = Idle(1.);
                    let to = self.home.house.map_or(inside((self.pos.0, self.pos.1 + 40.), area), |h| h.ground(self.pos.0));
                    return self.leap(to, None);
                };
                let hit = match piece {
                    Lamp | Frame => t == 0.,
                    Plant => t >= 2.4 && t - dt < 2.4,
                    Tank => (t / TAP) as u32 != ((t - dt).max(0.) / TAP) as u32,
                    _ => false,
                };
                let paws = piece == Post || hit;
                self.roam.plan = Plan::Use(cell, piece, t + if paws { SwatL.timing().1 } else { dt }, end);
                if t > end { return self.leave(cell) }
                self.pos = to;
                match piece {
                    Post => {
                        self.set(if self.anim == SwatL { SwatR } else { SwatL });
                        self.dir = 1;
                        // un solo sonido para todos los arañazos
                        if t > 0. { self.cue = None }
                    }
                    _ if hit => {
                        self.dir = 1;
                        self.set(SwatR);
                        let Some(h) = &mut self.home.house else { return };
                        match piece {
                            Lamp => h.flipped = !h.flipped,
                            Frame => h.crooked[cell] = !h.crooked[cell],
                            _ => {}
                        }
                    }
                    Plant if t < 2.4 => self.set(Sniff),
                    // disimula después de darle a las hojas
                    Plant => self.set(Groom),
                    Tank | Frame | Shelf => {
                        self.dir = 1;
                        self.set(Sit);
                    }
                    Hammock => self.set(Sleep),
                    // escondido, sube a asomarse y vuelve a bajar
                    Carton => {
                        let k = t % 5.5;
                        let up = ((k - 1.6) / 0.25).min((5.3 - k) / 0.2).clamp(0., 1.);
                        self.pos.1 -= PEEK_OUT * up;
                        self.set(if up > 0. { Sit } else { Sleep });
                    }
                    Window if t % 9. > 5.6 => self.set(Hunt),
                    Tower if t % 11. > 8. => self.set(Groom),
                    _ => {
                        self.set(Sit);
                        if (t / 2.6) as u32 != ((t - dt) / 2.6) as u32 { self.dir = 4 - self.dir }
                    }
                }
            }
            Fetch(spent, hits) => {
                let floor = self.home.room.3;
                let walls = (self.home.room.0 + 30., self.home.room.2 - 30.);
                let Some(ball) = &mut self.home.ball else { return self.roam.plan = Idle(1.) };
                self.roam.plan = Fetch(spent + dt, hits);
                if hits == 0 || spent > 20. {
                    self.roam.plan = Act;
                    let then = self.roam.pick(&[Purr, Groom, Sit]);
                    return self.set(then);
                }
                if ball.held {
                    let x = ball.pos.0;
                    self.face(x);
                    return self.set(Sit);
                }
                let x = ball.pos.0;
                let side = if self.pos.0 < x { -23. } else { 23. };
                let to = ((x + ball.vel.0 * 0.15 + side).clamp(walls.0, walls.1.max(walls.0)), floor - FEET);
                let dist = (to.0 - self.pos.0).hypot(to.1 - self.pos.1);
                let (away, grounded) = (x - self.pos.0, (self.pos.1 - to.1).abs() < 8.);
                // viene hacia él o le cae encima, o la tiene el otro: la espera sin darle la espalda
                let coming = away.abs() < 120. && ball.vel.0 * away < -30. * away.abs();
                let wait = self.body.waits || ball.being_hit() && away.abs() < 60. || coming || away.abs() < 34.;
                if away.abs() < 34. && grounded && floor - ball.pos.1 < 28. && !ball.being_hit() && !self.body.waits {
                    let r = &mut self.roam;
                    let vel = (r.between(260., 620.) * (x - self.pos.0).signum(), -r.between(180., 520.));
                    ball.push(vel);
                    r.plan = Fetch(spent, hits - 1);
                    let paw = if hits == 1 { SwatBoth } else { r.pick(&[SwatL, SwatR]) };
                    self.set(paw);
                    (self.t, self.cue) = (0., Some(paw));
                    return self.face(x);
                }
                if dist < 6. || wait && grounded {
                    self.set(Sit);
                    return self.face(x);
                }
                let speed = (dist * 5.).clamp(160., 620.);
                self.go(to, speed, dt);
                self.set(if speed > 300. { Run } else { Walk });
            }
            Peek(t) => {
                let (old, t) = (t, t + dt);
                self.set(Sit);
                self.roam.plan = Peek(t);
                // cada asomada dura 2,8 s: escondido, sube, mira y baja
                let up = |t: f32| ((t - 0.7) / 0.3).min((2.5 - t) / 0.25).clamp(0., 1.);
                if old < 2.8 && t >= 2.8 {
                    // cambia de sitio mientras no se le ve
                    let step = self.roam.between(140., 320.);
                    let left = self.pos.0 - step > area.0 + 60. && (self.roam.dice() < 0.5 || self.pos.0 + step > area.2 - 60.);
                    self.pos.0 += if left { -step } else { step };
                    self.dir = if left { 1 } else { 3 };
                }
                self.pos.1 = area.3 + HIDDEN + (PEEKING - HIDDEN) * up(t % 2.8);
                if t > 4.8 {
                    self.roam.next = Idle(3.);
                    self.leap(self.clear((self.pos.0, area.3 - 100.)), None);
                }
            }
        }
    }

    /// Deja la pieza con un saltito hacia el centro de la casa.
    fn leave(&mut self, cell: usize) {
        self.roam.next = Idle(self.roam.between(1., 3.));
        let Some(h) = self.home.house else { return self.roam.plan = self.roam.next };
        let c = h.center(cell);
        let to = (c.0 + if c.0 < h.at.0 { 40. } else { -40. }, h.level(cell / COLS));
        self.leap(to, None);
    }

    fn clear(&self, p: Point) -> Point { self.home.house.map_or(p, |h| h.clear(p)) }

    /// Dónde caer al bajar de una ventana: si toca delante de la casa, baja recto.
    fn landing(&self, p: Point) -> Point { if self.clear(p) == p { p } else { self.clear((self.pos.0, p.1)) } }

    /// Un paso hacia el lado del puntero, sin taparlo; `None` si ya está a menos de `near`.
    fn toward(&mut self, cur: Point, area: Area, dt: f32, near: f32, top: f32) -> Option<f32> {
        let (left, right) = (cur.0 - 80. > area.0, cur.0 + 80. < area.2);
        // junto a un borde solo queda un lado: el segundo gato se pone detrás del primero
        let far = if self.body.seat > 0. && !(left && right) { 88. } else { 44. };
        let side = if self.keeps_left(cur) && left || !right { -far } else { far };
        let to = inside((cur.0 + side, cur.1 + 14.), area);
        let dist = (to.0 - self.pos.0).hypot(to.1 - self.pos.1);
        if dist < near { return None }
        let speed = (dist * 2.).clamp(80., top);
        self.go(self.home.house.map_or(to, |h| h.around(self.pos, to)), speed, dt);
        self.set(if let Gift(_) = self.roam.plan { Bring } else if speed > 300. { Run } else { Walk });
        Some(dist)
    }

    /// El puntero se movió: lo descubrieron. Se sienta, mira hacia otro lado y disimula.
    fn caught(&mut self, cur: Point) {
        self.end_hunt();
        let r = &mut self.roam;
        r.aloof = r.between(40., 90.);
        r.follow_wait = r.follow_wait.max(r.aloof);
        r.plan = Feign(r.pick(&[1, 2, 2]));
        // delante de la casa no hay suelo: primero baja
        if let Some(to) = self.home.house.and_then(|h| h.below(self.pos)) {
            self.roam.next = self.roam.plan;
            return self.leap(to, None);
        }
        self.set(Sit);
        (self.t, self.dir) = (0., self.away_from(cur));
    }

    /// De frente al usuario, pero sin mirar al puntero.
    fn away_from(&self, cur: Point) -> u8 { if cur.0 > self.pos.0 { 3 } else { 1 } }

    /// Punto junto al borde de abajo desde el que saltar bajo la pantalla, que no quede delante de la casa.
    fn beside_house(&self, x: f32, area: Area) -> Point {
        let mut x = x.clamp(area.0 + 60., area.2 - 60.);
        if let Some(h) = self.home.house.filter(|h| (x - h.at.0).abs() < HALF + 60.) {
            x = h.at.0 + if h.at.0 < (area.0 + area.2) / 2. { HALF + 60. } else { -HALF - 60. };
        }
        (x, area.3 - 70.)
    }

    fn choose(&mut self, cur: Point, area: Area) -> Plan {
        let vacant = self.home.house.map_or(vec![], |h| h.vacant(self.who()));
        let r = &mut self.roam;
        let now = Now {
            windows: !r.spots.is_empty(),
            company: holds(area, cur) && self.since_key > 5. && r.still < 60. && r.aloof < 0.,
            follow: r.follow_wait < 0.,
            ball: self.home.ball.as_ref().is_some_and(|b| !b.held),
            house: !vacant.is_empty(),
            visit: r.visit_wait < 0. && self.exits.contains(&true),
        };
        let mut random = r.random;
        let want = r.mind.choose(&now, || { random = shuffle(random); fraction(random) });
        r.random = random;
        if want == Want::Nap && let Some(plan) = self.bed_plan() { return plan }
        let r = &mut self.roam;
        let spot = |r: &mut Roam| {
            let ids: Vec<isize> = r.spots.iter().map(|s| s.id).collect();
            (!ids.is_empty()).then(|| (r.pick(&ids), r.between(0., 1.)))
        };
        match want {
            Want::Explore => Go { spot: spot(r), to: (0., 0.), then: r.pick(&[Sniff, Sniff, SwatBoth, Groom, Sit]) },
            Want::Topple => Go { spot: spot(r), to: (0., 0.), then: Topple },
            Want::Nap => match spot(r) {
                Some(s) => Go { spot: Some(s), to: (0., 0.), then: Sleep },
                None => {
                    self.set(Yawn);
                    Act
                }
            },
            Want::House => {
                let dice = r.dice();
                Enter(r.mind.corner(&vacant, dice))
            }
            Want::Ball => Fetch(0., r.pick(&[3, 4, 5])),
            Want::Follow => {
                let time = r.between(8., 18.);
                // sentado parecería que ya llegó
                self.set(Walk);
                Follow(time)
            }
            Want::Gift => Gift(0.),
            Want::Visit => {
                let ways: Vec<Edge> = Edge::ALL.into_iter().filter(|e| self.exits[*e as usize]).collect();
                Plan::Depart(r.pick(&ways), false)
            }
            Want::Zoom => Zoom(r.pick(&[3, 4, 5]), self.pos),
            Want::Peek => {
                let to = self.beside_house(self.pos.0, area);
                Go { spot: None, to, then: Leap }
            }
            Want::Amuse => {
                let play = r.pick(&[Groom, Hunt, Chase]);
                self.set(play);
                Act
            }
            Want::Stroll | Want::Hunt => {
                let height = area.3 - area.1;
                let mut to = cur;
                // de paseo no va adonde está el puntero: parecería que lo sigue
                for _ in 0..8 {
                    to = (r.between(area.0 + 60., area.2 - 60.), r.between(area.1 + height * 0.35, area.3 - 60.));
                    if (to.0 - cur.0).hypot(to.1 - cur.1) > 300. { break }
                }
                let then = r.pick(&[Sniff, Hunt, Chase, Sit]);
                Go { spot: None, to: self.clear(inside(to, area)), then }
            }
        }
    }
}

/// Caja en la que se está metido si se está en `p`.
fn boxed(house: Option<House>, p: Point) -> Option<usize> {
    let h = house?;
    (0..CELLS).find(|c| h.piece(*c) == Some(Carton) && h.stand(*c).is_some_and(|s| (s.0 - p.0).abs() < 0.5 && (-0.5..PEEK_OUT + 0.5).contains(&(s.1 - p.1))))
}

fn shuffle(mut x: u32) -> u32 {
    x ^= x << 13;
    x ^= x >> 17;
    x ^ x << 5
}

/// De 0 a 1, sin llegar a 1.
fn fraction(x: u32) -> f32 { (x >> 8) as f32 / (1 << 24) as f32 }

fn holds(a: Area, p: Point) -> bool { (a.0..a.2).contains(&p.0) && (a.1..a.3).contains(&p.1) }

pub(super) fn inside(p: Point, a: Area) -> Point {
    (p.0.clamp(a.0 + 30., (a.2 - 30.).max(a.0 + 30.)), p.1.clamp(a.1 + 30., (a.3 - 36.).max(a.1 + 30.)))
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    const AREA: Area = (0., 0., 1920., 1080.);
    const DT: f32 = 1. / 60.;
    const BAR: Spot = Spot { id: 1, left: 30., right: 1890., y: 1040. };
    const WINDOW: Spot = Spot { id: 2, left: 500., right: 1200., y: 300. };

    fn cat() -> Brain {
        let mut b = Brain::new((900., 700.));
        b.set_free(true, 7);
        b
    }

    /// Sale entero por cada lado y, en un equipo con otra pantalla, entra por el contrario a la misma altura.
    #[test]
    fn crosses_every_edge() {
        let other: Area = (0., 0., 1366., 768.);
        for edge in Edge::ALL {
            for on in [None, Some(WINDOW.id)] {
                for house in [false, true] {
                    let mut b = cat();
                    if house { b.home.house = Some(House::new((400., 1040.), crate::settings::get().design, (0., 0., 1920., 1040.))) }
                    b.see(vec![WINDOW, BAR], AREA);
                    if on.is_some() { (b.pos, b.roam.on) = ((900., WINDOW.y - FEET), on) }
                    b.exits[edge as usize] = true;
                    b.depart();
                    let mut secs = 0.;
                    while b.left.is_none() {
                        let old = b.pos;
                        b.step(DT, (300., 300.), AREA);
                        steps(&b, old);
                        secs += DT;
                        assert!(secs < 30., "{edge:?} {:?} {:?}", b.pos, b.roam.plan);
                    }
                    let (side, at) = b.left.take().unwrap();
                    assert!(side == edge && !holds((-48., -48., 1968., 1128.), b.pos), "{edge:?} {:?}", b.pos);

                    let mut b = Brain::new((0., 0.));
                    b.set_free(true, 3);
                    let shelf = Spot { id: 5, left: 200., right: 1300., y: 400. };
                    b.see(vec![shelf], other);
                    b.arrive(edge.opposite(), at, other);
                    let start = edge.opposite().fraction(b.pos, other);
                    assert!((start - at).abs() < 0.1 && !holds((-48., -48., 1414., 816.), b.pos), "{edge:?} {at} {:?}", b.pos);
                    for _ in 0..(1.8 / DT) as u32 {
                        let old = b.pos;
                        b.step(DT, (300., 300.), other);
                        steps(&b, old);
                        assert!((b.pos.0 - old.0).hypot(b.pos.1 - old.1) < 60., "salto en {:?}", b.roam.plan);
                    }
                    assert!(holds(other, b.pos), "{edge:?} {:?}", b.pos);
                    if edge == Edge::Bottom { assert_eq!((b.pos.1, b.roam.on), (400. - FEET, Some(5))) }
                }
            }
        }
    }

    /// Solo se va de visita si hay adónde ir, y no nada más llegar.
    #[test]
    fn visits_now_and_then() {
        for exits in [[false; 4], [false, false, true, false]] {
            let mut b = cat();
            b.exits = exits;
            let mut when = None;
            for i in 0..(1200. / DT) as u32 {
                b.step(DT, (300., 300.), AREA);
                if b.left.take().is_some() { when = Some(i as f32 * DT); break }
            }
            assert_eq!(when.is_some(), exits[2], "{when:?}");
            assert!(when.is_none_or(|t| t > 60.));
        }
    }

    #[test]
    fn keeps_you_company_from_afar() {
        let mut b = cat();
        b.roam.plan = Idle(0.);
        for _ in 0..200 {
            b.roam.plan = b.choose((300., 300.), AREA);
            if matches!(b.roam.plan, Follow(_)) { break }
            (b.roam.follow_wait, b.roam.aloof, b.anim) = (-1., -1., Sit);
        }
        for _ in 0..(6. / DT) as u32 { tick(&mut b, (300., 300.)) }
        assert!(matches!(b.roam.plan, Follow(_)) && b.anim == Sit && (b.pos.0 - 300.).hypot(b.pos.1 - 300.) < 100., "{:?} {:?}", b.pos, b.roam.plan);
    }

    thread_local! { static STUCK: std::cell::Cell<[(u32, f32); 2]> = const { std::cell::Cell::new([(0, 0.); 2]) } }

    /// Si se desplaza, mueve las patas; en una pieza de la casa solo se acomoda. `old`: dónde estaba en el cuadro anterior.
    pub(in crate::brain) fn steps(b: &Brain, old: Point) {
        let moved = (b.pos.0 - old.0).hypot(b.pos.1 - old.1) > 0.3 && b.anim != Leap && !matches!(b.roam.plan, Plan::Leap { .. } | Peek(_) | Plan::Use(..));
        let mut all = STUCK.get();
        let (frame, time) = &mut all[b.who()];
        *time = if moved && *frame == b.frame() { *time + DT } else { 0. };
        *frame = b.frame();
        assert!(!moved || matches!(b.anim, Walk | Run | Carry | Stalk | Bring), "se desliza: {:?} {:?}", b.anim, b.roam.plan);
        assert!(*time < 0.15, "no mueve las patas: {:?} {:?}", b.anim, b.roam.plan);
        STUCK.set(all);
    }

    /// Lo acompaña a cualquier paso, con y sin modo libre, también al que separa andar de correr.
    #[test]
    fn walks_at_any_pace() {
        for speed in (40..700).step_by(10) {
            for (free, carrying) in [(true, false), (false, false), (false, true)] {
                let mut b = Brain::new((100., 500.));
                b.set_free(free, 7);
                (b.roam.plan, b.anim) = (if free { Follow(9.) } else { Idle(1.) }, Walk);
                for i in 0..(2. / DT) as u32 {
                    let old = b.pos;
                    b.carrying = carrying;
                    b.step(DT, (200. + speed as f32 * i as f32 * DT, 500.), AREA);
                    steps(&b, old);
                }
            }
        }
    }

    #[test]
    fn opens_its_presents() {
        for kind in 0..home::PRESENTS {
            for (free, housed) in [(true, false), (false, false), (true, true)] {
                let mut b = Brain::new((900., 700.));
                b.set_free(free, 7);
                b.home.bowl = Some((1010., 1038.));
                if housed { b.home.house = Some(house::tests::furnished((900., 1040.))) }
                b.home.deliver(b.pos, (0., 0., 1920., 1040.), kind);
                let at = b.home.present.as_ref().unwrap().pos;
                assert!((at.0 - 1010.).abs() > 100. && (!housed || (at.0 - 900.).abs() > HALF));
                let (mut secs, mut stages) = (0., vec![0]);
                while let Some(g) = &b.home.present {
                    if g.stage != stages[stages.len() - 1] {
                        stages.push(g.stage);
                        assert!((b.pos.0 - at.0).abs() < 40., "lo abre de lejos");
                    }
                    tick(&mut b, (860., 690.));
                    secs += DT;
                    assert!(secs < 90., "no lo abre: {:?} {:?}", b.roam.plan, b.anim);
                }
                assert_eq!(stages.len(), if kind == 0 { 3 } else { 2 });
                for _ in 0..60 { tick(&mut b, (860., 690.)) }
                assert!(!b.unwrapping());
            }
        }
        // el segundo gato no abre los del primero
        let mut b = Brain::new((900., 700.));
        b.set_free(true, 7);
        b.body.seat = 13.;
        b.home.deliver(b.pos, AREA, 0);
        for _ in 0..3600 { tick(&mut b, (300., 300.)); assert!(!b.unwrapping()) }
    }

    /// Avanza un cuadro y comprueba que no se teletransporta ni sale de la pantalla.
    fn tick(b: &mut Brain, cur: Point) {
        let (old, boxed) = (b.pos, b.hidden_in(b.home.house));
        b.home.step(DT);
        b.step(DT, cur, AREA);
        // en la caja solo se entra y se sale saltando por encima del borde
        assert!(boxed == b.hidden_in(b.home.house) || matches!(b.roam.plan, Plan::Leap { .. }), "{boxed:?} {:?}", b.roam.plan);
        steps(b, old);
        let moved = (b.pos.0 - old.0).hypot(b.pos.1 - old.1);
        // solo cambia de sitio de golpe cuando está escondido
        // acompañando al puntero corre más
        let hidden = !b.free || matches!(b.roam.plan, Peek(_)) && old.1 > 1080. + HIDDEN - 1.;
        assert!(moved <= 640. * DT || hidden, "salto de {moved} en {:?}", b.roam.plan);
        let floor = if matches!(b.roam.plan, Peek(_) | Plan::Leap { .. }) { 1080. + HIDDEN + 1. } else { 1080. };
        assert!((0.0..1920.).contains(&b.pos.0) && (20.0..floor).contains(&b.pos.1), "fuera: {:?} {:?}", b.pos, b.roam.plan);
    }

    #[test]
    fn lives_on_its_own_for_an_hour() {
        let mut b = cat();
        b.home.room = (0., 0., 1920., 1040.);
        (b.home.ball, b.home.bed, b.home.bowl, b.home.food) = (Some(home::Ball::new((900., 100.))), Some((1800., 1010.)), Some((1650., 1010.)), 1);
        let (mut fetched, mut in_bed) = (false, false);
        let mut seen = std::collections::HashSet::new();
        let (mut cur, mut with_you, mut peeked, mut meows) = ((300., 300.), 0., false, 0);
        for i in 0..(3600. / DT) as u32 {
            let secs = i as f32 * DT;
            if i % 60 == 0 {
                // la ventana aparece y desaparece cada dos minutos
                let mut spots = vec![BAR];
                if (secs / 120.) as u32 % 2 == 0 { spots.push(WINDOW) }
                b.see(spots, AREA);
            }
            // el puntero cambia de sitio cada 50 s
            if i % 3000 < 60 { cur = (300. + (secs * 7.) % 1200., 300. + (secs * 3.) % 500.) }
            tick(&mut b, cur);
            seen.insert(b.anim);
            meows += (b.cue.take() == Some(Meow)) as u32;
            if matches!(b.roam.plan, Follow(_)) { with_you += DT }
            peeked |= matches!(b.roam.plan, Peek(_));
            fetched |= matches!(b.roam.plan, Fetch(..));
            in_bed |= b.anim == Sleep && b.pos == (1800., 980.);
        }
        for a in [Sit, Walk, Leap, Sniff, Notice, Stalk, Wiggle, SwatL, SwatR, SwatBoth, Run, Groom, Hunt, Chase, Sleep, Stretch, Purr, Topple, Bring, Offer, Munch, Hungry] {
            assert!(seen.contains(&a), "nunca hizo {a:?}");
        }
        assert!(peeked && fetched && in_bed, "{peeked} {fetched} {in_bed}");
        // lo acompaña muy de vez en cuando: menos de cinco minutos en una hora
        assert!((5.0..300.).contains(&with_you), "{with_you}");
        assert!((10..36).contains(&meows), "{meows} maullidos");
    }

    /// Está parado sobre un suelo de la casa, en una pieza o en la cama; nunca en el aire.
    pub(in crate::brain) fn stands_well(b: &Brain, house: Option<House>, bed: Option<Point>) -> bool {
        let Some(h) = house.filter(|h| b.roam.on.is_none() && h.aloft(b.pos)) else { return true };
        if matches!(b.roam.plan, Plan::Leap { .. } | Follow(_) | Gift(_) | Pursue(_) | Creep(_) | Plan::Wiggle | Play(_) | Plan::Notice) || b.anim == Walk { return true }
        let on_piece = (0..CELLS).filter_map(|c| h.stand(c)).any(|s| (s.0 - b.pos.0).abs() < 1. && (-1.0..PEEK_OUT + 1.).contains(&(s.1 - b.pos.1)));
        let on_floor = (0..h.design.floors).any(|f| (h.surface(f) - FEET - b.pos.1).abs() < 5.);
        on_piece || on_floor || b.body.cushion(bed).is_some_and(|c| (c.0 - b.pos.0).hypot(c.1 - b.pos.1) < 1.)
    }

    #[test]
    fn enjoys_its_house() {
        let (mut used, mut straight) = (std::collections::HashMap::new(), false);
        for seed in 0..6 {
            // la cama y el plato, arriba
            let bed = (seed % 2 == 1).then_some((860., 914.));
            let mut b = cat();
            b.roam.random ^= seed * 7919;
            b.home.room = (0., 0., 1920., 1040.);
            b.home.house = Some(house::tests::furnished((900., 1040.)));
            (b.home.bed, b.home.bowl, b.home.food) = (bed, Some((980., 928.)), 3);
            let (mut inside, mut flips, mut ate, mut in_bed) = (0., 0, false, false);
            let (mut cur, mut lamp, mut floating) = ((300., 300.), false, 0.);
            let mut frames = (false, false);
            for i in 0..(3 * 3600 * 60) {
                if i % 60 == 0 { b.see(vec![BAR, WINDOW], AREA) }
                if i % 3000 < 60 { cur = (300. + (i / 9) as f32 % 1200., 300. + (i / 20) as f32 % 600.) }
                tick(&mut b, cur);
                // jugar con el puntero delante de la casa puede dejarlo en el aire un momento
                floating = if stands_well(&b, b.home.house, b.home.bed) { 0. } else { floating + DT };
                assert!(floating < 3.5, "flota en {:?}: {:?} {:?}", b.pos, b.roam.plan, b.anim);
                if let Plan::Use(_, p, ..) = b.roam.plan { *used.entry(p).or_insert(0.) += DT; inside += DT }
                let h = b.home.house.unwrap();
                if h.crooked[9] { frames.0 = true } else { frames.1 |= frames.0 }
                if h.flipped != lamp { lamp = h.flipped; flips += 1 }
                ate |= b.anim == Munch && b.aloft();
                in_bed |= b.anim == Sleep && bed.is_some_and(|p| b.pos == (p.0, p.1 - FEET));
                if matches!(b.roam.plan, Go { .. } | Enter(_)) && !h.holds(b.pos) { assert!(!h.aloft(b.pos)) }
            }
            assert!(flips > 1 && ate && in_bed == bed.is_some(), "{flips} {ate} {in_bed}");
            straight |= frames.1;
            // también sale: la casa no lo es todo
            assert!((900.0..7000.).contains(&inside), "{inside}");
        }
        for p in Piece::ALL { assert!(used.get(&p).is_some_and(|t| *t > 5.), "{p:?}: {used:?}") }
        assert!(straight, "nunca endereza el cuadro");
    }

    #[test]
    fn the_house_can_change_around_it() {
        for want in Piece::ALL {
            let mut b = cat();
            let mut h = house::tests::furnished((900., 1040.));
            let cell = (0..CELLS).find(|c| h.piece(*c) == Some(want)).unwrap();
            b.home.house = Some(h);
            b.roam.plan = Enter(cell);
            for _ in 0..30 * 60 {
                tick(&mut b, (300., 300.));
                if matches!(b.roam.plan, Plan::Use(..)) { break }
            }
            assert!(matches!(b.roam.plan, Plan::Use(c, p, ..) if c == cell && p == want), "{want:?} {:?}", b.roam.plan);
            assert_eq!((b.hidden_in(b.home.house).is_some(), b.watching().is_some()), (want == Carton, want == Tank));
            // la arrastran: va con ella
            tick(&mut b, (300., 300.));
            let before = b.pos;
            let old = h;
            h.at.0 += 5.;
            b.home.house = Some(h);
            b.house_moved(old, h.at);
            tick(&mut b, (300., 300.));
            assert_eq!(b.pos, (before.0 + 5., before.1));
            // le quitan la pieza: acaba en el suelo
            b.home.house.as_mut().unwrap().design.cells[cell] = None;
            for _ in 0..50 { tick(&mut b, (300., 300.)) }
            assert!(!b.aloft(), "{want:?} {:?}", b.pos);
            // y si quitan la casa entera, sigue como siempre
            b.home.house = None;
            for _ in 0..600 { tick(&mut b, (300., 300.)) }
        }
    }

    #[test]
    fn hunts_a_still_pointer_once() {
        let mut b = cat();
        let cur = (1300., 500.);
        let mut story = vec![];
        for _ in 0..(40. / DT) as u32 {
            tick(&mut b, cur);
            if matches!(b.anim, Notice | Stalk | Wiggle | Leap | SwatBoth) && story.last() != Some(&b.anim) { story.push(b.anim) }
            if story.last() == Some(&SwatBoth) { break }
        }
        assert_eq!(story, [Notice, Stalk, Wiggle, Leap, SwatBoth]);
        assert!((b.pos.0 - cur.0).hypot(b.pos.1 - cur.1) < 30., "no lo alcanza: {:?}", b.pos);
        // sin tocar el mouse no vuelve a cazarlo
        for _ in 0..(300. / DT) as u32 {
            tick(&mut b, cur);
            assert_ne!(b.anim, Notice);
        }
    }

    /// Si el puntero se mueve en cualquier momento de la caza, disimula y se va a otra cosa sin seguirlo.
    #[test]
    fn plays_dumb_when_caught() {
        for stage in [Notice, Walk, Stalk, Wiggle, SwatL] {
            let mut caught = 0;
            for seed in 0..40 {
                let mut b = cat();
                b.roam.random ^= shuffle(seed + 1);
                let mut cur = (1500., 500.);
                for _ in 0..60 * 60 {
                    tick(&mut b, cur);
                    let hunting = matches!(b.roam.plan, Plan::Notice | Creep(_) | Plan::Wiggle | Play(_));
                    if hunting && (b.anim == stage || stage == SwatL && matches!(b.anim, SwatL | SwatR)) { break }
                }
                // a veces en ese minuto le apetece otra cosa
                if !matches!(b.roam.plan, Plan::Notice | Creep(_) | Plan::Wiggle | Play(_)) { continue }
                caught += 1;
                let started = b.pos;
                let mut acts = vec![];
                for i in 0..35 * 60 {
                    // lo pasea por la pantalla
                    if i < 600 { cur = (1100. + 500. * (i as f32 * 0.02).cos(), 500. + 200. * (i as f32 * 0.03).sin()) }
                    tick(&mut b, cur);
                    // como mucho termina el zarpazo que ya estaba dando
                    assert!(!b.after_cursor() || i < if stage == SwatL { 40 } else { 1 }, "{stage:?} {seed}: {:?} a los {i}", b.roam.plan);
                    if matches!(b.roam.plan, Feign(_)) {
                        assert!((b.pos.0 - started.0).hypot(b.pos.1 - started.1) < 1.);
                        if acts.last() != Some(&b.anim) { acts.push(b.anim) }
                    }
                }
                assert!(acts.len() > 1 && acts[0] == Sit, "{stage:?} {seed}: {acts:?}");
            }
            assert!(caught > 20, "{stage:?}: {caught}");
        }
    }

    #[test]
    fn plays_with_the_ball_and_goes_back() {
        for free in [true, false] {
            let mut b = cat();
            b.set_free(free, 1);
            b.home.room = (0., 0., 1920., 1040.);
            b.home.ball = Some(home::Ball::new((400., 200.)));
            b.home.let_go();
            let mut hits = 0;
            for _ in 0..(22. / DT) as u32 {
                let was = b.anim;
                tick(&mut b, (1300., 300.));
                if was != b.anim && matches!(b.anim, SwatL | SwatR | SwatBoth) { hits += 1 }
            }
            assert!(hits >= 3, "libre {free}: {hits} toques");
            if !free {
                for _ in 0..(4. / DT) as u32 { tick(&mut b, (1300., 300.)) }
                assert!((b.pos.0 - 1344.).abs() < 25. && !b.on_errand(), "{:?}", b.pos);
            }
        }
    }

    #[test]
    fn faces_the_ball_when_it_hits() {
        // el puntero, a un lado y al otro
        for x in [30., 1890.] {
            let mut b = cat();
            b.home.room = (0., 0., 1920., 1040.);
            b.home.ball = Some(home::Ball::new((900., 200.)));
            b.home.let_go();
            let mut hits = 0;
            for _ in 0..(20. / DT) as u32 {
                let was = b.anim;
                tick(&mut b, (x, 300.));
                let ball = b.home.ball.as_ref().unwrap().pos.0;
                if matches!(b.roam.plan, Fetch(..)) && matches!(b.anim, Sit | Walk | Run) && (b.pos.1 - 1010.).abs() < 1. && (4.0..30.).contains(&(ball - b.pos.0).abs()) {
                    assert_eq!(matches!(b.dir, 3..6), ball < b.pos.0, "se aleja de la bola, puntero en {x}: {:?} {}", b.anim, b.dir);
                }
                // mientras prepara la pata la bola sigue a su lado; después sale despedida
                if matches!(b.roam.plan, Fetch(..)) && matches!(b.anim, SwatL | SwatR | SwatBoth) && b.t < 0.1 {
                    assert_eq!(b.dir, if ball < b.pos.0 { 3 } else { 1 }, "de espaldas a la bola, puntero en {x}");
                    assert!((ball - b.pos.0).abs() < 40., "golpea el aire");
                    if was != b.anim { hits += 1 }
                }
            }
            assert!(hits >= 3, "{hits}");
        }
    }

    #[test]
    fn eats_from_its_bowl() {
        let mut b = cat();
        b.set_free(false, 1);
        b.home.bowl = Some((600., 1000.));
        let mut seen = vec![];
        for _ in 0..(30. / DT) as u32 {
            tick(&mut b, (900., 700.));
            if seen.last() != Some(&b.anim) { seen.push(b.anim) }
            if b.anim == Munch { assert!((b.pos.0 - 555.).abs() < 4. && b.dir == 0) }
        }
        assert!(seen.contains(&Munch) && b.home.food == home::FULL - 1, "{seen:?}");
        // sin comida se acerca al plato y la pide
        let mut b = cat();
        (b.home.bowl, b.home.food) = (Some((600., 1000.)), 0);
        for _ in 0..(90. / DT) as u32 { tick(&mut b, (900., 700.)); if b.anim == Hungry { return } }
        panic!("no pide comida");
    }

    #[test]
    fn sleeps_in_its_bed_until_you_move() {
        let mut b = cat();
        b.set_free(false, 1);
        b.home.bed = Some((1500., 900.));
        for _ in 0..(60. / DT) as u32 { tick(&mut b, (900., 700.)) }
        assert_eq!((b.anim, b.pos), (Sleep, (1500., 870.)));
        b.home.bed = Some((1400., 800.));
        b.bed_moved((1500., 900.), (1400., 800.));
        assert_eq!((b.anim, b.pos), (Sleep, (1400., 770.)));
        for _ in 0..(120. / DT) as u32 { tick(&mut b, (900., 700.)) }
        assert_eq!(b.anim, Sleep);
        for _ in 0..(4. / DT) as u32 { tick(&mut b, (300., 300.)) }
        assert!((b.pos.0 - 344.).abs() < 25., "{:?}", b.pos);
    }

    #[test]
    fn follows_for_a_while_and_gets_bored() {
        let mut b = cat();
        (b.roam.plan, b.anim) = (Follow(10.), Walk);
        let cur = |i: u32| (400. + 0.8 * i.min(600) as f32, 400.);
        for i in 0..590 { tick(&mut b, cur(i)) }
        assert!((b.pos.0 - cur(590).0).abs() < 130., "se queda atrás: {:?}", b.pos);
        for i in 590..720 { tick(&mut b, cur(i)) }
        assert!(!matches!(b.roam.plan, Follow(_)) && b.roam.follow_wait > 100.);
    }

    #[test]
    fn welcomes_you_back() {
        let mut b = cat();
        for _ in 0..(310. / DT) as u32 { tick(&mut b, (300., 300.)) }
        // si justo estaba ocupado, termina antes de ir
        for i in 0..(8. / DT) as u32 { tick(&mut b, (300. + (i as f32 * 4.).min(400.), 300.)) }
        assert!((b.pos.0 - 700.).hypot(b.pos.1 - 300.) < 70., "{:?} {:?}", b.pos, b.roam.plan);
    }

    #[test]
    fn petting_teaches_it() {
        let mut b = cat();
        b.roam.plan = Idle(9.);
        b.roam.mind.start(Want::Gift);
        for i in 0..120 { tick(&mut b, (900. + 12. * (i as f32 * DT * 5.).sin(), 696.)) }
        assert_eq!((b.anim, b.tastes().wants[Want::Gift as usize] > 110), (Purr, true));
    }

    #[test]
    fn ignores_a_busy_pointer() {
        let mut b = cat();
        b.roam.follow_wait = 99.;
        for i in 0..(60. / DT) as u32 {
            let a = i as f32 * DT;
            tick(&mut b, (900. + 500. * a.sin(), 500. + 300. * a.cos()));
            assert!(!matches!(b.anim, Stalk | Notice) && !matches!(b.roam.plan, Pursue(_)), "{:?}", b.anim);
        }
    }

    #[test]
    fn does_not_hunt_while_typing() {
        let mut b = cat();
        for i in 0..(60. / DT) as u32 {
            if i % 20 == 0 { b.typed() }
            tick(&mut b, (1300., 500.));
            assert_ne!(b.anim, Notice);
        }
    }

    #[test]
    fn shaking_calls_it() {
        let mut b = cat();
        for i in 0..(5. / DT) as u32 {
            let a = (i as f32 * DT).min(1.5);
            tick(&mut b, (300. + 80. * (a * 25.).sin(), 300.));
        }
        assert!((b.pos.0 - 300.).hypot(b.pos.1 - 300.) < 120., "{:?}", b.pos);
    }

    #[test]
    fn rides_its_window_and_jumps_off() {
        let mut b = cat();
        b.roam.hunt_wait = 99.;
        b.see(vec![WINDOW], AREA);
        b.roam.plan = Go { spot: Some((2, 0.5)), to: (0., 0.), then: Sleep };
        for _ in 0..(20. / DT) as u32 { tick(&mut b, (100., 100.)) }
        assert_eq!((b.anim, b.standing_on()), (Sleep, Some(2)));
        assert!((b.pos.0 - 850.).abs() < 4. && (b.pos.1 - 270.).abs() < 4.);
        // la arrastran
        b.ride(Some((500., 300.)), AREA);
        b.ride(Some((560., 340.)), AREA);
        assert!((b.pos.0 - 910.).abs() < 4. && (b.pos.1 - 310.).abs() < 4.);
        // la cierran
        b.ride(None, AREA);
        for _ in 0..60 { tick(&mut b, (100., 100.)) }
        assert_eq!((b.anim, b.standing_on()), (Sit, None));
        assert!(b.pos.1 > 400.);
    }

    #[test]
    fn new_windows_make_it_curious() {
        let mut b = cat();
        b.see(vec![BAR], AREA);
        tick(&mut b, (100., 100.));
        b.see(vec![BAR, WINDOW], AREA);
        for _ in 0..(12. / DT) as u32 {
            tick(&mut b, (100., 100.));
            if b.anim == Sniff { break }
        }
        assert_eq!((b.anim, b.standing_on()), (Sniff, Some(2)));
    }

    #[test]
    fn music_does_not_keep_it_from_roaming() {
        let mut b = cat();
        let mut danced = 0.;
        for i in 0..(60. / DT) as u32 {
            b.listen(Some(0.2 + 0.3 * (1. - (i as f32 * DT * 2.).fract())), DT);
            tick(&mut b, (100., 100.));
            if b.anim == Dance { danced += DT }
        }
        assert!((4.0..20.).contains(&danced), "{danced}");
    }

    #[test]
    fn distant_clicks_are_ignored_and_it_comes_back_when_disabled() {
        let mut b = cat();
        tick(&mut b, (100., 100.));
        b.click(Click::Left);
        b.wheel();
        assert_eq!(b.anim, Sit);
        b.set_free(false, 0);
        for _ in 0..(5. / DT) as u32 { b.step(DT, (100., 100.), AREA) }
        assert!((b.pos.0 - 144.).abs() < 3. && b.anim == Sit);
    }
}
