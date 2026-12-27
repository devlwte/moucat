//! Ventana de personalización, en su propio hilo para no frenar al gato.
use crate::{album::Album, bitmap_info, brain::Piece, draw::{self, Anim}, house, settings::{self, DOTS, NAME, Name, SIZES, Settings}, skins::*};
use std::{cell::{Cell, RefCell}, ptr::{null, null_mut}, sync::atomic::{AtomicBool, AtomicIsize, Ordering::SeqCst}, time::Instant};
use windows_sys::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::LibraryLoader::GetModuleHandleW,
        UI::{Controls::*, HiDpi::GetDpiForSystem, Input::KeyboardAndMouse::{EnableWindow, GetFocus, SetFocus}, WindowsAndMessaging::*},
    },
    core::w,
};

pub const BG: Rgb = [1., 0.965, 0.95];
pub const CARD: Rgb = [1., 1., 1.];
pub const LINE: Rgb = [0.90, 0.82, 0.82];
pub const PICKED: Rgb = [1., 0.90, 0.94];
const ACCENT: Rgb = [0.80, 0.22, 0.45];
const MUTED: Rgb = [0.62, 0.55, 0.57];
pub const TEXT: Rgb = [0.23, 0.16, 0.20];

pub const SKIN: usize = 100;
const ACCESSORY: usize = 200;
const COLLAR: usize = 300;
const SIZE_ID: usize = 400;
const SOUND: usize = 500;
const DOT: usize = 501;
const KEYS: usize = 502;
const MUSIC: usize = 503;
const REST: usize = 504;
const CLIMB: usize = 505;
const NIGHT: usize = 506;
const FREE: usize = 507;
const BALL: usize = 508;
const BOWL: usize = 509;
const BED: usize = 510;
const GROW: usize = 511;
pub const FRIEND: usize = 512;
const HOUSE: usize = 513;
const BUILD: usize = 514;
const NAME_ID: usize = 600;
/// Pestañas para elegir a qué gato se le cambia el aspecto y el nombre.
const WHO: usize = 700;
const PAGE: usize = 710;
const VOLUME: usize = 720;
const DOT_SIZE: usize = 721;
/// `windows-sys` no la trae.
const TBM_GETPOS: u32 = WM_USER;
/// Se suma a los identificadores de aspecto para referirse al segundo gato.
pub const SECOND: usize = 1000;

const WIDTH: i32 = 828;
const HEIGHT: i32 = 598;
/// Vista previa: x, y y lado, en unidades lógicas.
const PREVIEW: (i32, i32, i32) = (50, 56, 200);
/// Tarjeta del nombre: x, y, ancho y alto. El campo de Windows va dentro, sin su borde.
const NAME_CARD: [i32; 4] = [20, 266, 260, 36];
/// Borde izquierdo y ancho de lo que cambia con cada pestaña.
const LEFT: i32 = 304;
const WIDE: i32 = 504;
const PAGES: [&str; 3] = ["Aspecto", "Comportamiento", "Cosas y casa"];
/// Títulos de cada pestaña y a qué altura van. El del collar lleva además su color.
const HEADS: [&[(&str, i32)]; 3] = [
    &[("Gatos", 62), ("Gatitas", 200), ("Accesorio", 338), ("Collar", 476)],
    &[("Sonido", 62), ("Con el puntero", 174), ("Contigo", 318), ("Con los días y las noches", 494)],
    &[("Juguetes y descanso", 62), ("Su casa", 246)],
];
/// Barras de Comportamiento: identificador, altura, nombre y extremos.
const BARS: [(usize, i32, &str, (usize, usize)); 2] = [(VOLUME, 126, "Volumen", (0, 100)), (DOT_SIZE, 272, "Puntito", DOTS)];
/// Lo que hace el gato de muestra: animación, dirección y segundos.
const SHOW: [(Anim, u8, f32); 8] = [(Anim::Sit, 3, 2.), (Anim::Type, 3, 1.44), (Anim::Dance, 3, 3.), (Anim::Walk, 1, 2.4), (Anim::Purr, 3, 2.4), (Anim::SwatBoth, 3, 0.56), (Anim::Sit, 3, 2.), (Anim::Walk, 7, 1.8)];

pub const SWITCHES: [(usize, &str); 8] = [
    (SOUND, "Sonidos"), (FREE, "Modo libre (no te sigue)"), (DOT, "Ocultar puntero (deja un puntito)"), (KEYS, "Teclear contigo"), (MUSIC, "Bailar con la música"), (REST, "Recordar descansos"),
    (CLIMB, "Subirse a las ventanas"), (NIGHT, "Gorrito de noche"),
];

pub const THINGS: [(usize, &str); 5] = [(BALL, "Bola de estambre"), (BOWL, "Plato de comida y agua"), (BED, "Cama"), (GROW, "Crecer desde cachorro"), (HOUSE, "Casa")];

/// Ajustes de elegir uno: título, primer identificador y nombres.
pub fn choices() -> [(&'static str, usize, Vec<&'static str>); 4] {
    [
        ("Gato", SKIN, SKINS.iter().map(|s| s.name).collect()),
        ("Accesorio", ACCESSORY, ACCESSORIES.to_vec()),
        ("Collar", COLLAR, COLLARS.iter().map(|c| c.0).collect()),
        ("Tamaño", SIZE_ID, SIZES.iter().map(|s| s.0).collect()),
    ]
}

