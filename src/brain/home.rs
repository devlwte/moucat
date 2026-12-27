//! Las cosas del gato: bola de estambre, platito y cama. Aquí solo está lo que hacen, no sus ventanas.
use super::{HALF, House, roam::{Area, FEET, Point}};
use crate::draw::Anim::{self, *};

pub const RADIUS: f32 = 11.;
/// Raciones de un plato lleno.
pub const FULL: usize = 3;
const GRAVITY: f32 = 2400.;
/// Lo que tarda la pata en llegar a la bola.
const REACH: f32 = 0.14;
const MAX_THROW: f32 = 2600.;
/// A partir de aquí tiene hambre; `HUNGRY_IN` son los segundos que tarda en ir de 0 a 1.
const HUNGRY: f32 = 0.5;
const HUNGRY_IN: f32 = 90. * 60.;
/// Segundos entre un reclamo de comida y el siguiente.
const BEG_EVERY: f32 = 600.;

pub struct Ball {
    pub pos: Point,
    pub vel: Point,
    /// Cuánto ha rodado, en radianes.
    pub turn: f32,
    pub held: bool,
    resting: bool,
    /// Golpe en camino: lo que falta y la velocidad que le dará.
    hit: Option<(f32, Point)>,
}

impl Ball {
    pub fn new(pos: Point) -> Self { Ball { pos, vel: (0., 0.), turn: 0., held: false, resting: false, hit: None } }

    /// La lleva la mano: se recuerda la velocidad para cuando la suelte.
    pub fn hold(&mut self, to: Point, dt: f32) {
        let k = (dt / 0.05).min(1.);
        self.vel.0 += ((to.0 - self.pos.0) / dt.max(1e-3) - self.vel.0) * k;
        self.vel.1 += ((to.1 - self.pos.1) / dt.max(1e-3) - self.vel.1) * k;
        (self.pos, self.held, self.resting, self.hit) = (to, true, false, None);
    }

    /// La para con la pata y, en cuanto llega, la lanza con velocidad `vel`.
    pub fn push(&mut self, vel: Point) { (self.vel.0, self.resting, self.hit) = (0., false, Some((REACH, vel))) }

    /// Un gato la está golpeando ahora mismo.
    pub(super) fn being_hit(&self) -> bool { self.hit.is_some() }

    fn step(&mut self, dt: f32, room: Area) {
        let floor = room.3 - RADIUS;
        // la barra de tareas puede aparecer o esconderse debajo de ella
        if self.held || self.resting && (self.pos.1 - floor).abs() < 1. { return }
        self.resting = false;
        if let Some((wait, vel)) = self.hit {
            self.hit = Some((wait - dt, vel));
            if wait <= dt { (self.vel, self.hit) = (vel, None) }
        }
        let steps = (dt * 120.).ceil().max(1.);
        let h = dt / steps;
        for _ in 0..steps as u32 {
            self.vel.1 += GRAVITY * h;
            self.pos.0 += self.vel.0 * h;
            self.pos.1 += self.vel.1 * h;
            let (left, right, top) = (room.0 + RADIUS, room.2 - RADIUS, room.1 + RADIUS);
            if self.pos.0 < left { (self.pos.0, self.vel.0) = (left, self.vel.0.abs() * 0.7) }
            if self.pos.0 > right { (self.pos.0, self.vel.0) = (right, -self.vel.0.abs() * 0.7) }
            if self.pos.1 < top { (self.pos.1, self.vel.1) = (top, self.vel.1.abs() * 0.5) }
            if self.pos.1 > floor {
                self.pos.1 = floor;
                self.vel.1 = if self.vel.1 > 160. { -self.vel.1 * 0.55 } else { 0. };
            }
            if self.pos.1 == floor { self.vel.0 *= 1. - 1.1 * h }
            self.turn += self.vel.0 * h / RADIUS;
        }
        if self.pos.1 == floor && self.vel.1 == 0. && self.vel.0.abs() < 8. && self.hit.is_none() { (self.vel, self.resting) = ((0., 0.), true) }
    }
}

