#![windows_subsystem = "windows"]
mod album;
mod brain;
mod draw;
mod files;
mod guard;
mod house;
mod layer;
mod panel;
mod props;
mod scene;
mod settings;
mod skins;
mod sound;
mod trash;
mod volume;

use album::Album;
use brain::{Ball, Brain, CELL, Click, Design, FULL, HALF, House, Pair, Piece, Power, ROOF};
use draw::Anim;
use files::Finder;
use layer::Layer;
use house::{SHELF, Tool, View};
use props::{Kind, Props, State, turn_state};
use settings::{Pet, SIZES, Settings};
use panel::wide;
use skins::{CATS, Look, NIGHTCAP, SKINS};
use sound::{Player, Sounds};
use volume::Volume;
use std::{mem::size_of, process::Child, ptr::{null, null_mut}, sync::atomic::{AtomicBool, AtomicIsize, Ordering::Relaxed}, time::{Duration, Instant}};
use windows_sys::{
    Win32::{
        Foundation::*,
        Graphics::{Dwm::{DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute}, Gdi::*},
        System::{
            DataExchange::{AddClipboardFormatListener, CountClipboardFormats}, LibraryLoader::GetModuleHandleW,
            Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS}, SystemInformation::GetLocalTime, Threading::*,
        },
        UI::{Accessibility::{HWINEVENTHOOK, SetWinEventHook}, HiDpi::*, Input::{KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON}, *}, Shell::*, WindowsAndMessaging::*},
    },
    core::w,
};

const WM_TRAY: u32 = WM_APP + 1;
const WM_TRAY_LOST: u32 = WM_APP + 2;
const WM_VOLUME: u32 = WM_APP + 3;
const WM_AUDIO_DEVICE: u32 = WM_APP + 4;
const WM_FILE: u32 = WM_APP + 5;
const WM_SETTINGS: u32 = WM_APP + 6;
const WM_PANEL: u32 = WM_APP + 7;
const WM_POWER: u32 = WM_APP + 8;
const WM_TRASH: u32 = WM_APP + 9;
const WM_TRAY_CLICK: u32 = WM_APP + 10;
const WM_MENU: u32 = WM_APP + 11;
// los ajustes usan los identificadores del panel, a partir de 100
const CMD_PAUSE: usize = 1;
const CMD_QUIT: usize = 2;
const CMD_PANEL: usize = 3;
const CMD_SERVE: usize = 4;
const CMD_BUILD: usize = 5;
/// Encima de todo, sin recibir clics ni el foco.
const CAT_STYLE: u32 = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
/// Lo que se separa cada gato del centro de la cama cuando son dos.
const SEAT: f32 = 13.;
const FAST: Duration = Duration::from_millis(16);
const SLOW_CHECK: Duration = Duration::from_secs(1);
/// Lo aprendido se guarda como mucho cada minuto.
const SAVE_EVERY: Duration = Duration::from_secs(60);

/// Ventana del gato, para `on_window`, que no recibe datos propios.
static CAT: AtomicIsize = AtomicIsize::new(0);

/// Ventana del segundo gato, o cero.
static FRIEND: AtomicIsize = AtomicIsize::new(0);

/// Frente de la caja donde se esconde un gato, o cero. Va delante de los dos.
static FRONT: AtomicIsize = AtomicIsize::new(0);
/// Es el primer gato quien está en la caja; el frente va justo delante de él y detrás del otro.
static FIRST_IN: AtomicBool = AtomicBool::new(false);

type Frame = (Anim, u8, u32);

/// Un gato en pantalla.
struct Cat {
    layer: Layer,
    brain: Brain,
    grown: f32,
    frames: Album<Frame>,
    shown: Option<(Frame, POINT)>,
}

/// Botón pulsado sobre el Explorador, a la espera de saber si había un archivo.
struct Press { id: usize, at: POINT, right: bool, file: bool }

/// Pieza que se lleva en la mano, y el hueco de donde salió si no viene del catálogo.
struct Carry { piece: Piece, from: Option<usize> }

struct App {
    hwnd: HWND,
    dpi: f32,
    /// Píxeles por unidad lógica: la escala de la pantalla por el tamaño elegido.
    scale: f32,
    cat: Cat,
    friend: Option<Cat>,
    pair: Pair,
    props: Props,
    /// Armando la casa: se ve el catálogo y se pueden mover las piezas.
    build: bool,
    carry: Option<Carry>,
    /// Es de noche en la calle, aunque el gorrito esté apagado.
    dark: bool,
    /// Texto que ya muestra el icono de la bandeja.
    tip: String,
    paused: bool,
    fullscreen: bool,
    set: Settings,
    tray_icon: HICON,
    guard: Option<Child>,
    power: Power,
    night: bool,
    sounds: Sounds,
    player: Player,
    finder: Finder,
    press: Option<Press>,
    clicks: usize,
    /// Hasta cuándo esperar a que aparezca el menú contextual.
    menu_until: Option<Instant>,
    last_step: Instant,
    last_input: Instant,
    last_check: Instant,
    /// Última mirada a las ventanas en modo libre.
    last_look: Instant,
    last_save: Instant,
}

fn main() {
    if guard::run_if_asked() { return }
    unsafe {
        let mutex = CreateMutexW(null(), 0, w!("Local\\Moucat"));
        if mutex.is_null() { return }
        if GetLastError() == ERROR_ALREADY_EXISTS {
            // abrirlo otra vez muestra la personalización del que ya está en marcha
            let w = FindWindowW(w!("Moucat"), null());
            let mut pid = 0;
            GetWindowThreadProcessId(w, &mut pid);
            AllowSetForegroundWindow(pid);
            PostMessageW(w, WM_PANEL, 0, 0);
            return;
        }
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        std::panic::set_hook(Box::new(|_| restore_cursors()));
        let before = arrow_hotspot();
        restore_cursors();
        // si la flecha cambió, el gato y su guardián murieron a la vez con el puntito puesto
        run(arrow_hotspot() != before);
        restore_cursors();
    }
}