/// Botones de la ventana: pestaña en la que salen, si no están siempre, identificador, nombre y rectángulo.
fn layout() -> Vec<(Option<usize>, usize, &'static str, [i32; 4])> {
    let mut all = vec![];
    for i in 0..2 { all.push((None, WHO + i, "", [20 + 132 * i as i32, 16, 128, 30])) }
    for (i, (name, _)) in SIZES.iter().enumerate() { all.push((None, SIZE_ID + i, name, [20 + 88 * i as i32, 364, 84, 32])) }
    all.push((None, FRIEND, "Segundo gato", [20, 416, 260, 30]));
    for (i, name) in PAGES.iter().enumerate() { all.push((None, PAGE + i, name, [LEFT + 170 * i as i32, 16, 164, 30])) }
    for (i, s) in SKINS.iter().enumerate() {
        let (col, y) = if i < CATS { (i, 90) } else { (i - CATS, 228) };
        all.push((Some(0), SKIN + i, s.name, [LEFT + 84 * col as i32, y, 78, 102]));
    }
    for (i, name) in ACCESSORIES.iter().enumerate() { all.push((Some(0), ACCESSORY + i, name, [LEFT + 84 * i as i32, 366, 78, 102])) }
    for (i, (name, _)) in COLLARS.iter().enumerate() { all.push((Some(0), COLLAR + i, name, [LEFT + 48 * i as i32, 506, 40, 40])) }
    let rows = [(1, SOUND, 90), (1, FREE, 202), (1, DOT, 236), (1, KEYS, 346), (1, MUSIC, 380), (1, REST, 414), (1, CLIMB, 448), (1, NIGHT, 522), (1, GROW, 556),
        (2, BALL, 90), (2, BOWL, 124), (2, BED, 158), (2, HOUSE, 274)];
    for (page, id, y) in rows { all.push((Some(page), id, SWITCHES.iter().chain(&THINGS).find(|s| s.0 == id).unwrap().1, [LEFT, y, WIDE, 30])) }
    all.push((Some(2), BUILD, "Armar casa", [LEFT, 308, 164, 30]));
    all
}

pub fn is_on(s: &Settings, id: usize) -> bool {
    let look = &s.pets[id / SECOND].look;
    match id % SECOND {
        id @ 0..SIZE_ID => match id {
            ..ACCESSORY => look.skin == id - SKIN,
            ACCESSORY..COLLAR => look.accessory == id - ACCESSORY,
            _ => look.collar == id - COLLAR,
        },
        SIZE_ID..SOUND => s.size == id - SIZE_ID,
        SOUND => s.sound,
        KEYS => s.keys,
        MUSIC => s.music,
        REST => s.rest,
        CLIMB => s.climb,
        NIGHT => s.night,
        FREE => s.free,
        BALL => s.ball,
        BOWL => s.bowl,
        BED => s.bed,
        GROW => s.grow,
        FRIEND => s.friend,
        HOUSE => s.house,
        _ => s.dot,
    }
}

/// Elige la opción `id` o cambia el interruptor.
pub fn choose(s: &mut Settings, id: usize) {
    let look = &mut s.pets[id / SECOND].look;
    match id % SECOND {
        id @ SKIN..ACCESSORY => *look = Look::of(id - SKIN),
        id @ ACCESSORY..COLLAR => look.accessory = id - ACCESSORY,
        id @ COLLAR..SIZE_ID => look.collar = id - COLLAR,
        SIZE_ID..SOUND => s.size = id - SIZE_ID,
        SOUND => s.sound = !s.sound,
        KEYS => s.keys = !s.keys,
        MUSIC => s.music = !s.music,
        REST => s.rest = !s.rest,
        CLIMB => s.climb = !s.climb,
        NIGHT => s.night = !s.night,
        FREE => s.free = !s.free,
        BALL => s.ball = !s.ball,
        BOWL => s.bowl = !s.bowl,
        BED => s.bed = !s.bed,
        GROW => s.grow = !s.grow,
        HOUSE => s.house = !s.house,
        FRIEND => {
            s.friend = !s.friend;
            s.arrive();
        }
        _ => s.dot = !s.dot,
    }
}

/// Una barra solo se mueve si su interruptor está encendido.
fn bar_on(s: &Settings, bar: usize) -> bool { [s.sound, s.dot][bar] }

/// Pudo cambiar el aspecto: hay que revisar los iconos y las barras.
const WM_LOOK: u32 = WM_APP;

static OPEN: AtomicIsize = AtomicIsize::new(0);
static STARTING: AtomicBool = AtomicBool::new(false);

type Frame = (Anim, u8, u32);

struct Panel {
    cat: isize,
    changed: u32,
    scale: f32,
    font: HFONT,
    title: HFONT,
    start: Instant,
    /// Cuadros de la vista previa ya dibujados y el aspecto al que pertenecen.
    frames: RefCell<Album<Frame>>,
    drawn: Cell<Option<((Look, f32, Option<Piece>), Frame)>>,
    icons: Cell<Option<(Look, [HICON; 2])>>,
    /// Gato que se está personalizando.
    who: Cell<usize>,
    page: Cell<usize>,
    /// En el orden de `BARS`.
    sliders: Cell<[HWND; 2]>,
}

