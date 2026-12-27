//! Dibujo de la casa, sus piezas y el catálogo para armarla.
use crate::{brain::{BASE, CELL, CELLS, COLS, Design, FLOORS, HALF, Piece, ROOF, SHELVED, STORY}, draw::{ACCENT, Cap, DARK, Far, Ink, PINK, SKY, V2, WHITE, face}, panel::{BG, CARD, Canvas, Font, LINE, PICKED, TEXT}, props::{oval, trinket}, settings::Name, skins::{Look, Rgb, hex}};
use std::f32::consts::TAU;
use Piece::*;

/// Lado del cuadro y punto donde se apoya la casa.
pub const SIDE: f32 = 456.;
pub const ANCHOR: V2 = [228., 448.];
const GROUND: f32 = ANCHOR[1] - BASE;

pub const PAINTS: usize = 5;
const WALLS: [Rgb; PAINTS] = [hex(0xffe3d0), hex(0xf9d5e2), hex(0xd3e6f7), hex(0xd5edd6), hex(0xe4dcf6)];
const FLOORING: [Rgb; PAINTS] = [hex(0xc98d5a), hex(0x8f5f42), hex(0xe2bd8e), hex(0xb9a7a0), hex(0xd98f9f)];
const ROOFS: [Rgb; PAINTS] = [hex(0xd9566b), hex(0x5b86c9), hex(0x4fa07a), hex(0x8f6fc4), hex(0xdd8a3c)];
const PALETTES: [(&str, [Rgb; PAINTS]); 3] = [("Pared", WALLS), ("Piso", FLOORING), ("Techo", ROOFS)];

const ROPE: Rgb = hex(0xd9b98c);
const WOOD: Rgb = hex(0xa8764c);
const PLUSH: Rgb = hex(0xf2a7bb);
const CARDBOARD: Rgb = hex(0xcf9c66);
const GLOW: Rgb = hex(0xffe08a);
const LEAF: Rgb = hex(0x5fae6b);
const CLAY: Rgb = hex(0xd9825b);
const PLAQUE: Rgb = hex(0xfff3e2);

pub fn name(p: Piece) -> &'static str {
    match p { Post => "Rascador", Tower => "Torre", Hammock => "Hamaca", Carton => "Caja", Window => "Ventana", Lamp => "Lámpara", Tank => "Pecera", Plant => "Planta", Frame => "Cuadro", Shelf => "Repisa" }
}

/// Lo que se ve de la casa en un momento dado.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct View {
    pub design: Design,
    pub night: bool,
    pub lit: bool,
    pub build: bool,
    pub hover: Option<usize>,
    pub crooked: [bool; CELLS],
    /// Los gatos que salen en los cuadros.
    pub pets: [Option<Look>; 2],
    /// Regalos que se guardan en las repisas.
    pub gifts: [Option<usize>; SHELVED],
}

impl View {
    /// Lo que cambia el catálogo: ni las piezas puestas ni la hora.
    pub fn plain(design: Design, pets: [Option<Look>; 2]) -> Self {
        View { design: Design { cells: [None; _], ..design }, night: false, lit: false, build: false, hover: None, crooked: [false; _], pets, gifts: [None; _] }
    }
}

/// Retrato ya dibujado, para tomar de él cada punto del cuadro.
struct Portrait { n: usize, px: Vec<u32> }

impl Portrait {
    /// `scale`: píxeles por unidad. Se dibuja al doble para que torcido no salga dentado.
    fn all(pets: [Option<Look>; 2], scale: f32) -> Vec<Portrait> {
        let side = if pets[1].is_some() { 24. } else { 38. };
        let n = (side * scale * 2.).round() as usize;
        pets.iter().flatten().map(|l| Portrait { n, px: face(n, l) }).collect()
    }

    /// Color en (x, y), de 0 a 1.
    fn paint(&self, ink: &mut Ink, x: f32, y: f32) {
        let (x, y) = (x * self.n as f32 - 0.5, y * self.n as f32 - 0.5);
        let (fx, fy) = (x - x.floor(), y - y.floor());
        let mut sum = [0.; 4];
        for (dx, dy, w) in [(0., 0., (1. - fx) * (1. - fy)), (1., 0., fx * (1. - fy)), (0., 1., (1. - fx) * fy), (1., 1., fx * fy)] {
            let (x, y) = (x.floor() + dx, y.floor() + dy);
            if x < 0. || y < 0. || x >= self.n as f32 || y >= self.n as f32 { continue }
            let p = self.px[y as usize * self.n + x as usize];
            for (k, s) in [16, 8, 0, 24].into_iter().enumerate() { sum[k] += (p >> s & 255) as f32 / 255. * w }
        }
        if sum[3] > 0. { ink.over([sum[0] / sum[3], sum[1] / sum[3], sum[2] / sum[3]], sum[3]) }
    }
}

/// Cómo están las piezas al dibujarlas.
struct Scene<'a> { night: bool, lit: bool, crooked: bool, portraits: &'a [Portrait], gifts: [Option<usize>; SHELVED] }

fn shade(c: Rgb, k: f32) -> Rgb { c.map(|v| (v * k).min(1.)) }

fn block(q: V2, c: V2, hw: f32, hh: f32, r: f32) -> f32 {
    let (x, y) = ((q[0] - c[0]).abs() - hw + r, (q[1] - c[1]).abs() - hh + r);
    x.max(0.).far(y.max(0.)) + x.max(y).min(0.) - r
}

/// Trapecio de `top` a `bottom` cuya mitad de ancho pasa de `a` a `b`.
fn trapeze(q: V2, x: f32, (top, bottom): (f32, f32), a: f32, b: f32) -> f32 {
    let slope = (b - a) / (bottom - top);
    let side = ((q[0] - x).abs() - a - (q[1] - top) * slope) / (1. + slope * slope).sqrt();
    side.max(top - q[1]).max(q[1] - bottom)
}