/// `rescued`: se acaba de recuperar un puntero que se había quedado oculto.
unsafe fn run(rescued: bool) {
    unsafe {
        let inst = GetModuleHandleW(null());
        let class = WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: inst, lpszClassName: w!("Moucat"), ..std::mem::zeroed() };
        RegisterClassW(&class);
        // escala del monitor principal; no se recalcula al pasar a otro con escala distinta
        let dpi = GetDpiForSystem() as f32 / 96.;
        settings::load();
        if rescued {
            // lo deja a la vista; si no se puede guardar, vale hasta cerrar
            let _ = settings::change(|s| s.dot = false);
        }
        let mut set = settings::get();
        if set.pets[0].born == 0 || set.friend && set.pets[1].born == 0 {
            // sin poder guardarlo, mañana volverá a ser su primer día
            let _ = settings::change(|s| s.arrive());
            set = settings::get();
        }
        let scale = dpi * SIZES[set.size].1;
        let hwnd = CreateWindowExW(
            CAT_STYLE,
            w!("Moucat"), w!("Moucat"), WS_POPUP,
            0, 0, 1, 1, null_mut(), null_mut(), inst, null(),
        );
        assert!(!hwnd.is_null());

        let now = Instant::now();
        let cur = cursor();
        let mut app = App {
            hwnd, dpi, scale, cat: Cat::new(hwnd, (cur.x as f32 / scale + 44., cur.y as f32 / scale + 14.), scale, &set.pets[0]),
            friend: None, pair: Pair::new(), props: Props::default(), build: false, carry: None, dark: false, tip: String::new(),
            paused: false, fullscreen: false,
            set, tray_icon: tray_icon(&set.pets[0].look), guard: None,
            // batería llena: si arranca con poca, avisa
            power: Power { plugged: false, percent: 100 }, night: false,
            sounds: Sounds::load(&std::env::current_exe().unwrap_or_default().with_file_name("assets")), player: Player::new(),
            finder: Finder::new(hwnd, WM_FILE), press: None, clicks: 0, menu_until: None,
            last_step: now, last_input: now, last_check: now, last_look: now, last_save: now,
        };
        app.cat.brain.set_free(set.free, std::process::id());
        app.cat.brain.home.food = set.food;
        app.tray(NIM_ADD);
        app.check_age();
        app.apply_active();

        AddClipboardFormatListener(hwnd);
        CAT.store(hwnd as isize, Relaxed);
        for event in [EVENT_SYSTEM_FOREGROUND, EVENT_OBJECT_SHOW] {
            SetWinEventHook(event, event, null_mut(), Some(on_window), 0, 0, WINEVENT_OUTOFCONTEXT);
        }
        trash::watch(hwnd, WM_TRASH);
        PostMessageW(hwnd, WM_POWER, 0, 0);

        // sin audio disponible el gato funciona igual, solo no maúlla con el volumen
        let mut volume = Volume::watch(hwnd, WM_VOLUME, WM_AUDIO_DEVICE).ok();

        let mut timer = CreateWaitableTimerExW(null(), null(), CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, TIMER_ALL_ACCESS);
        if timer.is_null() { timer = CreateWaitableTimerExW(null(), null(), 0, TIMER_ALL_ACCESS) }
        assert!(!timer.is_null());

        let mut msg: MSG = std::mem::zeroed();
        loop {
            while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                match msg.message {
                    WM_QUIT => {
                        app.tray(NIM_DELETE);
                        app.player.close();
                        restore_cursors();
                        guard::stop(&mut app.guard);
                        return;
                    }
                    WM_LBUTTONDOWN if msg.hwnd != hwnd => app.grab(msg.hwnd),
                    WM_LBUTTONUP if msg.hwnd != hwnd => app.drop_prop(true),
                    WM_INPUT => app.raw_input(msg.lParam as HRAWINPUT),
                    WM_TRAY_CLICK if msg.lParam as u32 == WM_RBUTTONUP => {
                        let (cat, set, paused, build) = (hwnd as isize, app.set, app.paused, app.build);
                        std::thread::spawn(move || menu(cat, &set, paused, build));
                    }
                    WM_MENU => app.on_menu(msg.wParam),
                    WM_TRAY_CLICK if msg.lParam as u32 == WM_LBUTTONUP => panel::open(hwnd, WM_SETTINGS),
                    WM_PANEL => panel::open(hwnd, WM_SETTINGS),
                    WM_SETTINGS => app.apply_settings(),
                    WM_VOLUME if app.active() => {
                        app.last_input = Instant::now();
                        // si el primero está ocupado, contesta el otro
                        if !app.cat.brain.meow() && let Some(f) = &mut app.friend { f.brain.meow(); }
                    }
                    // vacío: alguien borró el portapapeles
                    WM_CLIPBOARDUPDATE if app.active() && CountClipboardFormats() > 0 => { app.cat.brain.react(Anim::Catch); }
                    WM_TRASH if app.active() => { app.cat.brain.react(Anim::Eat); }
                    WM_POWER => app.check_power(),
                    WM_FILE => app.on_file(msg.wParam),
                    WM_AUDIO_DEVICE => {
                        app.player.close();
                        if let Some(v) = &mut volume { v.rebind() }
                    }
                    WM_TRAY_LOST => app.tray(NIM_ADD),
                    _ => {}
                }
                // WM_INPUT también debe pasar por DefWindowProc para liberarse
                DispatchMessageW(&msg);
            }
            let wait = app.tick(volume.as_ref());
            if let Some(d) = wait {
                let due = -(d.as_nanos() as i64 / 100).max(1);
                SetWaitableTimer(timer, &due, 0, None, null(), 0);
            }
            MsgWaitForMultipleObjectsEx(wait.is_some() as u32, &timer, INFINITE, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
        }
    }
}

impl Cat {
    unsafe fn new(hwnd: HWND, pos: (f32, f32), scale: f32, pet: &Pet) -> Self {
        let mut brain = Brain::new(pos);
        brain.set_tastes(pet.tastes);
        Cat { layer: unsafe { Layer::new(hwnd, (draw::SIDE * scale).round() as usize) }, brain, grown: 1., frames: Album::new(), shown: None }
    }

    /// Cambió su aspecto: hay que volver a dibujarlo.
    fn forget(&mut self) {
        self.frames.clear();
        self.shown = None;
    }

    unsafe fn present(&mut self, mut look: Look, night: bool, scale: f32) {
        unsafe {
            let b = &self.brain;
            let key = (b.anim, b.dir, b.frame());
            let half = self.layer.n as f32 / 2.;
            let at = POINT { x: (b.pos.0 * scale - half).round() as i32, y: (b.pos.1 * scale - half).round() as i32 };
            match self.shown {
                Some((k, p)) if k == key => {
                    if (p.x, p.y) == (at.x, at.y) { return }
                    self.layer.move_to(&at);
                }
                _ => {
                    if night { look.accessory = NIGHTCAP }
                    let n = self.layer.n;
                    if !self.frames.fill(key, self.layer.pixels()) {
                        let px = draw::render(n, &look, self.grown, key.0, key.1, key.2);
                        self.layer.pixels().copy_from_slice(&px);
                        self.frames.keep(key, n, &px);
                    }
                    self.layer.show(&at);
                }
            }
            self.shown = Some((key, at));
        }
    }
}

/// Monitor donde vive ahora un gato y su rectángulo en unidades lógicas. Quien acompaña al puntero vive en el de este.
unsafe fn surroundings(b: &Brain, free: bool, cur: POINT, scale: f32) -> (HMONITOR, (f32, f32, f32, f32)) {
    let from = if free && !b.after_cursor() { POINT { x: (b.pos.0 * scale) as i32, y: (b.pos.1 * scale) as i32 } } else { cur };
    let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..unsafe { std::mem::zeroed() } };
    let monitor = unsafe { MonitorFromPoint(from, MONITOR_DEFAULTTONEAREST) };
    unsafe { GetMonitorInfoW(monitor, &mut mi) };
    let (u, r) = (|v: i32| v as f32 / scale, mi.rcMonitor);
    (monitor, (u(r.left), u(r.top), u(r.right), u(r.bottom)))
}

/// Modo libre: `look` para buscar ventanas nuevas; la que pisa se consulta siempre.
unsafe fn look_around(b: &mut Brain, monitor: HMONITOR, area: (f32, f32, f32, f32), scale: f32, look: bool) {
    if look { b.see(scene::spots(monitor, scale), area) }
    if let Some(id) = b.standing_on() { b.ride(scene::corner(id, scale), area) }
}

impl App {
    fn active(&self) -> bool { !self.paused && !self.fullscreen }

