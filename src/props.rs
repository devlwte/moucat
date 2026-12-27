//! Ventanas y dibujo de las cosas del gato. A diferencia de la suya, estas sí se pueden agarrar con el mouse.
use crate::{brain::{Design, Piece, RADIUS}, house::{self, View}, settings::Name, draw::{ACCENT, Cap, DARK, Far, Ink, PINK, SKY, V2, WHITE}, layer::Layer, skins::Rgb};
use std::{f32::consts::TAU, ptr::{null, null_mut}};
use windows_sys::{
    Win32::{Foundation::*, System::LibraryLoader::GetModuleHandleW, UI::{Input::KeyboardAndMouse::{GetCapture, ReleaseCapture, SetCapture}, WindowsAndMessaging::*}},
    core::w,
};
use Kind::*;

pub const CLASS: &str = "MoucatProp";
const FOOD: Rgb = [0.62, 0.38, 0.20];
const CREAM: Rgb = [1., 0.93, 0.84];
const LILAC: Rgb = [0.62, 0.56, 0.86];
const LEAF: Rgb = [0.36, 0.66, 0.40];
const FELT: Rgb = [0.62, 0.64, 0.70];
/// Píxeles que hay que mover el mouse para que sea arrastrar y no un clic.
const DRAG: i32 = 5;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind { House, Roof, Fish, Bed, Bowl, Gift, Yarn, Shelf, Front, Loose }

impl Kind {
    /// De abajo arriba. `Fish` son los peces de la pecera que mira un gato; `Front` va delante de los gatos; `Loose` es la pieza que se lleva en la mano.
    pub const ALL: [Kind; 10] = [House, Roof, Fish, Bed, Bowl, Gift, Yarn, Shelf, Front, Loose];

    fn side(self) -> f32 { match self { House | Roof => house::SIDE, Shelf => house::WIDE, Fish | Bed | Front | Loose => 96., Bowl => 64., Gift => 72., Yarn => 32. } }

    /// Punto del cuadro que corresponde a su posición: donde se apoya, o el centro de la bola.
    fn anchor(self) -> V2 { match self { Bed => [48., 60.], Bowl => [32., 50.], Gift => [18., 66.], Yarn => [16., 16.], House | Roof => house::ANCHOR, Shelf => [house::WIDE / 2., 0.], Fish | Front => [48., 94.], Loose => [48., 48.] } }
}

/// Lo que decide el dibujo de cada cosa.
#[derive(Clone, Copy, PartialEq)]
pub enum State {
    /// Raciones del plato, giro de la bola, paso de los peces o `gift_state`.
    Count(u32),
    House(View),
    Roof(Design, [Name; 2]),
    Shelf(View),
    Loose(Piece, View),
}

struct Prop { kind: Kind, layer: Layer, shown: Option<(State, POINT)> }

struct Grab { kind: Kind, from: POINT, offset: POINT, moved: bool }

#[derive(Default)]
pub struct Props { items: Vec<Prop>, grab: Option<Grab> }