fn paw(q: V2, c: V2, k: f32) -> f32 {
    let toes = [(-4.6, -3.2), (-1.6, -5.6), (1.6, -5.6), (4.6, -3.2)];
    toes.iter().fold(oval(q, c, 3.8 * k, 3. * k), |d, t| d.min(oval(q, [c[0] + t.0 * k, c[1] + t.1 * k], 1.5 * k, 1.8 * k)))
}

/// `q`: desde el centro del hueco sobre su suelo, con la vertical hacia abajo.
fn piece(ink: &mut Ink, p: Piece, q: V2, cov: &impl Fn(f32) -> f32, at: &Scene) {
    let (night, lit) = (at.night, at.lit);
    match p {
        Post => {
            ink.over(DARK, 0.16 * cov(oval(q, [10., -2.], 25., 4.5)));
            ink.over(shade(PLUSH, 0.8), cov(block(q, [10., -4.], 21., 4., 3.)));
            ink.over(PLUSH, cov(block(q, [10., -5.5], 21., 3., 3.)));
            let pole = block(q, [10., -36.], 6.5, 29., 2.);
            ink.over(ROPE, cov(pole));
            // vueltas de la cuerda
            let turn = ((q[1] + 0.25 * q[0]) / 4.).rem_euclid(1.);
            ink.over(shade(ROPE, 0.78), cov(pole.max((turn - 0.5).abs() * 4. - 0.6)));
            ink.over(shade(ROPE, 0.85), 0.7 * cov(pole.max(13.5 - q[0])));
            ink.over(shade(PLUSH, 0.8), cov(oval(q, [10., -68.], 12., 6.)));
            ink.over(PLUSH, cov(oval(q, [10., -69.5], 12., 5.)));
        }
        Tower => {
            ink.over(DARK, 0.16 * cov(oval(q, [0., -1.5], 35., 4.)));
            ink.over(shade(PLUSH, 0.8), cov(block(q, [0., -3.], 33., 3., 2.5)));
            for (x, top) in [(-20., -34.), (20., -34.), (29., -74.)] {
                let pole = block(q, [x, (top - 4.) / 2.], 4., (-top - 4.) / 2., 1.);
                ink.over(ROPE, cov(pole));
                ink.over(shade(ROPE, 0.78), cov(pole.max(((q[1] / 4.).rem_euclid(1.) - 0.5).abs() * 4. - 0.6)));
            }
            // repisa alta con un ratoncito colgando
            ink.over(shade(PLUSH, 0.8), cov(block(q, [25., -74.], 13., 3.5, 3.)));
            ink.over(PLUSH, cov(block(q, [25., -75.5], 13., 2.5, 2.5)));
            ink.over(DARK, 0.6 * cov(Cap { a: [15., -71.], ra: 0.4, b: [15., -60.], rb: 0.4 }.dist(q)));
            ink.over(ACCENT, cov(oval(q, [15., -57.], 3., 3.8)));
            ink.over(shade(PLUSH, 0.8), cov(block(q, [0., -33.], 29., 4., 3.5)));
            ink.over(PLUSH, cov(block(q, [0., -35.], 29., 3., 3.)));
        }
        Hammock => {
            ink.over(DARK, 0.16 * cov(oval(q, [0., -1.5], 36., 3.5)));
            for x in [-35., 35.] {
                ink.over(shade(WOOD, 0.85), cov(block(q, [x, -2.], 4.5, 2., 1.5)));
                ink.over(WOOD, cov(block(q, [x, -18.], 2.2, 18., 1.5)));
                ink.over(shade(WOOD, 1.2), cov(oval(q, [x, -37.], 3.2, 3.2)));
            }
            let sag = |x: f32| -9. - 23. * (x / 35.).powi(2);
            let cloth = ((q[1] - sag(q[0])).abs() / (1. + (0.038 * q[0]).powi(2)).sqrt() - 4.).max(q[0].abs() - 34.);
            let stripe = (q[0] / 7.).rem_euclid(2.) < 1.;
            ink.over(shade(SKY, 0.75), cov(cloth));
            ink.over(if stripe { SKY } else { WHITE }, cov(cloth + 1.));
        }
        Carton => {
            ink.over(DARK, 0.16 * cov(oval(q, [0., -1.5], 37., 4.)));
            // interior y solapas abiertas
            ink.over(shade(CARDBOARD, 0.5), cov(trapeze(q, 0., (-46., -36.), 25., 31.)));
            for s in [-1., 1.] {
                ink.over(shade(CARDBOARD, 0.88), cov(Cap { a: [30. * s, -37.], ra: 1.8, b: [37. * s, -47.], rb: 1.8 }.dist(q)));
            }
            carton_front(ink, q, cov);
        }
        Window => {
            let glass = block(q, [0., -60.], 29., 25., 2.);
            ink.over(shade(WHITE, 0.86), cov(block(q, [0., -59.], 34., 30., 3.)));
            ink.over(WHITE, cov(block(q, [0., -60.], 33., 29., 3.)));
            ink.over(if night { hex(0x2b3566) } else { hex(0x9fd8f7) }, cov(glass));
            if night {
                ink.over(GLOW, cov(oval(q, [15., -72.], 7., 7.).max(-oval(q, [11.5, -74.], 6.4, 6.4))));
                for s in [[-17., -77.], [-4., -70.], [22., -52.], [-20., -58.], [3., -80.]] { ink.over(WHITE, cov(oval(q, s, 0.9, 0.9))) }
            } else {
                ink.over(hex(0xffd75e), cov(oval(q, [16., -72.], 7., 7.).max(glass)));
                let cloud = oval(q, [-12., -73.], 9., 4.).min(oval(q, [-15., -76.], 5., 4.)).min(oval(q, [-9., -77.], 5., 5.));
                ink.over(WHITE, cov(cloud.max(glass)));
            }
            let hill = if night { hex(0x24503f) } else { hex(0x8ccf7e) };
            ink.over(shade(hill, 0.88), cov(oval(q, [18., -30.], 26., 14.).max(glass)));
            ink.over(hill, cov(oval(q, [-14., -30.], 28., 11.).max(glass)));
            ink.over(WHITE, cov((q[0].abs() - 1.3).min((q[1] + 60.).abs() - 1.3).max(glass)));
            // banco acolchado para mirar afuera
            for x in [-29., 29.] { ink.over(shade(WOOD, 0.85), cov(block(q, [x, -7.], 2.5, 7., 1.))) }
            ink.over(WOOD, cov(block(q, [0., -13.5], 35., 2.5, 1.5)));
            ink.over(shade(ACCENT, 0.85), cov(block(q, [0., -17.], 33., 3., 3.)));
            ink.over(shade(ACCENT, 1.1), cov(block(q, [0., -18.], 33., 2.2, 2.2)));
        }
        Lamp => {
            ink.over(DARK, 0.16 * cov(oval(q, [20., -1.5], 15., 3.5)));
            ink.over(shade(WOOD, 0.85), cov(oval(q, [20., -3.], 12., 3.4)));
            ink.over(WOOD, cov(block(q, [20., -36.], 1.8, 33., 1.)));
            let cover = trapeze(q, 20., (-90., -68.), 9., 17.) - 1.;
            ink.over(if lit { shade(GLOW, 0.92) } else { shade(PINK, 0.85) }, cov(cover));
            ink.over(if lit { hex(0xfff3c4) } else { PINK }, cov(cover + 1.6));
            ink.over(DARK, 0.5 * cov(Cap { a: [30., -68.], ra: 0.4, b: [30., -56.], rb: 0.4 }.dist(q)));
            ink.over(GLOW, cov(oval(q, [30., -54.], 2., 2.)));
        }
        Tank => {
            ink.over(DARK, 0.16 * cov(oval(q, [12., -1.5], 27., 4.)));
            for x in [-7., 31.] { ink.over(shade(WOOD, 0.8), cov(block(q, [x, -3.], 2.5, 3., 1.))) }
            let chest = block(q, [12., -14.], 25., 10., 2.);
            ink.over(shade(WOOD, 0.85), cov(chest));
            ink.over(WOOD, cov(chest + 1.5));
            ink.over(shade(WOOD, 0.75), cov(chest.max((q[0] - 12.).abs() - 0.5)));
            for x in [8., 16.] { ink.over(GLOW, cov(oval(q, [x, -14.], 1.5, 1.5))) }
            ink.over(shade(SKY, 0.6), cov(block(q, [12., -44.], 24.5, 20.5, 3.)));
            ink.over(hex(0xe4f5fd), cov(block(q, [12., -44.], 23., 19., 2.)));
            water(ink, q, cov, 0);
            ink.over(shade(WHITE, 0.82), cov(block(q, [12., -65.], 26., 2.5, 1.5)));
            ink.over(WHITE, cov(block(q, [12., -65.7], 26., 1.6, 1.4)));
        }
        Plant => {
            ink.over(DARK, 0.16 * cov(oval(q, [14., -1.5], 18., 4.)));
            // hojas de atrás hacia delante: base, punta y ancho
            let leaves: [(V2, V2, f32, f32); 7] = [([14., -26.], [2., -62.], 7.5, 0.72), ([15., -26.], [27., -66.], 7.5, 0.72), ([14., -26.], [14., -80.], 8., 0.86),
                ([13., -25.], [-6., -46.], 7., 0.95), ([15., -25.], [34., -48.], 7., 0.95), ([14., -25.], [8., -58.], 6.5, 1.08), ([15., -25.], [23., -56.], 6.5, 1.08)];
            for (a, b, wide, light) in leaves {
                let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
                let long = dx.far(dy);
                let (x, y) = (q[0] - a[0], q[1] - a[1]);
                let (u, v) = ((x * dx + y * dy) / long, (y * dx - x * dy) / long);
                ink.over(shade(LEAF, 0.6 * light), cov(Cap { a, ra: 0.9, b: [a[0] + dx * 0.5, a[1] + dy * 0.5], rb: 0.9 }.dist(q)));
                // la hoja ocupa la mitad de arriba del tallo
                let blade = oval([u, v], [long * 0.72, 0.], long * 0.33, wide);
                ink.over(shade(LEAF, 0.7 * light), cov(blade));
                ink.over(shade(LEAF, light), cov(blade + 1.));
                ink.over(shade(LEAF, 1.25 * light), cov((v.abs() - 0.45).max(blade + 2.)));
            }
            ink.over(shade(CLAY, 0.8), cov(trapeze(q, 14., (-23., -1.), 13., 9.) - 1.));
            ink.over(CLAY, cov(trapeze(q, 14., (-22., -2.), 12., 8.) - 1.));
            ink.over(shade(CLAY, 0.8), cov(block(q, [14., -24.], 15.5, 4., 2.)));
            ink.over(shade(CLAY, 1.12), cov(block(q, [14., -24.6], 14.5, 2.8, 1.5)));
            ink.over(shade(CLAY, 0.7), cov(paw(q, [14., -8.], 1.)));
        }
        Frame => {
            let two = at.portraits.len() > 1;
            let (hw, hh) = if two { (15.5, 19.) } else { (23., 25.) };
            for (i, portrait) in at.portraits.iter().enumerate() {
                let x = if !two { 4. } else if i == 0 { -18. } else { 18. };
                // cuelga de un clavo; torcido, gira alrededor de él
                let nail = [x, -91.];
                let lean = if !at.crooked { 0. } else if two { [0.1, -0.1][i] } else { 0.17 };
                let (sin, cos) = f32::sin_cos(lean);
                let (dx, dy) = (q[0] - nail[0], q[1] - nail[1]);
                let (u, v) = (dx * cos + dy * sin, dy * cos - dx * sin - 9. - hh);
                for side in [-1., 1.] { ink.over(shade(WOOD, 0.6), cov(Cap { a: [0., -9. - hh], ra: 0.5, b: [side * hw * 0.6, -hh], rb: 0.5 }.dist([u, v]))) }
                ink.over(DARK, 0.6 * cov(oval(q, nail, 1.4, 1.4)));
                let edge = block([u, v], [0., 0.], hw, hh, 2.);
                ink.over(shade(WOOD, 0.75), cov(edge));
                ink.over(shade(WOOD, 1.25), cov(edge + 0.8));
                ink.over(shade(WOOD, 0.75), cov(edge + 3.));
                let inner = edge + 3.6;
                ink.over([hex(0xcfe6d8), hex(0xf6dfc0)][i], cov(inner));
                let side = 2. * (hw - 3.6);
                if inner < 0. { portrait.paint(ink, u / side + 0.5, (v - 1.) / side + 0.5) }
            }
        }
        Shelf => {
            for (row, y) in [-64., -36.].into_iter().enumerate() {
                for x in [-12., 24.] { ink.over(shade(WOOD, 0.7), cov(Cap { a: [x, y + 2.], ra: 1.3, b: [x, y + 7.], rb: 0.9 }.dist(q))) }
                ink.over(shade(WOOD, 0.75), cov(block(q, [6., y + 1.], 30., 2.6, 1.2)));
                ink.over(shade(WOOD, 1.25), cov(block(q, [6., y + 0.4], 29., 1.4, 0.8)));
                for (i, kind) in at.gifts[2 * row..].iter().take(2).enumerate() {
                    let k = 0.8;
                    let c = [-8. + 28. * i as f32, y - 10.];
                    if let Some(kind) = kind { trinket(ink, *kind, [(q[0] - c[0]) / k, (q[1] - c[1]) / k], &|d| cov(d * k)) }
                }
            }
        }
    }
}

