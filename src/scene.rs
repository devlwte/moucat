//! Ventanas a la vista, para el modo libre. Solo se miran su posición y su estilo, nunca el título ni el contenido.
use crate::brain::Spot;
use std::{mem::size_of, ptr::null_mut};
use windows_sys::{
    Win32::{
        Foundation::*,
        Graphics::{Dwm::{DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute}, Gdi::*},
        UI::WindowsAndMessaging::*,
    },
    core::BOOL,
};

/// Rectángulo de una ventana, de la más alta a la más baja. `ledge`: se puede andar por su borde superior.
struct Pane { id: isize, r: RECT, ledge: Ledge }

#[derive(Clone, Copy, PartialEq)]
enum Ledge { No, Window, Taskbar }

/// Espacio que necesita el gato, en unidades lógicas.
const HEADROOM: f32 = 62.;
const MIN_WIDTH: f32 = 60.;
/// Botones de cerrar, maximizar y minimizar.
const BUTTONS: f32 = 150.;

pub fn spots(monitor: HMONITOR, scale: f32) -> Vec<Spot> {
    unsafe {
        let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..std::mem::zeroed() };
        GetMonitorInfoW(monitor, &mut mi);
        let mut panes: Vec<Pane> = vec![];
        EnumWindows(Some(collect), &raw mut panes as LPARAM);
        edges(&panes, mi.rcMonitor, scale)
    }
}

/// Esquina superior izquierda, en unidades lógicas; `None` si la ventana ya no sirve de apoyo.
pub fn corner(id: isize, scale: f32) -> Option<(f32, f32)> {
    let p = unsafe { pane(id as HWND) }?;
    (p.ledge != Ledge::No).then(|| (p.r.left as f32 / scale, p.r.top as f32 / scale))
}

unsafe extern "system" fn collect(w: HWND, out: LPARAM) -> BOOL {
    unsafe {
        if let Some(p) = pane(w) { (*(out as *mut Vec<Pane>)).push(p) }
    }
    1
}

unsafe fn pane(w: HWND) -> Option<Pane> {
    unsafe {
        let (style, ex) = (GetWindowLongW(w, GWL_STYLE) as u32, GetWindowLongW(w, GWL_EXSTYLE) as u32);
        // las transparentes al clic son superposiciones, como el propio gato
        if IsWindowVisible(w) == 0 || IsIconic(w) != 0 || ex & WS_EX_TRANSPARENT != 0 { return None }
        let mut cloaked = 0u32;
        DwmGetWindowAttribute(w, DWMWA_CLOAKED as u32, (&raw mut cloaked).cast(), 4);
        if cloaked != 0 { return None }
        let mut r: RECT = std::mem::zeroed();
        // GetWindowRect incluye el borde invisible para redimensionar
        if DwmGetWindowAttribute(w, DWMWA_EXTENDED_FRAME_BOUNDS as u32, (&raw mut r).cast(), size_of::<RECT>() as u32) != 0
            || r.right <= r.left || r.bottom <= r.top { return None }
        let mut name = [0u16; 32];
        let n = GetClassNameW(w, name.as_mut_ptr(), 32) as usize;
        let name = String::from_utf16_lossy(&name[..n]);
        // sus propias cosas no tapan las ventanas
        if name == crate::props::CLASS { return None }
        let ledge = if matches!(name.as_str(), "Shell_TrayWnd" | "Shell_SecondaryTrayWnd") {
            Ledge::Taskbar
        } else if IsZoomed(w) == 0 && GetWindow(w, GW_OWNER) == null_mut() && (style & WS_THICKFRAME != 0 || style & WS_CAPTION == WS_CAPTION) {
            Ledge::Window
        } else {
            Ledge::No
        };
        Some(Pane { id: w as isize, r, ledge })
    }
}

/// Tramo visible más ancho de cada borde superior: lo que tapan las ventanas de encima no cuenta.
fn edges(panes: &[Pane], m: RECT, scale: f32) -> Vec<Spot> {
    let u = |v: i32| v as f32 / scale;
    panes.iter().enumerate().filter(|(_, p)| p.ledge != Ledge::No).filter_map(|(i, p)| {
        let y = p.r.top;
        // una barra de tareas vertical o arriba no deja sitio encima
        if u(y - m.top) < HEADROOM || y >= m.bottom { return None }
        let mut free = vec![(p.r.left.max(m.left), p.r.right.min(m.right))];
        for above in panes[..i].iter().filter(|a| a.r.top <= y && a.r.bottom > y) {
            free = free.iter().flat_map(|&(l, r)| [(l, r.min(above.r.left)), (l.max(above.r.right), r)]).filter(|(l, r)| l < r).collect();
        }
        let end = p.r.right - (BUTTONS * scale) as i32;
        let (left, right) = free.into_iter()
            .map(|(l, r)| (l, if p.ledge == Ledge::Window { r.min(end) } else { r }))
            .max_by_key(|(l, r)| r - l)?;
        let (left, right) = (u(left) + 30., u(right) - 30.);
        (right - left >= MIN_WIDTH).then_some(Spot { id: p.id, left, right, y: u(y) })
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_visible_edges_count() {
        let m = RECT { left: 0, top: 0, right: 1920, bottom: 1080 };
        let p = |id, left, top, right, bottom, ledge| Pane { id, r: RECT { left, top, right, bottom }, ledge };
        let panes = [
            p(1, 0, 1032, 1920, 1080, Ledge::Taskbar),
            p(2, 100, 200, 900, 800, Ledge::Window),
            // tapada por la 2 hasta x = 900
            p(3, 300, 400, 1500, 900, Ledge::Window),
            // tapada del todo
            p(4, 150, 300, 850, 700, Ledge::Window),
            // pegada arriba: el gato no cabe
            p(5, 1000, 10, 1800, 300, Ledge::Window),
            p(6, 0, 0, 1920, 1080, Ledge::No),
            // debajo de una maximizada
            p(7, 1550, 500, 1900, 900, Ledge::Window),
        ];
        let got = edges(&panes, m, 1.);
        assert_eq!(got, [
            Spot { id: 1, left: 30., right: 1890., y: 1032. },
            Spot { id: 2, left: 130., right: 720., y: 200. },
            Spot { id: 3, left: 930., right: 1320., y: 400. },
        ]);
    }
}