impl Props {
    /// Crea o quita la ventana de `kind`. Devuelve si acaba de aparecer.
    pub unsafe fn keep(&mut self, kind: Kind, on: bool, scale: f32) -> bool {
        unsafe {
            if !on {
                if self.held(kind) { self.grab = None }
                self.items.retain(|p| p.kind != kind);
                return false;
            }
            let n = (kind.side() * scale).round() as usize;
            if let Some(p) = self.items.iter_mut().find(|p| p.kind == kind) {
                if p.layer.n != n {
                    p.layer.resize(n);
                    p.shown = None;
                }
                return false;
            }
            let inst = GetModuleHandleW(null());
            // registrarla otra vez falla sin consecuencias
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(DefWindowProcW), hInstance: inst, lpszClassName: w!("MoucatProp"), hCursor: LoadCursorW(null_mut(), IDC_HAND), ..std::mem::zeroed() });
            let through = if matches!(kind, House | Fish | Front | Loose | Gift) { WS_EX_TRANSPARENT } else { 0 };
            let hwnd = CreateWindowExW(through | WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("MoucatProp"), null(), WS_POPUP,
                0, 0, 1, 1, null_mut(), null_mut(), inst, null());
            if hwnd.is_null() { return false }
            self.items.push(Prop { kind, layer: Layer::new(hwnd, n), shown: None });
            true
        }
    }

    pub fn window(&self, kind: Kind) -> HWND { self.items.iter().find(|p| p.kind == kind).map_or(null_mut(), |p| p.layer.hwnd) }

    /// Decide si los clics le llegan o pasan a lo que tenga detrás.
    pub unsafe fn touchable(&self, kind: Kind, on: bool) {
        unsafe {
            let w = self.window(kind);
            if w.is_null() { return }
            let style = GetWindowLongW(w, GWL_EXSTYLE) as u32 & !WS_EX_TRANSPARENT;
            SetWindowLongW(w, GWL_EXSTYLE, (style | if on { 0 } else { WS_EX_TRANSPARENT }) as i32);
        }
    }

    /// Las vuelve a apilar debajo de `under` en el orden de `Kind::ALL`. El frente de la caja va con los gatos.
    pub unsafe fn stack(&self, mut under: HWND) {
        for kind in Kind::ALL.into_iter().rev().filter(|k| *k != Front) {
            let w = self.window(kind);
            if w.is_null() { continue }
            unsafe { SetWindowPos(w, under, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) };
            under = w;
        }
    }

    pub fn held(&self, kind: Kind) -> bool { self.grab.as_ref().is_some_and(|g| g.kind == kind) }

    pub fn grabbed(&self) -> bool { self.grab.is_some() }

    /// Agarró algo y ya movió el mouse.
    pub fn dragging(&self) -> bool { self.grab.as_ref().is_some_and(|g| g.moved) }

    /// Agarra lo que esté bajo un clic. `at`: posición en píxeles de cada cosa.
    pub unsafe fn press(&mut self, w: HWND, cur: POINT, at: impl Fn(Kind) -> Option<POINT>) -> Option<Kind> {
        let kind = self.items.iter().find(|p| p.layer.hwnd == w)?.kind;
        let p = at(kind)?;
        unsafe { SetCapture(w) };
        self.grab = Some(Grab { kind, from: cur, offset: POINT { x: p.x - cur.x, y: p.y - cur.y }, moved: false });
        Some(kind)
    }

    /// Adónde llevan ahora lo agarrado.
    pub fn drag(&mut self, cur: POINT) -> Option<(Kind, POINT)> {
        let g = self.grab.as_mut()?;
        g.moved |= (cur.x - g.from.x).abs().max((cur.y - g.from.y).abs()) > DRAG;
        g.moved.then_some((g.kind, POINT { x: cur.x + g.offset.x, y: cur.y + g.offset.y }))
    }

    /// Si se soltó, o Windows retiró la captura, dice qué era y si lo habían movido.
    pub unsafe fn release(&mut self, up: bool) -> Option<(Kind, bool)> {
        unsafe {
            let g = self.grab.as_ref()?;
            let ours = self.items.iter().any(|p| p.layer.hwnd == GetCapture());
            if !up && ours { return None }
            let was = (g.kind, g.moved);
            self.grab = None;
            if ours { ReleaseCapture(); }
            Some(was)
        }
    }

    /// `pos` en unidades lógicas.
    pub unsafe fn show(&mut self, kind: Kind, pos: (f32, f32), state: State, scale: f32) {
        unsafe {
            let Some(p) = self.items.iter_mut().find(|p| p.kind == kind) else { return };
            let a = kind.anchor();
            let at = POINT { x: ((pos.0 - a[0]) * scale).round() as i32, y: ((pos.1 - a[1]) * scale).round() as i32 };
            match p.shown {
                Some((s, q)) if s == state => {
                    if (q.x, q.y) == (at.x, at.y) { return }
                    p.layer.move_to(&at);
                }
                _ => {
                    let n = p.layer.n;
                    match (p.shown, state) {
                        (Some((State::House(old), _)), State::House(v)) => house::update(p.layer.pixels(), n, &v, Some(&old)),
                        _ => p.layer.pixels().copy_from_slice(&render(kind, n, state)),
                    }
                    p.layer.show(&at);
                    if p.shown.is_none() { ShowWindow(p.layer.hwnd, SW_SHOWNOACTIVATE); }
                }
            }
            p.shown = Some((state, at));
        }
    }
}

