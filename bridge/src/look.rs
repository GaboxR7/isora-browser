//! Isora's logo. The rest of what GDI cannot draw well is in Blood, in
//! `apps/motor/smooth.blood`. Places come in the units of the device
//! context and are drawn in real pixels.

use windows::Win32::Foundation::{COLORREF, POINT, RECT};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::WindowsAndMessaging::{CreateIconIndirect, ICONINFO};

struct Area {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}

/// Runs `draw` with the context in real pixels.
unsafe fn in_pixels(dc: u64, x: i32, y: i32, w: i32, h: i32, draw: impl FnOnce(HDC, Area)) {
    let dc = HDC(dc as *mut _);
    let mut p = [POINT { x, y }, POINT { x: x + w, y: y + h }];
    let _ = LPtoDP(dc, &mut p);
    let state = SaveDC(dc);
    SetMapMode(dc, MM_TEXT);
    let area = Area { x: p[0].x, y: p[0].y, w: p[1].x - p[0].x, h: p[1].y - p[0].y };
    if area.w > 0 && area.h > 0 && area.w < 16384 && area.h < 16384 {
        draw(dc, area);
    }
    let _ = RestoreDC(dc, state);
}

pub fn bitmap(w: i32, h: i32) -> Option<(HBITMAP, *mut u32)> {
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut bits = std::ptr::null_mut();
    let made = unsafe { CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0) }.ok()?;
    (!bits.is_null()).then_some((made, bits as *mut u32))
}

/// Blends a tile whose pixels, premultiplied, come from `pixel`.
unsafe fn tile(dc: HDC, x: i32, y: i32, w: i32, h: i32, mut pixel: impl FnMut(i32, i32) -> u32) {
    let Some((made, bits)) = bitmap(w, h) else { return };
    let pixels = std::slice::from_raw_parts_mut(bits, (w * h) as usize);
    for (i, p) in pixels.iter_mut().enumerate() {
        *p = pixel(i as i32 % w, i as i32 / w);
    }
    let source = CreateCompatibleDC(None);
    let old = SelectObject(source, made.into());
    let blend = BLENDFUNCTION { BlendOp: 0, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: 1 };
    let _ = GdiAlphaBlend(dc, x, y, w, h, source, 0, 0, w, h, blend);
    SelectObject(source, old);
    let _ = DeleteDC(source);
    let _ = DeleteObject(made.into());
}

/// A box of one colour, in real pixels.
///
/// # Safety
/// `dc` must be a device context.
pub unsafe fn solid(dc: HDC, r: RECT, color: u32) {
    SetDCBrushColor(dc, COLORREF((color & 0xFF) << 16 | color & 0xFF00 | color >> 16 & 0xFF));
    FillRect(dc, &r, HBRUSH(GetStockObject(DC_BRUSH).0));
}

/// The same with smooth round corners.
///
/// # Safety
/// `dc` must be a device context.
pub unsafe fn rounded(dc: HDC, r: RECT, radius: f32, color: u32) {
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    if w <= 0 || h <= 0 || w > 8192 || h > 8192 {
        return;
    }
    // How far a point goes into the corner, along one side.
    let into = |p: i32, n: i32| (radius - p as f32 - 0.5).max(p as f32 + 0.5 - (n as f32 - radius)).max(0.0);
    tile(dc, r.left, r.top, w, h, |x, y| faded(color, radius - into(x, w).hypot(into(y, h)) + 0.5));
}

/// The small emblem as a picture for our own pages, in the form of `draw.rs`.
pub fn emblem(size: i32) -> Vec<u8> {
    let n = size as u32;
    let head = [n, n, n, n, 0];
    head.into_iter().chain(logo(size, false)).flat_map(u32::to_le_bytes).collect()
}

/// `color` with only `part` of its strength, premultiplied.
pub fn faded(color: u32, part: f32) -> u32 {
    let a = (color >> 24) as f32 / 255.0 * part.clamp(0.0, 1.0);
    let c = |shift: u32| ((color >> shift & 255) as f32 * a + 0.5) as u32;
    ((a * 255.0 + 0.5) as u32) << 24 | c(16) << 16 | c(8) << 8 | c(0)
}

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

/// The whole logo, emblem over name, on nothing.
static LOGO: &[u8] = include_bytes!("../../assets/isora.png");
/// The emblem's place in it: left, top, width, height.
const EMBLEM: (u32, u32, u32, u32) = (80, 4, 950, 440);

/// The emblem without its orbit and star, for sizes where they would only be
/// dust: the red sun and the slanted letter. Points go from -1 to 1.
fn mark_at(x: f32, y: f32) -> Option<[f32; 3]> {
    // In the points of the original drawing.
    let (x, y) = (x * 180.0 + 776.0, y * 180.0 + 355.0);
    let slant = |x0: f32| x - (x0 - (y - 247.0) * 0.6245);
    let rounded = if y < 262.0 { (262.0 - y).powi(2) / 60.0 } else { 0.0 };
    if (221.0..=492.0).contains(&y) && slant(845.0) >= rounded && slant(942.0) <= 0.0 {
        return Some([245.0, 240.0, 236.0]);
    }
    ((x - 738.0).hypot(y - 354.0) <= 138.0 && slant(820.0) <= 0.0).then_some([210.0, 18.0, 26.0])
}

/// The dark square behind an icon.
fn plate_at(x: f32, y: f32) -> Option<[f32; 3]> {
    let (px, py) = (x.abs() - 0.54, y.abs() - 0.54);
    let inside = px.max(0.0).hypot(py.max(0.0)) < 0.42 && px < 0.42 && py < 0.42;
    inside.then(|| mix([30.0, 30.0, 33.0], [6.0, 6.0, 7.0], y * 0.5 + 0.5))
}

