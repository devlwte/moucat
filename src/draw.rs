//! Dibujo del gato: esqueleto 3D proyectado a formas 2D por distancia (SDF).
use crate::skins::{BOW, COLLARS, CROWN, FLOWER, Look, Marks, NIGHTCAP, Rgb, SKINS};
use std::f32::consts::{PI, TAU};

/// Lado del cuadro en unidades lógicas (1 unidad = 1 px al 100 %).
pub const SIDE: f32 = 96.0;
const CX: f32 = 48.0;
const GROUND: f32 = 78.0;
const OUTLINE: f32 = 2.0;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Anim { Sit, Walk, Run, Sleep, SwatL, SwatR, SwatBoth, Curl, Purr, Dizzy, Stretch, Meow, Carry, Type, Dance, Groom, Hunt, Chase, Yawn, Eat, Catch, Tired, Cheer, Rest, Sniff, Notice, Stalk, Wiggle, Leap, Topple, Bring, Offer, Munch, Hungry }
use Anim::*;

impl Anim {
    /// (cuadros, segundos que dura el ciclo)
    pub fn timing(self) -> (u32, f32) {
        match self {
            Sit => (32, 4.0),
            Walk => (12, 0.6),
            Run => (10, 0.36),
            Sleep => (12, 2.4),
            SwatL | SwatR => (16, 0.36),
            SwatBoth => (24, 0.56),
            Curl => (12, 0.6),
            Purr => (24, 1.2),
            Dizzy => (32, 2.2),
            Stretch => (12, 0.6),
            Meow => (20, 1.0),
            Carry => (12, 0.5),
            Type => (8, 0.24),
            Dance => (16, 1.0),
            Groom => (24, 2.4),
            Hunt => (36, 3.2),
            Chase => (8, 0.4),
            Yawn => (16, 1.8),
            Eat => (32, 2.0),
            Catch => (28, 1.6),
            Tired => (24, 3.0),
            Cheer => (24, 1.4),
            Rest => (36, 4.0),
            Sniff => (32, 2.4),
            Notice => (16, 0.7),
            Stalk => (16, 1.0),
            Wiggle => (12, 0.4),
            Leap => (14, 0.45),
            Topple => (48, 3.6),
            Bring => (12, 0.5),
            Offer => (32, 2.6),
            Munch => (48, 4.8),
            Hungry => (48, 3.6),
        }
    }

    /// Vale para las ocho direcciones. Las demás solo para 1 y 3, de frente.
    pub fn any_way(self) -> bool { matches!(self, Walk | Run | Stretch | Carry | Bring | Chase | Sniff | Stalk | Wiggle | Leap | Munch) }
}

type V3 = [f32; 3];
pub type V2 = [f32; 2];

#[derive(PartialEq)]
enum Eyes { Open, Wide, Closed, Happy, Crossed }

struct Pose {
    pelvis: (V3, f32),
    chest: (V3, f32),
    head: V3,
    /// delantera izq., delantera der., trasera izq., trasera der.
    legs: [(V3, V3); 4],
    raised: [bool; 2],
    tail: [V3; 4],
    roll: f32,
    eyes: Eyes,
    mouth: f32,
}

fn sit() -> Pose {
    Pose {
        pelvis: ([0., 11., -7.], 10.5),
        chest: ([0., 21., 2.], 8.),
        head: [0., 37., 6.],
        legs: [
            ([-4., 18., 6.], [-4., 3., 9.]), ([4., 18., 6.], [4., 3., 9.]),
            ([-8., 6., -4.], [-8.5, 3., 4.]), ([8., 6., -4.], [8.5, 3., 4.]),
        ],
        raised: [false; 2],
        tail: [[0., 5., -14.], [12., 4.5, -9.], [14., 3.2, 2.], [7., 3.2, 12.]],
        roll: 0.,
        eyes: Eyes::Open,
        mouth: 0.,
    }
}

fn stand() -> Pose {
    Pose {
        pelvis: ([0., 19., -12.], 8.5),
        chest: ([0., 20., 9.], 8.),
        head: [0., 34., 17.],
        legs: [
            ([-4.5, 15., 11.], [-4.5, 3., 12.]), ([4.5, 15., 11.], [4.5, 3., 12.]),
            ([-5., 15., -13.], [-5., 3., -14.]), ([5., 15., -13.], [5., 3., -14.]),
        ],
        raised: [false; 2],
        tail: [[0., 22., -18.], [0., 27., -28.], [0., 38., -29.], [0., 47., -24.]],
        roll: 0.,
        eyes: Eyes::Open,
        mouth: 0.,
    }
}

/// Agazapado, listo para saltar.
fn crouch() -> Pose {
    let mut p = stand();
    p.pelvis.0[1] = 14.;
    p.chest.0[1] = 12.;
    p.head = [0., 22., 20.];
    for leg in &mut p.legs { leg.0[1] = 9. }
    p.legs[0].1[2] += 4.;
    p.legs[1].1[2] += 4.;
    p.tail = [[0., 16., -18.], [0., 13., -25.], [0., 9., -30.], [0., 9., -35.]];
    p.eyes = Eyes::Wide;
    p
}

fn ball() -> Pose {
    Pose {
        pelvis: ([0., 11., -7.], 11.),
        chest: ([0., 11., 5.], 10.),
        head: [3., 13., 12.],
        legs: [
            ([-4., 7., 8.], [-5., 4., 13.]), ([4., 7., 8.], [5., 4., 13.]),
            ([-7., 7., -4.], [-9., 4., 3.]), ([7., 7., -4.], [9., 4., 3.]),
        ],
        raised: [false; 2],
        tail: [[0., 7., -13.], [8., 4., -13.], [12., 3.5, -4.], [9., 3.5, 7.]],
        roll: 0.,
        eyes: Eyes::Closed,
        mouth: 0.,
    }
}

