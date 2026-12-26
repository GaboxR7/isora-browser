//! Video through Windows Media Foundation. Windows downloads, decodes and
//! plays the sound; every frame is copied into memory that Blood draws.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;
use windows::core::{implement, Interface, Result, BSTR};
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppBGR, IWICBitmap, IWICImagingFactory,
    WICBitmapCacheOnDemand,
};
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
};

#[implement(IMFMediaEngineNotify)]
struct Listener {
    error: Arc<AtomicU32>,
}

impl IMFMediaEngineNotify_Impl for Listener_Impl {
    fn EventNotify(&self, event: u32, param1: usize, _param2: u32) -> Result<()> {
        if event == MF_MEDIA_ENGINE_EVENT_ERROR.0 as u32 {
            self.error.store(param1.max(1) as u32, Ordering::Relaxed);
        }
        Ok(())
    }
}

pub struct Video {
    engine: IMFMediaEngine,
    error: Arc<AtomicU32>,
    wic: IWICImagingFactory,
    surface: Option<(IWICBitmap, u32, u32)>,
    last: i64,
}

impl Video {
    fn open(url: &str) -> Result<Video> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            MFStartup(MF_VERSION, MFSTARTUP_FULL)?;
            let error = Arc::new(AtomicU32::new(0));
            let notify: IMFMediaEngineNotify = Listener { error: error.clone() }.into();
            let mut attributes = None;
            MFCreateAttributes(&mut attributes, 2)?;
            let attributes = attributes.unwrap();
            attributes.SetUnknown(&MF_MEDIA_ENGINE_CALLBACK, &notify)?;
            // DXGI_FORMAT_B8G8R8X8_UNORM
            attributes.SetUINT32(&MF_MEDIA_ENGINE_VIDEO_OUTPUT_FORMAT, 88)?;
            let factory: IMFMediaEngineClassFactory =
                CoCreateInstance(&CLSID_MFMediaEngineClassFactory, None, CLSCTX_INPROC_SERVER)?;
            let engine = factory.CreateInstance(0, &attributes)?;
            let wic = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            engine.SetSource(&BSTR::from(url))?;
            Ok(Video { engine, error, wic, surface: None, last: -1 })
        }
    }

    /// Width, height, position and length in ms, paused, ended, error, ready.
    fn info(&self) -> [i64; 8] {
        let (mut w, mut h) = (0, 0);
        let ms = |s: f64| if s.is_finite() { (s * 1000.0) as i64 } else { 0 };
        unsafe {
            let _ = self.engine.GetNativeVideoSize(Some(&mut w), Some(&mut h));
            [
                w as i64,
                h as i64,
                ms(self.engine.GetCurrentTime()),
                ms(self.engine.GetDuration()),
                self.engine.IsPaused().as_bool() as i64,
                self.engine.IsEnded().as_bool() as i64,
                self.error.load(Ordering::Relaxed) as i64,
                self.engine.GetReadyState() as i64,
            ]
        }
    }

    /// Copies the current frame, scaled to `w` by `h`, if it is a new one.
    fn frame(&mut self, w: u32, h: u32, out: &mut [u8]) -> Result<bool> {
        unsafe {
            if !matches!(&self.surface, Some((_, sw, sh)) if *sw == w && *sh == h) {
                let bitmap = self.wic.CreateBitmap(w, h, &GUID_WICPixelFormat32bppBGR, WICBitmapCacheOnDemand)?;
                self.surface = Some((bitmap, w, h));
                self.last = -1;
            }
            let time = self.engine.OnVideoStreamTick()?;
            if time == self.last || self.engine.GetReadyState() < 2 {
                return Ok(false);
            }
            let Some((bitmap, ..)) = &self.surface else { return Ok(false) };
            let area = RECT { left: 0, top: 0, right: w as i32, bottom: h as i32 };
            let black = MFARGB { rgbBlue: 0, rgbGreen: 0, rgbRed: 0, rgbAlpha: 255 };
            self.engine.TransferVideoFrame(bitmap, None, &area, Some(&black))?;
            bitmap.cast::<windows::Win32::Graphics::Imaging::IWICBitmapSource>()?.CopyPixels(
                std::ptr::null(),
                w * 4,
                out,
            )?;
            self.last = time;
            Ok(true)
        }
    }

    fn command(&self, what: u32, value: i64) {
        unsafe {
            let _ = match what {
                0 => self.engine.Pause(),
                1 => self.engine.Play(),
                2 => self.engine.SetCurrentTime(value as f64 / 1000.0),
                3 => self.engine.SetVolume((value as f64 / 100.0).clamp(0.0, 1.0)),
                _ => self.engine.SetMuted(value != 0),
            };
        }
    }
}

impl Drop for Video {
    fn drop(&mut self) {
        unsafe {
            let _ = self.engine.Shutdown();
            let _ = MFShutdown();
        }
    }
}

/// Starts loading the video at a UTF-8 address. Returns 0 on failure.
///
/// # Safety
/// `url` must point to `len` readable bytes.
#[no_mangle]
pub unsafe extern "C" fn bb_video_open(url: *const u8, len: usize) -> u64 {
    if url.is_null() {
        return 0;
    }
    let url = String::from_utf8_lossy(std::slice::from_raw_parts(url, len)).into_owned();
    match std::panic::catch_unwind(|| Video::open(&url)) {
        Ok(Ok(video)) => Box::into_raw(Box::new(video)) as u64,
        _ => 0,
    }
}

/// # Safety
/// `video` must come from `bb_video_open` and `out` hold 8 numbers.
#[no_mangle]
pub unsafe extern "C" fn bb_video_info(video: u64, out: *mut i64) {
    let info = (*(video as *const Video)).info();
    std::ptr::copy_nonoverlapping(info.as_ptr(), out, 8);
}

/// Writes a new BGRX frame and returns 1, or returns 0 when there is none.
///
/// # Safety
/// `video` must come from `bb_video_open` and `out` hold `cap` bytes.
#[no_mangle]
pub unsafe extern "C" fn bb_video_frame(video: u64, w: u32, h: u32, out: *mut u8, cap: usize) -> u32 {
    let size = w as usize * h as usize * 4;
    if size == 0 || size > cap {
        return 0;
    }
    let out = std::slice::from_raw_parts_mut(out, size);
    (*(video as *mut Video)).frame(w, h, out).unwrap_or(false) as u32
}

/// 0 pause, 1 play, 2 go to ms, 3 volume in percent, 4 mute.
///
/// # Safety
/// `video` must come from `bb_video_open`.
#[no_mangle]
pub unsafe extern "C" fn bb_video_command(video: u64, what: u32, value: i64) {
    (*(video as *const Video)).command(what, value);
}

/// # Safety
/// `video` must come from `bb_video_open` and not be used again.
#[no_mangle]
pub unsafe extern "C" fn bb_video_close(video: u64) {
    if video != 0 {
        drop(Box::from_raw(video as *mut Video));
    }
}