/// Abre la ventana o trae al frente la que ya está. Cada cambio envía `changed` a `cat`.
pub fn open(cat: HWND, changed: u32) {
    let w = OPEN.load(SeqCst);
    if w != 0 {
        unsafe {
            ShowWindow(w as HWND, SW_RESTORE);
            SetForegroundWindow(w as HWND);
        }
        return;
    }
    if STARTING.swap(true, SeqCst) { return }
    let cat = cat as isize;
    std::thread::spawn(move || {
        unsafe { run(cat, changed) };
        OPEN.store(0, SeqCst);
        STARTING.store(false, SeqCst);
    });
}

pub fn refresh() {
    let w = OPEN.load(SeqCst);
    if w != 0 {
        unsafe {
            RedrawWindow(w as HWND, null(), null_mut(), RDW_INVALIDATE | RDW_ALLCHILDREN);
            PostMessageW(w as HWND, WM_LOOK, 0, 0);
        }
    }
}

pub fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }

unsafe fn run(cat: isize, changed: u32) {
    unsafe {
        let inst = GetModuleHandleW(null());
        // escala del monitor principal, igual que en `main`
        let scale = GetDpiForSystem() as f32 / 96.;
        let px = |v: i32| (v as f32 * scale).round() as i32;
        let (font, title) = (Font::new(13, FW_NORMAL as i32, scale), Font::new(16, FW_SEMIBOLD as i32, scale));
        let panel = Panel { cat, changed, scale, font: font.0, title: title.0, start: Instant::now(), frames: RefCell::new(Album::new()), drawn: Cell::new(None), icons: Cell::new(None), who: Cell::new(0), page: Cell::new(0), sliders: Cell::new([null_mut(); 2]) };

        let class = WNDCLASSW {
            lpfnWndProc: Some(wndproc), hInstance: inst, lpszClassName: w!("MoucatPanel"),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            // el icono 1 lo incrusta build.rs; se ve en la barra de tareas y en Alt+Tab
            hIcon: LoadIconW(inst, 1 as _), ..std::mem::zeroed()
        };
        RegisterClassW(&class);
        let style = WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN;
        let mut r = RECT { left: 0, top: 0, right: px(WIDTH), bottom: px(HEIGHT) };
        AdjustWindowRectEx(&mut r, style, 0, 0);
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        let hwnd = CreateWindowExW(0, w!("MoucatPanel"), w!("Personaliza tu gato"), style,
            ((GetSystemMetrics(SM_CXSCREEN) - w) / 2).max(0), ((GetSystemMetrics(SM_CYSCREEN) - h) / 2).max(0), w, h,
            null_mut(), null_mut(), inst, null());
        if hwnd.is_null() { return }
        // `panel` vive hasta que termina el bucle, después de destruirse la ventana
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, &raw const panel as isize);

        let button = |id: usize, name: &str, x: i32, y: i32, w: i32, h: i32| {
            CreateWindowExW(0, w!("BUTTON"), wide(name).as_ptr(), WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_OWNERDRAW as u32,
                px(x), px(y), px(w), px(h), hwnd, id as HMENU, inst, null());
        };
        for (_, id, name, [x, y, w, h]) in layout() { button(id, name, x, y, w, h) }
        let edit = CreateWindowExW(0, w!("EDIT"), wide(&settings::get().pets[0].name.text()).as_ptr(), WS_CHILD | WS_VISIBLE | WS_TABSTOP | ES_AUTOHSCROLL as u32,
            px(90), px(273), px(156), px(22), hwnd, NAME_ID as HMENU, inst, null());
        SendMessageW(edit, WM_SETFONT, panel.title as usize, 0);
        SendMessageW(edit, EM_SETLIMITTEXT, NAME, 0);
        InitCommonControlsEx(&INITCOMMONCONTROLSEX { dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32, dwICC: ICC_BAR_CLASSES });
        let s = settings::get();
        let values = [s.volume, s.dot_size];
        panel.sliders.set(std::array::from_fn(|i| {
            let (id, y, name, (min, max)) = BARS[i];
            let slider = CreateWindowExW(0, TRACKBAR_CLASSW, wide(name).as_ptr(), WS_CHILD | WS_TABSTOP | TBS_NOTICKS,
                px(LEFT + 122), px(y), px(WIDE - 122), px(30), hwnd, id as HMENU, inst, null());
            SendMessageW(slider, TBM_SETRANGE, 0, (max << 16 | min) as isize);
            SendMessageW(slider, TBM_SETLINESIZE, 0, ((max - min) / 100) as isize);
            SendMessageW(slider, TBM_SETPAGESIZE, 0, ((max - min) / 10) as isize);
            SendMessageW(slider, TBM_SETPOS, 1, values[i] as isize);
            slider
        }));
        panel.turn(hwnd, 0);

        SendMessageW(hwnd, WM_LOOK, 0, 0);
        ShowWindow(hwnd, SW_SHOW);
        SetForegroundWindow(hwnd);
        OPEN.store(hwnd as isize, SeqCst);
        SetTimer(hwnd, 1, 50, None);

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            let bar = panel.sliders.get().iter().position(|b| *b == msg.hwnd);
            if msg.message == WM_LBUTTONDOWN && let Some(i) = bar { jump(msg.hwnd, msg.lParam as i16 as i32, BARS[i].3) }
            if IsDialogMessageW(hwnd, &msg) == 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            // en los extremos el control no avisa de que terminó
            if msg.message == WM_LBUTTONUP && let Some(i) = bar { panel.slide(hwnd, i, true) }
        }
        if let Some((_, icons)) = panel.icons.take() { for i in icons { DestroyIcon(i); } }
    }
}

