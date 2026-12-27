//! Sonidos de gatos reales (Joseph Sardin, CC0, bigsoundbank.com), recortados y a su tono natural.
use crate::draw::Anim::{self, *};
use std::{fs, mem::size_of, path::Path, ptr::null_mut, time::Instant};
use windows_sys::Win32::Media::Audio::*;

const RATE: u32 = 48000;
const PURR_RATE: u32 = 24000;

/// Muestras de un WAV mono de 16 bits, con el encabezado estándar de 44 bytes. Vacío si es de otra clase: sonaría a ruido.
fn pcm(wav: &[u8], rate: u32) -> Vec<i16> {
    let Some((head, data)) = wav.split_at_checked(44) else { return vec![] };
    let known = head[20..24] == [1, 0, 1, 0] && head[24..28] == rate.to_le_bytes() && head[34..36] == [16, 0] && head[36..40] == *b"data";
    if !known { return vec![] }
    data.chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]])).collect()
}

/// `meows`: los de cada gato, para que se les distinga la voz. `last`: el último que hizo cada uno.
pub struct Sounds { meows: [[Vec<i16>; 3]; 2], last: [usize; 2], purr: Vec<i16> }

impl Sounds {
    /// Los lee de la carpeta `dir`. El que falte o esté dañado no suena.
    pub fn load(dir: &Path) -> Self {
        let read = |name: &str, rate| fs::read(dir.join(name)).map_or(vec![], |wav| pcm(&wav, rate));
        Sounds {
            meows: [["kyra_1.wav", "kyra_2.wav", "kyra_3.wav"], ["naty_1.wav", "naty_2.wav", "naty_3.wav"]].map(|cat| cat.map(|name| read(name, RATE))),
            last: [0; 2],
            purr: read("ronroneo.wav", PURR_RATE),
        }
    }

    /// Lo que se oye cuando el gato `who` empieza `anim`. Casi todo va en silencio, como un gato de verdad.
    pub fn of(&mut self, anim: Anim, who: usize) -> Option<&[i16]> {
        if !matches!(anim, Meow | Cheer | Rest | Hungry) { return None }
        self.last[who] = (self.last[who] + 1) % 3;
        Some(&self.meows[who][self.last[who]][..]).filter(|pcm| !pcm.is_empty())
    }
}

/// Un sonido en curso, ya con su volumen, y cuándo empezó.
struct Voice { out: HWAVEOUT, hdr: Box<WAVEHDR>, data: Vec<i16>, start: Instant }

/// Salidas de audio que siguen abiertas entre sonidos: abrirlas cada vez retrasa unos 400 ms.
/// Son varias para que un sonido nunca corte a otro, que chasquea.
pub struct Player { voices: Vec<Voice>, purr: Option<Stream>, last: Instant }

const VOICES: usize = 2;

/// Muestras de silencio que despiertan la salida de audio. Ningún maullido es tan corto.
const HUSH: usize = 1024;

/// El ronroneo, que dura lo que haga falta: se escribe a trozos para que entre y salga poco a poco.
struct Stream { out: HWAVEOUT, chunks: Vec<(Box<WAVEHDR>, Vec<i16>)>, at: usize, gain: f32 }

/// 100 ms cada trozo; entre todos cubren la pausa más larga del bucle principal.
const CHUNK: usize = PURR_RATE as usize / 10;
const CHUNKS: usize = 4;

/// Copia en `out` lo que sigue de `purr`, que se repite sin costura, acercando poco a poco el volumen a `level`.
fn pour(purr: &[i16], at: &mut usize, gain: &mut f32, level: f32, out: &mut [i16]) {
    let (up, down) = (1. / 0.4 / PURR_RATE as f32, 1. / 0.6 / PURR_RATE as f32);
    for o in out {
        *gain = level.clamp(*gain - down, *gain + up);
        *o = (purr[*at] as f32 * *gain) as i16;
        *at = (*at + 1) % purr.len();
    }
}

/// Si ya terminó lo suyo. Sin nada escrito, `dwFlags` es 0.
fn idle(hdr: &WAVEHDR) -> bool { hdr.dwFlags == 0 || unsafe { (&raw const hdr.dwFlags).read_volatile() } & WHDR_DONE != 0 }

