//! Dibujos ya hechos de un gato, sin sus bordes vacíos y comprimidos sin pérdida con lo que trae Windows.
use std::{collections::HashMap, hash::Hash, ptr::{null, null_mut}};
use windows_sys::Win32::Storage::Compression::*;

/// Bytes que guarda como mucho. Al llenarse, olvida lo que lleva más tiempo sin usarse.
const ROOM: usize = 2 << 20;

/// Parte con dibujo de un cuadro de `n`×`n`: dónde empieza, su tamaño y sus puntos.
struct Shot { n: usize, x: usize, y: usize, w: usize, h: usize, data: Box<[u8]>, used: u64 }

/// Compresor de Windows. Sin él, los dibujos se guardan tal cual.
struct Press { pack: COMPRESSOR_HANDLE, open: DECOMPRESSOR_HANDLE }

impl Press {
    fn new() -> Self {
        let mut p = Press { pack: null_mut(), open: null_mut() };
        unsafe {
            if CreateCompressor(COMPRESS_ALGORITHM_XPRESS, null(), &mut p.pack) == 0 { p.pack = null_mut() }
            if CreateDecompressor(COMPRESS_ALGORITHM_XPRESS, null(), &mut p.open) == 0 { p.open = null_mut() }
        }
        p
    }

    /// `None` si no se puede o no compensa.
    fn squeeze(&self, px: &[u32]) -> Option<Box<[u8]>> {
        if self.pack.is_null() || self.open.is_null() || px.is_empty() { return None }
        let size = size_of_val(px);
        let (mut out, mut len) = (vec![0u8; size], 0);
        let ok = unsafe { Compress(self.pack, px.as_ptr().cast(), size, out.as_mut_ptr().cast(), size, &mut len) } != 0;
        // la copia es para no guardar también el hueco que sobra
        (ok && len < size).then(|| out[..len].into())
    }

    fn restore(&self, data: &[u8], px: &mut [u32]) -> bool {
        let size = size_of_val(px);
        if data.len() == size {
            for (p, b) in px.iter_mut().zip(data.as_chunks().0) { *p = u32::from_ne_bytes(*b) }
            return true;
        }
        let mut len = 0;
        (unsafe { Decompress(self.open, data.as_ptr().cast(), data.len(), px.as_mut_ptr().cast(), size, &mut len) }) != 0 && len == size
    }
}

impl Drop for Press {
    fn drop(&mut self) {
        unsafe {
            if !self.pack.is_null() { CloseCompressor(self.pack); }
            if !self.open.is_null() { CloseDecompressor(self.open); }
        }
    }
}

pub struct Album<K> { shots: HashMap<K, Shot>, press: Press, clock: u64, used: usize, desk: Vec<u32> }

impl<K: Copy + Eq + Hash> Album<K> {
    pub fn new() -> Self { Album { shots: HashMap::new(), press: Press::new(), clock: 0, used: 0, desk: vec![] } }

    pub fn clear(&mut self) {
        self.shots.clear();
        self.used = 0;
    }

    /// Guarda el cuadro `px`, de lado `n`.
    pub fn keep(&mut self, key: K, n: usize, px: &[u32]) {
        let (mut x, mut y, mut right, mut bottom) = (n, n, 0, 0);
        for i in (0..n * n).filter(|&i| px[i] != 0) {
            (x, y, right, bottom) = (x.min(i % n), y.min(i / n), right.max(i % n + 1), bottom.max(i / n + 1));
        }
        self.desk.clear();
        for r in y..bottom { self.desk.extend_from_slice(&px[r * n + x..r * n + right]) }
        let data = self.press.squeeze(&self.desk).unwrap_or_else(|| self.desk.iter().flat_map(|p| p.to_ne_bytes()).collect());
        self.clock += 1;
        self.used += data.len();
        let shot = Shot { n, x, y, w: right.saturating_sub(x), h: bottom.saturating_sub(y), data, used: self.clock };
        if let Some(old) = self.shots.insert(key, shot) { self.used -= old.data.len() }
        while self.used > ROOM && let Some(old) = self.shots.iter().min_by_key(|s| s.1.used).map(|s| *s.0) {
            self.used -= self.shots.remove(&old).map_or(0, |s| s.data.len());
        }
    }

    /// Pone en `out` el cuadro entero. `false` si no lo tiene.
    pub fn fill(&mut self, key: K, out: &mut [u32]) -> bool {
        let Some(s) = self.shots.get_mut(&key) else { return false };
        self.clock += 1;
        s.used = self.clock;
        self.desk.resize(s.w * s.h, 0);
        if !self.press.restore(&s.data, &mut self.desk) { return false }
        out.fill(0);
        for (r, line) in self.desk.chunks_exact(s.w.max(1)).enumerate() {
            let at = (s.y + r) * s.n + s.x;
            out[at..at + s.w].copy_from_slice(line);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{draw::{self, Anim::*}, skins::Look};

    #[test]
    fn keeps_the_picture_whole() {
        let n = 9;
        for squeeze in [true, false] {
            let mut a = Album::new();
            if !squeeze { a.press = Press { pack: null_mut(), open: null_mut() } }
            assert!(!a.fill(0, &mut [0; 81]));
            for spots in [vec![], vec![0], vec![80], vec![12, 13, 31, 58], vec![0, 80], (0..81).collect()] {
                let mut px = vec![0; n * n];
                for (k, i) in spots.into_iter().enumerate() { px[i] = (k as u32 + 1).wrapping_mul(0x9E37_79B9) }
                let mut out = vec![7; n * n];
                a.keep(0, n, &px);
                assert!(a.fill(0, &mut out) && out == px);
            }
            // tamaños de la ventana de personalización y del gato, uno tras otro
            for (n, anim) in [(144, Sit), (72, Walk), (200, Dance)] {
                let px = draw::render(n, &Look::of(7), 1., anim, 1, 3);
                let mut out = vec![7; n * n];
                a.keep(1, n, &px);
                assert!(a.fill(1, &mut out) && out == px);
                assert!(!squeeze || a.shots[&1].data.len() * 2 < a.desk.len() * 4);
            }
        }
    }

    #[test]
    fn forgets_what_was_used_longest_ago() {
        // tres caben y cuatro no
        let n = (ROOM / 4 / 3).isqrt();
        let mut a = Album::new();
        a.press = Press { pack: null_mut(), open: null_mut() };
        let (full, mut out) = (vec![1; n * n], vec![0; n * n]);
        for k in 0..3 { a.keep(k, n, &full) }
        assert!(a.fill(0, &mut out));
        a.keep(3, n, &full);
        assert_eq!(a.used, 3 * 4 * n * n);
        assert_eq!([0, 1, 2, 3].map(|k| a.fill(k, &mut out)), [true, false, true, true]);
        a.clear();
        assert!(a.used == 0 && !a.fill(0, &mut out));
    }
}
