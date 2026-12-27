//! Decide qué hace el gato. Sin llamadas a Windows, para poder probarlo.
use crate::draw::Anim::{self, *};
use std::f32::consts::PI;

mod home;
mod house;
mod mind;
mod pair;
mod roam;
pub use home::{Ball, FULL, Home, PRESENTS, RADIUS, SHELVED};
pub use house::{BASE, CELL, CELLS, COLS, Design, FLOORS, HALF, House, Piece, ROOF, STORY};
pub use pair::{Pair, take_turns};
pub use mind::{NEWBORN, Tastes};
pub use roam::{Edge, Spot};
#[cfg(test)]
pub use roam::HOP;

/// Segundos sentado antes de entretenerse solo.
const BORED_AFTER: f32 = 7.0;
/// Entretenimientos seguidos antes del bostezo y la siesta.
const PLAYS: u32 = 3;
/// Segundos de uso seguido antes de invitar a un descanso, y de ausencia que cuentan como uno.
const WORK_LIMIT: f32 = 50. * 60.;
const BREAK: f32 = 5. * 60.;
/// Segundos sin teclear para dejar el teclado.
const TYPING_ENDS: f32 = 1.5;
const MAX_SPEED: f32 = 2200.0;
const RUN_SPEED: f32 = 420.0;

#[derive(Clone, Copy)]
pub enum Click { Left, Right, Middle }

/// Detecta sacudidas: seis cambios de sentido horizontales, cada uno a menos de 0.4 s del anterior.
#[derive(Default)]
struct Shake { last_x: Option<f32>, sign: f32, run: f32, turns: u32, path: f32, time: f32, since_turn: f32 }

impl Shake {
    fn feed(&mut self, x: f32, dt: f32) -> Option<Anim> {
        let dx = x - self.last_x.replace(x).unwrap_or(x);
        self.since_turn += dt;
        // se mide desde el primer cambio de sentido: el reposo previo no cuenta
        self.time += dt;
        self.path += dx.abs();
        if self.since_turn > 0.4 { self.turns = 0 }
        if dx != 0. && dx.signum() != self.sign {
            // los temblores pequeños no cuentan como ida y vuelta
            if self.run > 40. {
                if self.turns == 0 { (self.path, self.time) = (0., 0.) }
                self.turns += 1;
                self.since_turn = 0.;
            }
            self.sign = dx.signum();
            self.run = 0.;
        }
        self.run += dx.abs();
        if self.turns < 6 { return None }
        self.turns = 0;
        Some(if self.path / self.time > 2600. { Dizzy } else { Purr })
    }
}

/// Distingue música de sonidos sueltos y marca los golpes. Solo recibe el nivel de volumen.
#[derive(Default)]
struct Ear { heard: f32, average: f32, since_beat: f32 }

impl Ear {
    fn playing(&self) -> bool { self.heard > 3. }

    /// Devuelve si toca un golpe. La voz tiene pausas que descuentan más de lo que suma, y casi nunca llega a `playing`.
    fn feed(&mut self, level: f32, dt: f32) -> bool {
        self.heard = (self.heard + if level > 0.01 { dt } else { -3. * dt }).clamp(0., 5.);
        self.since_beat += dt;
        let hit = level > self.average * 1.2 && self.since_beat > 0.28;
        self.average += (level - self.average) * (dt / 0.4).min(1.);
        let beat = hit || self.since_beat > 0.65;
        if beat { self.since_beat = 0. }
        beat
    }
}

/// Estado de la batería: enchufada y porcentaje.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Power { pub plugged: bool, pub percent: u8 }

impl Power {
    /// Se alegra al enchufarla y avisa una vez al bajar de 20 % y otra al bajar de 10 %.
    pub fn news(self, before: Power) -> Option<Anim> {
        if self.plugged { return (!before.plugged).then_some(Cheer) }
        [20, 10].iter().any(|&p| before.percent > p && self.percent <= p).then_some(Tired)
    }
}