/// Regalos distintos: pescado, estambre, flor, juguete y nota.
pub const PRESENTS: usize = 4;
/// Los que caben en la repisa.
pub const SHELVED: usize = 4;

/// Regalo de otra persona, en su cajita.
pub struct Present {
    /// Donde se apoya lo que hay dentro; la caja queda a su derecha.
    pub pos: Point,
    pub kind: usize,
    /// 0 cerrado, 1 abierto y 2 abierto y vacío.
    pub stage: u32,
}

impl Present {
    /// Lo que hace el gato con él. Los dos primeros son abrir la caja.
    pub(super) fn plays(&self) -> &'static [Anim] {
        match self.kind {
            0 => &[Sniff, SwatBoth, Munch, Cheer],
            1 => &[Sniff, SwatBoth, SwatR, SwatL, SwatR, Purr, Sit],
            2 => &[Sniff, SwatBoth, Sniff, Purr, Sit],
            _ => &[Sniff, SwatBoth, Notice, SwatR, SwatL, SwatBoth, Cheer, Sit],
        }
    }
}

/// Lo que comparten todos los gatos.
pub struct Home {
    pub ball: Option<Ball>,
    /// Punto del suelo donde se apoya cada cosa.
    pub bowl: Option<Point>,
    pub bed: Option<Point>,
    pub house: Option<House>,
    pub present: Option<Present>,
    pub food: usize,
    /// Sitio donde bota la bola: el monitor donde está, sin la barra de tareas.
    pub room: Area,
    /// Veces que el usuario ha soltado la bola.
    throws: u32,
    /// Quién ocupa el lado derecho de la cama y del plato: ahí caben el segundo gato o una visita, de uno en uno.
    pub(super) right: [Option<usize>; 2],
}

impl Home {
    pub fn new() -> Self { Home { ball: None, bowl: None, bed: None, house: None, present: None, food: FULL, room: (0., 0., 1920., 1080.), throws: 0, right: [None; 2] } }

    /// El gato `who` ya no está: deja libre lo que ocupaba.
    pub fn vacate(&mut self, who: usize) {
        if let Some(h) = &mut self.house { h.guests[who] = None }
        for r in &mut self.right { if *r == Some(who) { *r = None } }
    }

    /// Hay que refrescar a menudo: la bola se mueve.
    pub fn lively(&self) -> bool { self.ball.as_ref().is_some_and(|b| !b.resting) }

    pub fn let_go(&mut self) {
        let Some(b) = &mut self.ball else { return };
        let k = (MAX_THROW / b.vel.0.hypot(b.vel.1).max(1.)).min(1.);
        (b.vel, b.held) = ((b.vel.0 * k, b.vel.1 * k), false);
        self.throws += 1;
    }

    pub fn step(&mut self, dt: f32) {
        if let Some(b) = &mut self.ball { b.step(dt, self.room) }
    }

    /// Deja un regalo en el suelo cerca de `near`, sin taparlo con la casa ni con las otras cosas.
    pub fn deliver(&mut self, near: Point, room: Area, kind: usize) {
        let fits = |x: f32| x - 64. >= room.0 && x + 56. <= room.2 && [self.bowl, self.bed].into_iter().flatten().all(|p| (p.0 - x).abs() > 100.)
            && self.house.is_none_or(|h| (h.at.0 - x).abs() > HALF + 64.);
        let x = (0..60).flat_map(|i| [1., -1.].map(|s| near.0 + s * (110. + 50. * i as f32))).find(|x| fits(*x)).unwrap_or((room.0 + room.2) / 2.);
        self.present = Some(Present { pos: (x, room.3 - 2.), kind, stage: 0 });
    }

    pub(super) fn eat(&mut self) { self.food = self.food.saturating_sub(1) }
}

/// Lo que tiene cada gato por su cuenta.
pub struct Body {
    /// Tamaño frente a uno adulto, para arrimarse bien al plato.
    pub stature: f32,
    /// Lado de la cama y del plato que le toca cuando son dos: negativo a la izquierda, positivo a la derecha.
    pub seat: f32,
    /// Le toca al otro gato ir por la bola.
    pub waits: bool,
    /// Está de visita, y cuál de ellas es; 0 en su casa.
    pub guest: usize,
    hunger: f32,
    beg_wait: f32,
    throws: u32,
}

