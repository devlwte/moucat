//! Nombre que llevan encima los gatos que vienen de visita, y la nota que traen.
use crate::{draw::SIDE, panel::{ACCENT, CARD, Canvas, Font, LINE, TEXT}};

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
        cut(c.pixels(), n, scale, |x, y| ((x - SIDE / 2.).abs() - (wide - HIGH) / 2.).max(0.).hypot(y - top - HIGH / 2.) - HIGH / 2.)
    }
}

/// Deja transparente lo que cae fuera de la forma. `out`: distancia a su borde.
fn cut(px: &[u32], n: usize, scale: f32, out: impl Fn(f32, f32) -> f32) -> Vec<u32> {
    let at = |i: usize| (i as f32 + 0.5) / scale;
    px.iter().enumerate().map(|(i, p)| {
        let a = ((0.5 - out(at(i % n), at(i / n)) * scale).clamp(0., 1.) * 255.) as u32;
        [0, 8, 16].iter().fold(a << 24, |o, s| o | (p >> s & 255) * a / 255 << s)
    }).collect()
}

/// Lado del cuadro de una nota.
pub const WIDE: f32 = 200.;
const LINE_HIGH: i32 = 19;

/// Una nota abierta, pegada abajo de un cuadro de lado `n`, y lo que mide de alto.
pub fn letter(n: usize, from: &str, text: &str, scale: f32) -> (Vec<u32>, f32) {
    unsafe {
        let Some(c) = Canvas::new(n as i32, n as i32, scale) else { return (vec![0; n * n], 0.) };
        let (font, bold) = (Font::new(13, 400, scale), Font::new(12, 600, scale));
        let fits = |s: &str| c.width(s, font.0) < WIDE - 24.;
        let mut lines = vec![String::new()];
        for word in text.split_whitespace() {
            let last = lines.last_mut().unwrap();
            let longer = if last.is_empty() { word.into() } else { format!("{last} {word}") };
            if fits(&longer) { *last = longer; continue }
            if !last.is_empty() { lines.push(String::new()) }
            // una palabra más ancha que la nota se parte
            for l in word.chars() {
                let last = lines.last_mut().unwrap();
                if fits(&format!("{last}{l}")) { last.push(l) } else { lines.push(l.into()) }
            }
        }
        let high = (28 + LINE_HIGH * lines.len() as i32) as f32;
        let top = WIDE - high;
        c.round(-9., -9., WIDE + 18., WIDE + 18., 0., LINE);
        c.round(1., top + 1., WIDE - 2., high - 2., 11., CARD);
        c.text(from, bold.0, ACCENT, (12, top as i32 + 5, WIDE as i32 - 24, 16), 0);
        for (i, l) in lines.iter().enumerate() { c.text(l, font.0, TEXT, (12, top as i32 + 22 + LINE_HIGH * i as i32, WIDE as i32 - 24, LINE_HIGH), 0) }
        let px = cut(c.pixels(), n, scale, |x, y| {
            let (dx, dy) = ((x - WIDE / 2.).abs() - WIDE / 2. + 12., (y - top - high / 2.).abs() - high / 2. + 12.);
            dx.max(0.).hypot(dy.max(0.)) + dx.max(dy).min(0.) - 12.
        });
        (px, high)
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

    /// Con `$NOTE` guarda la segunda en crudo, 300×300 BGRA.
    #[test]
    fn the_longest_note_fits() {
        let mut highs = vec![];
        for text in ["Hola", "¿Te vienes a jugar esta tarde cuando salgas de clase, Kyra?", &"W".repeat(crate::settings::NOTE)] {
            let (px, high) = letter(300, "Naty, de Laura", text, 1.5);
            assert!(high < WIDE && px.iter().all(|p| [0, 8, 16].iter().all(|s| p >> s & 255 <= p >> 24)));
            assert!(px[..((WIDE - high) * 1.5) as usize * 300 - 300].iter().all(|p| *p == 0));
            if highs.len() == 1 && let Ok(path) = std::env::var("NOTE") { std::fs::write(path, px.iter().flat_map(|p| p.to_le_bytes()).collect::<Vec<_>>()).unwrap() }
            highs.push(high);
        }
        assert!(highs[0] < highs[1] && highs[1] < highs[2]);
    }
}
