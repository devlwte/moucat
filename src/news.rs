//! Aviso de versiones nuevas. Apagado de fábrica: es lo único que usa internet.
use crate::panel::wide;
use std::{ffi::c_void, ptr::{null, null_mut}, sync::Mutex};
use windows_sys::{Win32::{Foundation::HWND, Networking::WinHttp::*, UI::{Shell::ShellExecuteW, WindowsAndMessaging::{PostMessageW, SW_SHOWNORMAL}}}, core::w};

type Version = [u32; 3];

static LATEST: Mutex<Option<Version>> = Mutex::new(None);

pub fn text([a, b, c]: Version) -> String { format!("{a}.{b}.{c}") }

/// La de este programa.
pub fn ours() -> Version {
    // para ver el aviso sin esperar a que haya una versión nueva
    #[cfg(debug_assertions)]
    if let Some(v) = std::env::var("MOUCAT_VERSION").ok().and_then(|v| version(&v)) { return v }
    version(env!("CARGO_PKG_VERSION")).unwrap_or_default()
}

/// La publicada, si es más nueva que esta.
pub fn newer() -> Option<Version> { LATEST.lock().unwrap().filter(|v| *v > ours()) }

/// Pregunta en su propio hilo y, si le contestan, avisa con `msg` a `cat`.
pub fn check(cat: HWND, msg: u32) {
    let cat = cat as isize;
    std::thread::spawn(move || {
        let Some(v) = ask().and_then(|t| tag(&t)) else { return };
        *LATEST.lock().unwrap() = Some(v);
        unsafe { PostMessageW(cat as HWND, msg, 0, 0) };
    });
}

/// Abre en el navegador la página de descarga. La dirección es fija: nada de lo que contesta el servidor se abre.
pub fn download() {
    unsafe { ShellExecuteW(null_mut(), w!("open"), w!("https://github.com/devlwte/moucat/releases/latest"), null(), null(), SW_SHOWNORMAL) };
}

fn version(text: &str) -> Option<Version> {
    let parts: Option<Vec<u32>> = text.trim().trim_start_matches('v').split('.').map(|p| p.parse().ok()).collect();
    parts?.try_into().ok()
}

/// Versión que hay en la respuesta de GitHub.
fn tag(json: &str) -> Option<Version> {
    let rest = json.split_once("\"tag_name\"")?.1.trim_start().strip_prefix(':')?.trim_start().strip_prefix('"')?;
    version(rest.split_once('"')?.0)
}

struct Handle(*mut c_void);

impl Handle {
    fn new(h: *mut c_void) -> Option<Self> { (!h.is_null()).then_some(Handle(h)) }
}

impl Drop for Handle {
    fn drop(&mut self) { unsafe { WinHttpCloseHandle(self.0) }; }
}

fn ask() -> Option<String> {
    unsafe {
        // GitHub exige un nombre de programa; no se envía nada del usuario ni del equipo
        let session = Handle::new(WinHttpOpen(w!("Moucat"), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, null(), null(), 0))?;
        WinHttpSetTimeouts(session.0, 10_000, 10_000, 10_000, 10_000);
        let server = Handle::new(WinHttpConnect(session.0, w!("api.github.com"), INTERNET_DEFAULT_HTTPS_PORT, 0))?;
        let path = wide("/repos/devlwte/moucat/releases/latest");
        let request = Handle::new(WinHttpOpenRequest(server.0, w!("GET"), path.as_ptr(), null(), null(), null(), WINHTTP_FLAG_SECURE))?;
        if WinHttpSendRequest(request.0, null(), 0, null(), 0, 0, 0) == 0 || WinHttpReceiveResponse(request.0, null_mut()) == 0 { return None }
        let (mut all, mut buf) = (vec![], [0u8; 4096]);
        // la versión viene al principio; el tope evita que una respuesta enorme llene la memoria
        while all.len() < 1 << 18 {
            let mut n = 0;
            if WinHttpReadData(request.0, buf.as_mut_ptr().cast(), buf.len() as u32, &mut n) == 0 { return None }
            if n == 0 { break }
            all.extend_from_slice(&buf[..n as usize]);
        }
        Some(String::from_utf8_lossy(&all).into_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_version() {
        assert_eq!(tag(r#"{"url":"x","tag_name": "v1.10.2","body":"\"tag_name\":\"v9.9.9\""}"#), Some([1, 10, 2]));
        for bad in ["", "{}", r#"{"tag_name":null}"#, r#"{"tag_name":"v1.2"}"#, r#"{"tag_name":"v1.2.x"}"#, r#"{"tag_name":"v1.2.3"#, r#"{"message":"Not Found"}"#] { assert_eq!(tag(bad), None, "{bad}") }
        assert!([1, 10, 0] > [1, 9, 9] && ours() > [1, 0, 0]);
    }

    #[test]
    #[ignore = "usa internet"]
    fn asks_github() { println!("{:?}", ask().and_then(|t| tag(&t))) }
}