/// Otro maullido antes de que el anterior vaya por la mitad solo hace ruido, como al hacer clics seguidos.
fn too_soon(elapsed: f32, samples: usize) -> bool { elapsed < samples as f32 / RATE as f32 / 2. }

fn output(rate: u32) -> Option<HWAVEOUT> {
    let fmt = WAVEFORMATEX { wFormatTag: WAVE_FORMAT_PCM as u16, nChannels: 1, nSamplesPerSec: rate, nAvgBytesPerSec: rate * 2, nBlockAlign: 2, wBitsPerSample: 16, cbSize: 0 };
    let mut out = null_mut();
    (unsafe { waveOutOpen(&mut out, WAVE_MAPPER, &fmt, 0, 0, CALLBACK_NULL) } == 0).then_some(out)
}

/// Escribe `pcm`, que debe vivir hasta que termine. `hdr` tiene que estar libre.
unsafe fn write(out: HWAVEOUT, hdr: &mut WAVEHDR, pcm: &[i16]) {
    let size = size_of::<WAVEHDR>() as u32;
    unsafe {
        waveOutUnprepareHeader(out, hdr, size);
        *hdr = std::mem::zeroed();
        hdr.lpData = pcm.as_ptr() as *mut u8;
        hdr.dwBufferLength = size_of_val(pcm) as u32;
        waveOutPrepareHeader(out, hdr, size);
        waveOutWrite(out, hdr, size);
    }
}

impl Player {
    pub fn new() -> Self { Player { voices: vec![], purr: None, last: Instant::now() } }

    /// Sin salida de audio, no suena nada.
    pub fn open(&mut self) {
        if !self.voices.is_empty() { return }
        let hdr = || Box::new(unsafe { std::mem::zeroed() });
        self.voices = (0..VOICES).map_while(|_| output(RATE)).map(|out| Voice { out, hdr: hdr(), data: vec![], start: Instant::now() }).collect();
        self.purr = output(PURR_RATE).map(|out| Stream { out, chunks: (0..CHUNKS).map(|_| (hdr(), vec![0; CHUNK])).collect(), at: 0, gain: 0. });
    }

    /// Reproduce `pcm` sin cortar lo que esté sonando; sin salidas libres, no suena. `gain`: 1 es como está grabado.
    pub fn play(&mut self, pcm: &[i16], gain: f32) {
        self.last = Instant::now();
        self.open();
        // el silencio de `keep_awake` no cuenta: suena justo antes del maullido de un clic
        let busy = |v: &Voice| !idle(&v.hdr) && v.data.len() != HUSH && too_soon(v.start.elapsed().as_secs_f32(), v.data.len());
        if self.voices.iter().any(busy) { return }
        let Some(v) = self.voices.iter_mut().find(|v| idle(&v.hdr)) else { return };
        v.data = pcm.iter().map(|&x| (x as f32 * gain) as i16).collect();
        unsafe { write(v.out, &mut v.hdr, &v.data) };
        v.start = self.last;
    }

    /// Hay que llamarla en cada vuelta: mantiene el ronroneo a ese volumen y con 0 lo apaga poco a poco.
    pub fn purr(&mut self, sounds: &Sounds, level: f32) {
        if sounds.purr.is_empty() { return }
        if level > 0. { self.open() }
        let Some(s) = &mut self.purr else { return };
        for (hdr, data) in &mut s.chunks {
            if level == 0. && s.gain == 0. { return }
            if !idle(hdr) { continue }
            pour(&sounds.purr, &mut s.at, &mut s.gain, level, data);
            unsafe { write(s.out, hdr, data) };
            self.last = Instant::now();
        }
    }

    pub fn purring(&self) -> bool { self.purr.as_ref().is_some_and(|s| s.gain > 0. || s.chunks.iter().any(|c| !idle(&c.0))) }

    /// El equipo apaga el audio tras unos segundos en silencio y tarda ~1 s en volver.
    /// Se llama al usar el mouse para que el próximo sonido salga a tiempo.
    pub fn keep_awake(&mut self) {
        if self.last.elapsed().as_secs() >= 4 { self.play(&[0; HUSH], 1.) }
    }