    /// Avanza si ya toca y devuelve cuánto dormir; `None` = hasta que llegue un mensaje.
    unsafe fn tick(&mut self, volume: Option<&Volume>) -> Option<Duration> {
        unsafe {
            if self.paused { return None }
            let now = Instant::now();
            if now - self.last_check >= SLOW_CHECK {
                self.last_check = now;
                let full = fullscreen_app();
                if full != self.fullscreen {
                    self.fullscreen = full;
                    self.apply_active();
                }
                self.check_night();
                self.check_age();
                self.cat.brain.ledge = if self.set.climb && !self.set.free { self.ledge(cursor()) } else { None };
                if !full {
                    if self.set.dot && guard::ensure(&mut self.guard, self.hwnd).is_err() { restore_cursors() }
                    raise();
                }
            }
            if self.fullscreen { return Some(SLOW_CHECK) }

            let quiet = (now - self.last_input).as_secs_f32();
            let calm = now - self.last_input > Duration::from_millis(500);
            let period = if self.props.grabbed() || self.cat.brain.home.lively() { FAST } else {
                self.friend.iter().chain([&self.cat]).map(|c| match c.brain.anim {
                    Anim::Sleep if calm => Duration::from_millis(200),
                    Anim::Sit if calm => Duration::from_millis(125),
                    Anim::Walk | Anim::Run | Anim::Carry | Anim::Leap | Anim::Bring => FAST,
                    _ if calm => Duration::from_millis(33),
                    _ => FAST,
                }).min().unwrap_or(FAST)
            };
            let elapsed = now - self.last_step;
            if elapsed < period { return Some(period - elapsed) }
            self.last_step = now;

            let cur = cursor();
            self.watch_files(cur);
            let look = now - self.last_look >= SLOW_CHECK;
            if look { self.last_look = now }
            let (monitor, area) = surroundings(&self.cat.brain, self.set.free, cur, self.scale);
            if self.set.free { look_around(&mut self.cat.brain, monitor, area, self.scale, look) }
            let dt = elapsed.as_secs_f32().min(0.25);
            let at = (cur.x as f32 / self.scale, cur.y as f32 / self.scale);
            let level = volume.filter(|_| self.set.music && !self.player.purring()).map(Volume::level);
            self.cat.brain.listen(level, dt);
            if self.set.rest { self.cat.brain.work(quiet, dt) }
            self.move_props(cur, dt);
            self.cat.brain.home.step(dt);
            self.cat.brain.step(dt, at, area);
            if let Some(f) = &mut self.friend {
                let (monitor, around) = surroundings(&f.brain, true, cur, self.scale);
                look_around(&mut f.brain, monitor, around, self.scale, look);
                f.brain.listen(level, dt);
                std::mem::swap(&mut self.cat.brain.home, &mut f.brain.home);
                f.brain.step(dt, at, around);
                std::mem::swap(&mut self.cat.brain.home, &mut f.brain.home);
                self.pair.step(&mut self.cat.brain, &mut f.brain, dt, area);
            }
            for (c, pet) in [Some(&mut self.cat), self.friend.as_mut()].into_iter().flatten().zip(&self.set.pets) { c.present(pet.look, self.night, self.scale) }
            self.show_props();
            let loud = self.set.volume as f32 / 50.;
            let cues = [self.cat.brain.cue.take(), self.friend.as_mut().and_then(|f| f.brain.cue.take())];
            if self.set.sound {
                for (who, cue) in cues.into_iter().enumerate() {
                    if let Some(pcm) = cue.and_then(|a| self.sounds.of(a, who)) { self.player.play(pcm, loud) }
                }
            }
            let purrs = [Some(&self.cat), self.friend.as_ref()].into_iter().flatten().any(|c| c.brain.anim == Anim::Purr);
            // más alto que la grabación, sus graves harían traquetear los altavoces
            self.player.purr(&self.sounds, if self.set.sound && purrs { loud.min(1.) } else { 0. });
            if look && now - self.last_save > SAVE_EVERY { self.save_tastes(now) }
            Some(period)
        }
    }

    unsafe fn save_tastes(&mut self, now: Instant) {
        self.last_save = now;
        let mut pets = self.set.pets;
        pets[0].tastes = self.cat.brain.tastes();
        if let Some(f) = &self.friend { pets[1].tastes = f.brain.tastes() }
        if pets == self.set.pets { return }
        self.set.pets = pets;
        // si no se puede guardar, lo recuerda hasta cerrar
        let _ = settings::change(|s| for (to, from) in s.pets.iter_mut().zip(pets) { to.tastes = from.tastes });
    }