fn pose(anim: Anim, t: f32) -> Pose {
    let w = (t * TAU).sin();
    match anim {
        Sit => {
            let mut p = sit();
            p.tail[3][1] += 1.5 * (1. + w);
            p.tail[3][0] += 1.5 * w;
            p.chest.0[1] += 0.4 * w;
            p.head[1] += 0.5 * w;
            if t > 0.93 { p.eyes = Eyes::Closed }
            p
        }
        Walk | Run | Carry | Bring | Chase => {
            let mut p = stand();
            let run = anim == Run;
            let (stride, lift, phases) = if run { (10., 6., [0., 0.1, 0.5, 0.6]) } else { (6., 4., [0., 0.5, 0.5, 0.]) };
            for (leg, ph) in p.legs.iter_mut().zip(phases) {
                let a = (t + ph) * TAU;
                leg.1[2] += stride * a.sin();
                leg.1[1] += lift * a.cos().max(0.);
            }
            let bob = (t * TAU * if run { 1. } else { 2. }).cos();
            p.pelvis.0[1] += bob;
            p.chest.0[1] -= bob;
            p.head[1] += bob * 0.7 + if matches!(anim, Carry | Bring) { 2. } else { 0. };
            if anim == Chase {
                p.tail = [[0., 22., -18.], [5., 24., -27.], [15., 25., -28.], [21., 26., -20.]];
                p.head[0] += 2.;
            }
            if run { p.tail = [[0., 22., -18.], [0., 25., -26.], [0., 30., -33.], [0., 38., -38.]] }
            for (i, v) in p.tail.iter_mut().enumerate() {
                v[0] += w * i as f32 * 1.5;
            }
            p
        }
        Stalk => {
            let mut p = crouch();
            for (leg, ph) in p.legs.iter_mut().zip([0., 0.5, 0.5, 0.]) {
                let a = (t + ph) * TAU;
                leg.1[2] += 4. * a.sin();
                leg.1[1] += 2.5 * a.cos().max(0.);
            }
            p.chest.0[1] += 0.8 * (t * TAU * 2.).cos();
            p.tail[3][0] += 5. * w;
            p.tail[2][0] += 2. * w;
            p
        }
        Wiggle => {
            let mut p = crouch();
            p.pelvis.0[1] += 3.;
            p.pelvis.0[0] += 3. * w;
            p.head[1] -= 1.;
            for (i, v) in p.tail.iter_mut().enumerate() {
                v[0] += 3. * w + i as f32 * 2.5 * (t * TAU - i as f32 * 0.7).sin();
                v[1] += 3.;
            }
            p
        }
        Leap => {
            let mut p = stand();
            let (up, reach) = (12. * 4. * t * (1. - t), (t * PI).sin());
            for (i, leg) in p.legs.iter_mut().enumerate() {
                let s = if i < 2 { 1. } else { -1. };
                leg.1[2] += s * 10. * reach;
                leg.1[1] += 5. * reach + up;
                leg.0[1] += up;
            }
            // sube con el pecho y baja con las patas delanteras
            let tilt = 4. * (t * TAU).sin();
            p.chest.0[1] += up + tilt;
            p.head[1] += up + tilt - 4. * reach;
            p.pelvis.0[1] += up - tilt;
            p.tail = [[0., 22., -18.], [0., 24., -26.], [0., 27., -32.], [0., 32., -36.]];
            for v in &mut p.tail { v[1] += up - tilt }
            p.eyes = Eyes::Wide;
            p
        }
        Sniff => {
            let mut p = stand();
            let k = (t * 6.).min((1. - t) * 6.).min(1.);
            p.head[1] -= k * (15. - 1.2 * (t * TAU * 6.).sin());
            p.head[2] += k * 5.;
            p.head[0] += k * 3. * (t * TAU * 1.5).sin();
            p.chest.0[1] -= 3. * k;
            p.tail[3][0] += 4. * (t * TAU * 2.).sin();
            p
        }
        Topple => {
            let mut p = sit();
            let k = (t * 8.).min((0.72 - t) * 8.).clamp(0., 1.);
            p.raised[1] = true;
            p.legs[1] = ([4.5, 18., 6.], [4. + k, 3. + 8. * k, 9. + k * (6. + cup_push(t))]);
            // mira la taza, te mira a ti y se hace el inocente
            p.head[1] -= 1.5 * k;
            p.head[2] += 2. * k;
            if t > 0.72 { p.eyes = Eyes::Happy }
            p
        }
        Munch => {
            let mut p = stand();
            let k = (t * 12.).min((1. - t) * 12.).min(1.);
            let chew = (t * TAU * 12.).sin();
            p.head[1] -= k * (18. - 1.4 * chew);
            p.head[2] += k * 7.;
            p.chest.0[1] -= 4. * k;
            p.tail[3][0] += 5. * (t * TAU * 3.).sin();
            p.mouth = k * 0.5 * (1. + chew);
            if (0.45..0.7).contains(&t) { p.eyes = Eyes::Happy }
            p
        }
        Hungry => {
            let mut p = sit();
            // dos maullidos mirándote
            p.mouth = ((t * TAU * 2.).sin()).max(0.);
            p.head[1] += 2.5 * p.mouth;
            p.eyes = Eyes::Wide;
            p.tail[3][0] += 2. * w;
            p
        }
        Offer => {
            let mut p = sit();
            p.head[1] += (t * TAU * 2.).sin();
            p.tail[3][1] += 2. * (1. + (t * TAU * 2.).sin());
            if (0.35..0.9).contains(&t) { p.eyes = Eyes::Happy }
            p
        }
        Notice => {
            let mut p = sit();
            let k = (t * 6.).min(1.);
            p.head[1] += 2.5 * k + 2. * (t * PI * 2.).sin().max(0.);
            p.head[2] += 2. * k;
            p.eyes = Eyes::Wide;
            p
        }
        Sleep => {
            let mut p = ball();
            p.pelvis.1 += 0.6 * w;
            p.chest.1 += 0.6 * w;
            p.head[1] += 0.5 * w;
            p
        }
        Curl => {
            let mut p = ball();
            p.roll = t * TAU;
            p
        }
        SwatL | SwatR | SwatBoth => {
            let mut p = sit();
            let mut lean = 0f32;
            for (i, s) in [-1., 1.].into_iter().enumerate() {
                if anim == [SwatR, SwatL][i] { continue }
                let (paw, l) = tap(if anim == SwatBoth { (t * 1.7 - 0.7 * i as f32).clamp(0., 1.) } else { t });
                lean = lean.max(l);
                p.raised[i] = true;
                p.legs[i] = ([s * 4.5, 18. + l, 6. + 2. * l], [s * paw[0], paw[1], paw[2]]);
            }
            p.chest.0[2] += 2. * lean;
            p.head[2] += 3.5 * lean;
            p.head[1] -= 1.5 * lean;
            p
        }
        Purr => {
            let mut p = sit();
            p.head[0] += 2.5 * w;
            p.chest.0[0] += w;
            p.tail[3][1] += 1.8 * (1. + w);
            p.eyes = Eyes::Happy;
            p
        }
        Type => {
            let mut p = sit();
            for (i, s) in [-1., 1.].into_iter().enumerate() {
                let up = ((t + 0.5 * i as f32) * TAU).sin().max(0.);
                p.raised[i] = true;
                p.legs[i] = ([s * 4.5, 18., 6.], [s * 5., 5. + 7. * up, 17. + up]);
                p.head[0] += s * up;
            }
            p.head[1] -= 1.5;
            p.head[2] += 2.;
            p
        }
        Dance => {
            let mut p = sit();
            let (side, bob) = ((t * TAU).cos(), (t * TAU).sin().abs());
            p.head[0] += 4.5 * side;
            p.head[1] -= 2. * (1. - bob);
            p.chest.0[0] += 2. * side;
            p.chest.0[1] -= 1. - bob;
            p.tail[3][1] += 5. * (1. + side);
            p.tail[3][0] += 3. * side;
            p.eyes = Eyes::Happy;
            p
        }
        Groom => {
            let mut p = sit();
            let k = (t * 6.).min((1. - t) * 6.).clamp(0., 1.);
            let lick = (t * TAU * 5.).sin();
            p.raised[0] = true;
            p.legs[0] = ([-4.5, 19., 7.], [-4. + k, 3. + k * (24. + 1.5 * lick), 9. + 8. * k]);
            p.head[1] -= k * (2. - lick);
            p.head[2] += k;
            p.mouth = 0.45 * k * (0.5 + 0.5 * lick);
            if k > 0.5 { p.eyes = Eyes::Closed }
            p
        }
        Hunt => {
            let mut p = sit();
            let k = ((t - 0.62) / 0.3).clamp(0., 1.);
            let (paw, lean) = tap(k);
            p.head[0] += 2.5 * (t * TAU * 2.).sin() * (1. - k);
            p.head[1] += 1.5 * (1. - lean);
            if k > 0. && k < 1. {
                p.raised[1] = true;
                p.legs[1] = ([4.5, 18. + lean, 6. + 2. * lean], paw);
                p.head[2] += 3. * lean;
            }
            p
        }
        Eat => {
            let mut p = sit();
            let chew = ((t - 0.4) / 0.5).clamp(0., 1.);
            p.mouth = if t < 0.4 { (t * 5.).min(1.) } else { 0.5 * (chew * TAU * 3.).sin().abs() };
            p.head[1] += if t < 0.4 { 2.5 * (t / 0.4) } else { 2.5 * (1. - chew) - (chew * TAU * 3.).sin().abs() };
            if t > 0.4 { p.eyes = Eyes::Happy }
            p
        }
        Catch => {
            let mut p = sit();
            // sube las patas, atrapa a mitad de camino y abraza el papel
            let up = (t * 5.).min(1.) * ((1. - t) * 6.).min(1.);
            let hug = ((t - 0.4) * 8.).clamp(0., 1.);
            for (i, s) in [-1., 1.].into_iter().enumerate() {
                p.raised[i] = true;
                p.legs[i] = ([s * 4.5, 18., 6.], [s * (4. + 2. * up * (1. - hug)), 3. + up * (22. - 6. * hug), 9. + 7. * up]);
            }
            p.head[1] += 1.5 * up * (1. - hug);
            if hug > 0.5 { p.eyes = Eyes::Happy }
            p
        }
        Tired => {
            let mut p = sit();
            let k = (t * 5.).min((1. - t) * 5.).min(1.);
            p.head[1] -= k * (4. + 0.6 * (t * TAU * 2.).sin());
            p.head[2] += 2. * k;
            p.chest.0[1] -= 1.5 * k;
            p.eyes = Eyes::Closed;
            p
        }
        Cheer => {
            let mut p = sit();
            let hop = 7. * (t * TAU).sin().abs();
            for v in [&mut p.pelvis.0, &mut p.chest.0, &mut p.head] { v[1] += hop }
            for v in &mut p.tail { v[1] += hop }
            for (a, b) in &mut p.legs { a[1] += hop; b[1] += hop }
            p.eyes = Eyes::Happy;
            p
        }
        Rest => {
            let mut p = sit();
            let k = (t * 6.).min((1. - t) * 6.).min(1.);
            let wave = (t * TAU * 4.).sin();
            p.raised[1] = true;
            p.legs[1] = ([4.5, 19., 6.], [4. + k * (6. + 2.5 * wave), 3. + 24. * k, 9. + 2. * k]);
            p.eyes = Eyes::Happy;
            p
        }
        Yawn => {
            let mut p = sit();
            p.mouth = 2.1 * (t * PI).sin().powf(1.5);
            p.head[1] += 1.2 * p.mouth;
            p.head[2] -= p.mouth;
            p.eyes = Eyes::Closed;
            p
        }
        Meow => {
            let mut p = sit();
            p.mouth = (t * PI).sin();
            p.head[1] += 3. * p.mouth;
            p.chest.0[1] += p.mouth;
            p.eyes = Eyes::Happy;
            p
        }
        Dizzy => {
            let mut p = stand();
            let k = (t / 0.12).min((1. - t) / 0.12).clamp(0., 1.);
            p.head = [0., 34. - 10. * k, 17. + 5. * k];
            for (i, leg) in p.legs.iter_mut().enumerate() {
                leg.1[1] += k * 3.;
                leg.1[2] += k * 4. * (t * TAU * 5. + i as f32 * 1.7).sin();
            }
            for (i, v) in p.tail.iter_mut().enumerate() {
                v[1] -= k * i as f32 * 7.;
                v[2] -= k * i as f32 * 2.;
            }
            p.roll = PI * k;
            p.eyes = Eyes::Crossed;
            p
        }
        Stretch => {
            let mut p = stand();
            let k = (t * PI).sin();
            p.chest.0[1] -= 9. * k;
            p.head[1] -= 12. * k;
            p.head[2] += 3. * k;
            p.pelvis.0[1] += 2. * k;
            for leg in &mut p.legs[..2] {
                leg.0[1] -= 7. * k;
                leg.1[2] += 9. * k;
            }
            p.eyes = Eyes::Happy;
            p
        }
    }
}