pub struct Brain {
    /// Centro del cuadro, en unidades lógicas.
    pub pos: (f32, f32),
    pub anim: Anim,
    pub dir: u8,
    pub cue: Option<Anim>,
    /// Hay un archivo arrastrándose: el gato lo lleva.
    pub carrying: bool,
    /// Punto donde posarse (el borde del menú) en vez de ir junto al puntero.
    pub perch: Option<(f32, f32)>,
    t: f32,
    idle: f32,
    curl_left: f32,
    shake: Shake,
    /// Hasta dónde puede avanzar `t` al teclear o bailar: cada tecla o golpe suma medio ciclo.
    goal: f32,
    since_key: f32,
    ear: Ear,
    plays: u32,
    next_play: usize,
    last_cur: Option<(f32, f32)>,
    /// Recorrido lento del puntero sobre el gato.
    stroked: f32,
    /// Tiempo que sigue ronroneando sin más caricias.
    pet_left: f32,
    /// Tiempo que espera quieto a un puntero que se le acerca despacio.
    stay: f32,
    /// Sitio libre sobre la ventana activa.
    pub ledge: Option<(f32, f32)>,
    /// Está sobre la ventana, y dónde quedó el puntero al subirse.
    climbed: Option<(f32, f32)>,
    /// De noche se duerme antes.
    pub sleepy: bool,
    worked: f32,
    /// Lo que falta para que maúlle porque sí.
    meow_wait: f32,
    /// Modo libre: hace su vida en vez de seguir al puntero.
    free: bool,
    /// Lados de la pantalla que dan a otro equipo, en el orden de `Edge`.
    pub exits: [bool; 4],
    /// Acaba de salir de la pantalla: por qué lado y a qué fracción de su largo.
    pub left: Option<(Edge, f32)>,
    roam: roam::Roam,
    /// Con dos gatos, la casa pasa de uno a otro según a quién le toca pensar.
    pub home: home::Home,
    pub body: home::Body,
}

impl Brain {
    pub fn new(pos: (f32, f32)) -> Self {
        Brain { pos, anim: Sit, dir: 3, cue: None, carrying: false, perch: None, t: 0., idle: 0., curl_left: 0., shake: Shake::default(),
            goal: 0., since_key: 9., ear: Ear::default(), plays: 0, next_play: 0, last_cur: None, stroked: 0., pet_left: 0., stay: 0.,
            ledge: None, climbed: None, sleepy: false, worked: 0., meow_wait: 25., free: false, exits: [false; 4], left: None, roam: roam::Roam::new(NEWBORN), home: home::Home::new(), body: home::Body::new() }
    }

    pub fn frame(&self) -> u32 {
        let (n, dur) = self.anim.timing();
        (self.t / dur * n as f32 + 1e-3) as u32 % n
    }

    fn set(&mut self, anim: Anim) {
        if self.anim != anim {
            // al cambiar de paso las patas siguen por donde iban: si no, dudando entre andar y correr se deslizaría
            let step = |a| matches!(a, Walk | Run | Carry | Bring);
            self.t = if step(self.anim) && step(anim) { self.t / self.anim.timing().1 * anim.timing().1 } else { 0. };
            self.anim = anim;
            self.cue = Some(anim);
        }
        // quieto solo está dibujado de frente: si venía corriendo hacia arriba quedaría de espaldas
        if !anim.any_way() && !matches!(self.dir, 1 | 3) { self.dir = if (3..6).contains(&self.dir) { 3 } else { 1 } }
        self.idle = 0.;
    }

    fn face(&mut self, cur_x: f32) { self.dir = if cur_x < self.pos.0 { 3 } else { 1 } }

    pub fn click(&mut self, c: Click) {
        if self.anim == Dizzy || self.engrossed() || !self.within_reach() { return }
        self.set(match c { Click::Left => SwatL, Click::Right => SwatR, Click::Middle => SwatBoth });
        self.t = 0.;
        self.cue = Some(Meow);
    }

    /// `false` si está ocupado con otra cosa.
    pub fn meow(&mut self) -> bool {
        let free = self.anim != Dizzy && !self.engrossed();
        // mantener pulsada la tecla de volumen no reinicia el maullido
        if free { self.set(Meow) }
        free
    }