    /// Trae o despide al segundo gato según los ajustes.
    unsafe fn invite(&mut self) {
        unsafe {
            if !self.set.friend {
                self.friend = None;
                FRIEND.store(0, Relaxed);
                self.cat.brain.live_alone();
                return;
            }
            if self.friend.is_none() {
                let inst = GetModuleHandleW(null());
                // registrarla otra vez falla sin consecuencias
                RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(DefWindowProcW), hInstance: inst, lpszClassName: w!("MoucatFriend"), ..std::mem::zeroed() });
                let hwnd = CreateWindowExW(CAT_STYLE, w!("MoucatFriend"), null(), WS_POPUP, 0, 0, 1, 1, null_mut(), null_mut(), inst, null());
                if hwnd.is_null() { return }
                FRIEND.store(hwnd as isize, Relaxed);
                // llega por el lado de la pantalla donde hay sitio
                let r = work_area(cursor());
                let pos = self.cat.brain.pos;
                let middle = (r.left + r.right) as f32 / 2. / self.scale;
                let mut f = Cat::new(hwnd, (pos.0 + if pos.0 < middle { 160. } else { -160. }, pos.1), self.scale, &self.set.pets[1]);
                f.brain.set_free(true, self.last_step.elapsed().subsec_nanos() ^ std::process::id());
                f.brain.sleepy = self.cat.brain.sleepy;
                (self.cat.brain.body.seat, f.brain.body.seat) = (-SEAT, SEAT);
                self.friend = Some(f);
                self.pair = Pair::new();
                self.check_age();
            }
            if let Some(f) = &self.friend { ShowWindow(f.layer.hwnd, if self.active() { SW_SHOWNOACTIVATE } else { SW_HIDE }); }
            raise();
        }
    }

    /// Pone o quita las cosas del gato según los ajustes. Las que faltan de sitio van abajo a la derecha.
    unsafe fn arrange(&mut self) {
        unsafe {
            let set = self.set;
            // sin casa a la vista no hay nada que armar
            if !set.house || !self.active() {
                (self.build, self.carry) = (false, None);
                for kind in [Kind::Shelf, Kind::Front, Kind::Loose, Kind::Fish] { self.props.keep(kind, false, self.scale); }
                FRONT.store(0, Relaxed);
            }
            for (kind, on, at) in [(Kind::House, set.house, set.house_at), (Kind::Roof, set.house, None), (Kind::Bed, set.bed, set.bed_at), (Kind::Bowl, set.bowl, set.bowl_at), (Kind::Yarn, set.ball, None)] {
                let new = self.props.keep(kind, on && self.active(), self.scale);
                if !on {
                    match kind {
                        Kind::House => self.cat.brain.home.house = None,
                        Kind::Bed => self.cat.brain.home.bed = None,
                        Kind::Bowl => self.cat.brain.home.bowl = None,
                        Kind::Yarn => self.cat.brain.home.ball = None,
                        _ => {}
                    }
                    continue;
                }
                if !new { continue }
                let cur = cursor();
                let r = work_area(cur);
                let px = |v: f32| (v * self.scale) as i32;
                let at = at.map_or(POINT { x: r.right - px(if kind == Kind::Bed { 70. } else { 200. }), y: r.bottom - px(26.) }, |(x, y)| POINT { x, y });
                match kind {
                    // cae desde arriba, cerca del puntero
                    Kind::Yarn if self.cat.brain.home.ball.is_none() => {
                        let x = cur.x.clamp(r.left + px(60.), (r.right - px(60.)).max(r.left + px(60.)));
                        self.cat.brain.home.ball = Some(Ball::new((x as f32 / self.scale, r.top as f32 / self.scale + 60.)));
                    }
                    Kind::Yarn | Kind::Roof => {}
                    Kind::House => {
                        let at = set.house_at.map_or(POINT { x: r.left + px(240.), y: r.bottom }, |(x, y)| POINT { x, y });
                        self.place(kind, self.settle_house(at));
                    }
                    _ => self.place(kind, self.settle(kind, at)),
                }
                self.props.stack(raise());
            }
            self.props.touchable(Kind::House, self.build);
        }
    }

    fn place(&mut self, kind: Kind, at: POINT) {
        let to = (at.x as f32 / self.scale, at.y as f32 / self.scale);
        match kind {
            Kind::House | Kind::Roof => {
                let room = self.units(unsafe { work_area(at) });
                let (bed, bowl) = (self.cat.brain.home.bed, self.cat.brain.home.bowl);
                let Some(h) = &mut self.cat.brain.home.house else {
                    self.cat.brain.home.house = Some(House::new(to, self.set.design, room));
                    return;
                };
                let old = *h;
                (h.at, h.room) = (to, room);
                for c in self.cats() { c.brain.house_moved(old, to) }
                // la cama y el plato que están dentro van con ella
                for (kind, p) in [(Kind::Bed, bed), (Kind::Bowl, bowl)] {
                    let Some(p) = p.filter(|p| old.floor_under(*p).is_some()) else { continue };
                    self.put(kind, (p.0 + to.0 - old.at.0, p.1 + to.1 - old.at.1));
                }
            }
            Kind::Bed | Kind::Bowl => self.put(kind, to),
            _ => {}
        }
    }

    fn put(&mut self, kind: Kind, to: (f32, f32)) {
        match kind {
            Kind::Bed if self.cat.brain.home.bed.is_none() => self.cat.brain.home.bed = Some(to),
            Kind::Bed => if let Some(old) = self.cat.brain.home.bed.replace(to) {
                for c in self.cats() { c.brain.bed_moved(old, to) }
            },
            Kind::Bowl => {
                self.cat.brain.home.bowl = Some(to);
                for c in self.cats() { c.brain.bowl_moved() }
            }
            _ => {}
        }
    }

    fn cats(&mut self) -> impl Iterator<Item = &mut Cat> { [Some(&mut self.cat), self.friend.as_mut()].into_iter().flatten() }

    fn pos_of(&self, kind: Kind) -> Option<(f32, f32)> {
        let h = &self.cat.brain.home;
        match kind { Kind::Bed => h.bed, Kind::Bowl => h.bowl, Kind::Yarn => h.ball.as_ref().map(|b| b.pos),
            Kind::House | Kind::Roof => h.house.map(|h| h.at),
            Kind::Front => [Some(&self.cat), self.friend.as_ref()].into_iter().flatten().find_map(|c| c.brain.hidden_in(h.house)).and_then(|c| Some(h.house?.center(c))),
            Kind::Fish => self.watched().and_then(|(c, _)| Some(h.house?.center(c))),
            Kind::Shelf => h.house.map(|h| {
                // encima de la casa; si no cabe, al lado
                let above = (h.at.0, h.top() - ROOF - 18. - SHELF);
                if above.1 > h.room.1 { return above }
                let side = if h.at.0 < (h.room.0 + h.room.2) / 2. { 1. } else { -1. };
                (h.at.0 + side * (2. * HALF + 16.), (h.at.1 - SHELF).max(h.room.1))
            }),
            Kind::Loose => Some(self.pointer()),
        }
    }

    /// Pecera que mira un gato y paso de sus peces.
    fn watched(&self) -> Option<(usize, u32)> { [Some(&self.cat), self.friend.as_ref()].into_iter().flatten().find_map(|c| c.brain.watching()) }

    fn units(&self, r: RECT) -> (f32, f32, f32, f32) {
        let u = |v: i32| v as f32 / self.scale;
        (u(r.left), u(r.top), u(r.right), u(r.bottom))
    }

    fn pixels(&self, p: (f32, f32)) -> POINT { POINT { x: (p.0 * self.scale).round() as i32, y: (p.1 * self.scale).round() as i32 } }

    fn pointer(&self) -> (f32, f32) {
        let cur = unsafe { cursor() };
        (cur.x as f32 / self.scale, cur.y as f32 / self.scale)
    }

    /// Deja la cama o el plato enteros en pantalla; dentro de la casa, sobre el suelo más cercano.
    fn settle(&self, kind: Kind, p: POINT) -> POINT {
        let to = (p.x as f32 / self.scale, p.y as f32 / self.scale);
        if let Some(h) = &self.cat.brain.home.house && let Some(floor) = h.floor_under(to) {
            let room = HALF - 8. - CELL * 0.6;
            // cuánto baja su dibujo por debajo del punto en que se apoya
            let below = if kind == Kind::Bed { 16. } else { 2. };
            return self.pixels((to.0.clamp(h.at.0 - room, h.at.0 + room), floor - below));
        }
        unsafe { settle(p, self.scale) }
    }

    /// Deja la casa entera en pantalla y la apoya abajo si queda cerca.
    fn settle_house(&self, p: POINT) -> POINT {
        let r = unsafe { work_area(p) };
        let px = |v: f32| (v * self.scale) as i32;
        let half = px(HALF + 8.);
        let y = if (r.bottom - p.y).abs() < px(40.) { r.bottom } else { p.y };
        let tall = self.set.design.floors as f32 * brain::STORY + ROOF + 24.;
        POINT { x: p.x.clamp(r.left + half, (r.right - half).max(r.left + half)), y: y.clamp((r.top + px(tall)).min(r.bottom), r.bottom) }
    }

    /// Guarda los cambios hechos al armar la casa y dónde quedó cada cosa.
    unsafe fn save_house(&mut self, design: Design) {
        let [house, bed, bowl] = [Kind::House, Kind::Bed, Kind::Bowl].map(|k| self.pos_of(k).map(|p| self.pixels(p)).map(|p| (p.x, p.y)));
        // si no se puede guardar, vale hasta cerrar
        let _ = settings::change(|s| {
            s.design = design;
            s.house_at = house.or(s.house_at);
            s.bed_at = bed.or(s.bed_at);
            s.bowl_at = bowl.or(s.bowl_at);
        });
        self.set = settings::get();
        self.apply_design();
    }

    /// La casa cambió de alto o de tamaño: que siga entera en pantalla.
    unsafe fn resettle(&mut self) {
        let Some(p) = self.pos_of(Kind::House) else { return };
        self.place(Kind::House, self.settle_house(self.pixels(p)));
        unsafe { self.save_house(self.set.design) };
    }

    fn apply_design(&mut self) {
        let design = self.set.design;
        let Some(h) = &mut self.cat.brain.home.house else { return };
        if h.design == design { return }
        let old = std::mem::replace(&mut h.design, design);
        h.crooked = [false; _];
        if design.floors >= old.floors { return }
        // lo que había en el piso que se quitó baja al otro
        let (top, floor) = (h.top(), h.surface(0));
        let gone = |p: (f32, f32)| p.1 < top + 10. && (p.0 - h.at.0).abs() < HALF;
        let (bed, bowl) = (self.cat.brain.home.bed.filter(|p| gone(*p)), self.cat.brain.home.bowl.filter(|p| gone(*p)));
        if let Some(p) = bed { self.put(Kind::Bed, (p.0, floor - 16.)) }
        if let Some(p) = bowl { self.put(Kind::Bowl, (p.0, floor - 2.)) }
    }

    /// Clic en el catálogo o en la casa mientras se arma.
    unsafe fn pick_tool(&mut self, kind: Kind) {
        let (Some(at), Some(h)) = (self.pos_of(kind), self.cat.brain.home.house) else { return };
        let cur = self.pointer();
        let mut design = self.set.design;
        if kind == Kind::House {
            if let Some(cell) = h.cell_at(cur) && let Some(piece) = design.cells[cell] { self.carry = Some(Carry { piece, from: Some(cell) }) }
            return;
        }
        match house::tool_at([cur.0 - at.0 + house::WIDE / 2., cur.1 - at.1]) {
            Some(Tool::Place(piece)) => self.carry = Some(Carry { piece, from: None }),
            Some(Tool::Paint(part, color)) => {
                design.paint[part] = color;
                unsafe { self.save_house(design) };
            }
            Some(Tool::Floors(n)) => {
                design.floors = n;
                unsafe {
                    self.save_house(design);
                    self.resettle();
                }
            }
            Some(Tool::Sign) => {
                design.sign = !design.sign;
                unsafe { self.save_house(design) };
            }
            Some(Tool::Done) => {
                self.build = false;
                unsafe { self.arrange() };
            }
            None => {}
        }
    }

    /// Suelta la pieza que llevaba: en un hueco se pone, fuera de la casa se quita.
    unsafe fn put_down(&mut self, carry: Carry, moved: bool) {
        let mut design = self.set.design;
        let cell = self.cat.brain.home.house.and_then(|h| h.cell_at(self.pointer()));
        match (cell, carry.from) {
            (Some(to), Some(from)) if moved => design.cells.swap(from, to),
            (Some(to), None) if moved => design.cells[to] = Some(carry.piece),
            (None, Some(from)) if moved => design.cells[from] = None,
            // un clic en el catálogo la pone en el primer hueco libre
            (_, None) if !moved => {
                let rooms = design.floors * brain::COLS;
                if let Some(free) = design.cells[..rooms].iter_mut().find(|c| c.is_none()) { *free = Some(carry.piece) }
            }
            _ => return,
        }
        unsafe { self.save_house(design) };
    }

    unsafe fn grab(&mut self, w: HWND) {
        unsafe {
            let at = Kind::ALL.map(|k| self.pos_of(k).map(|p| POINT { x: (p.0 * self.scale) as i32, y: (p.1 * self.scale) as i32 }));
            let kind = self.props.press(w, cursor(), |k| at[k as usize]);
            if let Some(kind @ (Kind::House | Kind::Shelf)) = kind { self.pick_tool(kind) }
        }
    }

    /// `up`: se soltó el botón; si no, solo comprueba que la captura siga siendo nuestra.
    unsafe fn drop_prop(&mut self, up: bool) {
        unsafe {
            let Some((kind, moved)) = self.props.release(up) else { return };
            if let Some(carry) = self.carry.take() {
                // si Windows retiró la captura, la pieza vuelve a su sitio
                if up { self.put_down(carry, moved) }
                return;
            }
            match kind {
                Kind::House | Kind::Roof if moved => {
                    let Some(p) = self.pos_of(kind) else { return };
                    self.place(kind, self.settle_house(self.pixels(p)));
                    self.save_house(self.set.design);
                }
                Kind::Yarn => self.cat.brain.home.let_go(),
                Kind::Bowl if !moved => self.serve(),
                Kind::Bed | Kind::Bowl if moved => {
                    let Some(p) = self.pos_of(kind) else { return };
                    let at = self.settle(kind, self.pixels(p));
                    self.place(kind, at);
                    // si no se puede guardar, se queda ahí hasta cerrar
                    let _ = settings::change(|s| *if kind == Kind::Bed { &mut s.bed_at } else { &mut s.bowl_at } = Some((at.x, at.y)));
                    self.set = settings::get();
                }
                _ => {}
            }
        }
    }

    fn serve(&mut self) { self.cat.brain.home.food = FULL }

    /// Lleva lo agarrado y dice por dónde puede botar la bola.
    unsafe fn move_props(&mut self, cur: POINT, dt: f32) {
        unsafe {
            self.drop_prop(false);
            if let Some((kind, at)) = self.props.drag(cur) && !matches!(kind, Kind::Yarn | Kind::Shelf) && self.carry.is_none() { self.place(kind, at) }
            else if self.props.held(Kind::Yarn) && let Some(b) = &mut self.cat.brain.home.ball {
                b.hold((cur.x as f32 / self.scale, cur.y as f32 / self.scale), dt);
            }
            if let Some(b) = &self.cat.brain.home.ball {
                let r = work_area(POINT { x: (b.pos.0 * self.scale) as i32, y: (b.pos.1 * self.scale) as i32 });
                self.cat.brain.home.room = (r.left as f32 / self.scale, r.top as f32 / self.scale, r.right as f32 / self.scale, r.bottom as f32 / self.scale);
            }
        }
    }

    unsafe fn show_props(&mut self) {
        unsafe {
            let pets = [Some(self.set.pets[0].look), self.set.friend.then_some(self.set.pets[1].look)];
            let view = self.cat.brain.home.house.map(|h| {
                let rooms = h.design.floors * brain::COLS;
                let lamp = h.design.cells[..rooms].contains(&Some(Piece::Lamp));
                View { design: h.design, night: self.dark, lit: lamp && self.dark != h.flipped, build: self.build, crooked: h.crooked, pets,
                    hover: self.carry.as_ref().filter(|_| self.props.dragging()).and_then(|_| h.cell_at(self.pointer())) }
            });
            let loose = self.carry.as_ref().filter(|_| self.props.dragging()).map(|c| c.piece);
            let hidden = self.pos_of(Kind::Front).is_some();
            let first = self.cat.brain.hidden_in(self.cat.brain.home.house).is_some();
            let fish = self.watched();
            if self.props.keep(Kind::Fish, fish.is_some(), self.scale) { self.props.stack(raise()) }
            let plain = View::plain(self.set.design, pets);
            for (kind, on) in [(Kind::Shelf, self.build), (Kind::Front, hidden), (Kind::Loose, loose.is_some())] {
                let new = self.props.keep(kind, on, self.scale);
                if kind != Kind::Front { continue }
                FRONT.store(self.props.window(kind) as isize, Relaxed);
                if FIRST_IN.swap(first, Relaxed) != first || new { raise(); }
            }
            for kind in Kind::ALL {
                let Some(pos) = self.pos_of(kind) else { continue };
                let state = match kind {
                    Kind::Bed | Kind::Front => State::Count(0),
                    Kind::Bowl => State::Count(self.cat.brain.home.food as u32),
                    Kind::House => { let Some(v) = view else { continue }; State::House(v) }
                    Kind::Roof => State::Roof(plain.design, self.set.sign()),
                    Kind::Shelf => State::Shelf(plain),
                    Kind::Loose => { let Some(p) = loose else { continue }; State::Loose(p, plain) }
                    Kind::Yarn => State::Count(self.cat.brain.home.ball.as_ref().map_or(0, |b| turn_state(b.turn))),
                    Kind::Fish => State::Count(fish.map_or(0, |f| f.1 % house::SWIM)),
                };
                self.props.show(kind, pos, state, self.scale);
            }
            if self.cat.brain.home.food != self.set.food {
                self.set.food = self.cat.brain.home.food;
                let _ = settings::change(|s| s.food = self.set.food);
            }
        }
    }

    /// Edad y nombre: el cuerpo cambia un poco cada día.
    unsafe fn check_age(&mut self) {
        let set = self.set;
        for (i, c) in self.cats().enumerate() {
            if c.grown != set.grown(i) {
                c.grown = set.grown(i);
                c.brain.body.stature = draw::stature(c.grown);
                c.forget();
            }
        }
        let tip = if set.friend { format!("{} y {}", set.called(0), set.called(1)) } else { format!("{}\n{}", set.called(0), set.age(0)) };
        if tip != self.tip {
            self.tip = tip;
            unsafe { self.tray(NIM_MODIFY) };
        }
    }

    unsafe fn check_power(&mut self) {
        let mut s: SYSTEM_POWER_STATUS = unsafe { std::mem::zeroed() };
        // 128: sin batería; 255: estado desconocido
        if unsafe { GetSystemPowerStatus(&mut s) } == 0 || s.BatteryFlag >= 128 || s.BatteryLifePercent > 100 { return }
        let now = Power { plugged: s.ACLineStatus == 1, percent: s.BatteryLifePercent };
        let first = self.power == Power { plugged: false, percent: 100 };
        if let Some(a) = now.news(self.power) && self.active() && !(first && now.plugged) { self.cat.brain.react(a); }
        self.power = now;
    }

    unsafe fn check_night(&mut self) {
        let mut t = unsafe { std::mem::zeroed() };
        unsafe { GetLocalTime(&mut t) };
        let dark = !(6..21).contains(&t.wHour);
        if dark != self.dark {
            self.dark = dark;
            if let Some(h) = &mut self.cat.brain.home.house { h.flipped = false }
        }
        let night = self.set.night && dark;
        for c in self.cats() { c.brain.sleepy = night }
        if night != self.night {
            self.night = night;
            for c in self.cats() { c.forget() }
        }
    }

    /// Punto sobre la barra de título de la ventana activa, si cabe el gato encima.
    unsafe fn ledge(&self, cur: POINT) -> Option<(f32, f32)> {
        unsafe {
            let w = GetForegroundWindow();
            let monitor = MonitorFromPoint(cur, MONITOR_DEFAULTTONEAREST);
            if w.is_null() || IsZoomed(w) != 0 || IsIconic(w) != 0 || MonitorFromWindow(w, MONITOR_DEFAULTTONEAREST) != monitor
                || GetWindowLongW(w, GWL_STYLE) as u32 & WS_THICKFRAME == 0 && GetWindowLongW(w, GWL_STYLE) as u32 & WS_CAPTION != WS_CAPTION { return None }
            let mut r: RECT = std::mem::zeroed();
            // GetWindowRect incluye el borde invisible para redimensionar
            if DwmGetWindowAttribute(w, DWMWA_EXTENDED_FRAME_BOUNDS as u32, (&raw mut r).cast(), size_of::<RECT>() as u32) != 0 { return None }
            let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..std::mem::zeroed() };
            GetMonitorInfoW(monitor, &mut mi);
            let u = |v: i32| v as f32 / self.scale;
            // a la derecha quedan libres los botones de la ventana
            let (left, right) = (u(r.left.max(mi.rcMonitor.left)) + 30., u(r.right.min(mi.rcMonitor.right)) - 150.);
            if right < left || u(r.top - mi.rcMonitor.top) < 62. || r.top >= mi.rcWork.bottom { return None }
            Some((u(cur.x).clamp(left, right), u(r.top) - 30.))
        }
    }

    unsafe fn apply_settings(&mut self) {
        unsafe {
            let old = std::mem::replace(&mut self.set, settings::get());
            if old.size != self.set.size {
                let scale = self.dpi * SIZES[self.set.size].1;
                let k = self.scale / scale;
                // lo que está dentro de la casa sigue en su sitio aunque esta cambie de tamaño
                let house = self.cat.brain.home.house;
                let moved = |p: (f32, f32)| match house {
                    Some(h) if h.floor_under(p).is_some() => (p.0 + h.at.0 * (k - 1.), p.1 + h.at.1 * (k - 1.)),
                    _ => (p.0 * k, p.1 * k),
                };
                let h = &mut self.cat.brain.home;
                let ball = h.ball.as_mut().map(|b| &mut b.pos);
                for p in [h.bed.as_mut(), h.bowl.as_mut(), ball].into_iter().flatten() { *p = moved(*p) }
                if let Some(h) = &mut h.house { h.at = (h.at.0 * k, h.at.1 * k) }
                self.scale = scale;
                for c in self.cats() {
                    c.brain.pos = moved(c.brain.pos);
                    c.layer.resize((draw::SIDE * scale).round() as usize);
                    c.forget();
                }
            }
            let new = self.set.pets;
            for ((c, old), new) in self.cats().zip(old.pets).zip(new) { if old.look != new.look { c.forget() } }
            if old.pets[0].look != self.set.pets[0].look {
                let icon = std::mem::replace(&mut self.tray_icon, tray_icon(&self.set.pets[0].look));
                self.tray(NIM_MODIFY);
                DestroyIcon(icon);
            }
            self.check_night();
            self.check_age();
            self.invite();
            self.arrange();
            self.apply_design();
            if old.size != self.set.size { self.resettle() }
            self.cat.brain.set_free(self.set.free, self.last_step.elapsed().subsec_nanos());
            // una muestra de cómo queda
            if old.volume != self.set.volume && self.set.sound && let Some(pcm) = self.sounds.of(Anim::Meow, 0) { self.player.play(pcm, self.set.volume as f32 / 50.) }
            if (old.sound, old.dot, old.dot_size, old.keys) != (self.set.sound, self.set.dot, self.set.dot_size, self.set.keys) { self.apply_active() }
        }
    }

    unsafe fn raw_input(&mut self, h: HRAWINPUT) {
        unsafe {
            let mut raw: RAWINPUT = std::mem::zeroed();
            let mut size = size_of::<RAWINPUT>() as u32;
            let got = GetRawInputData(h, RID_INPUT, (&raw mut raw).cast(), &mut size, size_of::<RAWINPUTHEADER>() as u32);
            if got == u32::MAX || raw.header.dwType == RIM_TYPEHID { return }
            self.last_input = Instant::now();
            if raw.header.dwType == RIM_TYPEKEYBOARD {
                // solo importa que se pulsó algo: el código de la tecla no se lee
                if raw.data.keyboard.Flags as u32 & RI_KEY_BREAK == 0 { self.cat.brain.typed() }
                return;
            }
            if self.set.sound { self.player.keep_awake() }
            let f = raw.data.mouse.Anonymous.Anonymous.usButtonFlags as u32;
            if f & RI_MOUSE_LEFT_BUTTON_DOWN != 0 {
                self.click(Click::Left);
                self.ask_file(false);
            }
            if f & RI_MOUSE_RIGHT_BUTTON_DOWN != 0 {
                self.click(Click::Right);
                self.ask_file(true);
            }
            if f & RI_MOUSE_MIDDLE_BUTTON_DOWN != 0 { self.click(Click::Middle) }
            if f & (RI_MOUSE_WHEEL | RI_MOUSE_HWHEEL) != 0 { for c in self.cats() { c.brain.wheel() } }
        }
    }

    fn click(&mut self, c: Click) { for cat in self.cats() { cat.brain.click(c) } }

    unsafe fn ask_file(&mut self, right: bool) {
        self.clicks += 1;
        let at = unsafe { cursor() };
        self.press = self.finder.ask(at, self.clicks).then_some(Press { id: self.clicks, at, right, file: false });
    }

    /// Respuesta de `Finder`: el clic `id` cayó en un archivo.
    fn on_file(&mut self, id: usize) {
        if let Some(p) = &mut self.press && p.id == id {
            p.file = true;
            if p.right { self.menu_until = Some(Instant::now() + Duration::from_secs(2)) }
        }
    }

    unsafe fn watch_files(&mut self, cur: POINT) {
        unsafe {
            let held = GetAsyncKeyState(VK_LBUTTON as i32) < 0;
            self.cat.brain.carrying = held && (self.cat.brain.carrying || self.press.as_ref().is_some_and(|p| {
                p.file && !p.right && (cur.x - p.at.x).abs().max((cur.y - p.at.y).abs()) > GetSystemMetrics(SM_CXDRAG).max(6)
            }));

            if self.menu_until.is_none() && self.cat.brain.perch.is_none() { return }
            let was = self.cat.brain.perch;
            self.cat.brain.perch = files::menu_rect().map(|r| {
                // los pies quedan a 30 unidades del centro del cuadro
                let x = r.left as f32 + (r.right - r.left) as f32 * 0.7;
                (x / self.scale, r.top as f32 / self.scale - 30.)
            });
            match (was, self.cat.brain.perch) {
                (None, Some(_)) => {
                    self.menu_until = None;
                    // el menú clásico también es una ventana «siempre visible»
                    raise();
                }
                (None, None) if self.menu_until.is_some_and(|t| Instant::now() > t) => self.menu_until = None,
                _ => {}
            }
        }
    }

    /// Muestra u oculta todo; inactivo tampoco escucha el mouse.
    unsafe fn apply_active(&mut self) {
        unsafe {
            let on = self.active();
            // página 1: 2 es el mouse y 6 el teclado
            for (usage, on) in [(2, on), (6, on && self.set.keys)] {
                let dev = RAWINPUTDEVICE {
                    usUsagePage: 1, usUsage: usage,
                    dwFlags: if on { RIDEV_INPUTSINK } else { RIDEV_REMOVE },
                    hwndTarget: if on { self.hwnd } else { null_mut() },
                };
                RegisterRawInputDevices(&dev, 1, size_of::<RAWINPUTDEVICE>() as u32);
            }
            ShowWindow(self.hwnd, if on { SW_SHOWNOACTIVATE } else { SW_HIDE });
            if on && self.set.sound { self.player.open() } else { self.player.close() }
            restore_cursors();
            // sin guardián el puntero podría quedar oculto tras un fallo: entonces no se oculta
            if on && self.set.dot && guard::ensure(&mut self.guard, self.hwnd).is_ok() {
                set_dot_cursors(self.dpi, self.set.dot_size as f32 / 100.);
            } else {
                guard::stop(&mut self.guard);
            }
            self.last_step = Instant::now();
            (self.press, self.menu_until, self.cat.brain.perch, self.cat.brain.carrying) = (None, None, None, false);
            self.invite();
            self.arrange();
        }
    }

    unsafe fn on_menu(&mut self, cmd: usize) {
        unsafe {
            match cmd {
                CMD_PANEL => return panel::open(self.hwnd, WM_SETTINGS),
                CMD_PAUSE => {
                    self.paused = !self.paused;
                    return self.apply_active();
                }
                CMD_SERVE => return self.serve(),
                CMD_BUILD => {
                    self.build = !self.build && self.active();
                    let _ = settings::change(|s| s.house |= self.build);
                }
                CMD_QUIT => return PostQuitMessage(0),
                // si no se puede guardar, el cambio vale hasta cerrar
                id => { let _ = settings::change(|s| panel::choose(s, id)); }
            }
            self.apply_settings();
            panel::refresh();
        }
    }

    unsafe fn tray(&self, action: u32) {
        unsafe {
            let mut d: NOTIFYICONDATAW = std::mem::zeroed();
            d.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
            d.hWnd = self.hwnd;
            d.uID = 1;
            d.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
            d.uCallbackMessage = WM_TRAY;
            d.hIcon = self.tray_icon;
            for (dst, src) in d.szTip.iter_mut().zip(self.tip.encode_utf16()) { *dst = src }
            Shell_NotifyIconW(action, &d);
        }
    }
}