/// Lado, en píxeles, de los cuadritos en que se reparte el dibujo: en cada uno solo se miden las formas cercanas.
const TILE: usize = 8;
/// A más de esto de una forma ya no se nota que está: contorno, suavizado de `blob` y borde del píxel.
const REACH: f32 = OUTLINE + 6.;

pub struct Cap { pub a: V2, pub ra: f32, pub b: V2, pub rb: f32 }

impl Cap {
    pub fn dist(&self, p: V2) -> f32 {
        let (px, py) = (p[0] - self.a[0], p[1] - self.a[1]);
        let (bx, by) = (self.b[0] - self.a[0], self.b[1] - self.a[1]);
        let h = ((px * bx + py * by) / (bx * bx + by * by).max(1e-4)).clamp(0., 1.);
        // `hypot` cuesta varias veces más y aquí no hay riesgo de desbordar
        let (dx, dy) = (px - bx * h, py - by * h);
        (dx * dx + dy * dy).sqrt() - (self.ra + (self.rb - self.ra) * h)
    }

    /// Puede quedar a menos de `m` de `p`. Nunca dice que no por error.
    fn near(&self, p: V2, m: f32) -> bool {
        let r = self.ra.max(self.rb);
        Cap { ra: r, rb: r, ..*self }.dist(p) < m
    }
}

/// Unión simple: para curvas de muchos tramos, que la suave engordaría.
fn union<'a>(caps: impl IntoIterator<Item = &'a Cap>, p: V2) -> f32 {
    caps.into_iter().fold(1e3, |d, c| d.min(c.dist(p)))
}

/// Da lo mismo que `hypot`, varias veces más rápido.
pub trait Far { fn far(self, y: f32) -> f32; }

impl Far for f32 {
    fn far(self, y: f32) -> f32 { (self as f64 * self as f64 + y as f64 * y as f64).sqrt() as f32 }
}

fn blob<'a>(caps: impl IntoIterator<Item = &'a Cap>, p: V2) -> f32 {
    const K: f32 = 2.5;
    caps.into_iter().fold(1e3, |d, c| {
        let e = c.dist(p);
        let h = (K - (d - e).abs()).max(0.) / K;
        d.min(e) - h * h * K * 0.25
    })
}

/// Cuánto ha empujado la taza: tres toques, cada uno un poco más lejos.
fn cup_push(t: f32) -> f32 { [0.18, 0.34, 0.50].iter().map(|s| 4. * ((t - s) / 0.05).clamp(0., 1.)).sum() }

/// Toque de patita: la recoge, la lanza al frente, golpea hacia abajo y la apoya.
/// Devuelve dónde está la pata y cuánto se inclina el cuerpo (0 a 1).
fn tap(t: f32) -> (V3, f32) {
    const KEYS: [(f32, V3, f32); 6] = [
        (0.00, [4., 3., 9.], 0.),
        (0.22, [4.5, 15., 14.], 0.2),
        (0.45, [3.5, 25., 23.], 1.),
        (0.62, [3.5, 16., 25.], 0.9),
        (0.80, [4., 9., 17.], 0.4),
        (1.00, [4., 3., 9.], 0.),
    ];
    let k = KEYS.windows(2).find(|w| t <= w[1].0).unwrap_or(&KEYS[4..]);
    let u = (t - k[0].0) / (k[1].0 - k[0].0);
    let u = u * u * (3. - 2. * u);
    let mix = |a: f32, b: f32| a + (b - a) * u;
    (std::array::from_fn(|i| mix(k[0].1[i], k[1].1[i])), mix(k[0].2, k[1].2))
}

/// Curva suave que pasa por los cuatro puntos (Catmull-Rom), en 16 tramos.
fn smooth(k: &[V3; 4]) -> [V3; 17] {
    std::array::from_fn(|i| {
        let u = i as f32 * 3. / 16.;
        let s = (u as usize).min(2);
        let (t, at) = (u - s as f32, |j: usize| k[j.min(3)]);
        let (a, b, c, d) = (at(s.saturating_sub(1)), at(s), at(s + 1), at(s + 2));
        std::array::from_fn(|n| {
            b[n] + 0.5 * t * (c[n] - a[n] + t * (2. * a[n] - 5. * b[n] + 4. * c[n] - d[n] + t * (3. * (b[n] - c[n]) + d[n] - a[n])))
        })
    })
}

/// Gira (x, z) según el rumbo; devuelve (x en pantalla, altura, cercanía al observador).
fn turn(v: V3, a: f32) -> V3 {
    let (s, c) = a.sin_cos();
    [v[2] * c - v[0] * s, v[1], v[2] * s + v[0] * c]
}

fn project(v: V3, a: f32) -> V2 {
    let t = turn(v, a);
    [CX + t[0], GROUND - (t[1] * 0.92 - t[2] * 0.4)]
}

pub const DARK: Rgb = [0.075, 0.07, 0.095];
const EDGE: Rgb = [0.30, 0.28, 0.36];
pub const WHITE: Rgb = [0.98, 0.97, 0.95];
const GOLD: Rgb = [1.0, 0.80, 0.25];
pub const SKY: Rgb = [0.36, 0.66, 0.98];
const KEYCAP: Rgb = [0.80, 0.82, 0.90];
const THROAT: Rgb = [0.55, 0.14, 0.24];
const NIGHT: Rgb = [0.36, 0.42, 0.86];
const BAD: Rgb = [0.90, 0.22, 0.25];
const GOOD: Rgb = [0.25, 0.75, 0.42];
pub const ACCENT: Rgb = [0.80, 0.22, 0.45];
pub const PINK: Rgb = [0.96, 0.55, 0.62];

/// Color premultiplicado que se va componiendo de atrás hacia delante.
pub struct Ink(pub [f32; 4]);
impl Ink {
    pub fn over(&mut self, c: Rgb, a: f32) {
        if a <= 0. { return }
        for i in 0..3 { self.0[i] = c[i] * a + self.0[i] * (1. - a) }
        self.0[3] = a + self.0[3] * (1. - a);
    }

    pub fn pixel(&self) -> u32 {
        let c = self.0.map(|v| (v * 255. + 0.5) as u32);
        c[3] << 24 | c[0] << 16 | c[1] << 8 | c[2]
    }
}

/// Tamaño del cuadro entero y del cuerpo frente a la cabeza: un cachorro es menudo y cabezón.
fn build(grown: f32) -> (f32, f32) { (0.8 + 0.2 * grown, 0.76 + 0.24 * grown) }

/// Alcance de la cabeza frente a la de un adulto.
pub fn stature(grown: f32) -> f32 { let (size, body) = build(grown); size * (0.7 * body + 0.3) }

