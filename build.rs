//! Incrusta el icono y los datos del programa en el ejecutable, escribiendo el .res que entiende el enlazador de MSVC.
use std::{env, fs, path::PathBuf};

const RT_ICON: u16 = 3;
const RT_GROUP_ICON: u16 = 14;
const RT_VERSION: u16 = 16;

fn add(res: &mut Vec<u8>, kind: u16, id: u16, data: &[u8]) {
    res.extend((data.len() as u32).to_le_bytes());
    res.extend(32u32.to_le_bytes());
    for v in [0xffff, kind, 0xffff, id] { res.extend(v.to_le_bytes()) }
    res.extend([0; 16]);
    res.extend(data);
    res.resize(res.len().next_multiple_of(4), 0);
}

/// Bloque de VERSIONINFO: longitud total, longitud del valor, tipo (1 = texto), clave, valor y bloques de dentro.
fn block(key: &str, text: bool, len: usize, value: &[u8], inside: &[Vec<u8>]) -> Vec<u8> {
    let mut b = vec![0; 2];
    b.extend((len as u16).to_le_bytes());
    b.extend((text as u16).to_le_bytes());
    b.extend(utf16(key));
    for part in std::iter::once(value).chain(inside.iter().map(|v| &v[..])) {
        b.resize(b.len().next_multiple_of(4), 0);
        b.extend(part);
    }
    let size = b.len() as u16;
    b[..2].copy_from_slice(&size.to_le_bytes());
    b
}

fn utf16(s: &str) -> Vec<u8> { s.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect() }

/// Lo que Windows muestra en Propiedades, Detalles.
fn version() -> Vec<u8> {
    let var = |name: &str| env::var(name).unwrap();
    let number = var("CARGO_PKG_VERSION");
    let part = |name: &str| var(name).parse::<u32>().unwrap();
    let (high, low) = (part("CARGO_PKG_VERSION_MAJOR") << 16 | part("CARGO_PKG_VERSION_MINOR"), part("CARGO_PKG_VERSION_PATCH") << 16);
    // firma, versión de la estructura, archivo, producto, máscara, opciones, Windows NT, aplicación, subtipo y fecha
    let fixed: Vec<u8> = [0xFEEF04BD, 0x10000, high, low, high, low, 0x3F, 0, 0x40004, 1, 0, 0, 0].into_iter().flat_map(u32::to_le_bytes).collect();
    let strings = [
        ("CompanyName", "KyrnForge"), ("FileDescription", "Moucat"), ("FileVersion", &number), ("InternalName", "moucat"),
        ("LegalCopyright", "© 2026 KyrnForge (devlwte)"), ("OriginalFilename", "moucat.exe"), ("ProductName", "Moucat"), ("ProductVersion", &number),
        ("Comments", &var("CARGO_PKG_DESCRIPTION")),
    ].map(|(key, value)| block(key, true, value.encode_utf16().count() + 1, &utf16(value), &[]));
    // español en Unicode
    let table = block("0C0A04B0", true, 0, &[], &strings);
    let language = [0x0C0Au16, 0x04B0].map(u16::to_le_bytes).concat();
    let inside = [block("StringFileInfo", true, 0, &[], &[table]), block("VarFileInfo", true, 0, &[], &[block("Translation", false, 4, &language, &[])])];
    block("VS_VERSION_INFO", false, fixed.len(), &fixed, &inside)
}

fn main() {
    println!("cargo:rerun-if-changed=assets/moucat.ico");
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=Cargo.toml");
    let ico = fs::read("assets/moucat.ico").unwrap();
    let count = u16::from_le_bytes([ico[4], ico[5]]);
    let mut res = vec![];
    // el formato exige empezar con un recurso vacío
    add(&mut res, 0, 0, &[]);
    let mut group = ico[..6].to_vec();
    for (id, entry) in (1..=count).zip(ico[6..].chunks_exact(16)) {
        let at = |i: usize| u32::from_le_bytes(entry[i..i + 4].try_into().unwrap()) as usize;
        add(&mut res, RT_ICON, id, &ico[at(12)..at(12) + at(8)]);
        group.extend(&entry[..12]);
        group.extend(id.to_le_bytes());
    }
    add(&mut res, RT_GROUP_ICON, 1, &group);
    add(&mut res, RT_VERSION, 1, &version());
    let out = PathBuf::from(env::var("OUT_DIR").unwrap()).join("moucat.res");
    fs::write(&out, res).unwrap();
    println!("cargo:rustc-link-arg-bins={}", out.display());
}