/// Lleva el tirador adonde se hizo clic; por su cuenta Windows solo lo acercaría un paso.
unsafe fn jump(slider: HWND, x: i32, (min, max): (usize, usize)) {
    unsafe {
        let (mut bar, mut thumb): (RECT, RECT) = std::mem::zeroed();
        SendMessageW(slider, TBM_GETCHANNELRECT, 0, &raw mut bar as isize);
        SendMessageW(slider, TBM_GETTHUMBRECT, 0, &raw mut thumb as isize);
        let w = thumb.right - thumb.left;
        let (min, max) = (min as i32, max as i32);
        let pos = min + (x - bar.left - w / 2) * (max - min) / (bar.right - bar.left - w).max(1);
        SendMessageW(slider, TBM_SETPOS, 1, pos.clamp(min, max) as isize);
    }
}

pub struct Font(pub HFONT);

impl Font {
    pub unsafe fn new(size: i32, weight: i32, scale: f32) -> Self {
        Font(unsafe { CreateFontW(-(size as f32 * scale).round() as i32, 0, 0, 0, weight, 0, 0, 0, DEFAULT_CHARSET as u32, 0, 0, CLEARTYPE_QUALITY as u32, 0, w!("Segoe UI")) })
    }
}

impl Drop for Font {
    fn drop(&mut self) { unsafe { DeleteObject(self.0) }; }
}

/// Lienzo en memoria: formas suaves por software y texto de Windows.
pub struct Canvas { dc: HDC, bmp: HBITMAP, old: HGDIOBJ, bits: *mut u32, w: i32, h: i32, scale: f32 }

impl Canvas {
    pub unsafe fn new(w: i32, h: i32, scale: f32) -> Option<Self> {
        unsafe {
            let mut bits = null_mut();
            let dc = CreateCompatibleDC(null_mut());
            let mut info = bitmap_info(1);
            (info.bmiHeader.biWidth, info.bmiHeader.biHeight) = (w, -h);
            let bmp = CreateDIBSection(null_mut(), &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            if bmp.is_null() { DeleteDC(dc); return None }
            let c = Canvas { dc, bmp, old: SelectObject(dc, bmp), bits: bits.cast(), w, h, scale };
            c.pixels().fill(pack(BG));
            Some(c)
        }
    }

    #[allow(clippy::mut_from_ref)]
    pub unsafe fn pixels(&self) -> &mut [u32] { unsafe { std::slice::from_raw_parts_mut(self.bits, (self.w * self.h) as usize) } }

    pub unsafe fn round(&self, x: f32, y: f32, w: f32, h: f32, r: f32, c: Rgb) {
        let s = self.scale;
        for (i, p) in unsafe { self.pixels() }.iter_mut().enumerate() {
            let (px, py) = (((i as i32 % self.w) as f32 + 0.5) / s, ((i as i32 / self.w) as f32 + 0.5) / s);
            let (dx, dy) = ((px - x - w / 2.).abs() - w / 2. + r, (py - y - h / 2.).abs() - h / 2. + r);
            let d = dx.max(0.).hypot(dy.max(0.)) + dx.max(dy).min(0.) - r;
            let a = (0.5 - d * s).clamp(0., 1.);
            if a > 0. { *p = over(*p, pack(c.map(|v| v * a)) & 0xffffff | ((a * 255. + 0.5) as u32) << 24) }
        }
    }

    /// Dibujo del gato de lado `n`, con su esquina en (x, y) píxeles; lo que sobra se recorta.
    pub unsafe fn sprite(&self, px: &[u32], n: i32, x: i32, y: i32) {
        let dst = unsafe { self.pixels() };
        for iy in 0.max(-y)..n.min(self.h - y) {
            for ix in 0.max(-x)..n.min(self.w - x) {
                let d = &mut dst[((y + iy) * self.w + x + ix) as usize];
                *d = over(*d, px[(iy * n + ix) as usize]);
            }
        }
    }

    pub unsafe fn text(&self, s: &str, font: HFONT, c: Rgb, (x, y, w, h): (i32, i32, i32, i32), align: u32) {
        unsafe {
            let px = |v: i32| (v as f32 * self.scale).round() as i32;
            let mut r = RECT { left: px(x), top: px(y), right: px(x + w), bottom: px(y + h) };
            let old = SelectObject(self.dc, font);
            SetBkMode(self.dc, TRANSPARENT as i32);
            SetTextColor(self.dc, colorref(c));
            let s = wide(s);
            DrawTextW(self.dc, s.as_ptr(), -1, &mut r, align | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
            SelectObject(self.dc, old);
        }
    }

    /// Ancho del texto en unidades lógicas.
    pub unsafe fn width(&self, s: &str, font: HFONT) -> f32 {
        unsafe {
            let old = SelectObject(self.dc, font);
            let (s, mut size) = (wide(s), SIZE { cx: 0, cy: 0 });
            GetTextExtentPoint32W(self.dc, s.as_ptr(), s.len() as i32 - 1, &mut size);
            SelectObject(self.dc, old);
            size.cx as f32 / self.scale
        }
    }

    unsafe fn show(self, to: HDC, x: i32, y: i32) {
        unsafe { BitBlt(to, x, y, self.w, self.h, self.dc, 0, 0, SRCCOPY) };
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bmp);
            DeleteDC(self.dc);
        }
    }
}

