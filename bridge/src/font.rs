//! The fonts that pages bring. A cell rebuilds them (`rebuild.rs`) under a name
//! of their own, and here Windows gets them for this process alone.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Mutex;
use windows::Win32::Foundation::HANDLE;
use windows::Win32::Graphics::Gdi::*;

static NEXT: AtomicU32 = AtomicU32::new(1);
static OPEN: Mutex<Option<HashMap<u32, isize>>> = Mutex::new(None);

fn open(data: &[u8]) -> Option<u32> {
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    let font = crate::cell::font(data, &format!("Isora{id}"))?;
    let mut count = 0u32;
    // Windows makes a copy.
    let handle = unsafe { AddFontMemResourceEx(font.as_ptr().cast(), font.len() as u32, None, &mut count) };
    if handle.0.is_null() || count == 0 {
        return None;
    }
    OPEN.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(HashMap::new).insert(id, handle.0 as isize);
    Some(id)
}

/// Loads a font and returns its number, or 0. Its family is `Isora<number>`.
///
/// # Safety
/// `data` must have `len` bytes.
#[no_mangle]
pub unsafe extern "C" fn bb_font_open(data: *const u8, len: u64) -> u64 {
    let data = std::slice::from_raw_parts(data, len as usize);
    std::panic::catch_unwind(|| open(data)).ok().flatten().unwrap_or(0) as u64
}

#[no_mangle]
pub extern "C" fn bb_font_close(id: u64) {
    let gone = OPEN.lock().unwrap_or_else(|e| e.into_inner()).as_mut().and_then(|all| all.remove(&(id as u32)));
    if let Some(handle) = gone {
        let _ = unsafe { RemoveFontMemResourceEx(HANDLE(handle as *mut _)) };
    }
}

/// How far a font goes above and below its baseline, and the space it wants
/// between lines: the numbers that Chromium uses.
///
/// # Safety
/// `font` must be a font of GDI and `out` have room for three numbers.
#[no_mangle]
pub unsafe extern "C" fn bb_font_metrics(font: u64, out: *mut i32) {
    let out = std::slice::from_raw_parts_mut(out, 3);
    let dc = CreateCompatibleDC(None);
    let old = SelectObject(dc, HGDIOBJ(font as *mut _));
    let mut room = [0u64; 256];
    let about = room.as_mut_ptr().cast::<OUTLINETEXTMETRICW>();
    if GetOutlineTextMetricsW(dc, size_of_val(&room) as u32, Some(about)) != 0 && (*about).otmMacAscent > 0 {
        let m = &*about;
        out.copy_from_slice(&[m.otmMacAscent, m.otmMacDescent.abs(), m.otmMacLineGap as i32]);
    } else {
        let mut m = TEXTMETRICW::default();
        let _ = GetTextMetricsW(dc, &mut m);
        out.copy_from_slice(&[m.tmAscent, m.tmDescent, m.tmExternalLeading]);
    }
    SelectObject(dc, old);
    let _ = DeleteDC(dc);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_font_can_be_opened_and_closed() {
        let arial = std::fs::read("C:/Windows/Fonts/arialbd.ttf").unwrap();
        let id = open(&arial).unwrap();
        assert!(OPEN.lock().unwrap().as_ref().unwrap().contains_key(&id));
        bb_font_close(id as u64);
        assert!(!OPEN.lock().unwrap().as_ref().unwrap().contains_key(&id));
    }
}