    /// Cada pocos minutos maúlla sin motivo. Calla de noche, con música, mientras se escribe o si no hay nadie.
    fn chat(&mut self, dt: f32) {
        self.meow_wait -= dt;
        if self.meow_wait > 0. || !self.idles() || self.sleepy || self.ear.playing() || self.since_key < 5. { return }
        self.set(Meow);
        // con el mismo azar, los dos maullarían siempre a la vez
        self.meow_wait = self.roam.between(100., 260.) + self.who() as f32 * 25.;
    }

    /// Tranquilo: puede teclear, bailar o dejarse acariciar.
    pub fn at_ease(&self) -> bool { matches!(self.anim, Sit | Sleep | Groom | Hunt | Chase | Yawn | Type | Dance | Sniff) && !self.engrossed() }

    /// Se pulsó una tecla. Con una sola no se mueve: puede ser un atajo o el volumen.
    pub fn typed(&mut self) {
        let writing = self.since_key < 0.6;
        self.since_key = 0.;
        if writing && self.at_ease() && !self.carrying && self.perch.is_none() && !self.bored_of_mimic() { self.advance(Type) }
    }

    /// Reacción a algo que pasó en el equipo; `false` si ahora está ocupado con otra cosa.
    pub fn react(&mut self, anim: Anim) -> bool {
        let free = (self.at_ease() || matches!(self.anim, Walk | Run)) && !self.engrossed() && !self.carrying && self.perch.is_none();
        if free { self.set(anim) }
        free
    }

    /// `quiet`: segundos desde la última vez que se usó el mouse o el teclado.
    pub fn work(&mut self, quiet: f32, dt: f32) {
        if quiet > BREAK { self.worked = 0. } else if quiet < 60. { self.worked += dt }
        if self.worked > WORK_LIMIT && self.react(Rest) { self.worked = 0. }
    }

    /// Medio ciclo más de una animación que marcan otros, sin acumular más de uno.
    fn advance(&mut self, anim: Anim) {
        if self.anim != anim {
            self.set(anim);
            self.goal = 0.;
        }
        let dur = anim.timing().1;
        if self.goal < self.t + dur { self.goal += dur / 2. }
    }

    /// Volumen de lo que suena, de 0 a 1; `None` si no hay que bailar.
    pub fn listen(&mut self, level: Option<f32>, dt: f32) {
        let Some(level) = level else {
            self.ear = Ear::default();
            return;
        };
        // sus propios sonidos no cuentan como música
        if !self.at_ease() { return }
        let beat = self.ear.feed(level, dt);
        if beat && self.ear.playing() && self.anim != Type && self.perch.is_none() && !self.bored_of_mimic() { self.advance(Dance) }
    }

    /// Reconoce un puntero que pasa despacio por encima.
    fn feel(&mut self, dt: f32, cur: (f32, f32)) {
        let last = self.last_cur.replace(cur).unwrap_or(cur);
        let path = (cur.0 - last.0).hypot(cur.1 - last.1);
        let (x, y) = (cur.0 - self.pos.0, cur.1 - self.pos.1);
        let slow = path < 600. * dt;
        self.stay -= dt;
        self.pet_left -= dt;
        if !slow || x.hypot(y) > 56. { self.stay = 0. } else if path > 0. { self.stay = 1.5 }
        if !slow || x.abs() > 26. || y.abs() > 32. {
            self.stroked = 0.;
            return;
        }
        self.stroked += path;
        if path > 0. && self.stroked > 30. {
            self.pet_left = 0.7;
            if self.at_ease() && !self.carrying && self.perch.is_none() {
                self.set(Purr);
                self.cue = Some(Meow);
                self.roam.mind.learn(true);
            }
        }
    }

    pub fn wheel(&mut self) {
        if self.anim == Dizzy || self.engrossed() || !self.within_reach() { return }
        self.set(Curl);
        self.curl_left = 0.5;
    }

    /// Termina las reacciones cortas antes de seguir con lo demás.
    fn busy(&mut self, dt: f32, cur: (f32, f32)) -> bool {
        let dur = self.anim.timing().1;
        match self.anim {
            Purr if self.t >= dur && self.pet_left > 0. => {
                self.t -= dur;
                true
            }
            SwatL | SwatR | SwatBoth | Dizzy | Purr | Stretch | Meow | Eat | Catch | Tired | Cheer | Rest if self.t < dur => {
                // con un regalo, la bola o el otro gato, ya mira a donde debe
                if self.t <= dt && !self.has_playmate() && !self.unwrapping() { self.face(cur.0) }
                true
            }
            Curl => {
                self.curl_left -= dt;
                self.curl_left > 0.
            }
            _ => false,
        }
    }