/// Devuelve `n`×`n` píxeles BGRA premultiplicados. `dir`: 0 = derecha, sentido horario. `grown`: de cachorro, 0, a adulto, 1.
pub fn render(n: usize, look: &Look, grown: f32, anim: Anim, dir: u8, frame: u32) -> Vec<u32> {
    let t = frame as f32 / anim.timing().0 as f32;
    let mut ps = pose(anim, t);
    let (size, body_size) = build(grown);
    let shrink = |v: &mut V3| for c in v { *c *= body_size };
    for v in [&mut ps.pelvis.0, &mut ps.chest.0, &mut ps.head].into_iter().chain(&mut ps.tail).chain(ps.legs.iter_mut().flat_map(|l| [&mut l.0, &mut l.1])) { shrink(v) }
    ps.pelvis.1 *= body_size;
    ps.chest.1 *= body_size;
    let skin = &SKINS[look.skin];
    let (fur, edge) = (skin.fur, skin.edge);
    if dir == 3 {
        // mirando a la izquierda, la cola enroscada asoma por el otro lado
        for v in &mut ps.tail { v[0] = -v[0] }
    }
    let a = dir as f32 * PI / 4.;
    // la cabeza se gira un poco hacia el usuario para que se le vea la cara
    let to_viewer = (PI / 2. - a + PI).rem_euclid(TAU) - PI;
    let from_behind = a.sin() < -0.3;
    // de espaldas mira hacia donde va; si no, las orejas se montan una sobre otra
    let ha = a + if from_behind { ((1.5 * PI - a + PI).rem_euclid(TAU) - PI).clamp(-0.35, 0.35) } else { to_viewer.clamp(-0.6, 0.6) };
    let at = |v: V3| project(v, a);
    let hc = at(ps.head);
    let on_head = |v: V3| { let q = project(v, ha); [q[0] - CX + hc[0], q[1] - GROUND + hc[1]] };
    let cap = |a: V2, ra, b: V2, rb| Cap { a, ra, b, rb };

    let mut body = vec![cap(at(ps.pelvis.0), ps.pelvis.1, at(ps.chest.0), ps.chest.1)];
    let (mut arms, mut shoulders) = (vec![], vec![]);
    for (i, leg) in ps.legs.iter().enumerate() {
        let c = cap(at(leg.0), 4.2 * body_size, at(leg.1), 3.3 * body_size);
        if i < 2 && ps.raised[i] {
            shoulders.push(c.a);
            arms.push(cap(c.b, 3.9, c.b, 3.9));
            arms.push(c);
        } else {
            body.push(c);
        }
    }
    // el cuello une cabeza y cuerpo, pero no lleva borde propio
    let neck = cap(at(ps.chest.0), 6., hc, 6.);
    let tail: Vec<Cap> = smooth(&ps.tail).map(at).windows(2).enumerate()
        .map(|(i, w)| {
            let r = |i: usize| 3.1 - 1.1 * i as f32 / 16.;
            cap(w[0], r(i), w[1], r(i + 1))
        }).collect();
    let tail_root = at(ps.tail[0]);
    let tail_near = turn(ps.tail[3], a)[2] > turn(ps.pelvis.0, a)[2];
    let head = [
        cap(on_head([-3., 0., 0.]), 10., on_head([3., 0., 0.]), 10.),
        cap(on_head([-6., 5., 0.]), 4.8, on_head([-8.5, 17., -1.]), 0.9),
        cap(on_head([6., 5., 0.]), 4.8, on_head([8.5, 17., -1.]), 0.9),
    ];
    let ears_in = [
        cap(on_head([-6.6, 8., 1.]), 2.2, on_head([-8.2, 14., 0.]), 0.5),
        cap(on_head([6.6, 8., 1.]), 2.2, on_head([8.2, 14., 0.]), 0.5),
    ];
    let head_front = turn([ps.head[0], 0., ps.head[2]], a)[2] > -4.;
    let balled = matches!(anim, Sleep | Curl);

    let throat = |x: f32, y: f32| {
        let (c, h, z) = (ps.chest.0, ps.head, if from_behind { -5. } else { 6. });
        at([c[0] * 0.5 + h[0] * 0.5 + x, c[1] * 0.5 + h[1] * 0.5 + y, c[2] * 0.5 + h[2] * 0.5 + z])
    };
    let band = [throat(-7.5, 0.5), throat(-3., -2.3), throat(3., -2.3), throat(7.5, 0.5)];
    let collar: Vec<Cap> = smooth(&band.map(|v| [v[0], v[1], 0.])).windows(2)
        .map(|w| cap([w[0][0], w[0][1]], 1.5, [w[1][0], w[1][1]], 1.5)).collect();
    let bell = throat(0., -4.6);

    let paws: Vec<(V2, bool)> = ps.legs.iter().enumerate().map(|(i, l)| (at(l.1), i < 2 && ps.raised[i])).collect();
    let near = if a.cos() < 0. { -1. } else { 1. };
    let stripes: Vec<Cap> = if skin.marks != Marks::Tabby { vec![] } else {
        [0.05, 0.4, 0.75].iter().map(|f| {
            let m: V3 = std::array::from_fn(|i| ps.pelvis.0[i] + (ps.chest.0[i] - ps.pelvis.0[i]) * f);
            let rad = ps.pelvis.1 + (ps.chest.1 - ps.pelvis.1) * f;
            cap(at([m[0], m[1] + rad, m[2]]), 1.4, at([near * rad * 0.8, m[1] + rad * 0.1, m[2]]), 0.4)
        }).collect()
    };
    let brow = [-3.4, 0., 3.4].map(|x: f32| cap(on_head([x, 9.5, 4.]), 1.0, on_head([x * 0.8, 5.8, 8.]), 0.4));
    let chest = at([ps.chest.0[0], ps.chest.0[1] - 2., ps.chest.0[2] + 6.]);
    let spots = [(at([near * 5., ps.pelvis.0[1] + 3., ps.pelvis.0[2] - 1.]), 7.), (at([0., ps.chest.0[1] + 6., ps.chest.0[2] - 3.]), 5.)];
    let head_spots = [(on_head([-7., 7., 1.]), 6.5), (on_head([8., 7., 0.]), 5.5)];

    let trim = if look.collar == 0 { PINK } else { COLLARS[look.collar].1 };
    let deep = trim.map(|v| v * 0.62);
    let dot = |c: V2, r| cap(c, r, c, r);
    let accessory: Vec<(Cap, Rgb)> = match look.accessory {
        BOW => {
            let c = on_head([-7., 9., 4.]);
            let l = |x: f32, y: f32| cap([c[0] + x * 0.3, c[1] + y * 0.3], 0.8, [c[0] + x, c[1] + y], 2.5);
            vec![(l(-4.6, -2.2), trim), (l(4.6, 0.6), trim), (dot(c, 1.7), deep)]
        }
        FLOWER => {
            let c = on_head([-7., 8.5, 4.]);
            let petal = |i: usize| { let g = i as f32 * TAU / 5. - 0.3; dot([c[0] + 2.7 * g.sin(), c[1] - 2.7 * g.cos()], 1.9) };
            (0..5).map(|i| (petal(i), trim)).chain([(dot(c, 1.6), GOLD)]).collect()
        }
        CROWN => {
            let p = |x: f32, y: f32| on_head([x, 9. + y, 2.]);
            [-3.6, 0., 3.6].iter().map(|&x| (cap(p(x, 0.5), 1.7, p(x * 1.25, if x == 0. { 6.5 } else { 5. }), 0.6), GOLD))
                .chain([(cap(p(-3.8, 0.), 1.3, p(3.8, 0.), 1.3), GOLD), (dot(p(0., 0.6), 1.1), trim)]).collect()
        }
        NIGHTCAP => {
            let p = |x: f32, y: f32| on_head([x, y, 2.]);
            vec![(cap(p(0., 9.5), 6., p(3., 17.), 3.4), NIGHT), (cap(p(3., 17.), 3.4, p(10., 18.), 1.9), NIGHT), (cap(p(10., 18.), 1.9, p(13., 14.), 1.4), NIGHT),
                (cap(p(-6., 8.), 2., p(6., 8.), 2.), WHITE), (dot(p(13.3, 12.), 2.5), WHITE)]
        }
        _ => vec![],
    };

    struct Eye { c: V2, w: f32, cheek: V2, out: f32 }
    let eyes: Vec<Eye> = [-1f32, 1.].iter().filter_map(|s| {
        let facing = turn([s * 0.45, 0., 0.9], ha)[2];
        (facing > 0.3).then(|| Eye { c: on_head([s * 4.8, 1., 8.]), w: facing.min(1.), cheek: on_head([s * 7., -3., 7.]), out: -s })
    }).collect();
    let nose = (ha.sin() > 0.1).then(|| on_head([0., -2.5, 10.]));

    let scale = n as f32 / SIDE * size;
    let cov = |d: f32| (0.5 - d * scale).clamp(0., 1.);
    let pivot = if anim == Curl { [at([0., 11., 0.])[0], GROUND - 13.] } else { [CX, GROUND - 17.] };
    let (rs, rc) = ps.roll.sin_cos();
    let shadow_w = if balled || anim == Dizzy { 24. } else { 20. + 5. * a.cos().abs() };

    let grip = on_head([0., -5., 11.]);
    let side = if dir == 3 { -1. } else { 1. };
    // papel inclinado `tilt`, con el centro a 7 unidades por debajo de `c`
    let paper = |ink: &mut Ink, q: V2, c: V2, tilt: f32| {
        let (hs, hc) = tilt.sin_cos();
        let (x, y) = (q[0] - c[0], q[1] - c[1]);
        let (x, y) = (x * hc + y * hs, y * hc - x * hs - 7.);
        let d = (x.abs() - 6.).max(y.abs() - 8.).max((x + y - 10.5) * 0.707);
        ink.over(EDGE, cov(d - 1.));
        ink.over(WHITE, cov(d));
        for i in 0..3 { ink.over(EDGE, 0.7 * cov((y + 2.5 - i as f32 * 3.).abs().max(x.abs() - 3.8) - 0.45)) }
    };
    // pez de juguete centrado en `c`; `s` es hacia dónde mira
    let fish = |ink: &mut Ink, q: V2, c: V2, s: f32| {
        let (x, y) = ((q[0] - c[0]) * s, q[1] - c[1]);
        let body = ((x / 7.).far(y / 3.6) - 1.) * 3.6;
        let fin = Cap { a: [-6., 0.], ra: 0.6, b: [-10., -2.8], rb: 1.6 }.dist([x, y]).min(Cap { a: [-6., 0.], ra: 0.6, b: [-10., 2.8], rb: 1.6 }.dist([x, y]));
        let d = body.min(fin);
        ink.over(WHITE, cov(d - 1.8));
        ink.over(SKY, cov(d));
        ink.over(NIGHT, cov((x - 1.).abs().max(y.abs() - 2.6) - 0.5));
        ink.over(DARK, cov((x - 4.).far(y + 0.8) - 0.8));
    };
    let chest_front = at([0., 27. * body_size, 15. * body_size]);
    let falling = |ink: &mut Ink, q: V2| {
        let fall = (t / 0.4).min(1.);
        let from = [chest_front[0] + side * 6., 14.];
        let c = [from[0] + (chest_front[0] - from[0]) * fall, from[1] + (chest_front[1] - from[1]) * fall * fall];
        if t < 0.88 { paper(ink, q, c, 0.5 * (1. - fall) * (t * TAU * 3.).cos()) }
    };
    let ball = |ink: &mut Ink, q: V2| {
        let k = t / 0.4;
        if k >= 1. { return }
        let c = [grip[0] + side * 22. * (1. - k), grip[1] - 16. * (1. - k) - 34. * k * (1. - k)];
        let (x, y) = (q[0] - c[0], q[1] - c[1]);
        // el borde ondulado lo hace ver arrugado
        let d = x.far(y) - (4.4 - 1.4 * k) - 0.5 * (y.atan2(x) * 5. + k * 6.).sin();
        ink.over(EDGE, cov(d - 0.9));
        ink.over(WHITE, cov(d));
        ink.over(EDGE, 0.6 * cov(((x + y * 0.6).abs() - 0.35).max(d + 1.2)));
        ink.over(EDGE, 0.6 * cov(((x * 0.5 - y - 1.).abs() - 0.35).max(d + 1.2)));
    };

    let held = |ink: &mut Ink, q: V2| match anim {
        Carry => paper(ink, q, grip, 0.16 * (t * TAU).sin()),
        Bring => fish(ink, q, [grip[0], grip[1] + 1.], if a.cos() < 0. { -1. } else { 1. }),
        _ => {}
    };
    let ring = |d: f32| cov(d) * (1. - cov(d + 0.9));
    let draw_arms = |ink: &mut Ink, p: V2, d: f32, under: f32| {
        if d > 3. { return }
        // la pata nace del cuerpo: sin borde junto al hombro
        let free = shoulders.iter().fold(1e3f32, |d, s| d.min((p[0] - s[0]).far(p[1] - s[1])));
        ink.over(fur, cov(d));
        if matches!(skin.marks, Marks::Tux | Marks::Points) {
            let paw = paws.iter().filter(|w| w.1).fold(1e3f32, |d, w| d.min(dot(w.0, 4.4).dist(p)));
            ink.over(skin.tint, cov(paw.max(d)));
        }
        ink.over(edge, ring(d) * cov(under + 1.) * ((free - 5.) / 4.).clamp(0., 1.));
    };

    // el teclado está apoyado en el piso: cada píxel se pasa a coordenadas del suelo
    let far = 19. * body_size;
    let keys = at([0., 1., far]);
    let (kx, kz) = (at([1., 1., far]), at([0., 1., far + 1.]));
    let (kx, kz) = ([kx[0] - keys[0], kx[1] - keys[1]], [kz[0] - keys[0], kz[1] - keys[1]]);
    let det = kx[0] * kz[1] - kx[1] * kz[0];
    let keyboard = |ink: &mut Ink, q: V2| {
        let (x, y) = (q[0] - keys[0], q[1] - keys[1]);
        let (u, v) = ((x * kz[1] - y * kz[0]) / det, (y * kx[0] - x * kx[1]) / det);
        let slab = |w: f32, h: f32| ((u.abs() - w).max(v.abs() - h)) * 0.7;
        ink.over(WHITE, cov(slab(16.5, 9.5)));
        ink.over(DARK, cov(slab(14., 7.)));
        // distancia al borde de la tecla de `size` que toca en cada eje
        let key = |c: f32, size: f32| ((c / size).rem_euclid(1.) - 0.5).abs() * size - size / 2. + 0.65;
        ink.over(KEYCAP, cov(slab(13., 6.).max(key(u + 13., 5.2)).max(key(v + 6., 4.))));
    };

    // encoge hacia los pies, que siguen en el mismo sitio
    let place = |x: f32, y: f32| [x / scale + CX * (1. - 1. / size), y / scale + GROUND * (1. - 1. / size)];
    let roll = |q: V2| {
        let (dx, dy) = (q[0] - pivot[0], q[1] - pivot[1]);
        [pivot[0] + dx * rc + dy * rs, pivot[1] - dx * rs + dy * rc]
    };
    let mut out = vec![0; n * n];
    for (ty, tx) in (0..n).step_by(TILE).flat_map(|y| (0..n).step_by(TILE).map(move |x| (y, x))) {
        let half = TILE as f32 / 2.;
        let mid = roll(place(tx as f32 + half, ty as f32 + half));
        let reach = REACH + half * 1.42 / scale;
        let close = |c: &&Cap| c.near(mid, reach);
        let (body, tail_here, head_here, arms_here): (Vec<_>, Vec<_>, Vec<_>, Vec<_>) =
            (body.iter().filter(close).collect(), tail.iter().filter(close).collect(), head.iter().filter(close).collect(), arms.iter().filter(close).collect());
        let worn: Vec<_> = accessory.iter().filter(|a| close(&&a.0)).collect();
        // los rasgos de la cara caben en 10 unidades a la redonda
        let sees = |c: V2, r: f32| dot(c, r).near(mid, reach);
        let (eyes, nose, belled) = (eyes.iter().filter(|e| sees(e.c, 10.)).collect::<Vec<_>>(), nose.filter(|c| sees(*c, 10.)), sees(bell, 2.));
        let stripes: Vec<_> = stripes.iter().filter(close).collect();
        let collared = collar.iter().any(|c| close(&c));
        let empty = body.is_empty() && tail_here.is_empty() && head_here.is_empty() && arms_here.is_empty() && worn.is_empty() && !close(&&neck);
        for (iy, ix) in (ty..(ty + TILE).min(n)).flat_map(|y| (tx..(tx + TILE).min(n)).map(move |x| (y, x))) {
            let q = place(ix as f32 + 0.5, iy as f32 + 0.5);
            let mut ink = Ink([0.; 4]);
            let (sx, sy) = ((q[0] - CX - 2.) / shadow_w, (q[1] - GROUND - 1.) / 7.);
            if sx.abs() < 1. && sy.abs() < 1. { ink.over([0.; 3], 0.28 * (1. - sx.far(sy)).clamp(0., 1.)) }

            if from_behind { held(&mut ink, q) }
            if !empty {
                let p = roll(q);
                let d_torso = blob(body.iter().copied(), p);
                let d_tail = union(tail_here.iter().copied(), p);
                let d_neck = neck.dist(p);
                let d_body = d_torso.min(d_tail).min(d_neck);
                let d_head = blob(head_here.iter().copied(), p);
                let d_arms = blob(arms_here.iter().copied(), p);
                let d_cat = d_body.min(d_head).min(d_arms);
                let d_worn = union(worn.iter().map(|a| &a.0), p);
                let all = d_cat.min(d_worn);
                if all < OUTLINE + 1. {
                    ink.over(WHITE, cov(all - OUTLINE));
                    let fill = |ink: &mut Ink, d: f32, under: f32| {
                        ink.over(fur, cov(d));
                        // borde solo donde una parte tapa a otra
                        ink.over(edge, ring(d) * cov(under + 1.));
                    };
                    let draw_head = |ink: &mut Ink, under: f32| {
                        if d_head.min(d_worn) > 3. { return }
                        fill(ink, d_head, 1e3);
                        let mark = |ink: &mut Ink, c: Rgb, d: f32| ink.over(c, cov(d.max(d_head)));
                        let oval = |c: V2, rx: f32, ry: f32| (((p[0] - c[0]) / rx).far((p[1] - c[1]) / ry) - 1.) * rx.min(ry);
                        match skin.marks {
                            Marks::Calico => {
                                mark(ink, skin.tint, dot(head_spots[0].0, head_spots[0].1).dist(p));
                                mark(ink, skin.tint2, dot(head_spots[1].0, head_spots[1].1).dist(p));
                            }
                            Marks::Points => for e in &head[1..] { mark(ink, skin.tint, e.dist(p).max(p[1] - 0.4 * e.a[1] - 0.6 * e.b[1])) },
                            Marks::Tabby if !from_behind => mark(ink, skin.tint, union(&brow, p)),
                            _ => {}
                        }
                        if let Some(c) = nose {
                            let w = ha.sin().max(0.4);
                            match skin.marks {
                                Marks::Tux | Marks::Tabby => mark(ink, skin.tint2, oval([c[0], c[1] + 2.4], 5.4 * w, 3.9)),
                                Marks::Points => mark(ink, skin.tint, oval([c[0], c[1] + 0.6], 5. * w, 5.2)),
                                _ => {}
                            }
                        }
                        ink.over(edge, ring(d_head) * cov(under + 1.));
                        if ha.sin() > 0.1 {
                            for e in &ears_in { ink.over(skin.ear, cov(e.dist(p))) }
                        }
                        for e in &eyes {
                            if skin.lashes { mark(ink, PINK, oval(e.cheek, 2.3 * e.w, 1.3)) }
                            let (x, y) = ((p[0] - e.c[0]) / e.w, p[1] - e.c[1]);
                            match ps.eyes {
                                Eyes::Open | Eyes::Wide => {
                                    let pupil = if ps.eyes == Eyes::Wide { 2.2 } else { 1.3 };
                                    if skin.lashes {
                                        let l = |x0: f32, y0: f32, x1: f32, y1: f32| Cap { a: [x0 * e.out, y0], ra: 0.55, b: [x1 * e.out, y1], rb: 0.3 }.dist([x, y]);
                                        ink.over(skin.line, cov(l(2.2, -2.2, 4.4, -3.9).min(l(2.8, -1., 5., -1.9)).max(d_head)));
                                        ink.over(skin.line, cov((((x / 3.4).far(y / 3.8) - 1.) * 3.4 * e.w).max(y + 1.2)));
                                    }
                                    ink.over(skin.eye, cov(((x / 3.).far(y / 3.3) - 1.) * 3. * e.w));
                                    ink.over(DARK, cov(((x / pupil).far(y / 2.6) - 1.) * pupil * e.w));
                                    ink.over(WHITE, cov((x - 0.9).far(y + 1.3) - 0.8));
                                }
                                Eyes::Closed => ink.over(skin.line, cov((y - 1. + x * x * 0.12).abs().max(x.abs() - 2.8) - 0.55)),
                                Eyes::Happy => ink.over(skin.line, cov((y - x * x * 0.22 + 1.).abs().max(x.abs() - 2.8) - 0.6)),
                                Eyes::Crossed => {
                                    let d = (x - y).abs().min((x + y).abs()) * 0.707;
                                    ink.over(skin.line, cov(d.max(x.abs() - 2.4) - 0.6));
                                }
                            }
                        }
                        if let Some(c) = nose {
                            let wide = (ps.mouth - 1.).max(0.);
                            // al bostezar la nariz sube para que la boca quepa sobre la barbilla
                            let c = [c[0], c[1] - 3. * wide];
                            if ps.mouth > 0. {
                                let (rx, ry) = (1.9 + 1.6 * wide, 0.4 + 1.7 * ps.mouth.min(2.));
                                let d = ((p[0] - c[0]) / rx).far((p[1] - c[1] - 1.5 - ry) / ry) - 1.;
                                ink.over(PINK, cov((d * rx.min(ry)).max(d_head + 1.)));
                                if wide > 0. {
                                    let tongue = ((p[0] - c[0]) / (rx * 0.65)).far((p[1] - c[1] - 1. - 1.75 * ry) / (ry * 0.4)) - 1.;
                                    ink.over(THROAT, cov((d * rx.min(ry)).max(d_head + 1.)) * (wide * 2.).min(1.));
                                    ink.over(PINK, cov((tongue * ry * 0.4).max(d * rx.min(ry)).max(d_head + 1.)));
                                }
                            }
                            ink.over(PINK, cov((((p[0] - c[0]) / 1.5).far((p[1] - c[1]) / 1.) - 1.) * 1.));
                        }
                        // borde propio: un lazo rosa se pierde en un pelaje rosa
                        let rim = match look.accessory { CROWN => [0.72, 0.48, 0.08], NIGHTCAP => [0.20, 0.22, 0.52], _ => deep };
                        ink.over(rim, cov(d_worn - 0.6));
                        for (c, color) in &worn { ink.over(*color, cov(c.dist(p) + 0.2)) }
                    };
                    let draw_body = |ink: &mut Ink, under: f32| {
                        let d_bell = if belled { (p[0] - bell[0]).far(p[1] - bell[1]) - 2. } else { 1e3 };
                        if d_body.min(d_bell) > 3. { return }
                        fill(ink, d_body, 1e3);
                        let mark = |ink: &mut Ink, c: Rgb, d: f32| ink.over(c, cov(d.max(d_body)));
                        let paw = || paws.iter().filter(|w| !w.1).fold(1e3f32, |d, w| d.min(dot(w.0, 4.4).dist(p)));
                        let tip = |from: usize| if d_tail < 1. { union(&tail[from..], p) } else { 1e3 };
                        match skin.marks {
                            Marks::Plain => {}
                            Marks::Tux => {
                                if !from_behind && !balled { mark(ink, skin.tint, dot(chest, 6.).dist(p).max(d_torso)) }
                                mark(ink, skin.tint, paw().min(tip(13)));
                            }
                            Marks::Points => mark(ink, skin.tint, paw().min(tip(3))),
                            Marks::Tabby => {
                                mark(ink, skin.tint, union(stripes.iter().copied(), p));
                                for k in [5, 9, 13] { mark(ink, skin.tint, if d_tail < 1. { tail[k].dist(p) } else { 1e3 }) }
                            }
                            Marks::Calico => {
                                let (c, r) = spots[0];
                                mark(ink, skin.tint, cap(c, r * 0.8, [c[0] - 5. * near, c[1] + 5.], r * 0.55).dist(p).max(d_torso));
                                mark(ink, skin.tint2, dot(spots[1].0, spots[1].1).dist(p).max(d_torso).min(tip(11)));
                            }
                        }
                        ink.over(edge, ring(d_torso) * cov(under + 1.) * cov(1.5 - d_neck));
                        // la cola se distingue del cuerpo, salvo en la raíz, donde nace de él
                        let (top, below) = if tail_near { (d_tail, d_torso.min(d_neck).min(under)) } else { (d_torso, d_tail) };
                        let line = ring(top) * cov(below + 1.);
                        if line > 0. { ink.over(edge, line * (((p[0] - tail_root[0]).far(p[1] - tail_root[1]) - 3.) / 3.).clamp(0., 1.)) }
                        if !balled && look.collar != 0 {
                            let hidden = if tail_near { -d_tail } else { -1e3 };
                            if collared { ink.over(COLLARS[look.collar].1, cov(union(&collar, p).max(d_body + 0.3).max(hidden))) }
                            if !from_behind { ink.over(GOLD, cov(d_bell)) }
                        }
                    };
                    if head_front {
                        // lo que queda tapado del todo no hace falta pintarlo
                        if cov(d_head) < 1. { draw_body(&mut ink, 1e3) }
                        draw_head(&mut ink, d_body);
                    } else {
                        if cov(d_body) < 1. { draw_head(&mut ink, 1e3) }
                        draw_body(&mut ink, d_head);
                    }
                    if skin.is_light() { ink.over(edge, ring(d_cat) * cov(-d_worn)) }
                    draw_arms(&mut ink, p, d_arms, d_body.min(d_head));
                }
            }
            if anim == Eat { ball(&mut ink, q) }
            if matches!(anim, Type | Catch) {
                if anim == Type { keyboard(&mut ink, q) } else { falling(&mut ink, q) }
                draw_arms(&mut ink, q, blob(&arms, q), -1e3);
            }
            if !from_behind { held(&mut ink, q) }
            if anim == Offer { fish(&mut ink, q, [CX + side * 25., GROUND + 3. - 3. * (1. - (t * 8.).min(1.))], side) }
            if anim == Hungry {
                // globo de pensamiento con un pez
                let (c, alpha) = ([CX + side * 28., 24.], (t * 8.).min((1. - t) * 8.).min(1.));
                let puff = |x: f32, y: f32, r: f32| (q[0] - c[0] - side * x).far(q[1] - c[1] - y) - r;
                let cloud = puff(-5., 0., 8.).min(puff(5., 0., 8.)).min(puff(0., -3., 8.)).min(puff(0., 3., 8.)).min(puff(-9., 12., 2.2)).min(puff(-12., 17., 1.4));
                ink.over(EDGE, cov(cloud - 0.8) * alpha);
                ink.over(WHITE, cov(cloud) * alpha);
                if alpha == 1. { fish(&mut ink, [c[0] + 1. + (q[0] - c[0]) / 0.75, c[1] + (q[1] - c[1]) / 0.75], c, side) }
            }
            extras(&mut ink, anim, dir, t, q, &cov);

            out[iy * n + ix] = ink.pixel();
        }
    }
    out
}

