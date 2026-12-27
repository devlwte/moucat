//! La casa: sus huecos y piezas, dónde se pone un gato en cada una y cómo rodearla para entrar.
use super::roam::{Area, FEET, Point, Spot};

pub const COLS: usize = 4;
pub const FLOORS: usize = 3;
/// Primero los huecos del piso de abajo.
pub const CELLS: usize = COLS * FLOORS;
/// Ancho de un hueco y alto de un piso.
pub const CELL: f32 = 80.;
pub const STORY: f32 = 104.;
pub const BASE: f32 = 6.;
pub const ROOF: f32 = 54.;
/// Mitad del ancho, con las paredes.
pub const HALF: f32 = COLS as f32 * CELL / 2. + 8.;
/// Lo que se aparta para rodearla.
const MARGIN: f32 = 30.;
/// Diferencias de altura que se salvan sin saltar: el plato no apoya justo donde pisa el gato.
const STEP: f32 = 4.;
/// Las patas se apoyan un poco dentro del suelo, no en su canto.
const TREAD: f32 = 3.;

/// Los dos de la casa y las visitas que caben.
pub(super) const CATS: usize = 2 + crate::lan::GUESTS;

pub const PIECES: usize = 10;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Piece { Post, Tower, Hammock, Carton, Window, Lamp, Tank, Plant, Frame, Shelf }
use Piece::*;

impl Piece {
    /// El `.ini` las guarda por posición: una nueva va al final.
    pub const ALL: [Piece; PIECES] = [Post, Tower, Hammock, Carton, Window, Lamp, Tank, Plant, Frame, Shelf];

    /// Dónde se pone el gato: desvío del centro del hueco y altura sobre el suelo.
    fn stand(self) -> Point {
        match self { Post => (-20., TREAD), Tower => (0., 36.), Hammock => (0., 13.), Carton => (0., 9.), Window => (-10., 18.), Lamp => (-16., TREAD), Tank | Plant | Frame | Shelf => (-20., TREAD) }
    }
}

/// Lo que elige el usuario al armarla.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Design {
    pub floors: usize,
    /// Colores de paredes, suelo y techo.
    pub paint: [usize; 3],
    pub cells: [Option<Piece>; CELLS],
    /// Letrero con el nombre en el techo.
    pub sign: bool,
}

#[derive(Clone, Copy)]
pub struct House {
    /// Centro de la base, donde se apoya.
    pub at: Point,
    pub design: Design,
    /// El monitor donde está, sin la barra de tareas.
    pub room: Area,
    /// Hueco que usa o al que va cada gato.
    pub(super) guests: [Option<usize>; CATS],
    /// Un gato le dio al interruptor: la lámpara está al revés de lo que toca.
    pub flipped: bool,
    /// Huecos con el cuadro torcido de un zarpazo.
    pub crooked: [bool; CELLS],
}

impl House {
    pub fn new(at: Point, design: Design, room: Area) -> Self { House { at, design, room, guests: [None; CATS], flipped: false, crooked: [false; CELLS] } }

    /// Altura del suelo del piso `floor`, donde se apoyan los pies.
    pub fn surface(&self, floor: usize) -> f32 { self.at.1 - BASE - floor as f32 * STORY }
    pub(super) fn level(&self, floor: usize) -> f32 { self.surface(floor) - TREAD - FEET }

    pub fn top(&self) -> f32 { self.surface(self.design.floors) }

    /// Hueco bajo un punto.
    pub fn cell_at(&self, p: Point) -> Option<usize> {
        let (col, floor) = (((p.0 - self.at.0) / CELL + COLS as f32 / 2.).floor(), ((self.surface(0) - p.1) / STORY).floor());
        ((0.0..COLS as f32).contains(&col) && (0.0..self.design.floors as f32).contains(&floor)).then_some(floor as usize * COLS + col as usize)
    }

    /// Centro del hueco sobre su suelo.
    pub fn center(&self, cell: usize) -> Point { (self.at.0 + ((cell % COLS) as f32 + 0.5 - COLS as f32 / 2.) * CELL, self.surface(cell / COLS)) }

    pub(super) fn piece(&self, cell: usize) -> Option<Piece> { self.design.cells[cell].filter(|_| cell < self.design.floors * COLS) }

    pub(super) fn stand(&self, cell: usize) -> Option<Point> {
        let (dx, h) = self.piece(cell)?.stand();
        let c = self.center(cell);
        Some((c.0 + dx, c.1 - h - FEET))
    }

