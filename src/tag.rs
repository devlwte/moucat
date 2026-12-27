//! Nombre que llevan encima los gatos que vienen de visita.
use crate::{draw::SIDE, panel::{CARD, Canvas, Font, LINE, TEXT}};

/// Cuánto más arriba que la del gato queda su ventana, que es igual de grande.
pub const ABOVE: f32 = 84.;
const HIGH: f32 = 18.;

/// Etiqueta pegada abajo de un cuadro de lado `n`, con el resto transparente.
pub fn draw(n: usize, name: &str, scale: f32) -> Vec<u32> {
    unsafe {
        let Some(c) = Canvas::new(n as i32, n as i32, scale) else { return vec![0; n * n] };
        let top = SIDE - HIGH - 1.;
        // la letra más grande que quepa a lo ancho
        let font = (7..=11).rev().map(|size| Font::new(size, 600, scale)).find(|f| c.width(name, f.0) < SIDE - 14.).unwrap_or_else(|| Font::new(7, 600, scale));
        let wide = (c.width(name, font.0) + 12.).clamp(HIGH, SIDE);
        // el lienzo no guarda transparencia: se pinta opaco y luego se recorta la forma
        c.round(-9., -9., SIDE + 18., SIDE + 18., 0., LINE);
        c.round((SIDE - wide) / 2. + 1., top + 1., wide - 2., HIGH - 2., HIGH / 2. - 1., CARD);
        c.text(name, font.0, TEXT, (0, top as i32, SIDE as i32, HIGH as i32), 1);
        c.pixels().iter().enumerate().map(|(i, p)| {
            let at = |i: usize| (i as f32 + 0.5) / scale;
            let out = ((at(i % n) - SIDE / 2.).abs() - (wide - HIGH) / 2.).max(0.).hypot(at(i / n) - top - HIGH / 2.) - HIGH / 2.;
            let a = ((0.5 - out * scale).clamp(0., 1.) * 255.) as u32;
            [0, 8, 16].iter().fold(a << 24, |o, s| o | (p >> s & 255) * a / 255 << s)
        }).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_name_fits() {
        for scale in [0.75, 1., 2.] {
            for name in ["K", "Moucat", "WWWWWWWWWWWWWWW"] {
                let n = (SIDE * scale) as usize;
                let px = draw(n, name, scale);
                assert_eq!(px.len(), n * n);
                // Windows espera los colores ya multiplicados por la transparencia
                assert!(px.iter().all(|p| [0, 8, 16].iter().all(|s| p >> s & 255 <= p >> 24)), "{name} {scale}");
                assert!(px.iter().any(|p| *p >> 24 == 255) && px[..n * n / 2].iter().all(|p| *p == 0));
            }
        }
    }
}