/// Cara de frente para iconos de `n`×`n`. Se diseña sobre 32 unidades, con ojos y nariz en posiciones
/// que a 16 px caen en píxeles enteros: reducir el gato completo a ese tamaño lo vuelve una mancha.
pub fn face(n: usize, look: &Look) -> Vec<u32> {
    let skin = &SKINS[look.skin];
    let scale = n as f32 / 32.;
    let cov = |d: f32| (0.5 - d * scale).clamp(0., 1.);
    let cap = |ax: f32, ay: f32, ra: f32, bx: f32, by: f32, rb: f32| Cap { a: [ax, ay], ra, b: [bx, by], rb };
    let dot = |x: f32, y: f32, r: f32| cap(x, y, r, x, y, r);
    // borde de al menos un píxel, claro en los gatos oscuros para que se vean en una barra oscura
    let line = (1. / scale).max(1.3);
    let rim = if skin.is_light() { skin.edge } else { WHITE };
    let head = [cap(12.5, 19.5, 11., 19.5, 19.5, 11.), cap(8., 13., 5., 5.5, 4.5, 1.6), cap(24., 13., 5., 26.5, 4.5, 1.6)];
    let ears = [cap(7.6, 11., 2.4, 6.2, 6.6, 0.8), cap(24.4, 11., 2.4, 25.8, 6.6, 0.8)];
    let brow = [cap(16., 9.5, 1., 16., 13., 0.7), cap(11.6, 10.2, 1., 12.4, 13., 0.7), cap(20.4, 10.2, 1., 19.6, 13., 0.7)];

    let trim = if look.collar == 0 { PINK } else { COLLARS[look.collar].1 };
    let deep = trim.map(|v| v * 0.62);
    let accessory: Vec<(Cap, Rgb)> = match look.accessory {
        BOW => vec![(cap(22.5, 8., 1., 18.6, 6., 3.), trim), (cap(25.5, 8., 1., 28., 9.6, 3.), trim), (dot(23.6, 8., 2.), deep)],
        FLOWER => (0..5).map(|i| { let g = i as f32 * TAU / 5.; (dot(24. + 3.6 * g.sin(), 8.5 - 3.6 * g.cos(), 2.5), trim) }).chain([(dot(24., 8.5, 2.1), GOLD)]).collect(),
        CROWN => [-1., 0., 1.].iter().map(|i| (cap(16. + 4.4 * i, 9., 1.8, 16. + 5.6 * i, 3.8, 0.9), GOLD)).chain([(cap(11.6, 9.4, 1.6, 20.4, 9.4, 1.6), GOLD)]).collect(),
        NIGHTCAP => vec![(cap(11., 9.5, 4.2, 20.5, 8.5, 4.8), NIGHT), (cap(15., 6., 4.4, 26., 6.5, 2.6), NIGHT),
            (cap(7., 12., 2.2, 25., 12., 2.2), WHITE), (dot(28., 9., 2.8), WHITE)],
        _ => vec![],
    };
    let accessory_rim = match look.accessory { CROWN => [0.72, 0.48, 0.08], NIGHTCAP => [0.20, 0.22, 0.52], _ => deep };

    (0..n * n).map(|i| {
        let p = [((i % n) as f32 + 0.5) / scale, ((i / n) as f32 + 0.5) / scale];
        let oval = |x: f32, y: f32, rx: f32, ry: f32| (((p[0] - x) / rx).far((p[1] - y) / ry) - 1.) * rx.min(ry);
        let mut ink = Ink([0.; 4]);
        let d = union(&head, p);
        let inside = d + line;
        ink.over(rim, cov(d));
        ink.over(skin.fur, cov(inside));
        let mark = |ink: &mut Ink, c: Rgb, d: f32| ink.over(c, cov(d.max(inside)));
        match skin.marks {
            Marks::Calico => {
                mark(&mut ink, skin.tint, dot(6., 9., 7.5).dist(p));
                mark(&mut ink, skin.tint2, dot(27., 9., 6.5).dist(p));
            }
            Marks::Points => mark(&mut ink, skin.tint, union(&head[1..], p).max(p[1] - 11.)),
            Marks::Tabby => mark(&mut ink, skin.tint, union(&brow, p)),
            _ => {}
        }
        match skin.marks {
            Marks::Tux | Marks::Tabby => mark(&mut ink, skin.tint2, oval(16., 27., 6.5, 4.5)),
            Marks::Points => mark(&mut ink, skin.tint, oval(16., 24.5, 6., 6.5)),
            _ => {}
        }
        mark(&mut ink, skin.ear, union(&ears, p));
        for s in [-1., 1.] {
            if skin.lashes {
                mark(&mut ink, PINK, oval(16. + 10. * s, 25., 2.4, 1.5));
                mark(&mut ink, skin.line, cap(16. + 8.2 * s, 17.8, 0.9, 16. + 10.6 * s, 16.6, 0.5).dist(p));
            }
            // un iris claro sobre pelaje claro necesita contorno
            if skin.is_light() { ink.over(skin.line, 0.75 * cov(oval(16. + 5. * s, 20., 3.7, 4.7))) }
            ink.over(skin.eye, cov(oval(16. + 5. * s, 20., 3., 4.)));
            ink.over(DARK, cov(oval(16. + 5. * s, 20., 1.3, 3.2)));
            if n >= 20 { ink.over(WHITE, cov(oval(17. + 5. * s, 18.4, 1.1, 1.1))) }
        }
        ink.over(PINK, cov(oval(16., 25.2, 2., 1.2)));
        let d = accessory.iter().fold(1e3f32, |d, (c, _)| d.min(c.dist(p)));
        ink.over(accessory_rim, cov(d));
        for (c, color) in &accessory { ink.over(*color, cov(c.dist(p) + line * 0.7)) }
        ink.pixel()
    }).collect()
}