/// Menú de la bandeja, en su propio hilo: mientras está abierto, `TrackPopupMenu` no deja correr nada más.
/// Lo elegido llega a `cat` como `WM_MENU`.
fn menu(cat: isize, set: &Settings, paused: bool, build: bool) {
    unsafe {
        // el menú exige una ventana de su mismo hilo
        let owner = CreateWindowExW(WS_EX_TOOLWINDOW, w!("STATIC"), null(), WS_POPUP, 0, 0, 0, 0, null_mut(), null_mut(), null_mut(), null());
        if owner.is_null() { return }
        let m = CreatePopupMenu();
        let add = |m: HMENU, flags: u32, id: usize, name: &str| { AppendMenuW(m, flags, id, wide(name).as_ptr()); };
        let check = |b: bool| if b { MF_CHECKED } else { 0 };
        add(m, 0, CMD_PANEL, "Personalizar…");
        SetMenuDefaultItem(m, CMD_PANEL as u32, 0);
        add(m, MF_SEPARATOR, 0, "");
        for (title, base, names) in panel::choices() {
            // DestroyMenu también libera los submenús
            let sub = CreatePopupMenu();
            for (i, name) in names.into_iter().enumerate() {
                if base == panel::SKIN && i == CATS { add(sub, MF_SEPARATOR, 0, "") }
                add(sub, 0, base + i, name);
                if panel::is_on(set, base + i) { CheckMenuRadioItem(sub, (base + i) as u32, (base + i) as u32, (base + i) as u32, MF_BYCOMMAND); }
            }
            add(m, MF_POPUP, sub as usize, title);
        }
        add(m, MF_SEPARATOR, 0, "");
        for (id, name) in panel::SWITCHES { add(m, check(panel::is_on(set, id)), id, name) }
        let sub = CreatePopupMenu();
        for (id, name) in panel::THINGS { add(sub, check(panel::is_on(set, id)), id, name) }
        add(sub, MF_SEPARATOR, 0, "");
        add(sub, if set.bowl { 0 } else { MF_GRAYED }, CMD_SERVE, "Servir comida y agua");
        add(sub, check(build) | if paused { MF_GRAYED } else { 0 }, CMD_BUILD, "Armar casa");
        add(m, MF_POPUP, sub as usize, "Sus cosas");
        let sub = CreatePopupMenu();
        add(sub, check(set.friend), panel::FRIEND, "Tener un segundo gato");
        add(sub, MF_SEPARATOR, 0, "");
        for (i, skin) in SKINS.iter().enumerate() {
            let id = panel::SECOND + panel::SKIN + i;
            add(sub, if set.friend { 0 } else { MF_GRAYED }, id, skin.name);
            if set.friend && panel::is_on(set, id) { CheckMenuRadioItem(sub, id as u32, id as u32, id as u32, MF_BYCOMMAND); }
        }
        add(m, MF_POPUP, sub as usize, "Segundo gato");
        add(m, MF_SEPARATOR, 0, "");
        add(m, check(paused), CMD_PAUSE, "Pausar");
        add(m, 0, CMD_QUIT, "Cerrar Moucat");
        let p = cursor();
        // sin esto el menú no se cierra al hacer clic fuera
        SetForegroundWindow(owner);
        let cmd = TrackPopupMenu(m, TPM_RETURNCMD | TPM_NONOTIFY, p.x, p.y, 0, owner, null());
        DestroyMenu(m);
        DestroyWindow(owner);
        if cmd != 0 { PostMessageW(cat as HWND, WM_MENU, cmd as usize, 0); }
    }
}

