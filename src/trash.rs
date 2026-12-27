//! Avisa cuando algo llega a la papelera. Windows guarda ahí un archivo `$I…` por cada elemento borrado.
use std::{ffi::c_void, ptr::{null, null_mut}};
use windows_sys::Win32::{
    Foundation::*,
    Storage::FileSystem::*,
    UI::WindowsAndMessaging::PostMessageW,
};

/// Un hilo por disco fijo, dormido hasta que hay cambios. La ventana recibe `msg`.
pub fn watch(hwnd: HWND, msg: u32) {
    let drives = unsafe { GetLogicalDrives() };
    for letter in (0..26u8).filter(|i| drives >> i & 1 == 1).map(|i| (b'A' + i) as char) {
        let root: Vec<u16> = format!("{letter}:\\\0").encode_utf16().collect();
        // 3 es DRIVE_FIXED
        if unsafe { GetDriveTypeW(root.as_ptr()) } != 3 { continue }
        let hwnd = hwnd as isize;
        std::thread::spawn(move || unsafe { listen(letter, hwnd, msg) });
    }
}

unsafe fn listen(letter: char, hwnd: isize, msg: u32) {
    unsafe {
        let path: Vec<u16> = format!("{letter}:\\$Recycle.Bin\0").encode_utf16().collect();
        let dir = CreateFileW(path.as_ptr(), FILE_LIST_DIRECTORY, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            null(), OPEN_EXISTING, FILE_FLAG_BACKUP_SEMANTICS, null_mut());
        if dir == INVALID_HANDLE_VALUE { return }
        let mut buf = [0u32; 2048];
        let mut len = 0;
        while ReadDirectoryChangesW(dir, buf.as_mut_ptr().cast::<c_void>(), size_of_val(&buf) as u32, 1,
            FILE_NOTIFY_CHANGE_FILE_NAME, &mut len, null_mut(), None) != 0
        {
            let bytes = std::slice::from_raw_parts(buf.as_ptr().cast::<u8>(), len as usize);
            if has_new_item(bytes) { PostMessageW(hwnd as HWND, msg, 0, 0); }
        }
        CloseHandle(dir);
    }
}

/// Recorre registros FILE_NOTIFY_INFORMATION: siguiente, acción, longitud del nombre y nombre.
fn has_new_item(mut b: &[u8]) -> bool {
    let word = |b: &[u8], i: usize| b.get(i..i + 4).map_or(0, |w| u32::from_le_bytes(w.try_into().unwrap()));
    loop {
        let name: Vec<u16> = b.get(12..12 + word(b, 8) as usize).unwrap_or_default()
            .chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        if word(b, 4) == FILE_ACTION_ADDED && String::from_utf16_lossy(&name).contains("\\$I") { return true }
        match word(b, 0) as usize {
            0 => return false,
            next => b = b.get(next..).unwrap_or_default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_new_items_count() {
        let record = |next: u32, action: u32, name: &str| {
            let name: Vec<u8> = name.encode_utf16().flat_map(u16::to_le_bytes).collect();
            [&next.to_le_bytes()[..], &action.to_le_bytes(), &(name.len() as u32).to_le_bytes(), &name].concat()
        };
        assert!(has_new_item(&record(0, FILE_ACTION_ADDED, "S-1-5\\$IAB12.txt")));
        assert!(!has_new_item(&record(0, FILE_ACTION_REMOVED, "S-1-5\\$IAB12.txt")));
        assert!(!has_new_item(&record(0, FILE_ACTION_ADDED, "S-1-5\\$RAB12.txt")));
        let first = record(0, FILE_ACTION_ADDED, "S-1-5\\$RAB1.txt");
        let first = record(first.len() as u32, FILE_ACTION_ADDED, "S-1-5\\$RAB1.txt");
        assert!(has_new_item(&[first, record(0, FILE_ACTION_ADDED, "S-1-5\\$IAB1.txt")].concat()));
        assert!(!has_new_item(&[]));
    }
}