impl Body {
    pub fn new() -> Self { Body { stature: 1., seat: 0., waits: false, guest: 0, hunger: 0.6, beg_wait: 20., throws: 0 } }

    /// De visita come al cabo de un rato, no nada más llegar, ni corre tras una bola lanzada antes.
    pub(super) fn call_on(&mut self, home: &Home, guest: usize, seat: f32) { (self.guest, self.seat, self.hunger, self.throws) = (guest, seat, 0.48, home.throws) }

    pub(super) fn live(&mut self, dt: f32) {
        self.beg_wait -= dt;
        self.hunger = (self.hunger + dt / HUNGRY_IN).min(1.);
    }

    /// Lanzaron la bola y aún no ha ido a por ella.
    pub(super) fn ball_calls(&self, home: &Home) -> bool { home.ball.is_some() && self.throws != home.throws }
    pub(super) fn heard_ball(&mut self, home: &Home) { self.throws = home.throws }

    /// Si tiene hambre y hay plato: dónde ponerse y si hay algo que comer.
    pub(super) fn meal(&mut self, home: &Home) -> Option<(Point, bool)> {
        let bowl = home.bowl.filter(|_| self.hunger > HUNGRY)?;
        if home.food == 0 {
            if self.beg_wait > 0. { return None }
            self.beg_wait = BEG_EVERY;
        }
        let side = if self.seat > 0. { 1. } else { -1. };
        Some(((bowl.0 + side * (11. + 34. * self.stature), bowl.1 - FEET), home.food > 0))
    }

    pub(super) fn sated(&mut self) { (self.hunger, self.beg_wait) = (0., 0.) }

    pub(super) fn cushion(&self, bed: Option<Point>) -> Option<Point> { bed.map(|b| (b.0 + self.seat, b.1 - FEET)) }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROOM: Area = (0., 0., 1920., 1040.);

    #[test]
    fn a_thrown_ball_bounces_inside_and_stops() {
        let mut h = Home { room: ROOM, ball: Some(Ball::new((900., 500.))), ..Home::new() };
        for i in 0..6 { h.ball.as_mut().unwrap().hold((900. + 90. * i as f32, 500. - 60. * i as f32), 0.016) }
        h.let_go();
        assert_eq!(h.throws, 1);
        let speed = h.ball.as_ref().unwrap().vel;
        assert!((1000.0..=MAX_THROW + 1.).contains(&speed.0.hypot(speed.1)), "{speed:?}");
        let mut secs = 0.;
        while h.lively() {
            // también con los pasos largos de cuando el equipo va cargado
            let dt = if secs < 1. { 0.25 } else { 0.016 };
            h.step(dt);
            secs += dt;
            let p = h.ball.as_ref().unwrap().pos;
            assert!((RADIUS..=1920. - RADIUS).contains(&p.0) && (RADIUS..=1040. - RADIUS).contains(&p.1), "{p:?}");
            assert!(secs < 15., "no se detiene");
        }
        // al esconderse la barra de tareas cae hasta el nuevo suelo
        h.room.3 = 1080.;
        for _ in 0..200 { h.step(0.016) }
        assert_eq!(h.ball.unwrap().pos.1, 1080. - RADIUS);
    }

    #[test]
    fn eats_when_hungry_and_asks_now_and_then() {
        let (mut h, mut b) = (Home { bowl: Some((500., 1000.)), ..Home::new() }, Body::new());
        assert!(b.meal(&h).unwrap().1);
        h.eat();
        b.sated();
        assert_eq!((h.food, b.meal(&h)), (FULL - 1, None));
        h.food = 0;
        let mut asked = 0;
        for _ in 0..2 * 3600 {
            b.live(1.);
            if let Some((_, food)) = b.meal(&h) { asked += 1; assert!(!food) }
        }
        assert!((6..=9).contains(&asked), "{asked}");
    }
}