/// Pone a los gatos por encima de todo. Va de arriba abajo, cada ventana debajo de la anterior: al revés, el gato se vería un instante por delante de la caja.
/// Devuelve la de más abajo.
unsafe fn raise() -> HWND {
    let mut above = HWND_TOPMOST;
    for w in if FIRST_IN.load(Relaxed) { [&FRIEND, &FRONT, &CAT] } else { [&CAT, &FRONT, &FRIEND] } {
        let w = w.load(Relaxed) as HWND;
        if w.is_null() { continue }
        unsafe { SetWindowPos(w, above, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) };
        above = w;
    }
    above
}

/// Apareció o se activó una ventana. Solo las que van siempre encima, como los menús, pueden tapar al gato.
unsafe extern "system" fn on_window(_: HWINEVENTHOOK, _: u32, w: HWND, object: i32, _: i32, _: u32, _: u32) {
    unsafe {
        let ours = [&FRIEND, &CAT, &FRONT].iter().any(|c| c.load(Relaxed) == w as isize);
        if object != OBJID_WINDOW || ours || GetWindowLongW(w, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST == 0 { return }
        raise();
    }
}

unsafe fn tray_icon(look: &Look) -> HICON { unsafe { icon(GetSystemMetrics(SM_CXSMICON) as usize, look) } }

unsafe fn icon(n: usize, look: &Look) -> HICON { unsafe { from_pixels(n, &draw::face(n, look), None) } }

/// Icono de lado `n` o, con punto activo, cursor.
unsafe fn from_pixels(n: usize, px: &[u32], hotspot: Option<u32>) -> HICON {
    unsafe {
        let mut bits = null_mut();
        let color = CreateDIBSection(null_mut(), &bitmap_info(n), DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        assert!(!color.is_null());
        std::ptr::copy_nonoverlapping(px.as_ptr(), bits.cast::<u32>(), n * n);
        let mask = CreateBitmap(n as i32, n as i32, 1, 1, null());
        let icon = CreateIconIndirect(&ICONINFO { fIcon: hotspot.is_none() as i32, xHotspot: hotspot.unwrap_or(0), yHotspot: hotspot.unwrap_or(0), hbmMask: mask, hbmColor: color });
        DeleteObject(color);
        DeleteObject(mask);
        icon
    }
}

fn bitmap_info(n: usize) -> BITMAPINFO {
    let mut bi: BITMAPINFO = unsafe { std::mem::zeroed() };
    bi.bmiHeader = BITMAPINFOHEADER {
        biSize: size_of::<BITMAPINFOHEADER>() as u32,
        biWidth: n as i32, biHeight: -(n as i32), biPlanes: 1, biBitCount: 32,
        ..bi.bmiHeader
    };
    bi
}

unsafe fn cursor() -> POINT {
    let mut p = POINT { x: 0, y: 0 };
    unsafe { GetCursorPos(&mut p) };
    p
}

/// El monitor de `p` sin la barra de tareas.
unsafe fn work_area(p: POINT) -> RECT {
    let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..unsafe { std::mem::zeroed() } };
    unsafe { GetMonitorInfoW(MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST), &mut mi) };
    mi.rcWork
}