fn pack(c: Rgb) -> u32 {
    let [r, g, b] = c.map(|v| (v * 255. + 0.5) as u32);
    r << 16 | g << 8 | b
}

/// Como lo pide Windows, con el azul en el byte alto.
fn colorref(c: Rgb) -> COLORREF { pack(c).swap_bytes() >> 8 }

fn over(dst: u32, src: u32) -> u32 {
    let ia = 255 - (src >> 24);
    [16, 8, 0].iter().fold(0, |o, s| o | ((src >> s & 255) + ((dst >> s & 255) * ia + 127) / 255).min(255) << s)
}

impl Panel {
    fn name_card(&self) -> RECT {
        let [x, y, w, h] = NAME_CARD;
        let px = |v: i32| (v as f32 * self.scale).round() as i32;
        RECT { left: px(x), top: px(y), right: px(x + w), bottom: px(y + h) }
    }

    /// Icono de la barra de título y de la barra de tareas, cada uno dibujado a su tamaño.
    unsafe fn set_icons(&self, hwnd: HWND) {
        unsafe {
            let look = settings::get().pets[0].look;
            let old = self.icons.get();
            if old.is_some_and(|o| o.0 == look) { return }
            let small = GetSystemMetrics(SM_CXSMICON) as usize;
            // la barra de tareas muestra 24 px por cada 16 del pequeño; con el tamaño grande estándar, de 32, lo encoge y emborrona
            let icons = [(ICON_SMALL, small), (ICON_BIG, small * 3 / 2)].map(|(kind, size)| {
                let icon = crate::icon(size, &look);
                SendMessageW(hwnd, WM_SETICON, kind as usize, icon as isize);
                icon
            });
            self.icons.set(Some((look, icons)));
            if let Some((_, old)) = old { for i in old { DestroyIcon(i); } }
        }
    }

    unsafe fn draw_button(&self, d: &DRAWITEMSTRUCT) {
        unsafe {
            let Some(c) = Canvas::new(d.rcItem.right, d.rcItem.bottom, self.scale) else { return };
            let (w, h) = (c.w as f32 / self.scale, c.h as f32 / self.scale);
            let (iw, ih) = (w.round() as i32, h.round() as i32);
            let s = settings::get();
            let (id, who) = (d.CtlID as usize, self.who.get());
            let current = s.pets[who].look;
            let focus = d.itemState & ODS_FOCUS != 0 && d.itemState & ODS_NOFOCUSRECT == 0;
            let down = d.itemState & ODS_SELECTED != 0;
            let frame = |picked: bool, r: f32| {
                c.round(0., 0., w, h, r, if focus { TEXT } else if picked { ACCENT } else { LINE });
                let b = if picked || focus { 2. } else { 1. };
                c.round(b, b, w - 2. * b, h - 2. * b, r - b, if picked || down { PICKED } else { CARD });
            };
            let label = |name: &str, picked: bool, at| c.text(name, self.font, if picked { ACCENT } else { TEXT }, at, DT_CENTER);
            match id {
                SKIN..COLLAR => {
                    let picked = is_on(&s, id + who * SECOND);
                    let (look, name) = if id < ACCESSORY {
                        (Look::of(id - SKIN), SKINS[id - SKIN].name)
                    } else {
                        (Look { accessory: id - ACCESSORY, ..current }, ACCESSORIES[id - ACCESSORY])
                    };
                    frame(picked, 12.);
                    let n = (106. * self.scale) as usize;
                    c.sprite(&draw::render(n, &look, 1., Anim::Sit, 3, 0), n as i32, c.w / 2 - n as i32 * 54 / 100, (-15. * self.scale) as i32);
                    label(name, picked, (0, ih - 26, iw, 22));
                }
                COLLAR..SIZE_ID => {
                    let i = id - COLLAR;
                    if current.collar == i || focus {
                        c.round(0., 0., w, h, w / 2., if focus { TEXT } else { ACCENT });
                        c.round(2., 2., w - 4., h - 4., w / 2. - 2., BG);
                    }
                    c.round(5., 5., w - 10., h - 10., w / 2. - 5., if i == 0 { LINE } else { COLLARS[i].1 });
                    if i == 0 {
                        c.round(6., 6., w - 12., h - 12., w / 2. - 6., CARD);
                        c.text("✕", self.font, TEXT, (0, 0, iw, ih), DT_CENTER);
                    }
                }
                SIZE_ID..SOUND => {
                    let i = id - SIZE_ID;
                    frame(s.size == i, 10.);
                    label(SIZES[i].0, s.size == i, (0, 0, iw, ih));
                }
                BUILD => {
                    frame(false, 10.);
                    label("Armar casa", true, (0, 0, iw, ih));
                }
                PAGE.. => {
                    let picked = id - PAGE == self.page.get();
                    frame(picked, 10.);
                    label(PAGES[id - PAGE], picked, (0, 0, iw, ih));
                }
                WHO.. => {
                    let picked = id - WHO == who;
                    frame(picked, 10.);
                    label(&s.called(id - WHO), picked, (4, 0, iw - 8, ih));
                }
                _ => {
                    let name = SWITCHES.iter().chain(&THINGS).find(|w| w.0 == id).map_or("Segundo gato", |w| w.1);
                    let on = is_on(&s, id);
                    frame(false, 10.);
                    c.text(name, self.font, TEXT, (12, 0, iw - 64, ih), DT_LEFT);
                    c.round(w - 48., h / 2. - 10., 36., 20., 10., if on { ACCENT } else { MUTED });
                    c.round(w - if on { 29. } else { 45. }, h / 2. - 7., 14., 14., 7., CARD);
                }
            }
            c.show(d.hDC, 0, 0);
        }
    }

