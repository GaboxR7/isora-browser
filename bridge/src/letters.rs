//! Letters with smooth curves. GDI smooths them only sideways, and less if the
//! user has that turned off in Windows. DirectWrite tells how much of each
//! pixel a letter covers, and it is mixed here into the picture of the window.
//! What this cannot do is left to GDI.

use std::cell::RefCell;
use std::collections::HashMap;
use std::mem::{size_of, transmute_copy, zeroed};
use windows::Win32::Foundation::{POINT, RECT, SIZE};
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Gdi::*;

/// Fonts kept open at most.
const MOST_FACES: usize = 32;

struct Writer {
    factory: IDWriteFactory2,
    interop: IDWriteGdiInterop,
    /// By what describes the font: handles are used again for others. None is
    /// one that DirectWrite cannot open.
    faces: HashMap<Vec<u8>, Option<IDWriteFontFace>>,
    /// From a colour to its light, and back.
    light: [f32; 256],
    dark: Vec<u8>,
}

thread_local! {
    static WRITER: RefCell<Option<Writer>> = const { RefCell::new(None) };
}

const GAMMA: f32 = 1.4;
const STEPS: usize = 1023;

fn start() -> Option<Writer> {
    unsafe {
        let factory: IDWriteFactory2 = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED).ok()?;
        let interop = factory.GetGdiInterop().ok()?;
        Some(Writer {
            factory,
            interop,
            faces: HashMap::new(),
            light: std::array::from_fn(|i| (i as f32 / 255.0).powf(GAMMA)),
            dark: (0..=STEPS).map(|i| ((i as f32 / STEPS as f32).powf(1.0 / GAMMA) * 255.0 + 0.5) as u8).collect(),
        })
    }
}

/// Letters that go one after another, each one a glyph.
fn simple(c: u16) -> bool {
    matches!(c, 0x20..=0x2FF | 0x370..=0x482 | 0x48A..=0x52F | 0x1E00..=0x1FFF | 0x2010..=0x2027 | 0x2030..=0x2DFF | 0x3000..=0x3029 | 0x3030..=0x3098 | 0x309B..=0x9FFF | 0xAC00..=0xD7A3 | 0xE000..=0xFAFF | 0xFF01..=0xFFEE)
}

