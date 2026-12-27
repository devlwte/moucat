//! Qué le apetece al gato en modo libre: necesidades que crecen, gustos que aprende y poca repetición.
use super::house::{PIECES, Piece};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Want { Stroll, Explore, Amuse, Nap, Hunt, Follow, Gift, Zoom, Peek, Topple, Ball, House, Visit }
use Want::*;

pub const WANTS: usize = 13;
const ALL: [Want; WANTS] = [Stroll, Explore, Amuse, Nap, Hunt, Follow, Gift, Zoom, Peek, Topple, Ball, House, Visit];

/// Cuánto le gusta cada cosa que hace y cada pieza de la casa, en tanto por ciento: 100 al nacer, entre 50 y 200.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Tastes { pub wants: [usize; WANTS], pub corners: [usize; PIECES] }
pub const NEWBORN: Tastes = Tastes { wants: [100; WANTS], corners: [100; PIECES] };

impl Tastes {
    /// Su rincón de la casa, cuando ya tiene uno que le gusta más que los demás.
    pub fn favorite(&self) -> Option<Piece> {
        let (i, best) = self.corners.iter().enumerate().max_by_key(|c| c.1)?;
        (*best >= 125).then(|| Piece::ALL[i])
    }
}

/// Lo que puede hacer ahora mismo.
pub struct Now {
    pub windows: bool,
    /// El puntero está a la vista y el usuario no escribe.
    pub company: bool,
    pub follow: bool,
    pub ball: bool,
    /// Hay algo libre en la casa.
    pub house: bool,
    /// Hay otro equipo al que cruzar y ya toca.
    pub visit: bool,
}

pub struct Mind {
    taste: [f32; WANTS],
    corners: [f32; PIECES],
    /// Pieza que usa, hasta que el usuario responda.
    corner: Option<Piece>,
    /// Necesidades, de 0 a 1.
    tired: f32,
    fun: f32,
    love: f32,
    curious: f32,
    /// Lo último que hizo, primero lo más reciente.
    recent: [Option<Want>; 3],
    since: f32,
}

impl Mind {
    pub fn new(tastes: Tastes) -> Self {
        let part = |t: usize| t.clamp(50, 200) as f32 / 100.;
        Mind { taste: tastes.wants.map(part), corners: tastes.corners.map(part), corner: None, tired: 0., fun: 0.4, love: 0.4, curious: 0.6, recent: [None; 3], since: 0. }
    }

    pub fn tastes(&self) -> Tastes {
        let whole = |t: f32| (t * 100.).round() as usize;
        Tastes { wants: self.taste.map(whole), corners: self.corners.map(whole) }
    }

    /// Elige entre las piezas libres, más a menudo las que más le gustan.
    pub fn corner<T: Copy>(&self, free: &[(T, Piece)], dice: f32) -> T {
        let weight = |p: Piece| self.corners[p as usize].powi(2);
        let mut left = dice * free.iter().map(|f| weight(f.1)).sum::<f32>();
        free.iter().find(|f| { left -= weight(f.1); left < 0. }).unwrap_or(&free[free.len() - 1]).0
    }

    /// Ya está en la pieza. Lo que elige a menudo se le vuelve costumbre: así cada gato acaba con su rincón.
    pub fn settle(&mut self, p: Piece) {
        self.corner = Some(p);
        if self.recent[0] != Some(House) { return }
        for c in &mut self.corners { *c += (1. - *c) * 0.02 }
        let c = &mut self.corners[p as usize];
        *c = (*c * 1.08).min(2.);
    }

    pub fn live(&mut self, dt: f32, asleep: bool, sleepy: bool) {
        self.since += dt;
        let grow = |v: &mut f32, secs: f32| *v = (*v + dt / secs).clamp(0., 1.);
        grow(&mut self.tired, if asleep { -20. } else if sleepy { 60. } else { 160. });
        if asleep { return }
        grow(&mut self.fun, 100.);
        grow(&mut self.love, 240.);
        grow(&mut self.curious, 120.);
    }

    pub fn miss_you(&mut self) { self.love = 1. }

    /// Elige lo que más le apetece. `dice` da un número entre 0 y 1: el ánimo del momento.
    pub fn choose(&mut self, now: &Now, mut dice: impl FnMut() -> f32) -> Want {
        let score = |w: Want, mood: f32| {
            let need = match w {
                Stroll => 0.3 + 0.3 * self.curious,
                Explore if now.windows => self.curious,
                Amuse => 0.3 + 0.2 * self.fun,
                Nap => 1.8 * self.tired * self.tired,
                Follow if now.follow && now.company => 1.1 * self.love,
                Gift if now.company => 0.95 * self.love,
                Zoom if now.company => 0.8 * self.fun,
                Peek => 0.8 * self.fun,
                Topple if now.windows => 0.9 * self.fun,
                Ball if now.ball => 0.9 * self.fun,
                House if now.house => 0.35 + 0.5 * self.curious,
                Visit if now.visit => 0.4 + 0.6 * self.curious,
                _ => 0.,
            };
            let novelty = match self.recent.iter().position(|r| *r == Some(w)) { Some(0) => 0.1, Some(1) => 0.4, Some(_) => 0.7, None => 1. };
            need * self.taste[w as usize] * novelty * (0.5 + mood)
        };
        let best = ALL.map(|w| (w, score(w, dice()))).into_iter().fold((Stroll, 0.), |a, b| if b.1 > a.1 { b } else { a }).0;
        self.start(best);
        best
    }