/// Deja la cama o el plato enteros en pantalla, con sitio para un gato a cada lado.
unsafe fn settle(p: POINT, scale: f32) -> POINT {
    let r = unsafe { work_area(p) };
    let px = |v: f32| (v * scale) as i32;
    let (left, top) = (r.left + px(75.), r.top + px(70.));
    POINT { x: p.x.clamp(left, (r.right - px(75.)).max(left)), y: p.y.clamp(top, (r.bottom - px(24.)).max(top)) }
}

/// Punto activo de la flecha del sistema: el del puntito está en otro sitio.
unsafe fn arrow_hotspot() -> (u32, u32) {
    unsafe {
        let mut i: ICONINFO = std::mem::zeroed();
        GetIconInfo(LoadCursorW(null_mut(), IDC_ARROW), &mut i);
        DeleteObject(i.hbmMask);
        DeleteObject(i.hbmColor);
        (i.xHotspot, i.yHotspot)
    }
}

unsafe fn restore_cursors() {
    unsafe { SystemParametersInfoW(SPI_SETCURSORS, 0, null_mut(), 0) };
}

/// Lado del cursor y sus píxeles: un punto blanco centrado, con un borde negro que no engorda con el tamaño.
fn dot(dpi: f32, size: f32) -> (usize, Vec<u32>) {
    let (r, border) = (3.6 * dpi * size, 1.3 * dpi);
    let side = (2. * r + 2.).ceil() as usize;
    let side = side.next_multiple_of(32);
    let mid = (side / 2) as f32;
    let px = (0..side * side).map(|i| {
        let d = ((i % side) as f32 - mid).hypot((i / side) as f32 - mid);
        let [alpha, white] = [r, r - border].map(|r| ((r - d + 0.5).clamp(0., 1.) * 255.).round() as u32);
        alpha << 24 | white * 0x10101
    });
    (side, px.collect())
}

