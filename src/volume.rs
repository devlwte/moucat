//! Avisa a la ventana cuando cambia el volumen general o el dispositivo de salida.
use windows::{
    Win32::{
        Foundation::PROPERTYKEY,
        Media::Audio::{Endpoints::*, *},
        System::Com::*,
    },
    core::{PCWSTR, Result, implement},
};
use windows_sys::Win32::{Foundation::HWND, UI::WindowsAndMessaging::PostMessageW};

// Windows llama a estos objetos desde sus propios hilos: solo envían un mensaje.
#[implement(IAudioEndpointVolumeCallback, IMMNotificationClient)]
struct Notifier { hwnd: isize, changed: u32, device: u32 }

impl Notifier {
    fn post(&self, msg: u32) { unsafe { PostMessageW(self.hwnd as HWND, msg, 0, 0) }; }
}

impl IAudioEndpointVolumeCallback_Impl for Notifier_Impl {
    fn OnNotify(&self, _: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> Result<()> {
        self.post(self.changed);
        Ok(())
    }
}

impl IMMNotificationClient_Impl for Notifier_Impl {
    fn OnDefaultDeviceChanged(&self, flow: EDataFlow, role: ERole, _: &PCWSTR) -> Result<()> {
        if flow == eRender && role == eConsole { self.post(self.device) }
        Ok(())
    }
    fn OnDeviceStateChanged(&self, _: &PCWSTR, _: DEVICE_STATE) -> Result<()> { Ok(()) }
    fn OnDeviceAdded(&self, _: &PCWSTR) -> Result<()> { Ok(()) }
    fn OnDeviceRemoved(&self, _: &PCWSTR) -> Result<()> { Ok(()) }
    fn OnPropertyValueChanged(&self, _: &PCWSTR, _: &PROPERTYKEY) -> Result<()> { Ok(()) }
}

pub struct Volume {
    devices: IMMDeviceEnumerator,
    on_volume: IAudioEndpointVolumeCallback,
    on_device: IMMNotificationClient,
    endpoint: Option<IAudioEndpointVolume>,
    meter: Option<IAudioMeterInformation>,
}

impl Volume {
    /// `changed` y `device` son los mensajes que recibirá la ventana.
    pub fn watch(hwnd: HWND, changed: u32, device: u32) -> Result<Self> {
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
            let on_volume: IAudioEndpointVolumeCallback = Notifier { hwnd: hwnd as isize, changed, device }.into();
            let mut v = Volume {
                devices: CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?,
                on_device: windows::core::Interface::cast(&on_volume)?,
                on_volume,
                endpoint: None,
                meter: None,
            };
            v.devices.RegisterEndpointNotificationCallback(&v.on_device)?;
            v.rebind();
            Ok(v)
        }
    }

    /// Pasa a escuchar la salida predeterminada actual; sin ninguna, espera a que aparezca.
    pub fn rebind(&mut self) {
        unsafe {
            self.release();
            let device = self.devices.GetDefaultAudioEndpoint(eRender, eConsole);
            self.meter = device.as_ref().ok().and_then(|d| d.Activate(CLSCTX_ALL, None).ok());
            self.endpoint = device
                .and_then(|d| d.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None))
                .and_then(|e| e.RegisterControlChangeNotify(&self.on_volume).map(|_| e))
                .ok();
        }
    }

    /// Nivel de lo que suena ahora, de 0 a 1. No da acceso al audio.
    pub fn level(&self) -> f32 { self.meter.as_ref().and_then(|m| unsafe { m.GetPeakValue() }.ok()).unwrap_or(0.) }

    fn release(&mut self) {
        if let Some(e) = self.endpoint.take() { let _ = unsafe { e.UnregisterControlChangeNotify(&self.on_volume) }; }
    }
}

impl Drop for Volume {
    fn drop(&mut self) {
        self.release();
        let _ = unsafe { self.devices.UnregisterEndpointNotificationCallback(&self.on_device) };
    }
}