    /// Empieza a hacer `w`: esa necesidad queda atendida.
    pub fn start(&mut self, w: Want) {
        match w {
            Zoom | Peek | Topple | Hunt | Ball => self.fun *= 0.35,
            Follow | Gift => self.love *= 0.25,
            Explore | Stroll | House | Visit => self.curious *= 0.4,
            Amuse => self.fun *= 0.8,
            Nap => {}
        }
        // un gusto que nadie alimenta se va olvidando
        let t = &mut self.taste[w as usize];
        *t += (1. - *t) * 0.02;
        self.recent = [Some(w), self.recent[0], self.recent[1]];
        self.since = 0.;
        self.corner = None;
    }

    /// El usuario respondió a lo que acaba de hacer: con mimos o con una sacudida que lo mareó.
    pub fn learn(&mut self, liked: bool) {
        let taught = |t: f32| (t * if liked { 1.2 } else { 0.8 }).clamp(0.5, 2.);
        // en la casa puede quedarse más rato del que vale para lo demás
        if let Some(p) = self.corner.take() { self.corners[p as usize] = taught(self.corners[p as usize]) }
        let Some(w) = self.recent[0] else { return };
        if self.since > 25. { return }
        self.taste[w as usize] = taught(self.taste[w as usize]);
        // una respuesta por cada cosa hecha
        self.since = f32::MAX;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: Now = Now { windows: true, company: true, follow: true, ball: true, house: true, visit: false };

    /// Vive `n` decisiones de 15 s y cuenta cuántas veces hace cada cosa.
    fn count(m: &mut Mind, n: usize, now: &Now, mut after: impl FnMut(&mut Mind, Want)) -> Vec<Want> {
        let mut seed = 99u32;
        (0..n).map(|_| {
            m.live(15., false, false);
            let w = m.choose(now, || { seed = seed.wrapping_mul(1664525).wrapping_add(1013904223); (seed >> 8) as f32 / (1 << 24) as f32 });
            if w == Nap { m.live(60., true, false) }
            after(m, w);
            w
        }).collect()
    }

    fn times(seen: &[Want], w: Want) -> usize { seen.iter().filter(|s| **s == w).count() }

    #[test]
    fn does_a_bit_of_everything_without_repeating() {
        let seen = count(&mut Mind::new(NEWBORN), 1000, &NOW, |_, _| {});
        for w in ALL { if !matches!(w, Hunt | Visit) { assert!(times(&seen, w) > 10, "{w:?}: {}", times(&seen, w)) } }
        let repeats = seen.windows(2).filter(|p| p[0] == p[1]).count();
        assert!(repeats < 30, "{repeats}");
        // seguir al puntero es algo de vez en cuando
        assert!(times(&seen, Follow) < 200, "{}", times(&seen, Follow));
    }

    #[test]
    fn learns_what_you_like_and_remembers_it() {
        let mut m = Mind::new(NEWBORN);
        let before = times(&count(&mut Mind::new(NEWBORN), 500, &NOW, |_, _| {}), Peek);
        count(&mut m, 200, &NOW, |m, w| if w == Peek { m.learn(true) } else if w == Zoom { m.learn(false) });
        let kept = m.tastes();
        assert!(kept.wants[Peek as usize] > 150 && kept.wants[Zoom as usize] < 85, "{kept:?}");
        let after = times(&count(&mut Mind::new(kept), 500, &NOW, |_, _| {}), Peek);
        assert!(after > before, "{after} frente a {before}");
    }

    #[test]
    fn leaves_you_alone_while_you_write() {
        let now = Now { windows: false, company: false, follow: true, ball: false, house: false, visit: false };
        let seen = count(&mut Mind::new(NEWBORN), 300, &now, |_, _| {});
        for w in [Follow, Gift, Zoom, Explore, Topple, Ball] { assert_eq!(times(&seen, w), 0, "{w:?}") }
    }

    #[test]
    fn every_cat_gets_its_own_corner() {
        let all = Piece::ALL.map(|p| (p, p));
        let mut favorites = std::collections::HashSet::new();
        for cat in 1..=8u32 {
            let (mut m, mut seed, mut used) = (Mind::new(NEWBORN), cat * 7919, [0; PIECES]);
            for _ in 0..300 {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                m.start(House);
                let p = m.corner(&all, (seed >> 8) as f32 / (1 << 24) as f32);
                m.settle(p);
                used[p as usize] += 1;
            }
            favorites.extend(m.tastes().favorite());
            // un favorito no le quita las ganas de lo demás
            assert!(used.iter().all(|u| (3..150).contains(u)), "{used:?}");
        }
        assert!(favorites.len() >= 3, "{favorites:?}");
        // los mimos en una pieza cuentan aunque lleve rato en ella, y una sola vez
        let mut m = Mind::new(NEWBORN);
        m.start(Nap);
        m.settle(Piece::Hammock);
        m.live(60., true, false);
        for _ in 0..3 { m.learn(true) }
        assert_eq!(m.tastes(), Tastes { corners: Piece::ALL.map(|p| if p == Piece::Hammock { 120 } else { 100 }), ..NEWBORN });
        assert_eq!(m.tastes().favorite(), None);
    }

    #[test]
    fn late_praise_does_not_count() {
        let mut m = Mind::new(NEWBORN);
        m.start(Gift);
        m.live(30., false, false);
        m.learn(true);
        assert_eq!(m.tastes(), NEWBORN);
    }
}