/// Dibujos de una vuelta completa de los peces.
pub const SWIM: u32 = 48;

/// El agua de la pecera, con los peces en el paso `step` de su vuelta.
fn water(ink: &mut Ink, q: V2, cov: &impl Fn(f32) -> f32, step: u32) {
    let pool = block(q, [12., -42.], 23., 17., 2.);
    if pool > 1. { return }
    ink.over(hex(0x8fd3f4), cov(pool));
    ink.over(hex(0x6fbfe8), cov(pool.max(-39. - q[1])));
    let turn = step as f32 / SWIM as f32 * TAU;
    let weed = |x: f32, top: f32| ((q[0] - x - 1.6 * (q[1] * 0.35 + turn * 2.).sin()).abs() - 1.3).max(top - q[1]);
    ink.over(shade(LEAF, 0.85), cov(pool.max(weed(-4., -50.))));
    ink.over(LEAF, cov(pool.max(weed(28., -46.))));
    ink.over(hex(0xe9d3a4), cov(pool.max(-28.5 - q[1] - (q[0] * 0.5).sin() * 0.7)));
    for (phase, y, reach, color) in [(0.6, -49., 13., hex(0xff9a3c)), (3.4, -37., 11., hex(0xf46a8a))] {
        let a = turn + phase;
        let (x, y) = (12. + reach * a.sin(), y + 1.5 * (2. * a).sin());
        let ahead = if a.cos() < 0. { -1. } else { 1. };
        let p = [(q[0] - x) * ahead, q[1] - y];
        let tail = trapeze([p[1], -p[0]], 0., (3.5, 8.5), 0.6, 3.6);
        ink.over(shade(color, 0.85), cov(pool.max(tail)));
        ink.over(color, cov(pool.max(oval(p, [0., 0.], 5.2, 3.2))));
        ink.over(WHITE, cov(pool.max(oval(p, [2.7, -0.7], 1.1, 1.1))));
        ink.over(DARK, cov(pool.max(oval(p, [3., -0.7], 0.6, 0.6))));
    }
    for k in 0..3 {
        let up = (step as f32 / SWIM as f32 * 2. + k as f32 / 3.).fract();
        ink.over(WHITE, 0.75 * cov(pool.max(oval(q, [21. + (up * 9.).sin(), -30. - 26. * up], 1.2, 1.2))));
    }
    ink.over(WHITE, 0.35 * cov(pool.max(Cap { a: [-7., -48.], ra: 1.2, b: [-3., -56.], rb: 1.2 }.dist(q))));
}