    /// Huecos con algo que hacer y sin otro gato. Cajas y peceras se usan de una en una y sin visitas: hay una sola ventana para cada dibujo que cambia.
    pub(super) fn vacant(&self, who: usize) -> Vec<(usize, Piece)> {
        let others: Vec<usize> = (0..CATS).filter(|i| *i != who).filter_map(|i| self.guests[i]).collect();
        let single = |p: Piece| matches!(p, Carton | Tank) && (who > 1 || others.iter().any(|c| self.piece(*c) == Some(p)));
        (0..CELLS).filter_map(|c| Some((c, self.piece(c)?))).filter(|(c, p)| !others.contains(c) && !single(*p)).collect()
    }

    /// El gato en `p` está dentro o delante, también si solo pisa el suelo de abajo.
    pub(super) fn holds(&self, p: Point) -> bool { (p.0 - self.at.0).abs() < HALF && p.1 < self.level(0) + STEP && p.1 > self.top() - 40. }

    /// Dentro y por encima del suelo de abajo.
    pub(super) fn aloft(&self, p: Point) -> bool { self.holds(p) && p.1 < self.level(0) - STEP }

    pub(super) fn ground(&self, x: f32) -> Point { (x, self.level(0)) }

    /// Dentro de la casa solo se anda por el suelo.
    pub(super) fn clear(&self, p: Point) -> Point { if self.aloft(p) { self.ground(p.0) } else { p } }

    /// Suelo al que caer si se quedó en el aire delante de la casa.
    pub(super) fn below(&self, p: Point) -> Option<Point> {
        let floor = (((self.level(0) + STEP - p.1) / STORY).floor().max(0.) as usize).min(self.design.floors - 1);
        (self.aloft(p) && self.level(floor) - p.1 > STEP).then(|| (p.0, self.level(floor)))
    }

    /// Siguiente suelo hacia abajo.
    pub(super) fn down(&self, p: Point) -> Point {
        let floor = (0..self.design.floors).rev().find(|f| self.level(*f) > p.1 + STEP).unwrap_or(0);
        (p.0, self.level(floor))
    }

    /// Suelo más cercano para algo que sueltan dentro.
    pub fn floor_under(&self, p: Point) -> Option<f32> {
        let inside = (p.0 - self.at.0).abs() < HALF - 8. && p.1 < self.at.1 + 10. && p.1 > self.top();
        inside.then(|| self.surface((((self.surface(0) - p.1) / STORY).round().max(0.) as usize).min(self.design.floors - 1)))
    }

    /// Siguiente paso para ir de `from` a `to`, un sitio de la casa: a dónde y si hay que saltar.
    pub(super) fn route(&self, from: Point, to: Point) -> (Point, bool) {
        if !self.holds(from) { return (self.around(from, self.ground(to.0)), false) }
        let floor = |y: f32| (((self.level(0) - y) / STORY).round().max(0.) as usize).min(self.design.floors - 1);
        let (here, there) = (floor(from.1), floor(to.1));
        let level = self.level(here);
        let grounded = (from.1 - level).abs() <= STEP;
        let below = (from.0 - to.0).abs() < 0.5;
        if here == there && below { return (to, (from.1 - to.1).abs() > STEP) }
        if !grounded { return ((from.0, level), true) }
        // de piso en piso
        if here > there { return ((from.0, self.level(here - 1)), true) }
        if below { return ((from.0, self.level(here + 1)), true) }
        ((to.0, if here == there && (to.1 - level).abs() <= STEP { to.1 } else { level }), false)
    }

    /// Hacia dónde andar para llegar a `to` sin cruzar la casa por el aire.
    pub(super) fn around(&self, from: Point, to: Point) -> Point {
        let (left, right, top, ground) = (self.at.0 - HALF, self.at.0 + HALF, self.top() - 40., self.level(0));
        let clear = |a: Point, b: Point| !crosses(a, b, (left, top, right, ground - STEP));
        if clear(from, to) { return to }
        let corners = [left - MARGIN, right + MARGIN].into_iter().flat_map(|x| [(x, ground), (x, top - MARGIN)])
            .filter(|p| p.0 >= self.room.0 + 24. && p.0 <= self.room.2 - 24. && p.1 >= self.room.1 + 24.).collect::<Vec<_>>();
        let far = |a: Point, b: Point| (a.0 - b.0).hypot(a.1 - b.1);
        let mut best = (f32::MAX, to);
        for &a in &corners {
            if far(from, a) < 1. || !clear(from, a) { continue }
            for &b in &corners {
                let long = far(from, a) + far(a, b) + far(b, to);
                if clear(a, b) && clear(b, to) && long < best.0 { best = (long, a) }
            }
        }
        best.1
    }

