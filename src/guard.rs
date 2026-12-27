//! Guardián del puntero: un segundo proceso que solo existe mientras el puntero está oculto.
//! Si el gato se cae, lo cierran a la fuerza o se queda colgado, devuelve el puntero normal.
use crate::restore_cursors;
use std::{io, os::windows::io::AsRawHandle, process::{Child, Command}, ptr::null_mut};
use windows_sys::Win32::{Foundation::*, System::Threading::*, UI::WindowsAndMessaging::*};

const ARG: &str = "--guardian";

/// Garantiza que hay un guardián en marcha; con error no se debe ocultar el puntero.
pub fn ensure(child: &mut Option<Child>, hwnd: HWND) -> io::Result<()> {
    if let Some(c) = child && c.try_wait()?.is_none() { return Ok(()) }
    let exe = std::env::current_exe()?;
    *child = Some(Command::new(exe).args([ARG, &std::process::id().to_string(), &(hwnd as isize).to_string()]).spawn()?);
    Ok(())
}

pub fn stop(child: &mut Option<Child>) {
    if let Some(mut c) = child.take() {
        unsafe { TerminateProcess(c.as_raw_handle(), 0) };
        let _ = c.wait();
    }
}

/// Si este proceso se lanzó como guardián, vigila hasta que el gato termine y devuelve `true`.
pub fn run_if_asked() -> bool {
    let args: Vec<String> = std::env::args().collect();
    let [_, arg, pid, hwnd] = &args[..] else { return false };
    if arg != ARG { return false }
    let (Ok(pid), Ok(hwnd)) = (pid.parse::<u32>(), hwnd.parse::<isize>()) else { return true };
    unsafe {
        let cat = OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_TERMINATE, 0, pid);
        // sin permiso o ya cerrado: en ambos casos lo seguro es devolver el puntero
        if !cat.is_null() {
            let mut hung = 0;
            while WaitForSingleObject(cat, 1000) == WAIT_TIMEOUT {
                // `IsHungAppWindow` no detecta esta ventana: se le pregunta si responde, dos veces seguidas
                let alive = SendMessageTimeoutW(hwnd as HWND, WM_NULL, 0, 0, SMTO_BLOCK, 3000, null_mut()) != 0;
                hung = if alive { 0 } else { hung + 1 };
                if hung == 2 {
                    TerminateProcess(cat, 1);
                    WaitForSingleObject(cat, 5000);
                    break;
                }
            }
            CloseHandle(cat);
        }
        restore_cursors();
    }
    true
}