/// Lo que tapa al gato cuando se mete en la caja.
fn carton_front(ink: &mut Ink, q: V2, cov: &impl Fn(f32) -> f32) {
    let front = block(q, [0., -18.5], 32., 18.5, 1.5);
    ink.over(shade(CARDBOARD, 0.82), cov(front));
    ink.over(CARDBOARD, cov(front + 1.));
    ink.over(shade(CARDBOARD, 1.14), cov(block(q, [0., -18.5], 5., 18., 0.)));
    ink.over(shade(CARDBOARD, 0.62), cov(paw(q, [18., -13.], 1.2)));
}

/// Resplandor de la lámpara sobre la pared.
fn glow(ink: &mut Ink, q: V2, night: bool) {
    let k = (1. - (q[0] - 20.).far(q[1] + 72.) / 78.).max(0.);
    ink.over(GLOW, k * k * if night { 0.75 } else { 0.4 });
}

fn canvas(n: usize, mut f: impl FnMut(&mut Ink, V2, f32)) -> Vec<u32> {
    let scale = n as f32 / SIDE;
    (0..n * n).map(|i| {
        let mut ink = Ink([0.; 4]);
        f(&mut ink, [((i % n) as f32 + 0.5) / scale, ((i / n) as f32 + 0.5) / scale], scale);
        ink.pixel()
    }).collect()
}

pub fn body(n: usize, v: &View) -> Vec<u32> {
    let mut px = vec![0; n * n];
    update(&mut px, n, v, None);
    px
}