/// The logo, or only its emblem, `w` pixels wide; premultiplied, with its height.
fn picture(w: i32, emblem: bool) -> (Vec<u32>, i32) {
    let Ok(all) = image::load_from_memory(LOGO) else { return (vec![0; w as usize], 1) };
    let mut all = all.to_rgba8();
    for p in all.pixels_mut() {
        let a = p.0[3] as u32;
        for c in 0..3 {
            p.0[c] = (p.0[c] as u32 * a / 255) as u8;
        }
    }
    if emblem {
        all = image::imageops::crop_imm(&all, EMBLEM.0, EMBLEM.1, EMBLEM.2, EMBLEM.3).to_image();
    }
    let h = (w as u32 * all.height() / all.width()).max(1);
    let small = image::imageops::resize(&all, w as u32, h, image::imageops::FilterType::Triangle);
    let pixels = small.pixels().map(|p| {
        let [r, g, b, a] = p.0.map(|v| v as u32);
        a << 24 | r.min(a) << 16 | g.min(a) << 8 | b.min(a)
    });
    (pixels.collect(), h as i32)
}

/// The square logo's pixels, premultiplied. `plate` puts it on a dark square;
/// big ones carry the whole emblem.
pub fn logo(size: i32, plate: bool) -> Vec<u32> {
    const FINE: i32 = 6;
    let whole = plate && size >= 64;
    let mut out = Vec::with_capacity((size * size) as usize);
    for i in 0..size * size {
        let (mut sum, mut hits) = ([0.0f32; 3], 0.0);
        for k in 0..FINE * FINE {
            let at = |p: i32, q: i32| (p as f32 + (q as f32 + 0.5) / FINE as f32) / size as f32 * 2.0 - 1.0;
            let (x, y) = (at(i % size, k % FINE), at(i / size, k / FINE));
            let c = if whole {
                None
            } else if plate {
                mark_at(x / 0.78, y / 0.78)
            } else {
                mark_at(x, y)
            };
            if let Some(c) = c.or_else(|| if plate { plate_at(x, y) } else { None }) {
                sum = [sum[0] + c[0], sum[1] + c[1], sum[2] + c[2]];
                hits += 1.0;
            }
        }
        let all = (FINE * FINE) as f32;
        let v = |x: f32| (x / all + 0.5) as u32;
        out.push(v(hits * 255.0) << 24 | v(sum[0]) << 16 | v(sum[1]) << 8 | v(sum[2]));
    }
    if whole {
        let w = size * 84 / 100;
        let (emblem, h) = picture(w, true);
        for (i, p) in emblem.iter().enumerate() {
            let (x, y) = (i as i32 % w + (size - w) / 2, i as i32 / w + (size - h) / 2);
            let under = &mut out[(y * size + x) as usize];
            let rest = 255 - (p >> 24);
            let old = *under;
            let c = |shift: u32| ((p >> shift & 255) + (old >> shift & 255) * rest / 255).min(255) << shift;
            *under = c(24) | c(16) | c(8) | c(0);
        }
    }
    out
}

/// Draws the small emblem without a square.
///
/// # Safety
/// `dc` must be a device context.
#[no_mangle]
pub unsafe extern "C" fn bb_logo(dc: u64, x: i32, y: i32, size: i32) {
    in_pixels(dc, x, y, size, size, |dc, a| {
        let pixels = logo(a.w, false);
        tile(dc, a.x, a.y, a.w, a.w, |px, py| pixels[(py * a.w + px) as usize]);
    });
}

/// Draws the whole logo, `w` wide.
///
/// # Safety
/// `dc` must be a device context.
#[no_mangle]
pub unsafe extern "C" fn bb_emblem(dc: u64, x: i32, y: i32, w: i32) {
    thread_local! {
        // The start page draws it again with every letter that is typed.
        static LAST: std::cell::RefCell<(i32, Vec<u32>, i32)> = const { std::cell::RefCell::new((0, Vec::new(), 0)) };
    }
    in_pixels(dc, x, y, w, w, |dc, a| {
        LAST.with_borrow_mut(|last| {
            if last.0 != a.w {
                let (pixels, h) = picture(a.w, false);
                *last = (a.w, pixels, h);
            }
            tile(dc, a.x, a.y, a.w, last.2, |px, py| last.1[(py * a.w + px) as usize]);
        });
    });
}

/// The logo as an icon for the window, or 0.
#[no_mangle]
pub extern "C" fn bb_icon(size: u32) -> u64 {
    let size = size.clamp(16, 256) as i32;
    let Some((color, bits)) = bitmap(size, size) else { return 0 };
    unsafe {
        std::ptr::copy_nonoverlapping(logo(size, true).as_ptr(), bits, (size * size) as usize);
        let mask = CreateBitmap(size, size, 1, 1, None);
        let made = CreateIconIndirect(&ICONINFO { fIcon: true.into(), xHotspot: 0, yHotspot: 0, hbmMask: mask, hbmColor: color });
        let _ = DeleteObject(mask.into());
        let _ = DeleteObject(color.into());
        made.map_or(0, |icon| icon.0 as u64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logo_is_premultiplied() {
        for plate in [true, false] {
            let l = logo(32, plate);
            assert!(l.iter().all(|p| (0..3).all(|c| (p >> (c * 8) & 255) <= p >> 24)));
            assert_eq!(l[0] >> 24, 0);
            assert!(l.iter().any(|p| p >> 24 == 255));
        }
    }
}