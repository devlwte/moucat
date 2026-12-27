//! Ventana de personalización, en su propio hilo para no frenar al gato.
use crate::{album::Album, bitmap_info, brain::{PRESENTS, Piece}, draw::{self, Anim}, house, lan, news, settings::{self, CELLS, CODE, COLUMNS, DOOR_ANY, DOOR_ASK, DOOR_NONE, DOTS, IN, KEEP_OUT, NAME, NOTE, Name, Note, SIZES, Settings}, skins::*};
use std::{cell::{Cell, RefCell}, ptr::{null, null_mut}, sync::atomic::{AtomicBool, AtomicIsize, Ordering::SeqCst}, time::Instant};
use windows_sys::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::LibraryLoader::GetModuleHandleW,
        UI::{Controls::*, Input::KeyboardAndMouse::{EnableWindow, GetFocus, SetFocus}, WindowsAndMessaging::*},
    },
    core::w,
};

pub const BG: Rgb = [1., 0.965, 0.95];
pub const CARD: Rgb = [1., 1., 1.];
pub const LINE: Rgb = [0.90, 0.82, 0.82];
pub const PICKED: Rgb = [1., 0.90, 0.94];
pub const ACCENT: Rgb = [0.80, 0.22, 0.45];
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
const LAN: usize = 515;
const NEWS: usize = 516;
/// Descarga la versión nueva; sin ella, dice cuál es esta.
const UPDATE: usize = 517;
const NAME_ID: usize = 600;
const PERSON_ID: usize = 601;
const WORLD_ID: usize = 602;
const CODE_ID: usize = 603;
const NOTE_ID: usize = 604;
/// Pestañas para elegir a qué gato se le cambia el aspecto y el nombre.
const WHO: usize = 700;
const PAGE: usize = 710;
const VOLUME: usize = 720;
const DOT_SIZE: usize = 721;
/// Sitios donde se coloca la gente del mundo.
const SPOT: usize = 800;
const DOOR: usize = 820;
const LEAVE: usize = 830;
/// Lo que se puede hacer con la persona elegida.
const LET_IN: usize = 840;
const BLOCK: usize = 841;
const VISIT: usize = 842;
const SEND_HOME: usize = 843;
const EXPEL: usize = 844;
/// Regalos para la persona elegida.
const GIVE: usize = 850;
const SEND: usize = GIVE + PRESENTS;
/// `windows-sys` no la trae.
const TBM_GETPOS: u32 = WM_USER;
/// Se suma a los identificadores de aspecto para referirse al segundo gato.
pub const SECOND: usize = 1000;

const WIDTH: i32 = 828;
const HEIGHT: i32 = 638;
/// Vista previa: x, y y lado, en unidades lógicas.
const PREVIEW: (i32, i32, i32) = (50, 56, 200);
/// Borde izquierdo y ancho de lo que cambia con cada pestaña.
const LEFT: i32 = 304;
const WIDE: i32 = 504;
/// Campos de texto: identificador, pestaña, título y lo que ocupa, y la tarjeta que lo rodea (x, y, ancho y alto).
/// El campo de Windows va dentro, sin su borde.
const FIELDS: [(usize, Option<usize>, &str, i32, [i32; 4]); 5] = [
    (NAME_ID, None, "Nombre", 58, [20, 266, 260, 36]),
    (PERSON_ID, Some(3), "Te llamas", 66, [LEFT, 126, 248, 36]),
    (WORLD_ID, Some(3), "Mundo", 58, [LEFT + 256, 126, 248, 36]),
    (CODE_ID, Some(3), "Código", 58, [LEFT, 168, 248, 36]),
    (NOTE_ID, Some(3), "Nota", 40, [LEFT, 530, 402, 36]),
];
const PAGES: [&str; 4] = ["Aspecto", "Comportamiento", "Cosas y casa", "Mundo"];
/// Títulos de cada pestaña y a qué altura van. El del collar lleva además su color.
const HEADS: [&[(&str, i32)]; 4] = [
    &[("Gatos", 62), ("Gatitas", 200), ("Accesorio", 338), ("Collar", 476)],
    &[("Sonido", 62), ("Con el puntero", 174), ("Contigo", 318), ("Con los días y las noches", 494)],
    &[("Juguetes y descanso", 62), ("Su casa", 246)],
    &[("Tu mundo", 62), ("Quién está", 248)],
];
/// Barras de Comportamiento: identificador, altura, nombre y extremos.
const BARS: [(usize, i32, &str, (usize, usize)); 2] = [(VOLUME, 126, "Volumen", (0, 100)), (DOT_SIZE, 272, "Puntito", DOTS)];
/// Lo que hace el gato de muestra: animación, dirección y segundos.
const SHOW: [(Anim, u8, f32); 8] = [(Anim::Sit, 3, 2.), (Anim::Type, 3, 1.44), (Anim::Dance, 3, 3.), (Anim::Walk, 1, 2.4), (Anim::Purr, 3, 2.4), (Anim::SwatBoth, 3, 0.56), (Anim::Sit, 3, 2.), (Anim::Walk, 7, 1.8)];