/// Whether the user wants smooth letters in Windows. Asked once.
fn wanted() -> bool {
    use windows::Win32::UI::WindowsAndMessaging::*;
    static WANTED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *WANTED.get_or_init(|| unsafe {
        // Our checks look at both ways.
        if crate::user::hidden() && std::env::var_os("ISORA_LETRAS").is_some() {
            return true;
        }
        let mut on = 1i32;
        let _ = SystemParametersInfoW(SPI_GETFONTSMOOTHING, 0, Some((&mut on as *mut i32).cast()), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
        on != 0
    })
}

/// Letters of whole pixels, for who has smoothing turned off. None for the
/// symbols, whose curves need it.
unsafe fn sharp(dc: HDC, chars: &[u16], steps: &[i32], x: i32, y: i32) -> Option<()> {
    let mut font: LOGFONTW = zeroed();
    if GetObjectW(GetCurrentObject(dc, OBJ_FONT), size_of::<LOGFONTW>() as i32, Some((&mut font as *mut LOGFONTW).cast())) == 0 {
        return None;
    }
    let name = String::from_utf16_lossy(&font.lfFaceName);
    if name.starts_with("Segoe Fluent Icons") {
        return None;
    }
    font.lfQuality = NONANTIALIASED_QUALITY;
    // In real pixels, where each letter has the width it was made for.
    let mut at = [POINT { x, y }, POINT { x: x + 1000, y: y + 1000 }];
    if GetGraphicsMode(dc) != GM_COMPATIBLE.0 as i32 || !LPtoDP(dc, &mut at).as_bool() {
        return None;
    }
    let scale = (at[1].x - at[0].x) as f32 / 1000.0;
    if scale <= 0.0 || (scale - (at[1].y - at[0].y) as f32 / 1000.0).abs() > 0.01 {
        return None;
    }
    font.lfHeight = (font.lfHeight as f32 * scale).round() as i32;
    let own = CreateFontIndirectW(&font);
    if own.is_invalid() {
        return None;
    }
    let state = SaveDC(dc);
    SetMapMode(dc, MM_TEXT);
    let _ = DPtoLP(dc, &mut at[..1]);
    SelectObject(dc, own.into());
    let (mut wide, mut size) = (vec![0i32; chars.len()], SIZE::default());
    let known = GetTextExtentExPointW(dc, windows::core::PCWSTR(chars.as_ptr()), chars.len() as i32, 0, None, Some(wide.as_mut_ptr()), &mut size).as_bool();
    if known {
        for i in (1..wide.len()).rev() {
            wide[i] -= wide[i - 1];
        }
        fit(chars, &mut wide, (steps.iter().sum::<i32>() as f32 * scale).round() as i32);
    }
    let done = known && ExtTextOutW(dc, at[0].x, at[0].y, ETO_OPTIONS(0), None, windows::core::PCWSTR(chars.as_ptr()), chars.len() as u32, Some(wide.as_ptr())).as_bool();
    let _ = RestoreDC(dc, state);
    let _ = DeleteObject(own.into());
    done.then_some(())
}

/// Brings a line close to the room it was given: its spaces take up to 2 pixels
/// each or give one. If it is still 3 too long, some letters give one.
fn fit(chars: &[u16], wide: &mut [i32], room: i32) {
    let spaces: Vec<usize> = (0..chars.len()).filter(|i| chars[*i] == 0x20).collect();
    let mut left = room - wide.iter().sum::<i32>();
    for (n, i) in spaces.iter().enumerate() {
        let part = (left / (spaces.len() - n) as i32).clamp(-1, 2);
        wide[*i] += part;
        left -= part;
    }
    let over = (-left - 3).clamp(0, wide.len() as i32) as usize;
    for n in 0..over {
        wide[n * chars.len() / over] -= 1;
    }
}

/// Writes with the font, the colour and the base line of `dc`; `steps` is how
/// wide each letter is, in the units of `dc`. Returns None if GDI has to do it.
///
/// # Safety
/// `dc` must be a device context whose picture, if it has one, starts on top.
pub unsafe fn write(dc: HDC, chars: &[u16], steps: &[i32], x: i32, y: i32) -> Option<()> {
    if !wanted() && !chars.is_empty() && chars.len() == steps.len() {
        let aligned = SetTextAlign(dc, TA_BASELINE);
        let done = sharp(dc, chars, steps, x, y);
        SetTextAlign(dc, TEXT_ALIGN_OPTIONS(aligned));
        if done.is_some() {
            return done;
        }
    }
    if chars.is_empty() || chars.len() != steps.len() || !chars.iter().all(|c| simple(*c)) || GetGraphicsMode(dc) != GM_COMPATIBLE.0 as i32 {
        return None;
    }
    let mut picture: DIBSECTION = zeroed();
    let bitmap = GetCurrentObject(dc, OBJ_BITMAP);
    if GetObjectW(bitmap, size_of::<DIBSECTION>() as i32, Some((&mut picture as *mut DIBSECTION).cast())) != size_of::<DIBSECTION>() as i32 {
        return None;
    }
    let b = picture.dsBm;
    if b.bmBits.is_null() || b.bmBitsPixel != 32 || b.bmWidth <= 0 || b.bmHeight <= 0 || b.bmWidthBytes < b.bmWidth * 4 {
        return None;
    }
    // Where it may draw, in pixels.
    let mut seen = RECT { left: 0, top: 0, right: b.bmWidth, bottom: b.bmHeight };
    let region = CreateRectRgn(0, 0, 0, 0);
    let clipped = GetClipRgn(dc, region);
    let mut within = RECT::default();
    let kind = GetRgnBox(region, &mut within);
    let _ = DeleteObject(region.into());
    if clipped < 0 || (clipped == 1 && kind == COMPLEXREGION) {
        return None;
    }
    if clipped == 1 {
        seen = common(seen, within);
        if kind == NULLREGION || empty(seen) {
            return Some(());
        }
    }
    let mut font: LOGFONTW = zeroed();
    if GetObjectW(GetCurrentObject(dc, OBJ_FONT), size_of::<LOGFONTW>() as i32, Some((&mut font as *mut LOGFONTW).cast())) == 0 || font.lfHeight >= 0 || font.lfEscapement != 0 {
        return None;
    }
    let mut at = [POINT { x, y }, POINT { x: x + 1000, y: y + 1000 }];
    if !LPtoDP(dc, &mut at).as_bool() {
        return None;
    }
    let scale = (at[1].y - at[0].y) as f32 / 1000.0;
    let across = (at[1].x - at[0].x) as f32 / 1000.0;
    if !(0.2..=10.0).contains(&scale) || (scale - across).abs() > 0.01 {
        return None;
    }
    let size = -font.lfHeight as f32 * scale;
    if size > 400.0 {
        return None;
    }
    let ink = GetTextColor(dc).0;
    WRITER.with_borrow_mut(|w| {
        if w.is_none() {
            *w = start();
        }
        let w = w.as_mut()?;
        // Its height does not change the letters.
        let mut key = std::slice::from_raw_parts((&font as *const LOGFONTW).cast::<u8>(), size_of::<LOGFONTW>()).to_vec();
        key[..8].fill(0);
        if w.faces.len() >= MOST_FACES && !w.faces.contains_key(&key) {
            w.faces.clear();
        }
        let interop = &w.interop;
        let face = w.faces.entry(key).or_insert_with(|| interop.CreateFontFaceFromHdc(dc).ok()).clone()?;
        let codes: Vec<u32> = chars.iter().map(|c| *c as u32).collect();
        let mut glyphs = vec![0u16; codes.len()];
        face.GetGlyphIndices(codes.as_ptr(), codes.len() as u32, glyphs.as_mut_ptr()).ok()?;
        if glyphs.contains(&0) {
            return None;
        }
        let advances: Vec<f32> = steps.iter().map(|s| *s as f32 * scale).collect();
        let mut run: DWRITE_GLYPH_RUN = zeroed();
        // Lent, not given: `face` lives longer than the run.
        run.fontFace = transmute_copy(&face);
        run.fontEmSize = size;
        run.glyphCount = glyphs.len() as u32;
        run.glyphIndices = glyphs.as_ptr();
        run.glyphAdvances = advances.as_ptr();
        let look = w.factory.CreateGlyphRunAnalysis(&run, None, DWRITE_RENDERING_MODE_NATURAL_SYMMETRIC, DWRITE_MEASURING_MODE_NATURAL, DWRITE_GRID_FIT_MODE_DEFAULT, DWRITE_TEXT_ANTIALIAS_MODE_CLEARTYPE, at[0].x as f32, at[0].y as f32).ok()?;
        let area = common(look.GetAlphaTextureBounds(DWRITE_TEXTURE_CLEARTYPE_3x1).ok()?, seen);
        if empty(area) {
            return Some(());
        }
        let (wide, tall) = ((area.right - area.left) as usize, (area.bottom - area.top) as usize);
        let mut cover = vec![0u8; wide * tall * 3];
        look.CreateAlphaTexture(DWRITE_TEXTURE_CLEARTYPE_3x1, &area, &mut cover).ok()?;
        let _ = GdiFlush();
        // Red, green, blue.
        let ink = [ink & 255, ink >> 8 & 255, ink >> 16 & 255];
        let shine = (ink[0] * 30 + ink[1] * 59 + ink[2] * 11) as f32 / 25500.0;
        // Dark letters look thinner than they are.
        let more = 0.5 * (1.0 - shine);
        let ink = ink.map(|c| w.light[c as usize]);
        for row in 0..tall {
            let line = b.bmBits.cast::<u8>().add((area.top as usize + row) * b.bmWidthBytes as usize + area.left as usize * 4);
            let line = std::slice::from_raw_parts_mut(line, wide * 4);
            for (dot, part) in line.chunks_exact_mut(4).zip(cover[row * wide * 3..].chunks_exact(3)) {
                for c in 0..3 {
                    if part[c] == 0 {
                        continue;
                    }
                    let a = part[c] as f32 / 255.0;
                    let a = a * (1.0 + more) / (1.0 + a * more);
                    let under = w.light[dot[2 - c] as usize];
                    dot[2 - c] = w.dark[((under + (ink[c] - under) * a) * STEPS as f32 + 0.5) as usize & STEPS];
                }
            }
        }
        Some(())
    })
}

fn common(a: RECT, b: RECT) -> RECT {
    RECT { left: a.left.max(b.left), top: a.top.max(b.top), right: a.right.min(b.right), bottom: a.bottom.min(b.bottom) }
}

fn empty(r: RECT) -> bool {
    r.right <= r.left || r.bottom <= r.top
}

/// Writes `len` letters, or returns 0 if GDI has to do it.
///
/// # Safety
/// `chars` and `steps` must have `len` numbers, and `dc` as in `write`.
#[no_mangle]
pub unsafe extern "C" fn bb_letters(dc: u64, chars: *const u16, steps: *const i32, len: u64, x: i32, y: i32) -> i32 {
    let (chars, steps) = (std::slice::from_raw_parts(chars, len as usize), std::slice::from_raw_parts(steps, len as usize));
    let done = std::panic::catch_unwind(|| write(HDC(dc as *mut _), chars, steps, x, y));
    done.ok().flatten().is_some() as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_fits_its_room() {
        let text: Vec<u16> = "ab cd ef".encode_utf16().collect();
        let sum = |room: i32| {
            let mut wide = vec![8; 8];
            fit(&text, &mut wide, room);
            wide.iter().sum::<i32>()
        };
        assert_eq!((sum(64), sum(66), sum(61), sum(90), sum(55)), (64, 66, 62, 68, 58));
    }

    #[test]
    fn letters_are_mixed_into_a_picture() {
        unsafe {
            let head = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: 60, biHeight: -30, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
            let mut bits = std::ptr::null_mut();
            let picture = CreateDIBSection(None, &head, DIB_RGB_COLORS, &mut bits, None, 0).unwrap();
            let dc = CreateCompatibleDC(None);
            SelectObject(dc, picture.into());
            let font = CreateFontW(-16, 0, 0, 0, 400, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, 0, windows::core::w!("Segoe UI"));
            SelectObject(dc, font.into());
            SetBkMode(dc, TRANSPARENT);
            SetTextColor(dc, windows::Win32::Foundation::COLORREF(0xFFFFFF));
            IntersectClipRect(dc, 0, 0, 30, 30);
            let text: Vec<u16> = "OOOO".encode_utf16().collect();
            assert!(write(dc, &text, &[12; 4], 4, 20).is_some());
            let _ = GdiFlush();
            let dots = std::slice::from_raw_parts(bits.cast::<u32>(), 60 * 30);
            let lit = |from: usize, to: usize| (0..30).flat_map(|y| (from..to).map(move |x| y * 60 + x)).filter(|i| dots[*i] & 0xFFFFFF != 0).count();
            assert!(lit(0, 30) > 20 && lit(30, 60) == 0);
        }
    }
}