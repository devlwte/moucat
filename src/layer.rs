//! Ventana transparente que muestra un dibujo cuadrado.
use crate::bitmap_info;
use std::ptr::{null, null_mut};
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, UI::WindowsAndMessaging::*};

pub struct Layer { pub hwnd: HWND, pub n: usize, dc: HDC, bmp: HBITMAP, bits: *mut u32 }

impl Layer {
    pub unsafe fn new(hwnd: HWND, n: usize) -> Self {
        unsafe {
            let mut l = Layer { hwnd, n, dc: CreateCompatibleDC(null_mut()), bmp: null_mut(), bits: null_mut() };
            l.resize(n);
            l
        }
    }

    pub unsafe fn resize(&mut self, n: usize) {
        unsafe {
            let mut bits = null_mut();
            let bmp = CreateDIBSection(null_mut(), &bitmap_info(n), DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            assert!(!bmp.is_null());
            SelectObject(self.dc, bmp);
            DeleteObject(self.bmp);
            (self.n, self.bmp, self.bits) = (n, bmp, bits.cast());
        }
    }

    /// Sus `n`×`n` píxeles BGRA premultiplicados, con lo último que se dibujó.
    pub fn pixels(&mut self) -> &mut [u32] { unsafe { std::slice::from_raw_parts_mut(self.bits, self.n * self.n) } }

    /// Muestra lo que haya en `pixels`.
    pub unsafe fn show(&self, at: &POINT) {
        unsafe {
            let size = SIZE { cx: self.n as i32, cy: self.n as i32 };
            let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
            UpdateLayeredWindow(self.hwnd, null_mut(), at, &size, self.dc, &POINT { x: 0, y: 0 }, 0, &blend, ULW_ALPHA);
        }
    }

    /// Mismo dibujo en otro sitio, sin volver a subir píxeles.
    pub unsafe fn move_to(&self, at: &POINT) {
        unsafe { UpdateLayeredWindow(self.hwnd, null_mut(), at, null(), null_mut(), null(), 0, null(), 0) };
    }
}

impl Drop for Layer {
    fn drop(&mut self) {
        unsafe {
            DeleteDC(self.dc);
            DeleteObject(self.bmp);
            DestroyWindow(self.hwnd);
        }
    }
}