pub const SWITCHES: [(usize, &str); 10] = [
    (SOUND, "Sonidos"), (FREE, "Modo libre (no te sigue)"), (DOT, "Ocultar puntero (deja un puntito)"), (KEYS, "Teclear contigo"), (MUSIC, "Bailar con la música"), (REST, "Recordar descansos"),
    (CLIMB, "Subirse a las ventanas"), (NIGHT, "Gorrito de noche"), (LAN, "Mundo de tu red (visitas de otros gatos)"),
    (NEWS, "Avisar de versiones nuevas"),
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
    all.push((None, NEWS, "Avisar de versiones nuevas", [20, 466, 260, 30]));
    all.push((None, UPDATE, "Descargar la versión nueva", [20, 500, 260, 30]));
    for (i, name) in PAGES.iter().enumerate() { all.push((None, PAGE + i, name, [LEFT + 127 * i as i32, 16, 123, 30])) }
    for (i, s) in SKINS.iter().enumerate() {
        let (col, y) = if i < CATS { (i, 90) } else { (i - CATS, 228) };
        all.push((Some(0), SKIN + i, s.name, [LEFT + 84 * col as i32, y, 78, 102]));
    }
    for (i, name) in ACCESSORIES.iter().enumerate() { all.push((Some(0), ACCESSORY + i, name, [LEFT + 84 * i as i32, 366, 78, 102])) }
    for (i, (name, _)) in COLLARS.iter().enumerate() { all.push((Some(0), COLLAR + i, name, [LEFT + 48 * i as i32, 506, 40, 40])) }
    let rows = [(1, SOUND, 90), (1, FREE, 202), (1, DOT, 236), (1, KEYS, 346), (1, MUSIC, 380), (1, REST, 414), (1, CLIMB, 448), (1, NIGHT, 522), (1, GROW, 556),
        (2, BALL, 90), (2, BOWL, 124), (2, BED, 158), (2, HOUSE, 274), (3, LAN, 90)];
    for (page, id, y) in rows { all.push((Some(page), id, SWITCHES.iter().chain(&THINGS).find(|s| s.0 == id).unwrap().1, [LEFT, y, WIDE, 30])) }
    all.push((Some(2), BUILD, "Armar casa", [LEFT, 308, 164, 30]));
    for i in 0..CELLS { all.push((Some(3), SPOT + i, "", [LEFT + 102 * (i % COLUMNS) as i32, 276 + 60 * (i / COLUMNS) as i32, 96, 56])) }
    all.push((Some(3), LEAVE, "Crear mi mundo", [LEFT + 340, 171, 164, 30]));
    for (i, name) in ["Todos", "Con permiso", "Nadie"].into_iter().enumerate() { all.push((Some(3), DOOR + i, name, [LEFT + 128 + 127 * i as i32, 212, 122, 30])) }
    for (i, name) in ["Dejar entrar", "Bloquear", "Visitar", "Enviar a casa", "Sacar"].into_iter().enumerate() { all.push((Some(3), LET_IN + i, name, [LEFT + 102 * i as i32, 460, 96, 30])) }
    for (i, name) in crate::GIFT_NAMES.iter().enumerate() { all.push((Some(3), GIVE + i, name, [LEFT + 102 * (i + 1) as i32, 494, 96, 30])) }
    all.push((Some(3), SEND, "Enviar nota", [LEFT + 408, 533, 96, 30]));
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
        LAN => s.lan.on,
        NEWS => s.news,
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
        LAN => s.lan.on = !s.lan.on,
        NEWS => s.news = !s.news,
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
    /// Cambia con el tamaño de la ventana: todo se agranda o encoge a la vez.
    scale: Cell<f32>,
    /// Esquina de lo dibujado; lo que sobra de la ventana queda a los lados.
    origin: Cell<(i32, i32)>,
    /// La normal y la de los títulos.
    fonts: RefCell<[Font; 2]>,
    /// La están moviendo o estirando.
    moving: Cell<bool>,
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
    /// Persona elegida en la cuadrícula.
    picked: Cell<u64>,
}