/// Huecos que se ven distintos en `a` y en `b`.
fn changes(a: &View, b: &View) -> [bool; CELLS] {
    let whole = (a.design.floors, a.design.paint, a.night, a.build, a.pets) != (b.design.floors, b.design.paint, b.night, b.build, b.pets)
        || a.night && a.lit != b.lit;
    let shelf = |i: usize| a.gifts != b.gifts && b.design.cells[i] == Some(Shelf);
    // una lámpara encendida alumbra su piso entero
    let glows = |v: &View, i: usize| -> [bool; COLS] { std::array::from_fn(|c| v.lit && v.design.cells[i / COLS * COLS + c] == Some(Lamp)) };
    std::array::from_fn(|i| {
        whole || shelf(i) || (a.design.cells[i], a.crooked[i], a.hover == Some(i)) != (b.design.cells[i], b.crooked[i], b.hover == Some(i)) || glows(a, i) != glows(b, i)
    })
}

/// Pone al día `px`, que muestra la casa como en `old`: solo vuelve a dibujar los huecos que cambiaron.
pub fn update(px: &mut [u32], n: usize, v: &View, old: Option<&View>) {
    let stale = old.map_or([true; CELLS], |old| changes(old, v));
    let [wall, floor, _] = [0, 1, 2].map(|k| PALETTES[k].1[v.design.paint[k]]);
    let top = GROUND - v.design.floors as f32 * STORY;
    // de noche, con la luz apagada, se ve en penumbra
    let dim = if v.night && !v.lit { 0.72 } else { 1. };
    let portraits = Portrait::all(v.pets, n as f32 / SIDE);
    let scale = n as f32 / SIDE;
    let cov = |d: f32| (0.5 - d * scale).clamp(0., 1.);
    let paint = |ink: &mut Ink, q: V2, (x, up, story, col): (f32, f32, f32, f32)| {
        let hull = block(q, [ANCHOR[0], (top + 4. + ANCHOR[1]) / 2.], HALF, (ANCHOR[1] - top - 4.) / 2., 3.);
        if hull > 3. { return }
        ink.over(WHITE, cov(hull - 2.));
        ink.over(shade(floor, 0.62), cov(hull));
        let h = up - story * STORY;
        let room = block([x, h], [0., (STORY - 6.) / 2.], HALF - 8., (STORY - 6.) / 2., 0.);
        // papel con rayas suaves, zócalo y tablones
        let line = if ((x + 160.) / 20.).rem_euclid(2.) < 1. { 1. } else { 0.965 };
        ink.over(shade(wall, line * dim), cov(room));
        // sombra bajo el techo
        ink.over(shade(wall, 0.82 * dim), cov(room.max(STORY - 11. - h)));
        ink.over(shade(WHITE, dim), cov(room.max(h - 16.)));
        ink.over(shade(floor, dim), cov(room.max(h - 11.)));
        let board = (((x + 6. * (h / 5.5).floor() * 5.) / 42.).rem_euclid(1.) - 0.5).abs() * 42. - 0.4;
        ink.over(shade(floor, 0.8 * dim), 0.7 * cov(room.max(h - 11.).max(board.min((h - 5.5).abs() - 0.35))));
        if room > 0.5 { return }
        let cell = (story * COLS as f32 + col) as usize;
        let local = [x - (col + 0.5 - COLS as f32 / 2.) * CELL, -h];
        if v.lit {
            for (i, p) in v.design.cells.iter().enumerate().filter(|(i, _)| i / COLS == story as usize) {
                if *p == Some(Lamp) { glow(ink, [local[0] + (col - (i % COLS) as f32) * CELL, local[1]], v.night) }
            }
        }
        if v.build {
            let slot = block(local, [0., -49.], 36., 43., 8.);
            let over = v.hover == Some(cell);
            ink.over(if over { ACCENT } else { WHITE }, if over { 0.3 } else { 0.35 } * cov(slot));
            let dash = ((local[0] + local[1]) / 5.).rem_euclid(2.) < 1.2;
            if dash || over { ink.over(ACCENT, if over { 1. } else { 0.55 } * cov((slot + 0.8).abs() - 0.8)) }
            if v.design.cells[cell].is_none() {
                let plus = block(local, [0., -49.], 9., 1.4, 1.).min(block(local, [0., -49.], 1.4, 9., 1.));
                ink.over(ACCENT, 0.7 * cov(plus));
            }
        }
        if let Some(p) = v.design.cells[cell] { piece(ink, p, local, &cov, &Scene { night: v.night, lit: v.lit, crooked: v.crooked[cell], portraits: &portraits, gifts: v.gifts }) }
    };
    for (i, out) in px.iter_mut().enumerate() {
        let q = [((i % n) as f32 + 0.5) / scale, ((i / n) as f32 + 0.5) / scale];
        let (x, up) = (q[0] - ANCHOR[0], GROUND - q[1]);
        let story = (up / STORY).floor().clamp(0., v.design.floors as f32 - 1.);
        let col = (x / CELL + COLS as f32 / 2.).floor().clamp(0., COLS as f32 - 1.);
        if !stale[story as usize * COLS + col as usize] { continue }
        let mut ink = Ink([0.; 4]);
        paint(&mut ink, q, (x, up, story, col));
        *out = ink.pixel();
    }
}

/// Letrero del techo con el nombre de los gatos.
struct Plaque { half: f32, w: usize, h: usize, px: Vec<u32> }