    /// `force`: aunque el cuadro no haya cambiado, porque Windows pide repintar.
    unsafe fn draw_preview(&self, to: HDC, force: bool) {
        unsafe {
            let px = |v: i32| (v as f32 * self.scale).round() as i32;
            let mut t = self.start.elapsed().as_secs_f32() % SHOW.iter().map(|s| s.2).sum::<f32>();
            let (anim, dir) = SHOW.iter().find(|s| { t -= s.2; t < 0. }).map_or((Anim::Sit, 3), |s| (s.0, s.1));
            let (count, secs) = anim.timing();
            // `t` es lo que falta para acabar el paso, en negativo
            let f = (t.rem_euclid(secs) / secs * count as f32) as u32 % count;
            let s = settings::get();
            let pet = &s.pets[self.who.get()];
            let corner = pet.tastes.favorite().filter(|_| s.house);
            let (now, frame) = ((pet.look, s.grown(self.who.get()), corner), (anim, dir, f));
            let last = self.drawn.replace(Some((now, frame)));
            if !force && last == Some((now, frame)) { return }

            let n = px(PREVIEW.2);
            let Some(c) = Canvas::new(n, n, self.scale) else { return };
            let mut frames = self.frames.borrow_mut();
            if last.is_some_and(|l| l.0 != now) { frames.clear() }
            if !frames.fill(frame, c.pixels()) {
                let w = PREVIEW.2 as f32;
                c.round(0., 0., w, w, 20., LINE);
                c.round(1., 1., w - 2., w - 2., 19., [0.98, 0.86, 0.89]);
                c.sprite(&draw::render(n as usize, &now.0, now.1, anim, dir, f), n, 0, px(8));
                if let Some(p) = corner {
                    let article = if matches!(p, Piece::Post | Piece::Frame) { "el" } else { "la" };
                    c.text(&format!("Su rincón: {article} {}", house::name(p).to_lowercase()), self.font, ACCENT, (0, 6, PREVIEW.2, 22), DT_CENTER);
                }
                frames.keep(frame, n as usize, c.pixels());
            }
            c.show(to, px(PREVIEW.0), px(PREVIEW.1));
        }
    }

    unsafe fn paint(&self, hwnd: HWND) {
        unsafe {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let dc = BeginPaint(hwnd, &mut ps);
            let mut r: RECT = std::mem::zeroed();
            GetClientRect(hwnd, &mut r);
            if let Some(c) = Canvas::new(r.right, r.bottom, self.scale) {
                let (s, who) = (settings::get(), self.who.get());
                let head = |t: &str, x: i32, y: i32, w: i32| c.text(t, self.title, TEXT, (x, y, w, 24), DT_LEFT);
                let [x, y, w, h] = NAME_CARD.map(|v| v as f32);
                let writing = GetFocus() == GetDlgItem(hwnd, NAME_ID as i32);
                let b = if writing { 2. } else { 1. };
                c.round(x, y, w, h, 10., if writing { ACCENT } else { LINE });
                c.round(x + b, y + b, w - 2. * b, h - 2. * b, 10. - b, CARD);
                let [x, y, w, h] = NAME_CARD;
                c.text("Nombre", self.font, ACCENT, (x + 12, y, 58, h), DT_LEFT);
                c.text("✎", self.title, if writing { ACCENT } else { MUTED }, (x + w - 30, y, 20, h), DT_CENTER);
                c.text(&s.age(who), self.font, ACCENT, (20, 306, 260, 22), DT_CENTER);
                head("Tamaño", 20, 336, 260);
                c.text("Los cambios se guardan al momento.", self.font, TEXT, (20, 546, 260, 30), DT_CENTER);
                for (t, y) in HEADS[self.page.get()] { head(t, LEFT, *y, WIDE) }
                match self.page.get() {
                    0 => c.text(COLLARS[s.pets[who].look.collar].0, self.font, ACCENT, (LEFT + 60, 478, 200, 24), DT_LEFT),
                    1 => for (i, (_, y, name, _)) in BARS.iter().enumerate() {
                        let value = SendMessageW(self.sliders.get()[i], TBM_GETPOS, 0, 0);
                        c.text(&format!("{name}: {value} %"), self.font, if bar_on(&s, i) { TEXT } else { MUTED }, (LEFT + 12, *y, 110, 30), DT_LEFT);
                    },
                    _ => {
                        c.text("Arrástralos por el escritorio adonde quieras.", self.font, TEXT, (LEFT, 194, WIDE, 24), DT_LEFT);
                        c.text("Elige los pisos, los colores y qué va en cada cuarto.", self.font, TEXT, (LEFT + 176, 308, WIDE - 176, 30), DT_LEFT);
                    }
                }
                c.show(dc, 0, 0);
            }
            self.draw_preview(dc, true);
            EndPaint(hwnd, &ps);
        }
    }