    /// Avanza hacia `to` y mira hacia allí.
    fn go(&mut self, to: (f32, f32), speed: f32, dt: f32) {
        let (dx, dy) = (to.0 - self.pos.0, to.1 - self.pos.1);
        let dist = dx.hypot(dy);
        let k = (speed * dt / dist.max(1e-3)).min(1.);
        self.pos.0 += dx * k;
        self.pos.1 += dy * k;
        if dist > 8. { self.head(dx, dy) }
    }

    /// Gira al rumbo más cercano de los ocho, con margen para no titubear entre dos.
    fn head(&mut self, dx: f32, dy: f32) {
        let off = (dy.atan2(dx) - self.dir as f32 * PI / 4. + PI).rem_euclid(2. * PI) - PI;
        if off.abs() > PI / 8. + 0.12 { self.dir = (dy.atan2(dx) / (PI / 4.)).round().rem_euclid(8.) as u8 }
    }

    /// `area`: (izq., arriba, der., abajo) del monitor donde está el puntero, o el gato en modo libre.
    pub fn step(&mut self, dt: f32, cur: (f32, f32), area: (f32, f32, f32, f32)) {
        self.t += dt;
        if matches!(self.anim, Type | Dance) { self.t = self.t.min(self.goal) }
        self.since_key += dt;
        self.feel(dt, cur);
        self.chores(dt);
        self.chat(dt);
        if self.free || self.on_errand() { return self.roam(dt, cur, area) }
        let dur = self.anim.timing().1;
        if let Some(s) = self.shake.feed(cur.0, dt) && self.anim != Dizzy && !self.carrying {
            self.set(s);
            self.face(cur.0);
            return;
        }

        // se coloca al lado del puntero, no encima
        let side = if cur.0 + 80. > area.2 { -44. } else { 44. };
        if let Some(at) = self.climbed && (self.ledge.is_none() || (cur.0 - at.0).hypot(cur.1 - at.1) > 24.) {
            self.climbed = None;
            self.plays = 0;
        }
        let (x, y) = self.perch.or(self.climbed.and(self.ledge)).unwrap_or((cur.0 + side, cur.1 + 14.));
        let to = (x, y.clamp(area.1 + 30., (area.3 - 36.).max(area.1 + 30.)));
        let (dx, dy) = (to.0 - self.pos.0, to.1 - self.pos.1);
        let dist = dx.hypot(dy);
        let moving = matches!(self.anim, Walk | Run | Carry);

        if self.carrying { self.set(Carry) }

        if self.busy(dt, cur) { return }
        match self.anim {
            Sleep if dist > 24. && self.stay <= 0. => {
                if self.climbed.is_none() { self.plays = 0 }
                return self.set(Stretch);
            }
            Sleep => return,
            _ => {}
        }

        if dist > if moving { 2. } else { 24. } && (moving || self.stay <= 0.) {
            if self.climbed.is_none() { self.plays = 0 }
            let speed = (dist * 5.).clamp(60., MAX_SPEED);
            self.go(to, speed, dt);
            // margen para no titubear entre andar y correr
            let limit = if self.anim == Run { RUN_SPEED * 0.7 } else { RUN_SPEED };
            self.set(if self.carrying { Carry } else if speed > limit { Run } else { Walk });
            return;
        }
        if self.carrying {
            self.t -= dt;
            return;
        }
        let playing = match self.anim {
            Type => self.since_key < TYPING_ENDS,
            Dance => self.ear.playing(),
            Chase => self.t < 2.4,
            Groom | Hunt | Yawn => self.t < dur,
            _ => false,
        };
        if playing {
            if self.anim == Chase { self.dir = (self.t * 7.) as u8 % 8 }
            return;
        }
        if self.anim == Yawn {
            if self.climbed.is_none() && self.go_to_bed() { return }
            return self.set(Sleep);
        }
        if self.anim != Sit {
            self.set(Sit);
            self.face(cur.0);
        }
        self.idle += dt;
        if self.idle > BORED_AFTER {
            if self.plays > 0 && self.climbed.is_none() && self.perch.is_none() && self.ledge.is_some() {
                self.climbed = Some(cur);
                self.idle = 0.;
                return;
            }
            if self.plays >= if self.sleepy { 1 } else { PLAYS } { return self.set(Yawn) }
            self.plays += 1;
            self.set([Groom, Hunt, Chase][self.next_play % 3]);
            self.next_play += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const AREA: (f32, f32, f32, f32) = (0., 0., 1920., 1080.);
    const DT: f32 = 1. / 60.;

    fn run(b: &mut Brain, secs: f32, cur: impl Fn(f32) -> (f32, f32)) {
        for i in 0..(secs / DT) as u32 { b.step(DT, cur(i as f32 * DT), AREA) }
    }

    #[test]
    fn chases_sits_naps_and_wakes() {
        let mut b = Brain::new((100., 100.));
        run(&mut b, 0.2, |_| (900., 100.));
        assert_eq!((b.anim, b.dir), (Run, 0));
        run(&mut b, 4., |_| (900., 100.));
        assert_eq!(b.anim, Sit);
        assert!((b.pos.0 - 944.).abs() < 3.);
        run(&mut b, 42., |_| (900., 100.));
        assert_eq!(b.anim, Sleep);
        run(&mut b, 0.1, |_| (300., 100.));
        assert_eq!(b.anim, Stretch);
        run(&mut b, 0.7, |_| (300., 100.));
        assert_eq!((b.anim, b.dir), (Run, 4));
    }

    #[test]
    fn clicks_and_wheel_end_in_sit() {
        let mut b = Brain::new((544., 514.));
        b.click(Click::Right);
        run(&mut b, 0.1, |_| (500., 500.));
        assert_eq!(b.anim, SwatR);
        b.wheel();
        run(&mut b, 0.1, |_| (500., 500.));
        assert_eq!(b.anim, Curl);
        run(&mut b, 1., |_| (500., 500.));
        assert_eq!(b.anim, Sit);
    }

    #[test]
    fn meow_sounds_once_per_reaction() {
        let mut b = Brain::new((544., 514.));
        b.meow();
        assert_eq!(b.cue.take(), Some(Meow));
        run(&mut b, 0.2, |_| (500., 500.));
        b.meow();
        assert_eq!((b.anim, b.cue), (Meow, None));
        run(&mut b, 1., |_| (500., 500.));
        assert_eq!(b.anim, Sit);
        b.click(Click::Left);
        b.cue = None;
        b.click(Click::Left);
        assert_eq!((b.anim, b.cue), (SwatL, Some(Meow)));
    }

    #[test]
    fn meows_by_itself_and_when_petted() {
        let mut b = Brain::new((544., 514.));
        let heard = |b: &mut Brain, secs: f32, cur: fn(f32) -> (f32, f32)| (0..(secs / DT) as u32).filter(|i| {
            b.step(DT, cur(*i as f32 * DT), AREA);
            b.cue.take() == Some(Meow)
        }).count();
        // con el puntero cambiando de sitio, para que no se duerma
        assert!((3..8).contains(&heard(&mut b, 600., |t| (500. + 100. * ((t / 20.) as u32 % 2) as f32, 500.))));
        b.sleepy = true;
        assert_eq!(heard(&mut b, 600., |t| (500. + 100. * ((t / 20.) as u32 % 2) as f32, 500.)), 0);
        let mut b = Brain::new((544., 514.));
        run(&mut b, 0.5, |_| (500., 500.));
        assert_eq!(heard(&mut b, 3., |t| (500. + (t * 80.).min(44.) + 12. * (t * 5.).sin(), 510.)), 1);
        assert_eq!(b.anim, Purr);
    }

    #[test]
    fn carries_file_then_lets_go() {
        let mut b = Brain::new((544., 514.));
        b.click(Click::Left);
        b.carrying = true;
        run(&mut b, 0.5, |t| (500. + 400. * t, 500.));
        assert_eq!((b.anim, b.dir), (Carry, 0));
        run(&mut b, 2., |_| (700., 500.));
        let f = b.frame();
        run(&mut b, 0.3, |_| (700., 500.));
        assert_eq!((b.anim, b.frame()), (Carry, f));
        b.carrying = false;
        run(&mut b, 0.1, |_| (700., 500.));
        assert_eq!(b.anim, Sit);
    }

    #[test]
    fn perches_until_menu_closes() {
        let mut b = Brain::new((544., 514.));
        b.perch = Some((650., 300.));
        run(&mut b, 2., |_| (500., 500.));
        assert_eq!(b.anim, Sit);
        assert!((b.pos.0 - 650.).hypot(b.pos.1 - 300.) < 3.);
        b.perch = None;
        run(&mut b, 2., |_| (500., 500.));
        assert!((b.pos.0 - 544.).hypot(b.pos.1 - 514.) < 3.);
    }

    #[test]
    fn shake_speed_decides_mood() {
        let wave = |hz: f32, amp: f32| move |t: f32| (900. + amp * (t * hz * 2. * PI).sin(), 500.);
        let seen = |hz, amp| {
            // el resultado no puede depender de cuánto estuvo quieto el mouse antes
            let all: Vec<_> = (0..20).map(|rest| {
                let (mut b, w) = (Brain::new((944., 514.)), wave(hz, amp));
                run(&mut b, rest as f32 * 0.1, |_| (900., 500.));
                (0..120).find_map(|i| {
                    b.step(DT, w(i as f32 * DT), AREA);
                    matches!(b.anim, Purr | Dizzy).then_some(b.anim)
                })
            }).collect();
            assert!(all.iter().all(|a| *a == all[0]), "{hz} Hz, {amp}: {all:?}");
            all[0]
        };
        assert_eq!(seen(3., 60.), Some(Purr));
        assert_eq!(seen(5., 250.), Some(Dizzy));
        assert_eq!(seen(1., 300.), None);
        assert_eq!(seen(8., 5.), None);
    }

    #[test]
    fn amuses_itself_before_napping() {
        let mut b = Brain::new((544., 514.));
        b.meow_wait = 99.;
        let mut seen = vec![];
        for _ in 0..(45. / DT) as u32 {
            b.step(DT, (500., 500.), AREA);
            if seen.last() != Some(&b.anim) { seen.push(b.anim) }
        }
        assert_eq!(seen, [Sit, Groom, Sit, Hunt, Sit, Chase, Sit, Yawn, Sleep]);
        // en pleno juego sigue atento al puntero
        let mut b = Brain::new((544., 514.));
        run(&mut b, 7.5, |_| (500., 500.));
        assert_eq!(b.anim, Groom);
        run(&mut b, 0.1, |_| (900., 500.));
        assert_eq!(b.anim, Run);
    }

    #[test]
    fn types_only_while_writing() {
        let mut b = Brain::new((544., 514.));
        b.typed();
        run(&mut b, 1., |_| (500., 500.));
        assert_eq!(b.anim, Sit);
        for _ in 0..10 {
            b.typed();
            run(&mut b, 0.15, |_| (500., 500.));
        }
        assert_eq!(b.anim, Type);
        run(&mut b, 0.5, |_| (500., 500.));
        let still = b.frame();
        run(&mut b, 0.5, |_| (500., 500.));
        assert_eq!((b.anim, b.frame()), (Type, still));
        run(&mut b, 1., |_| (500., 500.));
        assert_eq!(b.anim, Sit);
    }

    #[test]
    fn purrs_when_stroked_slowly() {
        let mut b = Brain::new((544., 514.));
        run(&mut b, 0.5, |_| (500., 500.));
        let stroke = |t: f32| (500. + (t * 80.).min(44.) + 12. * (t * 5.).sin(), 510.);
        run(&mut b, 3., stroke);
        assert_eq!(b.anim, Purr);
        assert!((b.pos.0 - 544.).abs() < 1., "no debe apartarse: {:?}", b.pos);
        // al parar, termina y vuelve a su sitio junto al puntero
        run(&mut b, 5., |_| (544., 510.));
        assert_eq!(b.anim, Sit);
        assert!((b.pos.0 - 588.).abs() < 3.);
        // cruzar deprisa no es acariciar
        let mut b = Brain::new((544., 514.));
        run(&mut b, 0.2, |t| (450. + t * 1000., 510.));
        assert_ne!(b.anim, Purr);
    }

    #[test]
    fn dances_to_music_but_not_to_speech() {
        let hear = |level: fn(f32) -> f32, secs: f32| {
            let mut b = Brain::new((544., 514.));
            let mut danced = 0;
            for i in 0..(secs / DT) as u32 {
                b.listen(Some(level(i as f32 * DT)), DT);
                b.step(DT, (500., 500.), AREA);
                danced += (b.anim == Dance) as u32;
            }
            (b, danced as f32 * DT)
        };
        let (mut b, danced) = hear(|t| 0.2 + 0.3 * (1. - (t * 2.).fract()), 10.);
        assert!(b.anim == Dance && danced > 5.);
        for _ in 0..180 {
            b.listen(Some(0.), DT);
            b.step(DT, (500., 500.), AREA);
        }
        assert_eq!(b.anim, Sit);
        assert_eq!(hear(|t| if t % 1.5 < 1.05 { 0.3 } else { 0. }, 20.).1, 0.);
        assert_eq!(hear(|t| if t < 1.5 { 0.6 } else { 0. }, 10.).1, 0.);
    }

    #[test]
    fn climbs_the_window_and_comes_back() {
        let mut b = Brain::new((544., 514.));
        b.ledge = Some((700., 200.));
        run(&mut b, 60., |_| (500., 500.));
        assert_eq!(b.anim, Sleep);
        assert!((b.pos.0 - 700.).hypot(b.pos.1 - 200.) < 3.);
        // la ventana se cierra
        b.ledge = None;
        run(&mut b, 4., |_| (500., 500.));
        assert!((b.pos.0 - 544.).hypot(b.pos.1 - 514.) < 3.);
        // y con la ventana abierta, vuelve al mover el mouse
        b.ledge = Some((700., 200.));
        run(&mut b, 25., |_| (500., 500.));
        assert!((b.pos.0 - 700.).abs() < 3.);
        run(&mut b, 4., |_| (400., 500.));
        assert!((b.pos.0 - 444.).abs() < 3.);
    }

    #[test]
    fn sleeps_sooner_at_night() {
        let mut b = Brain::new((544., 514.));
        b.sleepy = true;
        run(&mut b, 22., |_| (500., 500.));
        assert_eq!(b.anim, Sleep);
    }

    #[test]
    fn battery_news_come_once() {
        let at = |plugged, percent| Power { plugged, percent };
        assert_eq!(at(false, 20).news(at(false, 21)), Some(Tired));
        assert_eq!(at(false, 19).news(at(false, 20)), None);
        assert_eq!(at(false, 10).news(at(false, 11)), Some(Tired));
        assert_eq!(at(true, 15).news(at(false, 15)), Some(Cheer));
        assert_eq!(at(true, 16).news(at(true, 15)), None);
        assert_eq!(at(false, 90).news(at(true, 90)), None);
    }

    #[test]
    fn invites_to_rest_after_long_use() {
        let mut b = Brain::new((544., 514.));
        for _ in 0..49 * 60 { b.work(1., 1.) }
        assert_eq!(b.anim, Sit);
        // una pausa larga cuenta como descanso
        b.work(BREAK + 1., 1.);
        for _ in 0..49 * 60 { b.work(1., 1.) }
        assert_eq!(b.anim, Sit);
        // si está ocupado lo deja para cuando termine
        b.click(Click::Left);
        for _ in 0..2 * 60 { b.work(1., 1.) }
        assert_eq!(b.anim, SwatL);
        run(&mut b, 1., |_| (500., 500.));
        b.work(1., 1.);
        assert_eq!(b.anim, Rest);
    }

    #[test]
    fn stays_on_screen_at_the_corner() {
        let mut b = Brain::new((900., 500.));
        run(&mut b, 5., |_| (1919., 1079.));
        assert!(b.pos.0 < 1880. && b.pos.1 < 1050.);
    }
}
