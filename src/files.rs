//! Averigua si se hizo clic en un archivo del Explorador o del escritorio, y dónde está el menú contextual.
//! Solo mira el tipo de elemento: nunca el nombre ni el contenido.
use std::sync::mpsc::{Sender, channel};
use windows::{
    Win32::{
        Foundation::HWND as Hwnd,
        System::{Com::*, Variant::*},
        UI::Accessibility::*,
    },
};
use windows_sys::{
    Win32::{Foundation::*, UI::WindowsAndMessaging::*},
    core::w,
};

/// Consulta en otro hilo, porque el Explorador puede tardar en contestar.
pub struct Finder(Sender<(POINT, usize)>);

impl Finder {
    /// Si hay un archivo en el punto, la ventana recibe `msg` con el número de clic en `wParam`.
    pub fn new(hwnd: HWND, msg: u32) -> Self {
        let (tx, rx) = channel::<(POINT, usize)>();
        let hwnd = hwnd as isize;
        std::thread::spawn(move || {
            let mut uia = None;
            for (p, id) in rx {
                if uia.is_none() { uia = connect().ok() }
                if let Some(u) = &uia && is_file(u, p).unwrap_or(false) {
                    unsafe { PostMessageW(hwnd as HWND, msg, id, 0) };
                }
            }
        });
        Finder(tx)
    }

    /// Fuera del Explorador y el escritorio no pregunta nada y devuelve `false`.
    pub fn ask(&self, p: POINT, id: usize) -> bool {
        let root = unsafe { GetAncestor(WindowFromPoint(p), GA_ROOT) };
        matches!(class_of(root).as_str(), "CabinetWClass" | "Progman" | "WorkerW") && self.0.send((p, id)).is_ok()
    }
}

fn connect() -> windows::core::Result<IUIAutomation2> {
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
        let u: IUIAutomation2 = CoCreateInstance(&CUIAutomation8, None, CLSCTX_ALL)?;
        // una ventana colgada no debe dejar el hilo esperando
        u.SetConnectionTimeout(1000)?;
        u.SetTransactionTimeout(1000)?;
        Ok(u)
    }
}

/// Pide a la ventana que recibe el clic sus archivos visibles y mira si alguno está en el punto.
/// `ElementFromPoint` no sirve: se queda con superposiciones invisibles, como la de NVIDIA.
fn is_file(u: &IUIAutomation2, p: POINT) -> windows::core::Result<bool> {
    unsafe {
        let window = u.ElementFromHandle(Hwnd(WindowFromPoint(p).cast()))?;
        let only_rects = u.CreateCacheRequest()?;
        only_rects.AddProperty(UIA_BoundingRectanglePropertyId)?;
        let items = u.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(UIA_ListItemControlTypeId.0))?;
        let found = window.FindAllBuildCache(TreeScope_Descendants, &items, &only_rects)?;
        for i in 0..found.Length()? {
            let r = found.GetElement(i)?.CachedBoundingRectangle()?;
            if (r.left..r.right).contains(&p.x) && (r.top..r.bottom).contains(&p.y) { return Ok(true) }
        }
        Ok(false)
    }
}

pub fn class_of(h: HWND) -> String {
    let mut name = [0u16; 64];
    let len = unsafe { GetClassNameW(h, name.as_mut_ptr(), 64) }.max(0) as usize;
    String::from_utf16_lossy(&name[..len])
}

/// Rectángulo visible del menú contextual abierto. El de Windows 11 son dos ventanas: toma la de más arriba.
pub fn menu_rect() -> Option<RECT> {
    let kinds = [w!("Microsoft.UI.Content.PopupWindowSiteBridge"), w!("#32768")];
    let mut best: Option<RECT> = None;
    for class in kinds {
        let mut h = std::ptr::null_mut();
        loop {
            h = unsafe { FindWindowExW(std::ptr::null_mut(), h, class, std::ptr::null()) };
            if h.is_null() { break }
            let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
            if unsafe { IsWindowVisible(h) == 0 || GetWindowRect(h, &mut r) == 0 } || r.right - r.left < 40 || r.bottom - r.top < 20 { continue }
            if best.is_none_or(|b| r.top < b.top) { best = Some(r) }
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Consulta puntos reales de la pantalla: `PUNTOS="x,y x,y" cargo test puntos -- --ignored --nocapture`
    #[test]
    #[ignore = "depende de lo que haya en pantalla"]
    fn puntos() {
        use windows_sys::Win32::UI::HiDpi::*;
        unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
        let u = connect().unwrap();
        for s in std::env::var("PUNTOS").unwrap().split(' ') {
            let (x, y) = s.split_once(',').unwrap();
            let p = POINT { x: x.parse().unwrap(), y: y.parse().unwrap() };
            let t = std::time::Instant::now();
            println!("{s} en {}: archivo = {:?} ({:?})", class_of(unsafe { WindowFromPoint(p) }), is_file(&u, p), t.elapsed());
        }
    }
}