impl Plaque {
    fn new(names: &[Name; 2], scale: f32) -> Option<Plaque> {
        let names: Vec<String> = names.iter().map(|n| n.text()).filter(|n| !n.is_empty()).collect();
        let text = if names.is_empty() { "Moucat".into() } else { names.join(" y ") };
        let h = (HIGH * scale) as usize;
        unsafe {
            // la letra más grande que quepa entre los bordes del techo
            let probe = Canvas::new(1, 1, scale)?;
            let (font, wide) = (8..=17).rev().map(|size| Font::new(size, 600, scale)).map(|f| { let w = probe.width(&text, f.0); (f, w) }).find(|f| f.1 < 196.)
                .unwrap_or_else(|| (Font::new(8, 600, scale), 196.));
            let w = ((wide + 12.) * scale) as usize;
            let c = Canvas::new(w as i32, h as i32, scale)?;
            c.pixels().fill(0);
            c.round(-9., -9., w as f32 / scale + 18., HIGH + 18., 0., PLAQUE);
            c.text(&text, font.0, shade(WOOD, 0.55), (0, -1, (w as f32 / scale) as i32, HIGH as i32), 1);
            let px = c.pixels().to_vec();
            Some(Plaque { half: w as f32 / scale / 2., w, h, px })
        }
    }

    /// `q`: desde su centro.
    fn paint(&self, ink: &mut Ink, q: V2, scale: f32) {
        let cov = |d: f32| (0.5 - d * scale).clamp(0., 1.);
        let half = self.half + 16.;
        let board = block(q, [0., 0.], half, HIGH / 2. + 4., 5.);
        ink.over(DARK, 0.25 * cov(block(q, [0., 2.], half, HIGH / 2. + 4., 5.)));
        ink.over(shade(WOOD, 0.7), cov(board));
        ink.over(shade(WOOD, 1.1), cov(board + 1.));
        ink.over(PLAQUE, cov(board + 3.2));
        for s in [-1., 1.] { ink.over(ACCENT, cov(paw(q, [s * (self.half + 5.), 2.], 0.85))) }
        // el pequeño desvío evita que el redondeo se coma o repita una fila de puntos
        let (x, y) = (q[0] * scale + self.w as f32 / 2. + 0.04, q[1] * scale + self.h as f32 / 2. + 0.04);
        if x >= 0. && y >= 0. && (x as usize) < self.w && (y as usize) < self.h { ink.over(hex(self.px[y as usize * self.w + x as usize] & 0xffffff), 1.) }
    }
}

/// Alto del hueco del letrero para el texto.
const HIGH: f32 = 22.;

/// El techo va aparte: es por donde se agarra la casa.
pub fn roof(n: usize, d: &Design, names: &[Name; 2]) -> Vec<u32> {
    let color = ROOFS[d.paint[2]];
    let eaves = GROUND - d.floors as f32 * STORY + 5.;
    let plaque = if d.sign { Plaque::new(names, n as f32 / SIDE) } else { None };
    canvas(n, |ink, q, scale| {
        let cov = |d: f32| (0.5 - d * scale).clamp(0., 1.);
        let x = ANCHOR[0];
        let slab = trapeze(q, x, (eaves - ROOF + 4., eaves), 118., 167.) - 1.5;
        let chimney = block(q, [x + 78., eaves - ROOF - 1.], 11., 14., 1.5);
        let whole = slab.min(chimney);
        if whole > 3. { return }
        ink.over(WHITE, cov(whole - 2.));
        ink.over(shade(color, 0.6), cov(chimney));
        ink.over(shade(color, 0.72), cov(block(q, [x + 78., eaves - ROOF - 13.], 12.5, 3., 1.)));
        ink.over(color, cov(slab));
        // tejas en filas alternas
        let row = ((eaves - q[1]) / 10.).floor();
        let y = (eaves - q[1]).rem_euclid(10.);
        let u = ((q[0] - x) / 16. + row * 0.5).rem_euclid(1.) - 0.5;
        let scallop = (y - 3.2 + 10. * u * u * 1.2).abs() - 0.55;
        ink.over(shade(color, 0.8), cov(slab.max(scallop)));
        ink.over(shade(color, 0.7), cov(slab.max(eaves - 3. - q[1])));
        if let Some(p) = &plaque { return p.paint(ink, [q[0] - x, q[1] - eaves + 25.], scale) }
        // ventanita redonda con una patita
        let hole = oval(q, [x, eaves - 27.], 17., 17.);
        ink.over(WHITE, cov(hole));
        ink.over(shade(color, 0.85), cov(paw(q, [x, eaves - 24.], 1.7)));
    })
}

/// Un cuadro de 96 unidades con el hueco abajo en el centro.
fn tile(n: usize, f: impl Fn(&mut Ink, V2, &dyn Fn(f32) -> f32)) -> Vec<u32> {
    let scale = n as f32 / 96.;
    let cov = |d: f32| (0.5 - d * scale).clamp(0., 1.);
    (0..n * n).map(|i| {
        let mut ink = Ink([0.; 4]);
        f(&mut ink, [((i % n) as f32 + 0.5) / scale - 48., ((i / n) as f32 + 0.5) / scale - 94.], &cov);
        ink.pixel()
    }).collect()
}

/// Una pieza suelta; `card`: sobre una tarjeta.
pub fn single(n: usize, p: Piece, v: &View, card: bool) -> Vec<u32> {
    let portraits = Portrait::all(v.pets, n as f32 / 96.);
    let at = Scene { night: false, lit: false, crooked: false, portraits: &portraits, gifts: v.gifts };
    tile(n, |ink, q, cov| {
        if !card { return piece(ink, p, q, &cov, &at) }
        let edge = block(q, [0., -46.], 46., 47., 12.);
        ink.over(ACCENT, cov(edge));
        ink.over(PICKED, cov(edge + 1.6));
        if edge < -1.6 { piece(ink, p, [q[0], q[1] + 1.], &cov, &at) }
    })
}

/// El frente de la caja, para ponerlo delante del gato.
pub fn front(n: usize) -> Vec<u32> { tile(n, |ink, q, cov| carton_front(ink, q, &cov)) }

/// El agua de la pecera, encima de la que ya está dibujada.
pub fn swim(n: usize, step: u32) -> Vec<u32> { tile(n, |ink, q, cov| water(ink, q, &cov, step)) }

/// Ancho y alto del catálogo.
pub const WIDE: f32 = 418.;
pub const SHELF: f32 = 258.;
const ROW: usize = 6;