    /// Parte de un borde que la casa deja a la vista.
    pub(super) fn uncover(&self, mut s: Spot) -> Option<Spot> {
        if !self.aloft((self.at.0, s.y - FEET)) { return Some(s) }
        let (left, right) = (self.at.0 - HALF - 25., self.at.0 + HALF + 25.);
        if s.right <= left || s.left >= right { return Some(s) }
        if left - s.left > s.right - right { s.right = left } else { s.left = right }
        (s.right - s.left >= 60.).then_some(s)
    }
}

/// El tramo de `a` a `b` pasa por dentro del rectángulo.
fn crosses(a: Point, b: Point, r: Area) -> bool {
    let (mut from, mut to) = (0f32, 1f32);
    for (p, d, lo, hi) in [(a.0, b.0 - a.0, r.0, r.2), (a.1, b.1 - a.1, r.1, r.3)] {
        if d.abs() < 1e-3 {
            if p <= lo || p >= hi { return false }
            continue;
        }
        let (k, l) = ((lo - p) / d, (hi - p) / d);
        (from, to) = (from.max(k.min(l)), to.min(k.max(l)));
    }
    from < to
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    const ROOM: Area = (0., 0., 1920., 1040.);

    pub fn furnished(at: Point) -> House {
        House::new(at, Design { floors: 3, paint: [0; 3], sign: true,
            cells: [Some(Carton), None, Some(Post), Some(Lamp), Some(Window), Some(Tower), None, Some(Hammock), Some(Tank), Some(Frame), Some(Shelf), Some(Plant)] }, ROOM)
    }

    #[test]
    fn every_stand_is_reached_from_anywhere() {
        // en medio, y pegada a una esquina donde solo se puede entrar por un lado
        for at in [(900., 1040.), (178., 1040.), (1742., 1040.), (900., 700.)] {
            let h = furnished(at);
            let starts = (0..60).map(|i| (60. + (i * 397 % 1800) as f32, 60. + (i * 211 % 930) as f32)).chain((0..CELLS).filter_map(|c| h.stand(c)));
            for from in starts {
                for to in (0..CELLS).filter_map(|c| h.stand(c)) {
                    let (mut p, mut steps, outside) = (from, 0, !h.holds(from));
                    while (p.0 - to.0).hypot(p.1 - to.1) > 0.5 {
                        let (next, jump) = h.route(p, to);
                        let entering = outside && !h.holds(p);
                        assert!(!jump || !entering, "salta desde fuera en {p:?}");
                        assert!((next.0 - p.0).hypot(next.1 - p.1) < 150. || !jump, "salto muy largo de {p:?} a {next:?}");
                        // andando nunca atraviesa la casa por el aire
                        assert!(jump || !entering || !h.aloft(((p.0 + next.0) / 2., (p.1 + next.1) / 2.)), "{p:?} a {next:?} hacia {to:?}");
                        p = next;
                        steps += 1;
                        assert!(steps < 14, "{from:?} no llega a {to:?}: {p:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn cells_and_edges_match_the_drawing() {
        let mut h = furnished((900., 1040.));
        for c in 0..CELLS {
            let p = h.center(c);
            assert_eq!(h.cell_at((p.0 + 30., p.1 - 50.)), Some(c));
        }
        assert_eq!((h.cell_at((900., 1100.)), h.cell_at((700., 900.)), h.floor_under((900., 925.))), (None, None, Some(930.)));
        let s = Spot { id: 1, left: 100., right: 1200., y: 900. };
        let seen = h.uncover(s).unwrap();
        assert!(seen.left == 100. && seen.right < 900. - HALF);
        assert_eq!(h.uncover(Spot { y: 300., ..s }).unwrap().right, 1200.);
        // en un solo piso, lo de arriba se guarda pero no cuenta
        h.design.floors = 1;
        assert_eq!((h.vacant(0).len(), h.piece(5), h.cell_at((900., 880.))), (3, None, None));
        assert_eq!((h.down((900., 700.)), h.down((900., 1004.))), (h.ground(900.), h.ground(900.)));
        h.guests[1] = Some(0);
        assert!(!h.vacant(0).iter().any(|v| v.0 == 0));
    }
}