    pub fn close(&mut self) {
        let size = size_of::<WAVEHDR>() as u32;
        for mut v in self.voices.drain(..) {
            unsafe {
                waveOutReset(v.out);
                waveOutUnprepareHeader(v.out, &mut *v.hdr, size);
                waveOutClose(v.out);
            }
        }
        if let Some(mut s) = self.purr.take() {
            unsafe {
                waveOutReset(s.out);
                for (hdr, _) in &mut s.chunks { waveOutUnprepareHeader(s.out, &mut **hdr, size); }
                waveOutClose(s.out);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn real() -> Sounds { Sounds::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("assets")) }

    #[test]
    fn missing_or_broken_files_stay_silent() {
        let mut none = Sounds::load(Path::new("no existe"));
        assert!((0..4).all(|_| none.of(Meow, 0).is_none()));
        let mut player = Player::new();
        player.purr(&none, 1.);
        assert!(!player.purring());
        let wav = fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/kyra_1.wav")).unwrap();
        assert!(!pcm(&wav, RATE).is_empty());
        for bad in [&wav[..20], &wav[..44], b"", &[0; 100]] { assert!(pcm(bad, RATE).is_empty()) }
        assert!(pcm(&wav, PURR_RATE).is_empty());
    }

    /// Volumen contenido, sin silencio, cortes bruscos ni graves que un altavoz pequeño no aguanta.
    #[test]
    fn sounds_are_soft_and_short() {
        let s = real();
        for (pcm, rate) in s.meows.iter().flatten().map(|m| (m, RATE)).chain([(&s.purr, PURR_RATE)]) {
            let v: Vec<f32> = pcm.iter().map(|&x| x as f32 / 32768.).collect();
            let rms = |v: &[f32]| (v.iter().map(|x| x * x).sum::<f32>() / v.len() as f32).sqrt();
            let peak = v.iter().fold(0f32, |m, x| m.max(x.abs()));
            assert!((0.15..0.55).contains(&peak) && rms(&v) > 0.015, "pico {peak}, media {}", rms(&v));
            let (mut low, k) = (0., 1. - (-150. * std::f32::consts::TAU / rate as f32).exp());
            let deep: Vec<f32> = v.iter().map(|x| { low += (x - low) * k; low }).collect();
            assert!(rms(&deep) < 0.036, "demasiado grave: {}", rms(&deep));
            if rate == RATE { assert!(v[0].abs() < 0.01 && v[v.len() - 1].abs() < 0.01 && v.len() < RATE as usize * 8 / 5) }
        }
    }

    #[test]
    fn each_cat_has_its_voice() {
        let mut s = real();
        let mut heard = std::collections::HashSet::new();
        for who in [0, 1] {
            let three: Vec<Vec<i16>> = (0..4).map(|_| s.of(Meow, who).unwrap().to_vec()).collect();
            assert!(three[0] != three[1] && three[1] != three[2] && three[0] == three[3]);
            heard.extend(three);
        }
        assert_eq!(heard.len(), 6);
        for a in [SwatL, SwatBoth, Dizzy, Stretch, Purr, Walk] { assert!(s.of(a, 0).is_none(), "{a:?}") }
    }

    /// Entra y sale poco a poco, da la vuelta sin saltos y acaba en silencio.
    #[test]
    fn the_purr_never_clicks() {
        let s = real();
        let steepest = |v: &[i16]| v.windows(2).map(|w| (w[1] as i32 - w[0] as i32).abs()).max().unwrap();
        let (mut at, mut gain, mut all) = (0, 0., vec![]);
        for level in [1., 0.] {
            for _ in 0..if level > 0. { 100 } else { 8 } {
                let mut chunk = vec![0; CHUNK];
                pour(&s.purr, &mut at, &mut gain, level, &mut chunk);
                all.extend(chunk);
            }
        }
        assert!(all.len() > s.purr.len() + CHUNK && steepest(&all) <= steepest(&s.purr) + 1);
        assert!(all[..240].iter().all(|x| x.abs() < 600) && all[all.len() - CHUNK..].iter().all(|x| *x == 0) && gain == 0.);
    }

    #[test]
    fn meows_are_not_stacked() {
        assert!(too_soon(0.3, 48000));
        assert!(!too_soon(0.6, 48000));
    }
}