/// Lo que se puede tocar en el catálogo.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tool { Place(Piece), Sign, Paint(usize, usize), Floors(usize), Done }

/// Botones del catálogo: x, y, ancho y alto.
fn tools() -> Vec<(Tool, [f32; 4])> {
    let mut all: Vec<_> = Piece::ALL.iter().map(|p| Tool::Place(*p)).chain([Tool::Sign]).enumerate()
        .map(|(i, t)| (t, [13. + 66. * (i % ROW) as f32, 12. + 78. * (i / ROW) as f32, 62., 74.])).collect();
    for k in 0..PALETTES.len() {
        for i in 0..PAINTS { all.push((Tool::Paint(k, i), [58. + 25. * i as f32, 171. + 27. * k as f32, 24., 24.])) }
    }
    for f in 1..=FLOORS { all.push((Tool::Floors(f), [256. + 50. * (f - 1) as f32, 172., 49., 28.])) }
    all.push((Tool::Done, [256., 208., 149., 38.]));
    all
}

pub fn tool_at(p: V2) -> Option<Tool> {
    tools().into_iter().find(|(_, r)| (r[0]..r[0] + r[2]).contains(&p[0]) && (r[1]..r[1] + r[3]).contains(&p[1])).map(|t| t.0)
}

/// Catálogo de piezas y colores. Ocupa la parte de arriba del cuadro.
pub fn shelf(n: usize, v: &View) -> Vec<u32> {
    let (scale, d) = (n as f32 / WIDE, &v.design);
    unsafe {
        let Some(c) = Canvas::new(n as i32, n as i32, scale) else { return vec![0; n * n] };
        let (small, bold) = (Font::new(11, 400, scale), Font::new(14, 600, scale));
        for (tool, [x, y, w, h]) in tools() {
            let at = [x, y, w, h].map(|v| v as i32);
            let at = (at[0], at[1], at[2], at[3]);
            match tool {
                Tool::Place(p) => {
                    c.round(x, y, w, h, 9., LINE);
                    c.round(x + 1., y + 1., w - 2., h - 2., 8., CARD);
                    let m = (56. * scale) as usize;
                    let px = single(m, p, v, false);
                    c.sprite(&px, m as i32, ((x + w / 2. - 28.) * scale) as i32, ((y + 1.) * scale) as i32);
                    c.text(name(p), small.0, TEXT, (at.0, at.1 + 57, at.2, 16), 1);
                }
                Tool::Sign => {
                    c.round(x, y, w, h, 9., if d.sign { ACCENT } else { LINE });
                    c.round(x + 1., y + 1., w - 2., h - 2., 8., if d.sign { PICKED } else { CARD });
                    c.round(x + 7., y + 22., w - 14., 24., 4., shade(WOOD, 0.8));
                    c.round(x + 9., y + 24., w - 18., 20., 3., PLAQUE);
                    c.text("Miau", small.0, shade(WOOD, 0.55), (at.0, at.1 + 25, at.2, 16), 1);
                    c.text("Letrero", small.0, if d.sign { ACCENT } else { TEXT }, (at.0, at.1 + 57, at.2, 16), 1);
                }
                Tool::Paint(k, i) => {
                    let on = d.paint[k] == i;
                    if on { c.round(x, y, w, h, 12., ACCENT) }
                    c.round(x + 2., y + 2., w - 4., h - 4., 10., if on { BG } else { LINE });
                    c.round(x + 3.5, y + 3.5, w - 7., h - 7., 8.5, PALETTES[k].1[i]);
                    if i == 0 { c.text(PALETTES[k].0, small.0, TEXT, (14, at.1, 46, at.3), 0) }
                }
                Tool::Floors(f) => {
                    let on = d.floors == f;
                    c.round(x, y, w, h, 9., if on { ACCENT } else { LINE });
                    c.round(x + 1.5, y + 1.5, w - 3., h - 3., 7.5, if on { PICKED } else { CARD });
                    c.text(&(if f == 1 { "1 piso".into() } else { format!("{f} pisos") }), small.0, if on { ACCENT } else { TEXT }, at, 1);
                }
                Tool::Done => {
                    c.round(x, y, w, h, 12., ACCENT);
                    c.text("Listo", bold.0, CARD, at, 1);
                }
            }
        }
        c.pixels().iter().enumerate().map(|(i, p)| {
            let q = [((i % n) as f32 + 0.5) / scale, ((i / n) as f32 + 0.5) / scale];
            let card = block(q, [WIDE / 2., SHELF / 2.], WIDE / 2. - 2., SHELF / 2. - 2., 14.);
            let edge = (0.5 - (card + 1.5) * scale).clamp(0., 1.);
            let mut ink = Ink([0.; 4]);
            ink.over(ACCENT, (0.5 - card * scale).clamp(0., 1.));
            ink.over(hex(p & 0xffffff), edge);
            ink.pixel()
        }).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PETS: [Option<Look>; 2] = [Some(Look { skin: 0, accessory: 0, collar: 1 }), None];

    fn furnished() -> Design {
        Design { floors: 3, paint: [0; 3], sign: true,
            cells: [Some(Carton), Some(Post), Some(Shelf), Some(Lamp), Some(Window), Some(Hammock), Some(Tower), None, Some(Plant), Some(Frame), Some(Frame), Some(Tank)] }
    }

    /// Con `$HOUSE` guarda en crudo cinco casas y cuatro techos, de 684×684, y el catálogo, de 627×627.
    #[test]
    fn everything_fits_and_changes_show() {
        let v = View { design: furnished(), gifts: [Some(2), Some(0), Some(3), Some(1)], ..View::plain(furnished(), PETS) };
        let mut crooked = [false; CELLS];
        crooked[9] = true;
        let two = [PETS[0], Some(Look { skin: 7, accessory: 2, collar: 3 })];
        let build = View { build: true, hover: Some(2), design: Design { paint: [2, 1, 1], ..v.design }, ..v };
        let views = [v, View { night: true, lit: true, crooked, pets: two, ..v }, View { night: true, ..v }, build, View { design: Design { floors: 1, ..v.design }, ..v }];
        let n = 684;
        let mut all: Vec<Vec<u32>> = views.iter().map(|v| body(n, v)).collect();
        let long = [Name::of("Michi Pérez Garc"), Name::of("Emperatriz Luna")];
        all.extend([roof(n, &v.design, &[Name::of("Kyra"), Name::of("")]), roof(n, &v.design, &long), roof(n, &build.design, &[Name::of(""); 2]),
            roof(n, &Design { floors: 1, sign: false, ..v.design }, &long), shelf(627, &View::plain(v.design, PETS))]);
        for (i, px) in all.iter().enumerate() {
            let n = px.len().isqrt();
            assert!((0..n).all(|j| [j, (n - 1) * n + j, j * n, j * n + n - 1].iter().all(|&e| px[e] >> 24 < 8)), "{i} cortado");
            assert!(all[..i].iter().all(|other| other != px), "{i} repetido");
        }
        if let Ok(path) = std::env::var("HOUSE") { std::fs::write(path, all.concat().iter().flat_map(|p| p.to_le_bytes()).collect::<Vec<_>>()).unwrap() }
    }

    #[test]
    fn updating_equals_drawing_again() {
        let day = View::plain(furnished(), PETS);
        let day = View { design: furnished(), ..day };
        let mut moved = day.design;
        moved.cells.swap(2, 3);
        let mut crooked = [false; CELLS];
        crooked[9] = true;
        let steps = [day, View { lit: true, ..day }, View { lit: true, design: moved, ..day }, View { crooked, ..day }, View { night: true, lit: true, ..day }, View { night: true, ..day },
            View { gifts: [Some(2), None, None, None], ..day }, View { build: true, hover: Some(4), ..day }, View { build: true, hover: Some(5), ..day }, View { pets: [PETS[0], None], ..day }, View { design: Design { floors: 2, ..day.design }, ..day }, day];
        let n = 228;
        let mut px = body(n, &day);
        for w in steps.windows(2) {
            update(&mut px, n, &w[1], Some(&w[0]));
            assert!(px == body(n, &w[1]), "de {:?} a {:?}", w[0], w[1]);
        }
        assert_eq!(changes(&day, &steps[3]).iter().filter(|c| **c).count(), 1);
        assert_eq!(changes(&day, &steps[1]).iter().filter(|c| **c).count(), COLS);
    }

    /// Metido en la caja, el gato solo asoma por arriba; y cuando el frente aparece o se va, las patas ya pasan del borde.
    #[test]
    fn the_box_hides_the_cat() {
        use crate::{brain::HOP, draw::{Anim::{self, *}, render}};
        const N: i32 = 96;
        let front = front(N as usize);
        // puntos del gato por debajo del borde, tapados y a la vista; `at`: su centro desde el del hueco, en el suelo
        let low = |anim: Anim, dir: u8, frame: u32, look: &Look, grown: f32, at: (f32, f32)| {
            let (dx, dy) = (at.0.round() as i32, at.1.round() as i32 + 46);
            let mut seen = [0, 0];
            for (i, _) in render(N as usize, look, grown, anim, dir, frame).iter().enumerate().filter(|(_, p)| **p >> 24 > 90) {
                let (x, y) = (i as i32 % N + dx, i as i32 / N + dy);
                if y < 94 - 36 { continue }
                let hidden = (0..N).contains(&x) && (0..N).contains(&y) && front[(y * N + x) as usize] >> 24 > 200;
                seen[!hidden as usize] += 1;
            }
            seen
        };
        let mut bad = vec![];
        for (look, grown) in [(0, 1.), (1, 0.)].map(|(s, g)| (Look::of(s), g)) {
            for (dir, lift, anim) in [1, 3].into_iter().flat_map(|d| [(d, 0., Sleep), (d, 0., Sit), (d, 9., Sit)]) {
                for f in 0..anim.timing().0 {
                    let out = low(anim, dir, f, &look, grown, (0., -39. - lift))[1];
                    if out > 0 { bad.push(format!("{anim:?} {dir} {f} {grown} {lift}: {out}")) }
                }
            }
            let frames = Leap.timing().0;
            for (dir, side, from, to) in [(2, 0., -33., -39.), (1, 40., -39., -33.), (3, -40., -39., -33.)] {
                for f in 0..frames {
                    let k = (f as f32 + 0.5) / frames as f32;
                    let at = (side * k, from + (to - from) * k - 4. * HOP * k * (1. - k));
                    let [covered, out] = low(Leap, dir, f, &look, grown, at);
                    if (k >= 0.5) == (side == 0.) && out > 0 { bad.push(format!("salto {dir} {f} {grown}: {out}")) }
                    if (k - 0.5).abs() < 0.06 && covered + out > 0 { bad.push(format!("borde {dir} {f} {grown}: {}", covered + out)) }
                }
            }
        }
        assert!(bad.is_empty(), "{} {bad:?}", bad.len());
    }

    #[test]
    fn fish_swim_in_place() {
        // la vuelta se cierra, y el agua que se mueve cae justo sobre la dibujada
        let tank = single(144, Tank, &View::plain(furnished(), PETS), false);
        assert_eq!(swim(144, 0), swim(144, SWIM));
        assert_ne!(swim(144, 0), swim(144, SWIM / 2));
        for (still, moving) in tank.iter().zip(swim(144, 0)) { assert!(moving >> 24 < 255 || *still == moving) }
    }

    #[test]
    fn every_tool_can_be_touched() {
        for (tool, [x, y, w, h]) in tools() {
            assert_eq!(tool_at([x + w / 2., y + h / 2.]), Some(tool));
            assert!(x > 0. && y > 0. && x + w < WIDE && y + h < SHELF);
        }
        assert_eq!(tool_at([5., 5.]), None);
    }
}