/// Abre la ventana o trae al frente la que ya está. Cada cambio envía `changed` a `cat`.
pub fn open(cat: HWND, changed: u32) {
    let w = OPEN.load(SeqCst);
    if w != 0 {
        unsafe {
            if IsIconic(w as HWND) != 0 { ShowWindow(w as HWND, SW_RESTORE); }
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
        let panel = Panel { cat, changed, scale: Cell::new(0.), origin: Cell::new((0, 0)), fonts: RefCell::new(fonts(1.)), moving: Cell::new(false), start: Instant::now(), frames: RefCell::new(Album::new()), drawn: Cell::new(None), icons: Cell::new(None), who: Cell::new(0), page: Cell::new(0), sliders: Cell::new([null_mut(); 2]), picked: Cell::new(0) };

        let class = WNDCLASSW {
            lpfnWndProc: Some(wndproc), hInstance: inst, lpszClassName: w!("MoucatPanel"),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            // el icono 1 lo incrusta build.rs; se ve en la barra de tareas y en Alt+Tab
            hIcon: LoadIconW(inst, 1 as _), ..std::mem::zeroed()
        };
        RegisterClassW(&class);
        let (at, maximized) = settings::get().panel.unwrap_or_else(|| {
            let (room, (w, h)) = (crate::work_area(POINT { x: 0, y: 0 }), outer(crate::dpi()));
            ([(room.left + room.right - w) / 2, (room.top + room.bottom - h) / 2, w, h], false)
        });
        let [x, y, w, h] = on_screen(at);
        let hwnd = CreateWindowExW(0, w!("MoucatPanel"), w!("Personaliza tu gato"), STYLE, x, y, w, h, null_mut(), null_mut(), inst, null());
        if hwnd.is_null() { return }
        // `panel` vive hasta que termina el bucle, después de destruirse la ventana
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, &raw const panel as isize);

        // su sitio lo pone `Panel::fit`
        for (_, id, name, _) in layout() {
            CreateWindowExW(0, w!("BUTTON"), wide(name).as_ptr(), WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_OWNERDRAW as u32, 0, 0, 0, 0, hwnd, id as HMENU, inst, null());
        }
        for (id, ..) in FIELDS {
            let edit = CreateWindowExW(0, w!("EDIT"), null(), WS_CHILD | WS_VISIBLE | WS_TABSTOP | ES_AUTOHSCROLL as u32, 0, 0, 0, 0, hwnd, id as HMENU, inst, null());
            // el código admite algún espacio de más al pegarlo
            SendMessageW(edit, EM_SETLIMITTEXT, match id { CODE_ID => CODE + 4, NOTE_ID => NOTE, _ => NAME }, 0);
        }
        SetDlgItemTextW(hwnd, NAME_ID as i32, wide(&settings::get().pets[0].name.text()).as_ptr());
        panel.fill_lan(hwnd);
        InitCommonControlsEx(&INITCOMMONCONTROLSEX { dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32, dwICC: ICC_BAR_CLASSES });
        let s = settings::get();
        let values = [s.volume, s.dot_size];
        panel.sliders.set(std::array::from_fn(|i| {
            let (id, _, name, (min, max)) = BARS[i];
            let slider = CreateWindowExW(0, TRACKBAR_CLASSW, wide(name).as_ptr(), WS_CHILD | WS_TABSTOP | TBS_NOTICKS, 0, 0, 0, 0, hwnd, id as HMENU, inst, null());
            SendMessageW(slider, TBM_SETRANGE, 0, (max << 16 | min) as isize);
            SendMessageW(slider, TBM_SETLINESIZE, 0, ((max - min) / 100) as isize);
            SendMessageW(slider, TBM_SETPAGESIZE, 0, ((max - min) / 10) as isize);
            SendMessageW(slider, TBM_SETPOS, 1, values[i] as isize);
            slider
        }));
        panel.fit(hwnd);
        panel.turn(hwnd, 0);

        SendMessageW(hwnd, WM_LOOK, 0, 0);
        ShowWindow(hwnd, if maximized { SW_SHOWMAXIMIZED } else { SW_SHOW });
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

const STYLE: u32 = WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN;
/// Lo más pequeña que se deja hacer, respecto a la escala de Windows.
const SMALLEST: f32 = 0.7;

fn fonts(scale: f32) -> [Font; 2] { unsafe { [Font::new(13, FW_NORMAL as i32, scale), Font::new(16, FW_SEMIBOLD as i32, scale)] } }

/// Tamaño de la ventana, con sus bordes, para que lo de dentro quede a esa escala.
unsafe fn outer(scale: f32) -> (i32, i32) {
    let px = |v: i32| (v as f32 * scale).round() as i32;
    let mut r = RECT { left: 0, top: 0, right: px(WIDTH), bottom: px(HEIGHT) };
    unsafe { AdjustWindowRectEx(&mut r, STYLE, 0, 0) };
    (r.right - r.left, r.bottom - r.top)
}

/// Mete la ventana entera en el monitor que le quede más cerca, sin tapar la barra de tareas.
unsafe fn on_screen([x, y, w, h]: [i32; 4]) -> [i32; 4] {
    unsafe {
        let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..std::mem::zeroed() };
        GetMonitorInfoW(MonitorFromRect(&RECT { left: x, top: y, right: x.saturating_add(w), bottom: y.saturating_add(h) }, MONITOR_DEFAULTTONEAREST), &mut mi);
        // Windows deja un borde invisible a los lados y abajo: una ventana pegada al lado de la pantalla lo tiene fuera
        inside([x, y, w, h], mi.rcWork, GetSystemMetrics(SM_CXSIZEFRAME) + GetSystemMetrics(SM_CXPADDEDBORDER))
    }
}

fn inside([x, y, w, h]: [i32; 4], room: RECT, edge: i32) -> [i32; 4] {
    let (left, right, bottom) = (room.left - edge, room.right + edge, room.bottom + edge);
    let (w, h) = (w.min(right - left), h.min(bottom - room.top));
    [x.clamp(left, right - w), y.clamp(room.top, bottom - h), w, h]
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
        let span = |from: f32, long: f32, top: i32| (((from - 1.) * s) as i32).clamp(0, top)..(((from + long + 1.) * s) as i32 + 1).clamp(0, top);
        let all = unsafe { self.pixels() };
        for (ix, iy) in span(y, h, self.h).flat_map(|iy| span(x, w, self.w).map(move |ix| (ix, iy))) {
            let p = &mut all[(iy * self.w + ix) as usize];
            let (px, py) = ((ix as f32 + 0.5) / s, (iy as f32 + 0.5) / s);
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
    fn font(&self) -> HFONT { self.fonts.borrow()[0].0 }

    fn title(&self) -> HFONT { self.fonts.borrow()[1].0 }

    /// Ajusta lo de dentro al tamaño de la ventana.
    unsafe fn fit(&self, hwnd: HWND) {
        unsafe {
            let mut r = std::mem::zeroed();
            GetClientRect(hwnd, &mut r);
            let scale = (r.right as f32 / WIDTH as f32).min(r.bottom as f32 / HEIGHT as f32);
            if scale <= 0. { return }
            self.origin.set(((r.right - (WIDTH as f32 * scale) as i32) / 2, (r.bottom - (HEIGHT as f32 * scale) as i32) / 2));
            // los campos dejan de usar las anteriores antes de que se borren
            let old = (self.scale.replace(scale) != scale).then(|| {
                // los cuadros guardados son del tamaño anterior
                self.frames.borrow_mut().clear();
                self.fonts.replace(fonts(scale))
            });
            let put = |w: HWND, at: [i32; 4]| { let r = self.card(at); MoveWindow(w, r.left, r.top, r.right - r.left, r.bottom - r.top, 0); };
            for (_, id, _, at) in layout() { put(GetDlgItem(hwnd, id as i32), at) }
            for (id, _, _, label, [x, y, w, _]) in FIELDS {
                let edit = GetDlgItem(hwnd, id as i32);
                put(edit, [x + 12 + label, y + 7, w - label - 46, 22]);
                SendMessageW(edit, WM_SETFONT, self.title() as usize, 0);
            }
            for (w, (_, y, ..)) in self.sliders.get().into_iter().zip(BARS) { put(w, [LEFT + 122, y, WIDE - 122, 30]) }
            drop(old);
            RedrawWindow(hwnd, null(), null_mut(), RDW_INVALIDATE | RDW_ALLCHILDREN);
        }
    }

    /// Recuerda dónde está la ventana y, si algo quedó fuera de la pantalla, la mete.
    unsafe fn settle(&self, hwnd: HWND) {
        unsafe {
            if self.moving.get() || IsIconic(hwnd) != 0 { return }
            let old = settings::get().panel;
            let mut r = std::mem::zeroed();
            GetWindowRect(hwnd, &mut r);
            let here = [r.left, r.top, r.right - r.left, r.bottom - r.top];
            let max = IsZoomed(hwnd) != 0;
            let at = if max {
                // el tamaño de antes de maximizarla, en el monitor donde está ahora
                let [x, y, w, h] = old.map_or_else(|| { let (w, h) = outer(crate::dpi()); [i32::MAX, 0, w, h] }, |o| o.0);
                let there = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
                let same = x < i32::MAX && MonitorFromRect(&RECT { left: x, top: y, right: x + w, bottom: y + h }, MONITOR_DEFAULTTONEAREST) == there;
                if same { [x, y, w, h] } else { on_screen([(r.left + r.right - w) / 2, (r.top + r.bottom - h) / 2, w, h]) }
            } else { on_screen(here) };
            if !max && at != here { SetWindowPos(hwnd, null_mut(), at[0], at[1], at[2], at[3], SWP_NOZORDER | SWP_NOACTIVATE); }
            // sin poder guardarlo, vale hasta cerrar
            if old != Some((at, max)) { let _ = settings::change(|s| s.panel = Some((at, max))); }
        }
    }

    /// Los campos que se ven ahora y sus tarjetas en píxeles.
    fn fields(&self) -> impl Iterator<Item = (usize, RECT)> { FIELDS.into_iter().filter(|f| f.1.is_none_or(|p| p == self.page.get())).map(|f| (f.0, self.card(f.4))) }

    /// Nombre de la persona, del mundo y su código; vacíos hasta que se conecta por primera vez.
    unsafe fn fill_lan(&self, hwnd: HWND) {
        let l = settings::get().lan;
        for (id, text) in [(PERSON_ID, l.name.text()), (WORLD_ID, l.world.name.text()), (CODE_ID, l.code_text())] {
            unsafe {
                let edit = GetDlgItem(hwnd, id as i32);
                // no se toca lo que se está escribiendo
                if GetFocus() != edit && field(hwnd, id) != text { SetWindowTextW(edit, wide(&text).as_ptr()); }
            }
        }
    }

    fn card(&self, [x, y, w, h]: [i32; 4]) -> RECT {
        let px = |v: i32| (v as f32 * self.scale.get()).round() as i32;
        let (left, top) = self.origin.get();
        RECT { left: left + px(x), top: top + px(y), right: left + px(x + w), bottom: top + px(y + h) }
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
            let Some(c) = Canvas::new(d.rcItem.right, d.rcItem.bottom, self.scale.get()) else { return };
            let (w, h) = (c.w as f32 / self.scale.get(), c.h as f32 / self.scale.get());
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
            let label = |name: &str, picked: bool, at| c.text(name, self.font(), if picked { ACCENT } else { TEXT }, at, DT_CENTER);
            match id {
                SKIN..COLLAR => {
                    let picked = is_on(&s, id + who * SECOND);
                    let (look, name) = if id < ACCESSORY {
                        (Look::of(id - SKIN), SKINS[id - SKIN].name)
                    } else {
                        (Look { accessory: id - ACCESSORY, ..current }, ACCESSORIES[id - ACCESSORY])
                    };
                    frame(picked, 12.);
                    let n = (106. * self.scale.get()) as usize;
                    c.sprite(&draw::render(n, &look, 1., Anim::Sit, 3, 0), n as i32, c.w / 2 - n as i32 * 54 / 100, (-15. * self.scale.get()) as i32);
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
                        c.text("✕", self.font(), TEXT, (0, 0, iw, ih), DT_CENTER);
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
                UPDATE => {
                    let new = news::newer();
                    frame(new.is_some(), 10.);
                    let name = new.map_or(format!("Tienes la {}", news::text(news::ours())), |v| format!("Descargar la {}", news::text(v)));
                    c.text(&name, self.font(), if new.is_some() { ACCENT } else { MUTED }, (0, 0, iw, ih), DT_CENTER);
                }
                SPOT..DOOR => {
                    let Some((person, name)) = s.lan.world.grid[id - SPOT] else {
                        frame(false, 10.);
                        return c.show(d.hDC, 0, 0);
                    };
                    frame(self.picked.get() == person, 10.);
                    let now = lan::status();
                    let (seen, me) = (now.online.iter().find(|p| p.id == person), person == now.me);
                    let on = me || seen.is_some();
                    let title = if person == s.lan.world.home { format!("★ {}", name.text()) } else { name.text() };
                    c.text(&title, self.font(), if on { TEXT } else { MUTED }, (4, 2, iw - 8, 18), DT_CENTER | DT_END_ELLIPSIS);
                    let pet = if me { s.called(0) } else { seen.map(|p| p.pet.text()).filter(|p| !p.is_empty()).unwrap_or("Moucat".into()) };
                    // los corazones van primero para que un nombre largo no los corte
                    let pet = format!("{} {pet}", "♥".repeat(s.lan.friendship(person)));
                    if on { c.text(pet.trim(), self.font(), MUTED, (4, 18, iw - 8, 18), DT_CENTER | DT_END_ELLIPSIS) }
                    c.text(note(&s, &now, person), self.font(), if on { ACCENT } else { MUTED }, (4, 35, iw - 8, 18), DT_CENTER);
                }
                DOOR..=SEND => {
                    let person = self.picked.get();
                    let picked = match id {
                        LET_IN => person != 0 && s.lan.known(person) == IN,
                        BLOCK => s.lan.known(person) == KEEP_OUT,
                        DOOR..LEAVE => s.lan.door == id - DOOR,
                        _ => false,
                    };
                    frame(picked, 10.);
                    let name = match id {
                        VISIT if visits(&lan::status(), person) => "Que vuelva",
                        EXPEL if readmits(&s, person) => "Readmitir",
                        _ => layout().into_iter().find(|b| b.1 == id).map_or("", |b| b.2),
                    };
                    let on = d.itemState & ODS_DISABLED == 0;
                    c.text(name, self.font(), if !on { MUTED } else if picked || id >= LEAVE { ACCENT } else { TEXT }, (0, 0, iw, ih), DT_CENTER);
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
                    c.text(name, self.font(), TEXT, (12, 0, iw - 64, ih), DT_LEFT);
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
            let px = |v: i32| (v as f32 * self.scale.get()).round() as i32;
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
            let Some(c) = Canvas::new(n, n, self.scale.get()) else { return };
            let mut frames = self.frames.borrow_mut();
            if last.is_some_and(|l| l.0 != now) { frames.clear() }
            if !frames.fill(frame, c.pixels()) {
                let w = PREVIEW.2 as f32;
                c.round(0., 0., w, w, 20., LINE);
                c.round(1., 1., w - 2., w - 2., 19., [0.98, 0.86, 0.89]);
                c.sprite(&draw::render(n as usize, &now.0, now.1, anim, dir, f), n, 0, px(8));
                if let Some(p) = corner {
                    let article = if matches!(p, Piece::Post | Piece::Frame) { "el" } else { "la" };
                    c.text(&format!("Su rincón: {article} {}", house::name(p).to_lowercase()), self.font(), ACCENT, (0, 6, PREVIEW.2, 22), DT_CENTER);
                }
                frames.keep(frame, n as usize, c.pixels());
            }
            let (left, top) = self.origin.get();
            c.show(to, left + px(PREVIEW.0), top + px(PREVIEW.1));
        }
    }

    unsafe fn paint(&self, hwnd: HWND) {
        unsafe {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let dc = BeginPaint(hwnd, &mut ps);
            let mut r: RECT = std::mem::zeroed();
            GetClientRect(hwnd, &mut r);
            let inner = self.card([0, 0, WIDTH, HEIGHT]);
            if let Some(c) = Canvas::new(inner.right - inner.left, inner.bottom - inner.top, self.scale.get()) {
                let (s, who) = (settings::get(), self.who.get());
                let head = |t: &str, x: i32, y: i32, w: i32| c.text(t, self.title(), TEXT, (x, y, w, 24), DT_LEFT);
                for (id, page, name, label, card) in FIELDS {
                    if page.is_some_and(|p| p != self.page.get()) { continue }
                    let [x, y, w, h] = card.map(|v| v as f32);
                    let writing = GetFocus() == GetDlgItem(hwnd, id as i32);
                    let b = if writing { 2. } else { 1. };
                    c.round(x, y, w, h, 10., if writing { ACCENT } else { LINE });
                    c.round(x + b, y + b, w - 2. * b, h - 2. * b, 10. - b, CARD);
                    let [x, y, w, h] = card;
                    c.text(name, self.font(), ACCENT, (x + 12, y, label, h), DT_LEFT);
                    c.text("✎", self.title(), if writing { ACCENT } else { MUTED }, (x + w - 30, y, 20, h), DT_CENTER);
                }
                c.text(&s.age(who), self.font(), ACCENT, (20, 306, 260, 22), DT_CENTER);
                head("Tamaño", 20, 336, 260);
                c.text("Pregunta a GitHub una vez al día.", self.font(), TEXT, (20, 532, 260, 24), DT_CENTER);
                c.text("Los cambios se guardan al momento.", self.font(), TEXT, (20, HEIGHT - 52, 260, 30), DT_CENTER);
                for (t, y) in HEADS[self.page.get()] { head(t, LEFT, *y, WIDE) }
                match self.page.get() {
                    0 => c.text(COLLARS[s.pets[who].look.collar].0, self.font(), ACCENT, (LEFT + 60, 478, 200, 24), DT_LEFT),
                    1 => for (i, (_, y, name, _)) in BARS.iter().enumerate() {
                        let value = SendMessageW(self.sliders.get()[i], TBM_GETPOS, 0, 0);
                        c.text(&format!("{name}: {value} %"), self.font(), if bar_on(&s, i) { TEXT } else { MUTED }, (LEFT + 12, *y, 110, 30), DT_LEFT);
                    },
                    2 => {
                        c.text("Arrástralos por el escritorio adonde quieras.", self.font(), TEXT, (LEFT, 194, WIDE, 24), DT_LEFT);
                        c.text("Elige los pisos, los colores y qué va en cada cuarto.", self.font(), TEXT, (LEFT + 176, 308, WIDE - 176, 30), DT_LEFT);
                    }
                    _ => {
                        let now = lan::status();
                        c.text("Quién puede entrar", self.font(), TEXT, (LEFT, 212, 124, 30), DT_LEFT);
                        c.text("Regalarle", self.font(), TEXT, (LEFT, 494, 96, 30), DT_LEFT);
                        c.text(&situation(&s, &now, self.picked.get(), !field(hwnd, NOTE_ID).is_empty()), self.font(), ACCENT, (LEFT, 572, WIDE, 24), DT_LEFT);
                        let waiting = s.lan.pending(self.picked.get());
                        let hint = if let Some(text) = errand(&s, &now, self.picked.get()) { text } else if waiting > 0 { "Tu regalo está en camino. Si no está conectado, le llegará cuando se conecte." } else if s.lan.world.home == now.me && now.me != 0 { "Eres el padre (★): comparte el código. Para mover a alguien, elígelo y pulsa un hueco." } else { "Para entrar en el mundo de otra persona, escribe aquí el código que te dé." };
                        c.text(hint, self.font(), TEXT, (LEFT, 596, WIDE, 24), DT_LEFT);
                    }
                }
                c.show(dc, inner.left, inner.top);
            }
            self.draw_preview(dc, true);
            ExcludeClipRect(dc, inner.left, inner.top, inner.right, inner.bottom);
            let brush = CreateSolidBrush(colorref(BG));
            FillRect(dc, &r, brush);
            DeleteObject(brush);
            EndPaint(hwnd, &ps);
        }
    }

    /// Pasa a la pestaña `page`.
    unsafe fn turn(&self, hwnd: HWND, page: usize) {
        self.page.set(page);
        unsafe {
            for (on, id, ..) in layout() { if let Some(on) = on { ShowWindow(GetDlgItem(hwnd, id as i32), if on == page { SW_SHOW } else { SW_HIDE }); } }
            for (id, on, ..) in FIELDS { if let Some(on) = on { ShowWindow(GetDlgItem(hwnd, id as i32), if on == page { SW_SHOW } else { SW_HIDE }); } }
            for b in self.sliders.get() { ShowWindow(b, if page == 1 { SW_SHOW } else { SW_HIDE }); }
            RedrawWindow(hwnd, null(), null_mut(), RDW_INVALIDATE | RDW_ALLCHILDREN);
        }
    }

    /// `done`: soltó el tirador de la barra `i`. Solo entonces se guarda y se nota.
    unsafe fn slide(&self, hwnd: HWND, i: usize, done: bool) {
        unsafe {
            let (slider, y) = (self.sliders.get()[i], BARS[i].1);
            InvalidateRect(hwnd, &self.card([LEFT + 12, y, 110, 30]), 0);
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
            let Some(c) = Canvas::new(all.right, all.bottom, self.scale.get()) else { return };
            let s = self.scale.get();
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

    /// Clic en un sitio de la cuadrícula: elige a quien está o, si es el padre, mueve ahí a la persona elegida.
    unsafe fn spot(&self, hwnd: HWND, cell: usize) {
        match settings::get().lan.world.grid[cell] {
            Some((id, _)) => self.picked.set(if self.picked.get() == id { 0 } else { id }),
            None if rules(&settings::get()) => unsafe { self.change(|l| l.arrange(|w| if let Some(from) = w.cell(self.picked.get()) { w.grid.swap(from, cell) })) },
            None => {}
        }
        unsafe { SendMessageW(hwnd, WM_LOOK, 0, 0) };
        refresh();
    }

    unsafe fn change(&self, f: impl FnOnce(&mut settings::Lan)) {
        // sin poder guardarlo, vale hasta cerrar
        let _ = settings::change(|s| f(&mut s.lan));
        unsafe { PostMessageW(self.cat as HWND, self.changed, 0, 0) };
        refresh();
    }

    /// Un botón de la pestaña Mundo.
    unsafe fn act(&self, hwnd: HWND, id: usize) {
        let person = self.picked.get();
        let ask = |text: &str| unsafe { MessageBoxW(hwnd, wide(text).as_ptr(), w!("Moucat"), MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2) } == IDYES;
        let tell = |cmd: usize| unsafe { PostMessageW(self.cat as HWND, crate::WM_MENU, cmd, person as isize); };
        let name = settings::get().lan.world.person(person).unwrap_or_default();
        unsafe {
            match id {
                DOOR..LEAVE => self.change(|l| l.door = id - DOOR),
                LEAVE => if ask("¿Salir de este mundo y crear el tuyo, con otro código?") { self.change(|l| l.leave()) },
                LET_IN => self.change(|l| l.judge(person, IN)),
                BLOCK => self.change(|l| l.judge(person, KEEP_OUT)),
                VISIT => tell(if visits(&lan::status(), person) { crate::CMD_CALL } else { crate::CMD_VISIT }),
                SEND_HOME => tell(crate::CMD_DISMISS),
                GIVE..SEND => self.change(|l| l.give(person, id - GIVE, lan::clock())),
                SEND => {
                    let note = Note::of(&field(hwnd, NOTE_ID));
                    self.change(|l| l.write(person, note, lan::clock()));
                    SetDlgItemTextW(hwnd, NOTE_ID as i32, w!(""));
                }
                _ if readmits(&settings::get(), person) => self.readmit(hwnd),
                _ => if ask(&format!("¿Sacar a {name} de tu mundo? No podrá entrar hasta que lo readmitas.")) {
                    self.change(|l| l.expel(person));
                    self.picked.set(0);
                },
            }
        }
    }

    /// Menú con las personas que se sacó del mundo.
    unsafe fn readmit(&self, hwnd: HWND) {
        unsafe {
            let people: Vec<_> = settings::get().lan.expelled().collect();
            let menu = CreatePopupMenu();
            // un `&` suelto subrayaría la letra siguiente
            for (i, (_, name)) in people.iter().enumerate() { AppendMenuW(menu, MF_STRING, i + 1, wide(&name.replace('&', "&&")).as_ptr()); }
            let mut r = std::mem::zeroed();
            GetWindowRect(GetDlgItem(hwnd, EXPEL as i32), &mut r);
            let i = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_NONOTIFY, r.left, r.bottom, 0, hwnd, null());
            DestroyMenu(menu);
            if let Some((id, _)) = people.get((i as usize).wrapping_sub(1)) { self.change(|l| l.readmit(*id)) }
        }
    }

    /// Escribió su nombre, el del mundo o un código.
    unsafe fn typed(&self, hwnd: HWND, id: usize) {
        unsafe {
            // al rellenarlos el programa también avisan
            if GetFocus() != GetDlgItem(hwnd, id as i32) || lan::status().me == 0 { return }
            let text = field(hwnd, id);
            let mut done = true;
            let _ = settings::change(|s| match id {
                CODE_ID => done = s.lan.join(&text),
                WORLD_ID => s.lan.arrange(|w| w.name = Name::of(&text)),
                // vacío no serviría para saber quién es
                _ => if Name::of(&text).text().is_empty() { done = false } else { s.lan.name = Name::of(&text) },
            });
            if done { PostMessageW(self.cat as HWND, self.changed, 0, 0); }
        }
    }

    unsafe fn rename(&self, hwnd: HWND) {
        unsafe {
            let name = Name::of(&field(hwnd, NAME_ID));
            // sin poder guardarlo, vale hasta cerrar
            let _ = settings::change(|s| s.pets[self.who.get()].name = name);
            PostMessageW(self.cat as HWND, self.changed, 0, 0);
            InvalidateRect(GetDlgItem(hwnd, (WHO + self.who.get()) as i32), null(), 0);
        }
    }
}

/// Lo escrito en un campo.
unsafe fn field(hwnd: HWND, id: usize) -> String {
    let mut text = [0u16; NOTE + 1];
    let len = unsafe { GetDlgItemTextW(hwnd, id as i32, text.as_mut_ptr(), text.len() as i32) } as usize;
    String::from_utf16_lossy(&text[..len])
}

/// Este equipo es el padre de su mundo.
fn rules(s: &Settings) -> bool { s.lan.world.home != 0 && s.lan.world.home == lan::status().me }

/// Sin nadie elegido, el botón de sacar sirve para lo contrario.
fn readmits(s: &Settings, picked: u64) -> bool { rules(s) && s.lan.world.cell(picked).is_none() && s.lan.expelled().next().is_some() }

/// Un gato de aquí está con esa persona.
fn visits(now: &lan::Status, person: u64) -> bool { now.cats.contains(&Some(person)) }

/// Qué pasa con una persona, en dos palabras.
fn note(s: &Settings, now: &lan::Status, person: u64) -> &'static str {
    let seen = now.online.iter().find(|p| p.id == person);
    match s.lan.known(person) {
        _ if person == now.me => "Tú",
        KEEP_OUT => "Bloqueado",
        _ if seen.is_none() => "Sin conexión",
        _ if now.guests.contains(&person) => "Te visita",
        _ if visits(now, person) => "Tu gato, allí",
        0 if s.lan.door == DOOR_ASK => "¿Entra?",
        _ if seen.is_some_and(|p| p.open) => "Te recibe",
        IN if s.lan.door != DOOR_NONE => "Puede entrar",
        0 if s.lan.door == DOOR_ANY => "Puede entrar",
        _ => "No recibe",
    }
}

/// Cómo va el mundo, en una frase. `note`: hay una nota escrita.
fn situation(s: &Settings, now: &lan::Status, picked: u64, note: bool) -> String {
    if let Some(text) = bond(s, now, picked) { return text }
    if note && now.me != 0 && s.lan.world.grid.iter().flatten().count() > 1 { return "Elige en la cuadrícula a quién mandarle la nota.".into() }
    news(s, now).into()
}

fn news(s: &Settings, now: &lan::Status) -> &'static str {
    let w = &s.lan.world;
    if !s.lan.on { return "Apagado: tu gato no recibe visitas ni sale de este equipo." }
    if now.blocked { return "Windows no deja usar la red. Se volverá a intentar." }
    if now.me == 0 { return "No se pudo entrar en la red." }
    if w.home == 0 { return "Buscando el mundo de ese código. El equipo de quien lo creó tiene que estar encendido." }
    if w.cell(now.me).is_none() { return "Ya no estás en este mundo. Puedes crear el tuyo." }
    if w.grid.iter().flatten().count() == 1 { return "Aún no hay nadie más. Si Windows pregunta, permite las redes privadas." }
    match now.cats { [Some(_), Some(_)] => return "Tus dos gatos están de visita.", [None, None] => {} _ => return "Tu gato está de visita." }
    if s.lan.door != DOOR_ANY && s.lan.door != DOOR_NONE && now.online.iter().any(|p| s.lan.known(p.id) == 0 && w.cell(p.id).is_some()) { return "Hay gente esperando tu permiso: elígela y pulsa «Dejar entrar»." }
    if !s.free && !s.friend { return "Recibes visitas. Para que tu gato salga, enciende el modo libre." }
    if w.home != now.me && !now.online.iter().any(|p| p.id == w.home) { return "El padre no está: puedes seguir, pero nadie nuevo puede entrar." }
    "Elige a alguien para visitarlo o decidir si su gato entra."
}

/// Qué falta para que le llegue la nota a esa persona.
fn errand(s: &Settings, now: &lan::Status, person: u64) -> Option<&'static str> {
    s.lan.note_for(person)?;
    let seen = now.online.iter().find(|p| p.id == person);
    Some(if visits(now, person) { "Tu gato está allí y va a enseñarle la nota." }
        else if seen.is_none() { "Tu gato le llevará la nota cuando esa persona se conecte." }
        else if seen.is_some_and(|p| !p.open) { "Tu gato le llevará la nota cuando esa persona lo deje entrar." }
        else if !s.free && !s.friend { "Para que tu gato le lleve la nota, enciende el modo libre." }
        else { "Tu gato sale a llevarle la nota en cuanto esté libre." })
}

/// Cómo se llevan el gato de aquí y el de la persona elegida.
fn bond(s: &Settings, now: &lan::Status, picked: u64) -> Option<String> {
    let who = s.lan.world.person(picked).filter(|_| s.lan.on && picked != now.me)?;
    let pet = now.online.iter().find(|p| p.id == picked).map(|p| p.pet.text()).filter(|p| !p.is_empty()).unwrap_or(format!("el gato de {who}"));
    let bond = ["aún no han jugado", "ya se conocen", "son amigos", "son mejores amigos"][s.lan.friendship(picked)];
    let times = match s.lan.games(picked) { 0 => String::new(), 1 => ": han jugado 1 vez".into(), n => format!(": han jugado {n} veces") };
    let ours = if s.friend { "Tus gatos".into() } else { s.called(0) };
    Some(format!("{ours} y {pet} {bond}{times}."))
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
                panel.fill_lan(hwnd);
                let (s, now) = (settings::get(), lan::status());
                let (on, person) = (now.me != 0, panel.picked.get());
                let other = on && person != now.me && s.lan.world.cell(person).is_some();
                let open = now.online.iter().any(|p| p.id == person && p.open);
                let rules = rules(&s);
                let note = Note::of(&field(hwnd, NOTE_ID));
                let mut states = vec![(UPDATE, news::newer().is_some()), (NOTE_ID, on), (PERSON_ID, on), (WORLD_ID, rules), (CODE_ID, on), (LEAVE, on && !rules), (LET_IN, other), (BLOCK, other),
                    (VISIT, visits(&now, person) || other && open && (s.free && now.cats[0].is_none() || s.friend && now.cats[1].is_none())), (SEND_HOME, now.guests.contains(&person)), (EXPEL, other && rules || readmits(&s, person))];
                states.extend((DOOR..DOOR + 3).map(|id| (id, on)));
                states.extend((GIVE..SEND).map(|id| (id, other && s.lan.can_give(person))));
                states.push((SEND, other && note != Note::NONE && s.lan.can_write(person)));
                for (id, on) in states { EnableWindow(GetDlgItem(hwnd, id as i32), on as i32); }
                for (i, b) in panel.sliders.get().into_iter().enumerate() {
                    EnableWindow(b, bar_on(&settings::get(), i) as i32);
                    InvalidateRect(b, null(), 0);
                }
            }
            // un campo apagado pide sus colores como si fuera un texto fijo
            WM_CTLCOLOREDIT | WM_CTLCOLORSTATIC => {
                SetTextColor(wp as HDC, colorref(TEXT));
                SetBkColor(wp as HDC, colorref(CARD));
                return GetStockObject(WHITE_BRUSH) as LRESULT;
            }
            // toda la tarjeta sirve para escribir, no solo el hueco del texto
            WM_LBUTTONDOWN => {
                let at = POINT { x: lp as i16 as i32, y: (lp >> 16) as i16 as i32 };
                if let Some((id, _)) = panel.fields().find(|f| PtInRect(&f.1, at) != 0) { SetFocus(GetDlgItem(hwnd, id as i32)); }
            }
            WM_HSCROLL => if let Some(i) = panel.sliders.get().iter().position(|b| *b == lp as HWND) { panel.slide(hwnd, i, wp as u32 & 0xffff == TB_ENDTRACK) },
            WM_NOTIFY if matches!((*(lp as *const NMHDR)).idFrom, VOLUME | DOT_SIZE) && (*(lp as *const NMHDR)).code == NM_CUSTOMDRAW => {
                let d = &*(lp as *const NMCUSTOMDRAW);
                if d.dwDrawStage == CDDS_PREPAINT { panel.draw_slider(d.hdr.idFrom - VOLUME, d.hdc) }
                return CDRF_SKIPDEFAULT as LRESULT;
            }
            WM_ERASEBKGND => return 1,
            WM_SIZE if wp != SIZE_MINIMIZED as usize => panel.fit(hwnd),
            WM_GETMINMAXINFO => {
                let (w, h) = outer(crate::dpi() * SMALLEST);
                (*(lp as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: w, y: h };
            }
            WM_ENTERSIZEMOVE => panel.moving.set(true),
            WM_EXITSIZEMOVE => {
                panel.moving.set(false);
                panel.settle(hwnd);
            }
            WM_TIMER if IsIconic(hwnd) == 0 => {
                panel.settle(hwnd);
                let dc = GetDC(hwnd);
                panel.draw_preview(dc, false);
                ReleaseDC(hwnd, dc);
            }
            WM_COMMAND => match wp & 0xffff {
                // Esc
                2 => { DestroyWindow(hwnd); }
                BUILD if wp >> 16 == BN_CLICKED as usize => { PostMessageW(panel.cat as HWND, crate::WM_MENU, crate::CMD_BUILD, 0); }
                UPDATE if wp >> 16 == BN_CLICKED as usize => news::download(),
                id @ (SKIN..=HOUSE | LAN | NEWS) if wp >> 16 == BN_CLICKED as usize => panel.pick(hwnd, id),
                id @ DOOR..=SEND if wp >> 16 == BN_CLICKED as usize => panel.act(hwnd, id),
                id @ SPOT..DOOR if wp >> 16 == BN_CLICKED as usize => panel.spot(hwnd, id - SPOT),
                id @ PAGE..VOLUME if wp >> 16 == BN_CLICKED as usize => panel.turn(hwnd, id - PAGE),
                id @ WHO..PAGE if wp >> 16 == BN_CLICKED as usize => panel.show(hwnd, id - WHO),
                NAME_ID if wp >> 16 == EN_CHANGE as usize => panel.rename(hwnd),
                id @ PERSON_ID..=CODE_ID if wp >> 16 == EN_CHANGE as usize => panel.typed(hwnd, id),
                NOTE_ID if wp >> 16 == EN_CHANGE as usize => {
                    SendMessageW(hwnd, WM_LOOK, 0, 0);
                    InvalidateRect(hwnd, &panel.card([LEFT, 572, WIDE, 24]), 0);
                }
                id @ NAME_ID..=NOTE_ID if matches!((wp >> 16) as u32, EN_SETFOCUS | EN_KILLFOCUS) => {
                    if let Some((_, card)) = panel.fields().find(|f| f.0 == id) { InvalidateRect(hwnd, &card, 0); }
                    // un código a medias vuelve al que vale
                    if (wp >> 16) as u32 == EN_KILLFOCUS { panel.fill_lan(hwnd) }
                }
                _ => {}
            },
            WM_DESTROY => {
                panel.settle(hwnd);
                PostQuitMessage(0);
            }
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

    #[test]
    fn the_window_stays_on_screen() {
        // el monitor de la izquierda, con la barra de tareas abajo
        let room = RECT { left: -1920, top: 0, right: 0, bottom: 1040 };
        for (at, want) in [
            ([-1500, 100, 844, 677], [-1500, 100, 844, 677]),
            ([-2500, -300, 844, 677], [-1928, 0, 844, 677]),
            ([5000, 5000, 844, 677], [-836, 371, 844, 677]),
            ([-1000, 10, 4000, 3000], [-1928, 0, 1936, 1048]),
            // pegada a la mitad izquierda, como la deja Windows
            ([-1928, 0, 976, 1048], [-1928, 0, 976, 1048]),
        ] { assert_eq!(inside(at, room, 8), want) }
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
            for (_, page, name, _, card) in FIELDS { assert!(a.0.is_some() && page.is_some() && a.0 != page || apart(&a.3, &card), "{} y {name}", a.2) }
            for (t, y) in a.0.map_or(&[][..], |p| HEADS[p]) { assert!(apart(&a.3, &[LEFT, *y, WIDE, 24]), "{} y {t}", a.2) }
        }
        let shown = |id: usize| all.iter().any(|a| a.1 == id);
        assert!(choices().iter().all(|(_, base, names)| (*base..base + names.len()).all(shown)));
        assert!(SWITCHES.iter().chain(&THINGS).all(|s| shown(s.0)));
    }
}