fn extras(ink: &mut Ink, anim: Anim, dir: u8, t: f32, q: V2, cov: &impl Fn(f32) -> f32) {
    let line = |pts: &[V2]| pts.windows(2)
        .map(|w| Cap { a: w[0], ra: 0.9, b: w[1], rb: 0.9 }.dist(q))
        .fold(1e3, f32::min);
    let nearby = |x: f32, y: f32, r: f32| (q[0] - x).abs() < r && (q[1] - y).abs() < r;
    let mut sticker = |c: Rgb, d: f32, alpha: f32| {
        ink.over(WHITE, cov(d - 1.3) * alpha);
        ink.over(c, cov(d) * alpha);
    };
    match anim {
        Sleep => for i in 0..2 {
            let k = (t + i as f32 * 0.5).fract();
            let (x, y, r) = (64. + 8. * k, 46. - 22. * k, 2. + 2. * k);
            if !nearby(x, y, 9.) { continue }
            sticker(DARK, line(&[[x - r, y - r], [x + r, y - r], [x - r, y + r], [x + r, y + r]]), (k * PI).sin());
        },
        Purr => for i in 0..2 {
            let k = (t + i as f32 * 0.5).fract();
            if !nearby(70., 38. - 20. * k, 14.) { continue }
            let (x, y, s) = (70. + 3. * (k * TAU).sin(), 38. - 20. * k, 0.6 + 0.5 * k);
            let lobe = |side: f32| Cap { a: [x, y + 4. * s], ra: 0.4, b: [x + side * 2.4 * s, y], rb: 2.6 * s }.dist(q);
            sticker(PINK, lobe(-1.).min(lobe(1.)), ((1. - k) * 4.).min(k * 6.).min(1.));
        },
        Tired | Cheer => {
            let (x, y) = (q[0] - 73., q[1] - 32.);
            let (w, h) = (x.abs(), y.abs());
            let (color, charge) = if anim == Tired { (BAD, 0.22) } else { (GOOD, (t * 1.6).min(1.)) };
            let shell = (w - 7.).max(h - 4.2).min((x - 8.2).abs().max(h - 1.8) - 0.9);
            let alpha = (t * 8.).min((1. - t) * 8.).min(1.);
            sticker(DARK, shell, alpha);
            ink.over(WHITE, cov((w - 5.8).max(h - 3.)) * alpha);
            // en rojo parpadea
            let on = if anim == Tired { 0.45 + 0.55 * (t * TAU * 3.).cos().abs() } else { 1. };
            ink.over(color, cov((h - 2.3).max(-5.1 - x).max(x + 5.1 - 10.2 * charge)) * alpha * on);
        }
        Rest => {
            let (cx, cy) = (if dir == 3 { 20. } else { 76. }, 34.);
            let (x, y) = (q[0] - cx, q[1] - cy);
            let alpha = (t * 8.).min((1. - t) * 8.).min(1.);
            let cup = (x.abs() - 5.2 + 0.18 * (y + 4.)).max(y.abs() - 4.6);
            let handle = ((x - 5.4).far(y + 0.6) - 2.6).abs() - 0.8;
            sticker(ACCENT, cup.min(handle), alpha);
            ink.over(WHITE, cov(((x / 1.7).far(y / 1.5) - 1.) * 1.5) * alpha);
            for i in [-1., 1.] {
                let steam = (x - i * 2. - 0.9 * (y * 0.9 + t * TAU * 4.).sin()).abs() - 0.6;
                ink.over(WHITE, 0.9 * cov(steam.max((y + 10.).abs() - 3.)) * alpha);
            }
        }
        Dance => for i in 0..2 {
            let k = (t + i as f32 * 0.5).fract();
            if !nearby(if i == 0 { 73. } else { 19. }, 42. - 18. * k, 15.) { continue }
            let (x, y) = (if i == 0 { 73. } else { 19. } + 2. * (k * TAU).sin(), 42. - 18. * k);
            let head = ((q[0] - x) / 2.6).far((q[1] - y) / 2.) - 1.;
            sticker(GOLD, (head * 2.).min(line(&[[x + 2., y], [x + 2., y - 8.], [x + 5., y - 6.]])), ((1. - k) * 4.).min(k * 6.).min(1.));
        },
        Topple => {
            let side = if dir == 3 { -1. } else { 1. };
            let fall = ((t - 0.56) / 0.12).clamp(0., 1.);
            let (cx, cy) = (CX + side * (23. + 0.75 * cup_push(t) + 5. * fall), GROUND - 1. + 13. * fall * fall);
            let (x, y) = ((q[0] - cx) * side, q[1] - cy);
            let tilt = 1.2 * fall;
            let (x, y) = (x * tilt.cos() + y * tilt.sin(), y * tilt.cos() - x * tilt.sin());
            let cup = (x.abs() - 4.6 + 0.16 * (y + 4.)).max(y.abs() - 4.2);
            let handle = ((x - 4.8).far(y + 0.4) - 2.3).abs() - 0.7;
            let alpha = (t * 10.).min(1.) * (1. - ((fall - 0.35) / 0.45).clamp(0., 1.));
            sticker(ACCENT, cup.min(handle), alpha);
            ink.over(WHITE, cov((y + 1.).abs() - 0.7 + (x.abs() - 3.4).max(0.)) * alpha);
        }
        Notice => {
            let (x, y) = (if dir == 3 { 72. } else { 24. }, 24.);
            let mark = Cap { a: [x, y - 5.], ra: 2.2, b: [x, y + 2.], rb: 1.2 }.dist(q).min((q[0] - x).far(q[1] - y - 6.6) - 1.7);
            sticker(GOLD, mark, (t * 8.).min((1. - t) * 6.).min(1.));
        }
        Hunt if t < 0.9 => {
            let side = if dir == 3 { -1. } else { 1. };
            if !nearby(CX + side * 30., 29., 26.) { return }
            let away = ((t - 0.7) / 0.2).clamp(0., 1.);
            let x = CX + side * (27. + 6. * (t * TAU * 2.).sin() + 6. * away);
            let y = 40. + 7. * (t * TAU * 3.).cos() - 22. * away;
            let open = 0.35 + 0.65 * (t * TAU * 9.).cos().abs();
            let wing = |s: f32| {
                let big = Cap { a: [x + s, y], ra: 0.6, b: [x + s * 4.2 * open, y - 2.6], rb: 2.3 };
                let small = Cap { a: [x + s, y], ra: 0.5, b: [x + s * 3. * open, y + 2.6], rb: 1.5 };
                big.dist(q).min(small.dist(q))
            };
            let alpha = (t * 12.).min(1. - away);
            sticker(SKY, wing(-1.).min(wing(1.)), alpha);
            ink.over(DARK, cov(Cap { a: [x, y - 2.5], ra: 0.7, b: [x, y + 2.8], rb: 0.6 }.dist(q)) * alpha);
        }
        Meow => for i in 0..3 {
            let side = if dir == 3 { -1. } else { 1. };
            let (x, y) = ((q[0] - CX - side * 7.) * side, q[1] - 46.);
            let r = 17. + 5. * i as f32;
            // arco: anillo recortado a ±30° hacia donde mira
            let d = ((x.far(y) - r).abs() - 0.7).max(y.abs() - r * 0.5).max(-x);
            sticker(GOLD, d, ((t * 5. - i as f32).clamp(0., 1.) * ((1. - t) * 5.).min(1.)).max(0.));
        },
        Dizzy if (0.12..0.88).contains(&t) => for i in 0..3 {
            if (q[1] - 25.).abs() > 18. { return }
            let a = t * TAU * 2. + i as f32 * TAU / 3.;
            let (x, y) = (q[0] - CX - 20. * a.cos(), q[1] - 25. - 5. * a.sin());
            sticker(GOLD, (x.abs().sqrt() + y.abs().sqrt()).powi(2) * 0.6 - 2.6, 1.);
        },
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Descartar una forma por lejana nunca le quita puntos.
    #[test]
    fn near_never_misses() {
        let c = Cap { a: [20., 30.], ra: 6., b: [60., 44.], rb: 1.5 };
        for i in 0..100 * 100 {
            let p = [(i % 100) as f32, (i / 100) as f32];
            for m in [0., 3., REACH, 15.] { assert!(c.dist(p) >= m || c.near(p, m), "{p:?} a {m}") }
        }
    }

    /// Ningún cuadro sale vacío ni cortado por el borde. Deja además una hoja en `$SHEET` para mirarla.
    #[test]
    fn frames_fit_in_window() {
        let n = if std::env::var_os("SHEET").is_some() { 192 } else { 96 };
        let cols = 8;
        // con `$GROWN` se dibuja de otra edad
        let grown = std::env::var("GROWN").ok().and_then(|g| g.parse().ok()).unwrap_or(1.);
        let anims = [Sit, Walk, Run, Sleep, SwatL, SwatR, SwatBoth, Curl, Purr, Dizzy, Stretch, Meow, Carry, Type, Dance, Groom, Hunt, Chase, Yawn, Eat, Catch, Tired, Cheer, Rest, Sniff, Notice, Stalk, Wiggle, Leap, Topple, Bring, Offer, Munch, Hungry];
        // cada fila usa otro aspecto y prueba el accesorio más alto
        let rows: Vec<(Vec<u32>, Vec<String>)> = std::thread::scope(|sc| {
            let jobs: Vec<_> = anims.iter().enumerate().map(|(row, &anim)| sc.spawn(move || {
                let mut strip = vec![0u32; n * cols * n];
                let mut bad = vec![];
                let look = if std::env::var_os("SHEET").is_some() { Look::of(row % SKINS.len()) } else { Look { accessory: if row % 2 == 0 { CROWN } else { NIGHTCAP }, ..Look::of(row % SKINS.len()) } };
                let moving = anim.any_way();
                for dir in if moving { 0..8 } else { 0..4u8 } {
                    if !moving && dir % 2 == 0 { continue }
                    for f in 0..anim.timing().0 {
                        let px = render(n, &look, grown, anim, dir, f);
                        assert!(px.iter().filter(|&&p| p >> 24 == 255).count() > n * n / 25);
                        if (0..n).any(|i| [i, (n - 1) * n + i, i * n, i * n + n - 1].iter().any(|&j| px[j] >> 24 > 8)) {
                            bad.push(format!("{anim:?} {dir} {f}"));
                        }
                        let frames = anim.timing().0 as usize;
                        let col = if moving && anim != Stretch { (f == if matches!(anim, Sniff | Leap | Munch) { frames as u32 / 2 } else { 2 }).then_some(dir as usize) }
                            else { (dir == 3 || (anim == Stretch && dir == 0)).then(|| (0..cols).find(|c| c * frames / cols == f as usize)).flatten() };
                        if let Some(c) = col { paste(&mut strip, n * cols, c * n, &px, n) }
                    }
                }
                (strip, bad)
            })).collect();
            jobs.into_iter().map(|j| j.join().unwrap()).collect()
        });
        let sheet: Vec<u32> = rows.iter().flat_map(|r| r.0.iter().copied()).collect();
        let bad: Vec<_> = rows.iter().flat_map(|r| &r.1).collect();
        if let Ok(path) = std::env::var("SHEET") { save_bmp(&path, &sheet, n * cols) }
        assert!(bad.is_empty(), "cortados por el borde: {bad:?}");
    }

    /// Todos los aspectos se distinguen entre sí. Con `$SKINS` deja una hoja: un aspecto por fila.
    #[test]
    fn every_skin_looks_different() {
        let big = std::env::var("SKINS").ok();
        let n = if big.is_some() { 170 } else { 64 };
        let views = [(Sit, 3, 0), (Sit, 1, 0), (Walk, 0, 2), (Walk, 3, 2), (Walk, 5, 2), (Walk, 6, 2), (SwatR, 3, 7), (Sleep, 3, 0), (Purr, 3, 0)];
        let mut sheet = vec![0u32; n * views.len() * n * SKINS.len()];
        let mut seen = std::collections::HashSet::new();
        for s in 0..SKINS.len() {
            for (c, &(anim, dir, f)) in views.iter().enumerate() {
                let px = render(n, &Look::of(s), 1., anim, dir, f);
                if c == 0 { assert!(seen.insert(px.clone()), "{} repetido", SKINS[s].name) }
                paste(&mut sheet[s * n * n * views.len()..], n * views.len(), c * n, &px, n);
            }
        }
        if let Some(path) = big { save_bmp(&path, &sheet, n * views.len()) }
    }

    /// Con `$ICONS` deja una hoja: un aspecto por columna; accesorio propio y gorrito, a 16, 24, 32 y 48 px.
    #[test]
    fn icons_are_distinct_and_whole() {
        let mut sheet = vec![0u32; 48 * SKINS.len() * 48 * 8];
        for (row, n) in [16, 24, 32, 48].into_iter().enumerate() {
            let mut seen = std::collections::HashSet::new();
            for s in 0..SKINS.len() {
                for cap in 0..2 {
                    let look = if cap == 1 { Look { accessory: NIGHTCAP, ..Look::of(s) } } else { Look::of(s) };
                    let px = face(n, &look);
                    paste(&mut sheet[(row * 2 + cap) * 48 * 48 * SKINS.len()..], 48 * SKINS.len(), s * 48, &px, n);
                    assert_eq!(px[0] >> 24, 0, "esquina");
                    assert_eq!(px[n / 2 * n + n / 2] >> 24, 255, "centro");
                    // la pupila se distingue del iris hasta en el tamaño menor
                    let at = |x: f32| px[n * 20 / 32 * n + (x * n as f32 / 32.) as usize];
                    assert_ne!(at(11.), at(9.), "{} a {n}", SKINS[s].name);
                    assert!(seen.insert(px), "{} repetido a {n}", SKINS[s].name);
                }
            }
        }
        if let Ok(path) = std::env::var("ICONS") { save_bmp(&path, &sheet, 48 * SKINS.len()) }
    }

    fn paste(dst: &mut [u32], width: usize, x0: usize, px: &[u32], n: usize) {
        for (i, p) in px.iter().enumerate() {
            let ia = 255 - (p >> 24);
            let ch = |s: u32, b: u32| (((p >> s) & 255) + b * ia / 255).min(255) << s;
            dst[i / n * width + x0 + i % n] = ch(16, 0x78) | ch(8, 0x9a) | ch(0, 0xb8);
        }
    }

    fn save_bmp(path: &str, px: &[u32], width: usize) {
        let (w, h) = (width as i32, (px.len() / width) as i32);
        let mut f = b"BM".to_vec();
        for v in [54 + w * h * 4, 0, 54, 40, w, -h, 1 | 32 << 16, 0, 0, 0, 0, 0, 0] { f.extend(v.to_le_bytes()) }
        for p in px { f.extend(p.to_le_bytes()) }
        std::fs::write(path, f).unwrap();
    }
}