    /// Pasa a la pestaña `page`.
    unsafe fn turn(&self, hwnd: HWND, page: usize) {
        self.page.set(page);
        unsafe {
            for (on, id, ..) in layout() { if let Some(on) = on { ShowWindow(GetDlgItem(hwnd, id as i32), if on == page { SW_SHOW } else { SW_HIDE }); } }
            for b in self.sliders.get() { ShowWindow(b, if page == 1 { SW_SHOW } else { SW_HIDE }); }
            RedrawWindow(hwnd, null(), null_mut(), RDW_INVALIDATE | RDW_ALLCHILDREN);
        }
    }

    /// `done`: soltó el tirador de la barra `i`. Solo entonces se guarda y se nota.
    unsafe fn slide(&self, hwnd: HWND, i: usize, done: bool) {
        unsafe {
            let px = |v: i32| (v as f32 * self.scale).round() as i32;
            let (slider, y) = (self.sliders.get()[i], BARS[i].1);
            InvalidateRect(hwnd, &RECT { left: px(LEFT + 12), top: px(y), right: px(LEFT + 122), bottom: px(y + 30) }, 0);
            InvalidateRect(slider, null(), 0);
            if !done { return }
            let value = SendMessageW(slider, TBM_GETPOS, 0, 0) as usize;
            // sin poder guardarlo, vale hasta cerrar
            let _ = settings::change(|s| *[&mut s.volume, &mut s.dot_size][i] = value);
            PostMessageW(self.cat as HWND, self.changed, 0, 0);
        }
    }

    unsafe fn draw_slider(&self, i: usize, dc: HDC) {
        unsafe {
            let slider = self.sliders.get()[i];
            let (mut all, mut bar, mut thumb): (RECT, RECT, RECT) = std::mem::zeroed();
            GetClientRect(slider, &mut all);
            SendMessageW(slider, TBM_GETCHANNELRECT, 0, &raw mut bar as isize);
            SendMessageW(slider, TBM_GETTHUMBRECT, 0, &raw mut thumb as isize);
            let Some(c) = Canvas::new(all.right, all.bottom, self.scale) else { return };
            let s = self.scale;
            let (left, right, x, y) = (bar.left as f32 / s, bar.right as f32 / s, (thumb.left + thumb.right) as f32 / 2. / s, c.h as f32 / 2. / s);
            let color = if bar_on(&settings::get(), i) { ACCENT } else { MUTED };
            c.round(left, y - 3., right - left, 6., 3., LINE);
            c.round(left, y - 3., x - left, 6., 3., color);
            c.round(x - 9., y - 9., 18., 18., 9., if GetFocus() == slider { TEXT } else { color });
            c.round(x - 6., y - 6., 12., 12., 6., CARD);
            c.show(dc, 0, 0);
        }
    }

    unsafe fn pick(&self, hwnd: HWND, id: usize) {
        let id = if id < SIZE_ID { id + self.who.get() * SECOND } else { id };
        let saved = settings::change(|s| choose(s, id));
        unsafe {
            SetWindowTextW(hwnd, if saved.is_ok() { w!("Personaliza tu gato") } else { w!("Personaliza tu gato (no se pudo guardar)") });
            PostMessageW(self.cat as HWND, self.changed, 0, 0);
        }
        if id == FRIEND { unsafe { self.show(hwnd, settings::get().friend as usize) } }
        refresh();
    }

    /// Pasa a personalizar el gato `who`; elegir el segundo cuando no hay lo trae.
    unsafe fn show(&self, hwnd: HWND, who: usize) {
        if who == 1 && !settings::get().friend { return unsafe { self.pick(hwnd, FRIEND) } }
        self.who.set(who);
        unsafe { SetDlgItemTextW(hwnd, NAME_ID as i32, wide(&settings::get().pets[who].name.text()).as_ptr()) };
        refresh();
    }