/// Cambia la flecha y la mano por un punto; los de texto y redimensionar se quedan porque informan.
unsafe fn set_dot_cursors(dpi: f32, size: f32) {
    unsafe {
        let (side, px) = dot(dpi, size);
        for id in [OCR_NORMAL, OCR_HAND] {
            // SetSystemCursor se queda con el cursor: uno nuevo para cada tipo
            let c = from_pixels(side, &px, Some(side as u32 / 2));
            if !c.is_null() { SetSystemCursor(c, id); }
        }
    }
}

/// ¿La ventana activa cubre su monitor sin barra de título? (juegos, videos, presentaciones)
unsafe fn fullscreen_app() -> bool {
    unsafe {
        let w = GetForegroundWindow();
        if w.is_null() || GetWindowLongW(w, GWL_STYLE) as u32 & WS_CAPTION == WS_CAPTION { return false }
        if matches!(files::class_of(w).as_str(), "Progman" | "WorkerW") { return false }
        let mut r: RECT = std::mem::zeroed();
        let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..std::mem::zeroed() };
        GetWindowRect(w, &mut r) != 0
            && GetMonitorInfoW(MonitorFromWindow(w, MONITOR_DEFAULTTONEAREST), &mut mi) != 0
            && r.left <= mi.rcMonitor.left && r.top <= mi.rcMonitor.top
            && r.right >= mi.rcMonitor.right && r.bottom >= mi.rcMonitor.bottom
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_DESTROY => PostQuitMessage(0),
            WM_POWERBROADCAST => {
                PostMessageW(hwnd, WM_POWER, 0, 0);
                return 1;
            }
            // el Explorador lo envía directo a la ventana, sin pasar por la cola que lee `run`
            WM_TRAY => { PostMessageW(hwnd, WM_TRAY_CLICK, wp, lp); }
            // el Explorador se reinició: hay que volver a poner el icono
            _ if msg >= 0xC000 && msg == RegisterWindowMessageW(w!("TaskbarCreated")) => {
                PostMessageW(hwnd, WM_TRAY_LOST, 0, 0);
            }
            _ => return DefWindowProcW(hwnd, msg, wp, lp),
        }
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// El punto crece con la barra y nunca toca el borde del cursor, donde saldría cortado.
    #[test]
    fn the_dot_grows_uncut() {
        for dpi in [1., 1.5, 3.] {
            let mut last = 0;
            for size in [settings::DOTS.0, 250, settings::DOTS.1] {
                let (side, px) = dot(dpi, size as f32 / 100.);
                assert!((0..side).all(|i| [i, i * side, i * side + side - 1, (side - 1) * side + i].iter().all(|p| px[*p] == 0)), "{dpi} {size}");
                assert!(px.iter().any(|p| !matches!(p >> 24, 0 | 255)), "bordes suaves");
                let white = px.iter().filter(|p| **p == !0).count();
                assert!(white > last, "{dpi} {size}");
                last = white;
            }
        }
    }
}
