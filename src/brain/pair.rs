//! Lo que hacen juntos dos gatos: pelear en broma, mimarse, perseguirse y dormir pegados.
use super::{*, roam::{Area, Plan, Point, inside}};

/// Separación entre dos adultos sentados frente a frente, y pegados.
const APART: f32 = 42.;
const CLOSE: f32 = 30.;
const TOUCHES: u32 = 7;
const BEAT: f32 = 0.55;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Game {
    /// El segundo va junto al primero para empezar otro juego.
    Meet(Play),
    Paws(u32),
    Cuddle,
    /// Carreras que faltan y hasta dónde llega esta; a la mitad cambian los papeles.
    Tag(u32, Point),
    /// Descansan juntos del juego.
    Rest,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Play { Paws, Cuddle, Tag }

const LEGS: u32 = 6;

pub struct Pair {
    wait: f32,
    time: f32,
    game: Option<Game>,
    last: Option<Play>,
    /// `b` viene de otro equipo, y quizá también `a`.
    guest: bool,
    /// La visita juega con el segundo gato de la casa y no con el primero.
    second: bool,
    /// Terminaron un juego sin que nada los interrumpiera.
    done: bool,
}

/// Se turnan la bola para no correr unos encima de otros: va el más cercano y los demás la miran.
pub fn take_turns(ball: Option<f32>, cats: &mut [&mut Brain]) {
    let Some(ball) = ball else { return };
    // hace falta una ventaja clara para quitarle el turno a otro
    let far = |c: &Brain| (c.pos.0 - ball).abs() + if c.body.waits { 60. } else { 0. };
    // los que juegan entre ellos no corren tras la bola
    let plays = |c: &Brain| c.has_playmate() && !c.together();
    let first = cats.iter().enumerate().filter(|c| plays(c.1)).min_by(|a, b| far(a.1).total_cmp(&far(b.1))).map(|c| c.0);
    for (i, c) in cats.iter_mut().enumerate() { c.body.waits = plays(c) && first != Some(i) }
}

impl Pair {
    /// Al poco de conocerse ya se acercan.
    pub fn new() -> Self { Pair { wait: 3., time: 0., game: None, last: None, guest: false, second: false, done: false } }

    /// Con una visita. Si ya son amigos, lo primero es saludarse con mimos.
    pub fn with_guest(friends: bool) -> Self { Pair { guest: true, game: None, last: friends.then_some(Play::Tag), ..Self::new() } }

    /// Va después de `Brain::step` de todos. Juega con el primer gato y, si no está o anda ocupado, con el segundo.
    /// Cada gato va con el monitor donde está. Devuelve si terminaron un juego.
    pub fn host(&mut self, first: (&mut Brain, Area), away: bool, second: Option<(&mut Brain, Area)>, guest: &mut Brain, dt: f32) -> bool {
        if self.game.is_none() { self.second = second.as_ref().is_some_and(|s| away || !first.0.ready() && s.0.ready()) }
        match second {
            Some((s, area)) if self.second => {
                // la casa la guarda el primero
                std::mem::swap(&mut first.0.home, &mut s.home);
                self.step(s, guest, dt, area);
                std::mem::swap(&mut first.0.home, &mut s.home);
            }
            _ if !away && !self.second => self.step(first.0, guest, dt, first.1),
            _ => if self.game.take().is_some() { guest.stop_playing() },
        }
        std::mem::take(&mut self.done)
    }

    /// Dos visitas. `home` es la de la casa. Devuelve si terminaron un juego: ya les toca a otras dos.
    pub fn mingle(&mut self, home: &mut Home, a: &mut Brain, b: &mut Brain, dt: f32, area: Area) -> bool {
        std::mem::swap(home, &mut a.home);
        self.step(a, b, dt, area);
        std::mem::swap(home, &mut a.home);
        std::mem::take(&mut self.done)
    }

    /// La visita desaparece: a quien jugaba con ella hay que soltarlo.
    pub fn part(&self, first: &mut Brain, second: Option<&mut Brain>) {
        if self.game.is_none() { return }
        if let Some(c) = if self.second { second } else { Some(first) } { c.stop_playing() }
    }

    /// Va después de `Brain::step` de los dos. `b` siempre vive en modo libre.
    pub fn step(&mut self, a: &mut Brain, b: &mut Brain, dt: f32, area: Area) {
        self.wait -= dt;
        let Some(game) = self.game else { return self.propose(a, b, area) };
        // uno se fue: movieron el mouse, lanzaron la bola…
        if !a.together() || !b.together() || a.ball_calls() { return self.end(a, b) }
        self.time += dt;
        let size = (a.body.stature + b.body.stature) / 2.;
        // rodean la casa, que solo la tiene `a`
        let house = a.home.house;
        let past = |from: Point, to: Point| house.map_or(to, |h| h.around(from, to));
        for c in [&mut *a, &mut *b] {
            if matches!(c.anim, SwatL | SwatR | SwatBoth | Dizzy) && c.t >= c.anim.timing().1 { c.set(Sit) }
        }
        match game {
            Game::Meet(play) => {
                let gap = if play == Play::Cuddle { CLOSE } else { APART } * size;
                let mut side = if b.pos.0 < a.pos.0 { -gap } else { gap };
                if !(area.0 + 30.0..area.2 - 30.).contains(&(a.pos.0 + side)) { side = -side }
                let to = (a.pos.0 + side, a.pos.1);
                let dist = (to.0 - b.pos.0).hypot(to.1 - b.pos.1);
                a.set(Sit);
                a.face(b.pos.0);
                if dist > 0.5 {
                    if self.time > 20. { return self.end(a, b) }
                    let speed = (dist * 2.).clamp(110., 360.);
                    b.go(past(b.pos, to), speed, dt);
                    return b.set(if speed > 300. { Run } else { Walk });
                }
                b.set(Sit);
                b.face(a.pos.0);
                self.play(match play {
                    Play::Paws => Game::Paws(0),
                    Play::Cuddle => Game::Cuddle,
                    Play::Tag => Game::Tag(LEGS, a.pos),
                });
            }
            Game::Paws(done) => {
                if self.time < BEAT { return }
                if done == TOUCHES { return self.play(Game::Rest) }
                self.play(Game::Paws(done + 1));
                let (hits, gets) = if done % 2 == 0 { (a, b) } else { (b, a) };
                let last = done + 1 == TOUCHES;
                let paw = if last { SwatBoth } else { hits.roam.pick(&[SwatL, SwatR]) };
                hits.set(paw);
                (hits.t, hits.cue) = (0., Some(paw));
                // el último toque lo deja viendo estrellas; se le pasa enseguida
                if last { gets.set(Dizzy) }
            }
            Game::Cuddle => {
                let (licks, purrs) = if self.time < 2.4 { (a, b) } else { (b, a) };
                if self.time < 4.8 {
                    licks.set(Groom);
                    purrs.set(Purr);
                } else {
                    self.done = true;
                    self.end(licks, purrs);
                }
            }
            Game::Tag(legs, to) => {
                let (runs, chases) = if legs > LEGS / 2 { (a, b) } else { (b, a) };
                if self.time > 25. { return self.end(runs, chases) }
                if (to.0 - runs.pos.0).hypot(to.1 - runs.pos.1) < 1. {
                    if legs == 0 {
                        runs.set(Sit);
                        chases.set(Sit);
                        runs.face(chases.pos.0);
                        chases.face(runs.pos.0);
                        return self.play(Game::Rest);
                    }
                    let middle = (area.0 + area.2) / 2.;
                    let r = &mut runs.roam;
                    // no cruza una pantalla ancha entera: serían carreras muy largas
                    let far = r.between(250., 600.);
                    let to = (runs.pos.0 + if runs.pos.0 < middle { far } else { -far }, runs.pos.1 + r.between(-140., 140.));
                    self.game = Some(Game::Tag(legs - 1, house.map_or(inside(to, area), |h| h.clear(inside(to, area)))));
                    // la pillaron: ahora persigue ella
                    if legs == LEGS / 2 + 1 {
                        chases.set(SwatR);
                        chases.face(runs.pos.0);
                        (chases.t, chases.cue) = (0., Some(SwatR));
                    }
                    return;
                }
                if !matches!(runs.anim, SwatR) {
                    runs.go(past(runs.pos, to), 400., dt);
                    runs.set(Run);
                }
                let gap = (runs.pos.0 - chases.pos.0).hypot(runs.pos.1 - chases.pos.1);
                if matches!(chases.anim, SwatR) { return }
                if gap > 48. * size {
                    chases.go(past(chases.pos, runs.pos), 385., dt);
                    chases.set(Run);
                } else {
                    chases.set(Sit);
                    chases.face(runs.pos.0);
                }
            }
            Game::Rest => {
                if a.anim != Dizzy { a.set(Purr) }
                if b.anim != Dizzy { b.set(Purr) }
                if self.time > 2.4 {
                    self.done = true;
                    self.end(a, b);
                }
            }
        }
    }

    fn play(&mut self, game: Game) { (self.game, self.time) = (Some(game), 0.) }

    fn end(&mut self, a: &mut Brain, b: &mut Brain) {
        for c in [a, &mut *b] {
            if !c.together() { continue }
            c.set(Sit);
            c.roam.plan = Plan::Idle(if c.free { c.roam.between(2., 5.) } else { 0. });
        }
        self.game = None;
        self.wait = b.roam.between(25., 70.);
    }

    fn propose(&mut self, a: &mut Brain, b: &mut Brain, area: Area) {
        let (dx, dy) = (a.pos.0 - b.pos.0, a.pos.1 - b.pos.1);
        // la casa solo la tiene `a`; en lo alto de ella no hay sitio para juegos
        let house = a.home.house;
        let aloft = |c: &Brain| house.is_some_and(|h| c.standing_on().is_none() && h.aloft(c.pos));
        // si coinciden en el mismo sitio, uno se aparta
        if dx.abs() < 24. && dy.abs() < 20. && a.anim == Sit && b.ready() && !aloft(b) {
            let away = if dx > 0. && b.pos.0 - 60. > area.0 + 30. || b.pos.0 + 60. > area.2 - 30. { -60. } else { 60. };
            return b.start(Plan::Go { spot: None, to: inside((b.pos.0 + away, b.pos.1), area), then: Sit });
        }
        if self.wait > 0. || dx.hypot(dy) > 1500. { return }
        let (bed, right) = (a.home.bed, a.home.right);
        for turn in 0..2 {
            let (sleeper, other) = if turn == 0 { (&*a, &mut *b) } else { (&*b, &mut *a) };
            if sleeper.anim != Sleep || !other.free || !other.ready() { continue }
            // en la cama hay sitio para los dos; si no, se acurruca a su lado
            let in_bed = sleeper.body.cushion(bed).is_some_and(|c| (c.0 - sleeper.pos.0).hypot(c.1 - sleeper.pos.1) < 5.);
            if aloft(sleeper) && !in_bed || aloft(other) || in_bed && (self.guest || !other.has_seat(right, 0)) { continue }
            let side = if other.pos.0 < sleeper.pos.0 && sleeper.pos.0 - CLOSE > area.0 + 30. || sleeper.pos.0 + CLOSE > area.2 - 30. { -CLOSE } else { CLOSE };
            let to = if in_bed { (sleeper.pos.0 - 2. * sleeper.body.seat, sleeper.pos.1) } else { (sleeper.pos.0 + side, sleeper.pos.1) };
            other.start(Plan::Go { spot: None, to, then: Sleep });
            self.wait = other.roam.between(60., 120.);
            // el segundo no tiene la casa en este momento: si no se aparta aquí, otro podría elegir el mismo sitio
            if in_bed && other.body.seat > 0. { a.home.right[0] = Some(b.who()) }
            return;
        }
        if !a.ready() || !b.ready() || aloft(a) || aloft(b) { return }
        let plays: Vec<Play> = [Play::Paws, Play::Cuddle, Play::Tag].into_iter().filter(|p| Some(*p) != self.last).collect();
        let play = if self.guest && self.last == Some(Play::Tag) { Play::Cuddle } else { b.roam.pick(&plays) };
        self.last = Some(play);
        a.start(Plan::Together);
        b.start(Plan::Together);
        self.play(Game::Meet(play));
    }
}

#[cfg(test)]
mod tests {
    use super::{*, super::home::Ball};

    const AREA: Area = (0., 0., 1920., 1080.);
    const DT: f32 = 1. / 60.;

    fn two(first_free: bool) -> (Brain, Brain, Pair) {
        let (mut a, mut b) = (Brain::new((900., 700.)), Brain::new((400., 500.)));
        a.set_free(first_free, 7);
        b.set_free(true, 21);
        (a.body.seat, b.body.seat) = (-13., 13.);
        a.home.room = (0., 0., 1920., 1040.);
        (a, b, Pair::new())
    }

    fn tick(a: &mut Brain, b: &mut Brain, p: &mut Pair, cur: Point) {
        let old = [a.pos, b.pos];
        let boxed = [a.hidden_in(a.home.house), b.hidden_in(a.home.house)];
        a.home.step(DT);
        a.step(DT, cur, AREA);
        std::mem::swap(&mut a.home, &mut b.home);
        b.step(DT, cur, AREA);
        std::mem::swap(&mut a.home, &mut b.home);
        take_turns(a.home.ball.as_ref().map(|b| b.pos.0), &mut [a, b]);
        p.step(a, b, DT, AREA);
        for (c, was) in [&*a, &*b].into_iter().zip(boxed) {
            assert!(was == c.hidden_in(a.home.house) || !c.free || matches!(c.roam.plan, Plan::Leap { .. }), "{was:?} {:?} {:?}", c.roam.plan, p.game);
        }
        for (c, old) in [&*a, &*b].into_iter().zip(old) {
            let moved = (c.pos.0 - old.0).hypot(c.pos.1 - old.1);
            roam::tests::steps(c, old);
            // solo escondido bajo la pantalla cambia de sitio de golpe
            assert!(moved < 12. || old.1 > 1100. || !c.free, "salto de {moved} en {:?} {:?}", c.roam.plan, p.game);
            assert!((0.0..1920.).contains(&c.pos.0), "{:?}", c.pos);
            if !c.anim.any_way() {
                assert!(matches!(c.dir, 1 | 3), "{:?} de espaldas en {:?}", c.anim, c.roam.plan);
            }
            assert_eq!(c.together(), p.game.is_some(), "{:?} {:?}", c.roam.plan, p.game);
        }
        if matches!(p.game, Some(Game::Paws(_) | Game::Cuddle | Game::Rest)) {
            let (left, right) = if a.pos.0 < b.pos.0 { (&*a, &*b) } else { (&*b, &*a) };
            assert_eq!((left.dir, right.dir), (1, 3), "no se miran en {:?}: {:?} {:?}", p.game, left.anim, right.anim);
        }
    }

    /// Un paso con dos visitas, en el mismo orden que el programa.
    fn party(a: &mut Brain, b: &mut Brain, p: &mut Pair, cur: Point, guests: &mut [(Brain, Pair); 2], among: &mut Pair) {
        a.home.step(DT);
        a.step(DT, cur, AREA);
        std::mem::swap(&mut a.home, &mut b.home);
        b.step(DT, cur, AREA);
        std::mem::swap(&mut a.home, &mut b.home);
        p.step(a, b, DT, AREA);
        for (g, pair) in guests.iter_mut() {
            std::mem::swap(&mut a.home, &mut g.home);
            g.step(DT, cur, AREA);
            std::mem::swap(&mut a.home, &mut g.home);
            pair.host((a, AREA), false, Some((b, AREA)), g, DT);
        }
        let [(x, _), (y, _)] = guests;
        among.mingle(&mut a.home, x, y, DT, AREA);
        take_turns(a.home.ball.as_ref().map(|b| b.pos.0), &mut [a, b, x, y]);
    }

    #[test]
    fn they_share_an_hour() {
        let (mut a, mut b, mut p) = two(true);
        (a.home.bed, a.home.bowl, a.home.ball) = (Some((1700., 1010.)), Some((1400., 1010.)), Some(Ball::new((800., 90.))));
        let (mut seen, mut slept, mut in_bed, mut playing) = (vec![], 0., 0., 0.);
        for i in 0..3600 * 60 {
            let cur = if i % 3000 < 60 { (300. + (i % 1100) as f32, 400.) } else { a.last_cur.unwrap_or((300., 300.)) };
            tick(&mut a, &mut b, &mut p, cur);
            if p.game.is_some() { playing += DT }
            if p.last.is_some() && seen.last() != Some(&p.last) { seen.push(p.last) }
            if a.anim == Sleep && b.anim == Sleep {
                slept += DT;
                assert!((a.pos.0 - b.pos.0).hypot(a.pos.1 - b.pos.1) > 20., "uno encima del otro");
                if a.pos == (1687., 980.) && b.pos == (1713., 980.) { in_bed += DT }
            }
        }
        for g in [Play::Paws, Play::Cuddle, Play::Tag] { assert!(seen.iter().filter(|s| **s == Some(g)).count() >= 2, "{g:?}: {seen:?}") }
        assert!(slept > 60. && in_bed > 30., "{slept} {in_bed}");
        // también hacen su vida por separado
        assert!((120.0..1500.).contains(&playing), "{playing}");
    }

    #[test]
    fn they_share_the_house() {
        for free in [true, false] {
            let (mut a, mut b, mut p) = two(free);
            a.home.house = Some(house::tests::furnished((1500., 1040.)));
            a.home.bed = Some((1460., 914.));
            // piensan lo mismo a la vez: no deben elegir el mismo hueco
            for c in [&mut a, &mut b] { c.set_free(false, 0); c.set_free(true, 5) }
            a.set_free(free, 5);
            let (mut both, mut in_use, mut floating) = (0., [0.; 2], [0.; 2]);
            for i in 0..2 * 3600 * 60 {
                let cur = if i % 9000 < 60 { (300. + (i % 1100) as f32, 400.) } else { a.last_cur.unwrap_or((300., 300.)) };
                tick(&mut a, &mut b, &mut p, cur);
                let using = [&a, &b].map(|c| if let Plan::Use(cell, ..) = c.roam.plan { Some(cell) } else { None });
                assert!(using[0].is_none() || using[0] != using[1], "los dos en {using:?}");
                assert!(a.hidden_in(a.home.house).is_none() || b.hidden_in(a.home.house).is_none());
                assert!(a.watching().is_none() || b.watching().is_none());
                for (k, u) in using.iter().enumerate() { if u.is_some() { in_use[k] += DT } }
                if using[0].is_some() && using[1].is_some() { both += DT }
                let (house, bed) = (a.home.house, a.home.bed);
                for (c, floating) in [&a, &b].into_iter().zip(&mut floating) {
                    *floating = if !c.free || roam::tests::stands_well(c, house, bed) { 0. } else { *floating + DT };
                    assert!(*floating < 3.5, "flota: {:?} {:?}", c.pos, c.roam.plan);
                }
            }
            assert!(in_use[1] > 300. && in_use[0] > 60., "libre {free}: {in_use:?}");
            assert!(!free || both > 30., "{both}");
        }
    }

    /// Con uno acompañando al puntero o los dos libres, casi nunca se tapan.
    #[test]
    fn they_rarely_overlap() {
        for free in [true, false] {
            let (mut a, mut b, mut p) = two(free);
            a.home.ball = Some(Ball::new((800., 90.)));
            let (mut hidden, mut fetching, mut stacked) = (0., 0., 0.);
            for i in 0..3600 * 60 {
                let cur = if i % 2400 < 60 { (300. + (i % 1100) as f32, 400.) } else { a.last_cur.unwrap_or((300., 300.)) };
                tick(&mut a, &mut b, &mut p, cur);
                if (a.pos.0 - b.pos.0).abs() < 18. && (a.pos.1 - b.pos.1).abs() < 18. { hidden += DT }
                // los dos detrás de la bola
                if i % 7200 == 0 { a.home.let_go() }
                if a.has_playmate() && b.has_playmate() && p.game.is_none() {
                    fetching += DT;
                    if (a.pos.0 - b.pos.0).hypot(a.pos.1 - b.pos.1) < 18. { stacked += DT }
                }
            }
            assert!(hidden < 72., "libre {free}: {hidden} s");
            assert!(fetching > 60. && stacked < fetching * 0.15, "libre {free}: {stacked} de {fetching} s");
        }
    }

    #[test]
    fn moving_the_mouse_ends_the_game() {
        let (mut a, mut b, mut p) = two(false);
        let mut secs = 0.;
        while !matches!(p.game, Some(Game::Paws(_) | Game::Cuddle | Game::Tag(..))) {
            tick(&mut a, &mut b, &mut p, (860., 690.));
            secs += DT;
            assert!(secs < 90., "no juegan");
        }
        for _ in 0..180 { tick(&mut a, &mut b, &mut p, (300., 300.)) }
        assert!(p.game.is_none() && (a.pos.0 - 344.).abs() < 25., "{:?} {:?}", a.pos, p.game);
    }

    #[test]
    fn one_can_leave_mid_game() {
        let (mut a, mut b, mut p) = two(false);
        while p.game.is_none() { tick(&mut a, &mut b, &mut p, (860., 690.)) }
        a.live_alone();
        for _ in 0..180 { a.step(DT, (300., 300.), AREA) }
        assert!((a.pos.0 - 344.).abs() < 25., "{:?}", a.pos);
    }

    #[test]
    fn both_run_after_a_thrown_ball() {
        let (mut a, mut b, mut p) = two(true);
        while p.game.is_none() { tick(&mut a, &mut b, &mut p, (300., 300.)) }
        a.home.ball = Some(Ball::new((1000., 600.)));
        a.home.let_go();
        for _ in 0..30 { tick(&mut a, &mut b, &mut p, (300., 300.)) }
        assert!(matches!((a.roam.plan, b.roam.plan), (Plan::Fetch(..), Plan::Fetch(..))), "{:?} {:?}", a.roam.plan, b.roam.plan);
    }

    /// Tres en casa, uno de visita: juega con quien puede y nadie se queda esperando a quien ya no está.
    #[test]
    fn a_guest_plays_with_whoever_is_there() {
        for (free, away, with_second) in [(true, false, true), (false, false, true), (true, true, true), (true, false, false)] {
            let (mut a, mut b, mut p) = two(free);
            let mut g = Brain::new((1200., 600.));
            g.set_free(true, 99);
            (a.home.bed, a.home.ball, a.home.house) = (Some((1700., 1010.)), Some(Ball::new((800., 90.))), Some(house::tests::furnished((500., 1040.))));
            std::mem::swap(&mut a.home, &mut g.home);
            g.call_on(1, 13.);
            std::mem::swap(&mut a.home, &mut g.home);
            let (mut visit, mut games, mut with_b) = (Pair::with_guest(true), 0, 0);
            let mut first_play = None;
            for i in 0..1200 * 60 {
                let cur = if i % 3000 < 60 { (300. + (i % 1100) as f32, 400.) } else { a.last_cur.unwrap_or((300., 300.)) };
                a.home.step(DT);
                if !away { a.step(DT, cur, AREA) }
                std::mem::swap(&mut a.home, &mut b.home);
                b.step(DT, cur, AREA);
                std::mem::swap(&mut a.home, &mut b.home);
                if !away && with_second { p.step(&mut a, &mut b, DT, AREA) }
                let old = g.pos;
                std::mem::swap(&mut a.home, &mut g.home);
                g.step(DT, cur, AREA);
                std::mem::swap(&mut a.home, &mut g.home);
                games += visit.host((&mut a, AREA), away, with_second.then_some((&mut b, AREA)), &mut g, DT) as u32;
                let ball = a.home.ball.as_ref().map(|b| b.pos.0);
                if away { take_turns(ball, &mut [&mut b, &mut g]) } else { take_turns(ball, &mut [&mut a, &mut b, &mut g]) }
                assert!((g.pos.0 - old.0).hypot(g.pos.1 - old.1) < 12. || old.1 > 1100., "{:?}", g.roam.plan);
                if first_play.is_none() { first_play = visit.game.and(visit.last) }
                if visit.game.is_some() && visit.second { with_b += 1 }
                assert_eq!(g.together(), visit.game.is_some());
                let busy = [p.game.is_some() || visit.game.is_some() && !visit.second, p.game.is_some() || visit.game.is_some() && visit.second];
                assert_eq!([a.together(), b.together()], busy, "libre {free} fuera {away}");
            }
            assert_eq!(first_play, Some(Play::Cuddle), "los amigos se saludan");
            assert!(games >= 2 && (!away || with_b > 0), "libre {free} fuera {away}: {games} {with_b}");
        }
    }

    /// Dos de casa y dos visitas con la casa, la cama, el plato y la bola: usan todo sin estorbarse.
    #[test]
    fn guests_make_themselves_at_home() {
        let (mut a, mut b, mut p) = two(true);
        let bed = Some((1300., 1010.));
        (a.home.bed, a.home.bowl, a.home.ball, a.home.house) = (bed, Some((900., 1010.)), Some(Ball::new((800., 90.))), Some(house::tests::furnished((500., 1040.))));
        let mut guests = [1, 2].map(|i| {
            let mut g = Brain::new((1200. + 200. * i as f32, 600.));
            g.set_free(true, 99 * i as u32);
            std::mem::swap(&mut a.home, &mut g.home);
            g.call_on(i, 13.);
            std::mem::swap(&mut a.home, &mut g.home);
            (g, Pair::with_guest(false))
        });
        let mut among = Pair::with_guest(false);
        let (mut used, mut slept, mut ate, mut fetched, mut together, mut floating) = (0, 0, 0, 0, 0, [0.; 2]);
        for i in 0..2 * 3600 * 60 {
            let cur = if i % 9000 < 60 { (300. + (i % 1100) as f32, 400.) } else { a.last_cur.unwrap_or((300., 300.)) };
            if i % 20000 == 0 { (a.home.food, _) = (home::FULL, a.home.let_go()) }
            party(&mut a, &mut b, &mut p, cur, &mut guests, &mut among);
            let cells: Vec<usize> = [&a, &b, &guests[0].0, &guests[1].0].iter().filter_map(|c| if let Plan::Use(cell, ..) = c.roam.plan { Some(cell) } else { None }).collect();
            assert!((1..cells.len()).all(|i| !cells[..i].contains(&cells[i])), "dos en el mismo hueco: {cells:?}");
            let on_right = [&b, &guests[0].0, &guests[1].0].iter().filter(|c| c.anim == Sleep && c.body.cushion(bed).is_some_and(|q| (q.0 - c.pos.0).hypot(q.1 - c.pos.1) < 1.)).count();
            assert!(on_right <= 1, "dos en el mismo lado de la cama");
            for (k, (g, _)) in guests.iter().enumerate() {
                assert!(g.hidden_in(a.home.house).is_none() && g.watching().is_none());
                used += matches!(g.roam.plan, Plan::Use(..)) as u32;
                slept += (g.anim == Sleep && g.body.cushion(bed) == Some(g.pos)) as u32;
                ate += (g.anim == Munch) as u32;
                fetched += matches!(g.roam.plan, Plan::Fetch(..)) as u32;
                floating[k] = if roam::tests::stands_well(g, a.home.house, bed) { 0. } else { floating[k] + DT };
                assert!(floating[k] < 3.5, "flota: {:?} {:?}", g.pos, g.roam.plan);
            }
            together += among.game.is_some() as u32;
        }
        assert!(used > 3600 && slept > 600 && ate > 60 && fetched > 600 && together > 1200, "{used} {slept} {ate} {fetched} {together}");
        // al irse dejan libre lo que ocupaban
        for (g, _) in &guests { a.home.vacate(g.who()) }
        assert!(a.home.house.unwrap().guests[2..].iter().all(|c| c.is_none()) && a.home.right.iter().all(|r| r.is_none_or(|w| w < 2)));
    }

    #[test]
    fn nobody_waits_for_a_guest_who_left() {
        let (mut a, _, _) = two(true);
        let (mut g, mut p) = (Brain::new((1200., 600.)), Pair::with_guest(false));
        g.set_free(true, 99);
        while p.game.is_none() {
            a.step(DT, (300., 300.), AREA);
            g.step(DT, (300., 300.), AREA);
            p.host((&mut a, AREA), false, None, &mut g, DT);
        }
        // se va el de casa
        let mut other = Pair { ..p };
        other.host((&mut a, AREA), true, None, &mut g, DT);
        assert!(!g.together());
        // se va la visita
        p.part(&mut a, None);
        assert!(!a.together());
    }

    #[test]
    fn they_do_not_sit_on_each_other() {
        let (mut a, mut b, mut p) = two(false);
        p.wait = 99.;
        (a.pos, b.pos) = ((944., 714.), (950., 712.));
        for _ in 0..180 { tick(&mut a, &mut b, &mut p, (900., 700.)) }
        assert!((a.pos.0 - b.pos.0).abs() > 40., "{:?} {:?}", a.pos, b.pos);
    }
}