    unsafe fn rename(&self, hwnd: HWND) {
        let mut text = [0u16; NAME + 1];
        unsafe {
            let len = GetDlgItemTextW(hwnd, NAME_ID as i32, text.as_mut_ptr(), text.len() as i32) as usize;
            let name = Name::of(&String::from_utf16_lossy(&text[..len]));
            // sin poder guardarlo, vale hasta cerrar
            let _ = settings::change(|s| s.pets[self.who.get()].name = name);
            PostMessageW(self.cat as HWND, self.changed, 0, 0);
            InvalidateRect(GetDlgItem(hwnd, (WHO + self.who.get()) as i32), null(), 0);
        }
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        let Some(panel) = (GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const Panel).as_ref() else {
            return DefWindowProcW(hwnd, msg, wp, lp);
        };
        match msg {
            WM_DRAWITEM => panel.draw_button(&*(lp as *const DRAWITEMSTRUCT)),
            WM_PAINT => panel.paint(hwnd),
            WM_LOOK => {
                panel.set_icons(hwnd);
                for (i, b) in panel.sliders.get().into_iter().enumerate() {
                    EnableWindow(b, bar_on(&settings::get(), i) as i32);
                    InvalidateRect(b, null(), 0);
                }
            }
            WM_CTLCOLOREDIT => {
                SetTextColor(wp as HDC, colorref(TEXT));
                SetBkColor(wp as HDC, colorref(CARD));
                return GetStockObject(WHITE_BRUSH) as LRESULT;
            }
            // toda la tarjeta sirve para escribir, no solo el hueco del texto
            WM_LBUTTONDOWN if PtInRect(&panel.name_card(), POINT { x: lp as i16 as i32, y: (lp >> 16) as i16 as i32 }) != 0 => { SetFocus(GetDlgItem(hwnd, NAME_ID as i32)); }
            WM_HSCROLL => if let Some(i) = panel.sliders.get().iter().position(|b| *b == lp as HWND) { panel.slide(hwnd, i, wp as u32 & 0xffff == TB_ENDTRACK) },
            WM_NOTIFY if matches!((*(lp as *const NMHDR)).idFrom, VOLUME | DOT_SIZE) && (*(lp as *const NMHDR)).code == NM_CUSTOMDRAW => {
                let d = &*(lp as *const NMCUSTOMDRAW);
                if d.dwDrawStage == CDDS_PREPAINT { panel.draw_slider(d.hdr.idFrom - VOLUME, d.hdc) }
                return CDRF_SKIPDEFAULT as LRESULT;
            }
            WM_ERASEBKGND => return 1,
            WM_TIMER if IsIconic(hwnd) == 0 => {
                let dc = GetDC(hwnd);
                panel.draw_preview(dc, false);
                ReleaseDC(hwnd, dc);
            }
            WM_COMMAND => match wp & 0xffff {
                // Esc
                2 => { DestroyWindow(hwnd); }
                BUILD if wp >> 16 == BN_CLICKED as usize => { PostMessageW(panel.cat as HWND, crate::WM_MENU, crate::CMD_BUILD, 0); }
                id @ SKIN..=HOUSE if wp >> 16 == BN_CLICKED as usize => panel.pick(hwnd, id),
                id @ PAGE..VOLUME if wp >> 16 == BN_CLICKED as usize => panel.turn(hwnd, id - PAGE),
                id @ WHO..PAGE if wp >> 16 == BN_CLICKED as usize => panel.show(hwnd, id - WHO),
                NAME_ID if wp >> 16 == EN_CHANGE as usize => panel.rename(hwnd),
                NAME_ID if matches!((wp >> 16) as u32, EN_SETFOCUS | EN_KILLFOCUS) => { InvalidateRect(hwnd, &panel.name_card(), 0); }
                _ => {}
            },
            WM_DESTROY => PostQuitMessage(0),
            _ => return DefWindowProcW(hwnd, msg, wp, lp),
        }
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_option_can_be_chosen() {
        let mut s = settings::get();
        for (_, base, names) in choices() {
            for id in base..base + names.len() {
                choose(&mut s, id);
                assert!(is_on(&s, id), "{id}");
                if id >= SIZE_ID { continue }
                let first = s.pets[0];
                choose(&mut s, id + SECOND);
                assert!(is_on(&s, id + SECOND) && s.pets[0] == first, "{id} del segundo");
            }
        }
        let all: Vec<(usize, &str)> = SWITCHES.iter().chain(&THINGS).copied().chain([(FRIEND, "Segundo gato")]).collect();
        for &(id, name) in &all {
            let before: Vec<bool> = all.iter().map(|w| is_on(&s, w.0)).collect();
            choose(&mut s, id);
            let changed = all.iter().zip(&before).filter(|(w, b)| is_on(&s, w.0) != **b).count();
            assert_eq!((changed, is_on(&s, id)), (1, !before[all.iter().position(|w| w.0 == id).unwrap()]), "{name}");
        }
    }

    /// Cada opción sale una sola vez, dentro de la ventana y sin pisar a otra ni a los títulos de su pestaña.
    #[test]
    fn everything_has_its_place() {
        let all = layout();
        let apart = |a: &[i32; 4], b: &[i32; 4]| a[0] + a[2] <= b[0] || b[0] + b[2] <= a[0] || a[1] + a[3] <= b[1] || b[1] + b[3] <= a[1];
        for (i, a) in all.iter().enumerate() {
            let [x, y, w, h] = a.3;
            assert!(x >= 20 && y >= 16 && x + w <= WIDTH - 20 && y + h <= HEIGHT - 12, "{}", a.2);
            for b in &all[i + 1..] { assert!(a.1 != b.1 && (a.0.is_some() && b.0.is_some() && a.0 != b.0 || apart(&a.3, &b.3)), "{} y {}", a.2, b.2) }
            if a.0 == Some(1) { for (_, y, name, _) in BARS { assert!(apart(&a.3, &[LEFT, y, WIDE, 30]), "{} y {name}", a.2) } }
            for (t, y) in a.0.map_or(&[][..], |p| HEADS[p]) { assert!(apart(&a.3, &[LEFT, *y, WIDE, 24]), "{} y {t}", a.2) }
        }
        let shown = |id: usize| all.iter().any(|a| a.1 == id);
        assert!(choices().iter().all(|(_, base, names)| (*base..base + names.len()).all(shown)));
        assert!(SWITCHES.iter().chain(&THINGS).all(|s| shown(s.0)));
    }
}