/// Dibujos distintos de la bola en una vuelta.
const TURNS: f32 = 24.;
pub fn turn_state(turn: f32) -> u32 { (turn / TAU * TURNS).round().rem_euclid(TURNS) as u32 }

pub fn gift_state(kind: usize, stage: u32) -> u32 { 3 * kind as u32 + stage }

pub fn oval(q: V2, c: V2, rx: f32, ry: f32) -> f32 {
    let (x, y) = (q[0] - c[0], q[1] - c[1]);
    let k = (x / rx).far(y / ry);
    let slope = (x / (rx * rx)).far(y / (ry * ry));
    if slope < 1e-4 { -rx.min(ry) } else { k * (k - 1.) / slope }
}

fn render(kind: Kind, n: usize, state: State) -> Vec<u32> {
    let state = match state {
        State::House(v) => return house::body(n, &v),
        State::Roof(d, names) => return house::roof(n, &d, &names),
        State::Shelf(v) => return house::shelf(n, &v),
        State::Loose(p, v) => return house::single(n, p, v.pets, true),
        State::Count(c) if kind == Fish => return house::swim(n, c),
        State::Count(_) if kind == Front => return house::front(n),
        State::Count(c) => c,
    };
    let scale = n as f32 / kind.side();
    let cov = |d: f32| (0.5 - d * scale).clamp(0., 1.);
    let shade = |c: Rgb, k: f32| c.map(|v| v * k);
    (0..n * n).map(|i| {
        let q = [((i % n) as f32 + 0.5) / scale, ((i / n) as f32 + 0.5) / scale];
        let mut ink = Ink([0.; 4]);
        match kind {
            House | Roof | Fish | Shelf | Front | Loose => {}
            Bed => {
                let rim = oval(q, [48., 57.], 41., 17.);
                let side = rim.min(oval(q, [48., 64.], 41., 17.)).min((q[0] - 48.).abs().max((q[1] - 60.5).abs() + 37.5) - 41.);
                ink.over(WHITE, cov(side - 2.));
                ink.over(shade(LILAC, 0.78), cov(side));
                ink.over(LILAC, cov(rim));
                let hole = oval(q, [48., 57.], 32., 11.5);
                ink.over(shade(LILAC, 0.62), cov(hole));
                ink.over(CREAM, cov(oval(q, [48., 59.5], 30.5, 9.5).max(hole)));
                // patita bordada al frente
                let pad = oval(q, [48., 77.], 2.6, 1.7).min((0..3).fold(1e3, |d, i| oval(q, [44.8 + 3.2 * i as f32, if i == 1 { 73.6 } else { 74.4 }], 1.1, 1.1).min(d)));
                ink.over(CREAM, cov(pad));
            }
            Bowl => {
                let rim = oval(q, [32., 38.], 27., 7.5);
                let wall = ((q[0] - 32.).abs() - 26.8 + 0.35 * (q[1] - 38.)).max((q[1] - 42.).abs() - 4.);
                let body = rim.min(wall).min(oval(q, [32., 46.], 24., 7.));
                ink.over(WHITE, cov(body - 2.));
                ink.over(shade(PINK, 0.82), cov(body));
                ink.over(PINK, cov(rim));
                for (x, full) in [(20.5, FOOD), (43.5, SKY)] {
                    let well = oval(q, [x, 38.], 9.5, 4.4);
                    ink.over(shade(PINK, 0.6), cov(well));
                    if state == 0 { continue }
                    let level = state as f32;
                    if full == SKY {
                        ink.over(SKY, cov(oval(q, [x, 39.6 - 0.4 * level], 8.6, 3.4).max(well)));
                        ink.over(WHITE, 0.8 * cov(oval(q, [x - 3., 38.4 - 0.4 * level], 2., 0.6).max(well)));
                    } else {
                        // montoncito de bolitas que asoma por encima del borde
                        for (k, (dx, dy)) in [(0., 0.6), (-4.6, 0.8), (4.6, 0.8), (-2.4, -1.4), (2.4, -1.4), (0., -3.4), (-4.8, -1.), (4.8, -1.)].into_iter().enumerate() {
                            if k as u32 >= 3 * state - 1 { break }
                            let bit = oval(q, [x + dx, 38. + dy], 2.7, 2.2);
                            ink.over(shade(FOOD, 0.68), cov(bit));
                            ink.over(FOOD, cov(bit + 0.7));
                        }
                    }
                }
            }
            Gift => {
                let (item, stage) = (state / 3, state % 3);
                let slab = |x: f32, y: f32, w: f32, h: f32, r: f32| {
                    let (dx, dy) = ((q[0] - x).abs() - w + r, (q[1] - y).abs() - h + r);
                    dx.max(0.).hypot(dy.max(0.)) + dx.max(dy).min(0.) - r
                };
                let body = slab(51., 55., 14., 11., 2.5);
                let bow = (oval(q, [45.5, 32.5], 5.5, 3.6).abs() - 1.2).min(oval(q, [56.5, 32.5], 5.5, 3.6).abs() - 1.2).min(oval(q, [51., 34.], 2.4, 2.4));
                // abierta, la tapa queda apoyada detrás
                let lid = if stage == 0 { slab(51., 41., 16.5, 4.5, 2.) } else { Cap { a: [40., 40.], ra: 3.2, b: [63., 26.], rb: 3.2 }.dist(q) };
                let all = if stage == 0 { body.min(lid).min(bow) } else { body.min(lid) };
                ink.over(WHITE, cov(all - 2.));
                if stage > 0 {
                    ink.over(shade(LILAC, 0.86), cov(lid));
                    ink.over(ACCENT, cov((((q[0] - 51.5) * 0.854 - (q[1] - 33.) * 0.52).abs() - 2.4).max(lid)));
                }
                ink.over(LILAC, cov(body));
                ink.over(ACCENT, cov(((q[0] - 51.).abs() - 2.4).max(body)));
                if stage == 0 {
                    ink.over(shade(LILAC, 0.86), cov(lid));
                    ink.over(ACCENT, cov(((q[0] - 51.).abs() - 2.4).max(lid).min(bow)));
                } else {
                    ink.over(shade(LILAC, 0.45), cov(oval(q, [51., 45.], 12.5, 3.)));
                }
                if stage == 1 {
                    let (x, y) = (q[0] - 18., q[1] - 56.);
                    match item {
                        0 => {
                            let fins = Cap { a: [-7., 0.], ra: 0.8, b: [-12., -4.], rb: 1.8 }.dist([x, y]).min(Cap { a: [-7., 0.], ra: 0.8, b: [-12., 4.], rb: 1.8 }.dist([x, y]));
                            let d = oval([x, y], [1., 0.], 10., 5.5).min(fins);
                            ink.over(WHITE, cov(d - 2.));
                            ink.over(SKY, cov(d));
                            ink.over(shade(SKY, 0.6), cov(((x - 2.5).abs() - 0.7).max(y.abs() - 3.6)));
                            ink.over(DARK, cov((x - 6.5).hypot(y + 1.2) - 1.2));
                        }
                        1 => {
                            let d = x.hypot(y) - 9.;
                            ink.over(WHITE, cov(d - 2.));
                            ink.over(PINK, cov(d));
                            for i in 0..3 {
                                ink.over(shade(PINK, 0.72), cov((((x + 11.).hypot(y + 3.) - 8. - 3.4 * i as f32).abs() - 0.6).max(d + 0.8)));
                                ink.over(ACCENT, cov((((x - 3.).hypot(y - 11.) - 7. - 3.4 * i as f32).abs() - 0.6).max(d + 0.8)));
                            }
                        }
                        2 => {
                            let stem = Cap { a: [0., 8.], ra: 1.1, b: [0., -4.], rb: 1.1 }.dist([x, y]).min(oval([x, y], [4.5, 3.5], 4.2, 1.9));
                            let petals = (0..5).fold(1e3f32, |d, i| {
                                let (s, c) = (i as f32 * TAU / 5. - TAU / 4.).sin_cos();
                                d.min((x - 5.2 * c).hypot(y + 5. - 5.2 * s) - 3.8)
                            });
                            ink.over(WHITE, cov(stem.min(petals) - 2.));
                            ink.over(LEAF, cov(stem));
                            ink.over(ACCENT, cov(petals));
                            ink.over(CREAM, cov(x.hypot(y + 5.) - 3.));
                        }
                        _ => {
                            let tail = Cap { a: [-8., 5.], ra: 0.9, b: [-14., 1.], rb: 0.7 }.dist([x, y]);
                            let ear = (x - 3.).hypot(y + 3.5) - 3.6;
                            let d = oval([x, y], [0., 2.], 10.5, 6.5).min(ear);
                            ink.over(WHITE, cov(d.min(tail) - 2.));
                            ink.over(PINK, cov(tail));
                            ink.over(FELT, cov(d));
                            ink.over(PINK, cov(ear + 1.4));
                            ink.over(DARK, cov((x - 7.).hypot(y - 0.6) - 1.));
                            ink.over(PINK, cov((x - 10.2).hypot(y - 2.4) - 1.2));
                        }
                    }
                }
            }
            Yarn => {
                let (x, y) = (q[0] - 16., q[1] - 16.);
                let d = x.hypot(y) - RADIUS;
                ink.over(WHITE, cov(d - 2.));
                ink.over(ACCENT, cov(d));
                let (s, c) = (state as f32 / TURNS * TAU).sin_cos();
                let p = [x * c + y * s, y * c - x * s];
                // tres madejas cruzadas
                for (k, color) in [(0., shade(ACCENT, 0.7)), (1., PINK), (2., shade(ACCENT, 0.7))] {
                    let (s, c) = (k * TAU / 6. + 0.3).sin_cos();
                    let (u, v) = (p[0] * c + p[1] * s, p[1] * c - p[0] * s);
                    for i in 0..3 {
                        let strand = (((u + 13.).hypot(v)) - 9. - 3.2 * i as f32).abs() - 0.55;
                        ink.over(color, cov(strand.max(d + 0.8)));
                    }
                }
                ink.over(DARK, 0.18 * cov((d + 0.9).abs() - 0.5));
                ink.over(WHITE, 0.55 * cov(Cap { a: [11., 10.], ra: 1.3, b: [13.5, 8.4], rb: 0.9 }.dist(q)));
            }
        }
        ink.pixel()
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Con `$PROPS` guarda los dibujos en ese archivo, en crudo: 192×192 BGRA cada uno.
    #[test]
    fn drawings_fit_and_show_their_state() {
        let n = 192;
        let all: Vec<Vec<u32>> = [(Bed, 0), (Bowl, 0), (Bowl, 1), (Bowl, 3), (Yarn, 0), (Yarn, 5)].iter().map(|&(k, s)| render(k, n, State::Count(s))).collect();
        for (i, px) in all.iter().enumerate() {
            assert!(px.iter().filter(|&&p| p >> 24 == 255).count() > n * n / 8);
            assert!((0..n).all(|j| [j, (n - 1) * n + j, j * n, j * n + n - 1].iter().all(|&e| px[e] >> 24 < 8)), "{i} cortado");
            assert!(all[..i].iter().all(|other| other != px), "{i} repetido");
        }
        // cerrada es igual para todos: no se sabe qué trae
        let n = 144;
        let gifts: Vec<Vec<u32>> = [0, 1, 4, 7, 10, 2].iter().map(|&s| render(Gift, n, State::Count(s))).collect();
        for (i, px) in gifts.iter().enumerate() {
            assert!((0..n).all(|j| [j, (n - 1) * n + j, j * n, j * n + n - 1].iter().all(|&e| px[e] >> 24 < 8)), "regalo {i} cortado");
            assert!(gifts[..i].iter().all(|other| other != px), "regalo {i} repetido");
        }
        assert!((1..4).all(|k| render(Gift, n, State::Count(gift_state(k, 0))) == gifts[0]));
        if let Ok(path) = std::env::var("GIFTS") { std::fs::write(path, gifts.concat().iter().flat_map(|p| p.to_le_bytes()).collect::<Vec<_>>()).unwrap() }
        assert_eq!((turn_state(-0.01), turn_state(TAU), turn_state(TAU / 2.)), (0, 0, 12));
        if let Ok(path) = std::env::var("PROPS") { std::fs::write(path, all.concat().iter().flat_map(|p| p.to_le_bytes()).collect::<Vec<_>>()).unwrap() }
    }
}
