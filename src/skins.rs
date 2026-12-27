//! Aspectos del gato: solo datos.
pub type Rgb = [f32; 3];

pub const fn hex(c: u32) -> Rgb {
    [(c >> 16 & 255) as f32 / 255., (c >> 8 & 255) as f32 / 255., (c & 255) as f32 / 255.]
}

#[derive(Clone, Copy, PartialEq)]
pub enum Marks { Plain, Tux, Tabby, Points, Calico }

pub struct Skin {
    pub name: &'static str,
    pub fur: Rgb,
    pub edge: Rgb,
    pub marks: Marks,
    /// Color de las marcas y segundo color (hocico o segunda mancha).
    pub tint: Rgb,
    pub tint2: Rgb,
    pub ear: Rgb,
    pub eye: Rgb,
    pub line: Rgb,
    pub lashes: bool,
    /// Accesorio y collar con que viene; se pueden cambiar.
    pub accessory: usize,
    pub collar: usize,
}

impl Skin {
    /// Un pelaje claro necesita contorno oscuro para verse sobre fondos blancos.
    pub fn is_light(&self) -> bool { self.fur[0] + self.fur[1] + self.fur[2] > 1.2 }
}

const DARK_LINE: Rgb = hex(0x4a3340);
const EAR: Rgb = hex(0xf58c9e);

pub const ACCESSORIES: [&str; 5] = ["Ninguno", "Lazo", "Flor", "Corona", "Gorrito"];
pub const BOW: usize = 1;
pub const FLOWER: usize = 2;
pub const CROWN: usize = 3;
pub const NIGHTCAP: usize = 4;

pub const COLLARS: [(&str, Rgb); 7] = [
    ("Sin collar", hex(0x000000)), ("Rojo", hex(0xe63840)), ("Rosa", hex(0xff7eb0)), ("Lila", hex(0xa67cf0)),
    ("Azul", hex(0x3f8cf0)), ("Verde", hex(0x35b57a)), ("Dorado", hex(0xf0b429)),
];

/// Los primeros `CATS` son gatos; el resto, gatitas.
pub const CATS: usize = 6;
pub const SKINS: [Skin; 12] = [
    Skin { name: "Medianoche", fur: hex(0x131218), edge: hex(0x4d475c), marks: Marks::Plain, tint: hex(0), tint2: hex(0), ear: hex(0xb96c7c), eye: hex(0x99e666), line: hex(0x99e666), lashes: false, accessory: 0, collar: 1 },
    Skin { name: "Mandarina", fur: hex(0xf2963c), edge: hex(0xa85a18), marks: Marks::Tabby, tint: hex(0xcf6b1c), tint2: hex(0xfff3e2), ear: EAR, eye: hex(0x7fc65a), line: DARK_LINE, lashes: false, accessory: 0, collar: 4 },
    Skin { name: "Esmoquin", fur: hex(0x1b1a22), edge: hex(0x575268), marks: Marks::Tux, tint: hex(0xf8f6f2), tint2: hex(0xf8f6f2), ear: EAR, eye: hex(0xf5c542), line: hex(0xf5c542), lashes: false, accessory: 0, collar: 1 },
    Skin { name: "Siamés", fur: hex(0xf1e3cd), edge: hex(0xa58a6c), marks: Marks::Points, tint: hex(0x5e4436), tint2: hex(0x5e4436), ear: hex(0xb98276), eye: hex(0x57b4f2), line: DARK_LINE, lashes: false, accessory: 0, collar: 4 },
    Skin { name: "Humo", fur: hex(0x8d95a3), edge: hex(0x525968), marks: Marks::Tabby, tint: hex(0x596172), tint2: hex(0xeef0f3), ear: EAR, eye: hex(0xf2c14e), line: DARK_LINE, lashes: false, accessory: 0, collar: 5 },
    Skin { name: "Nube", fur: hex(0xfaf8f5), edge: hex(0xa8a0a8), marks: Marks::Plain, tint: hex(0), tint2: hex(0), ear: hex(0xffb9c6), eye: hex(0x55aef0), line: DARK_LINE, lashes: false, accessory: 0, collar: 1 },
    Skin { name: "Rosita", fur: hex(0xffb8d2), edge: hex(0xc96f95), marks: Marks::Tux, tint: hex(0xfff6fa), tint2: hex(0xfff6fa), ear: hex(0xff7fae), eye: hex(0xb0508a), line: DARK_LINE, lashes: true, accessory: BOW, collar: 2 },
    Skin { name: "Lavanda", fur: hex(0xc9b4f2), edge: hex(0x8468bd), marks: Marks::Tabby, tint: hex(0xa88be0), tint2: hex(0xfaf6ff), ear: hex(0xffa6cf), eye: hex(0x6a43c0), line: DARK_LINE, lashes: true, accessory: FLOWER, collar: 3 },
    Skin { name: "Princesa", fur: hex(0xfdfaf7), edge: hex(0xb9a3ae), marks: Marks::Plain, tint: hex(0), tint2: hex(0), ear: hex(0xffa9c4), eye: hex(0x4aa3ea), line: DARK_LINE, lashes: true, accessory: CROWN, collar: 2 },
    Skin { name: "Canela", fur: hex(0xfcf6ee), edge: hex(0xa98a74), marks: Marks::Calico, tint: hex(0xe88f45), tint2: hex(0x4a3b3c), ear: EAR, eye: hex(0x5fae62), line: DARK_LINE, lashes: true, accessory: BOW, collar: 1 },
    Skin { name: "Luna", fur: hex(0x17131f), edge: hex(0x5d4d78), marks: Marks::Plain, tint: hex(0), tint2: hex(0), ear: hex(0xd879a8), eye: hex(0xc58bff), line: hex(0xc58bff), lashes: true, accessory: BOW, collar: 3 },
    Skin { name: "Durazno", fur: hex(0xffcfa8), edge: hex(0xc58457), marks: Marks::Tux, tint: hex(0xfffaf3), tint2: hex(0xfffaf3), ear: hex(0xff9a8f), eye: hex(0x4f9e74), line: DARK_LINE, lashes: true, accessory: FLOWER, collar: 5 },
];

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Look { pub skin: usize, pub accessory: usize, pub collar: usize }

impl Look {
    pub fn of(skin: usize) -> Self { Look { skin, accessory: SKINS[skin].accessory, collar: SKINS[skin].collar } }
}
