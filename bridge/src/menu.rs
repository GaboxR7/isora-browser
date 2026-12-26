//! The menus. Windows opens them, walks through them and closes them; what they
//! look like is drawn here, so that they are as black as the rest of Isora.

use crate::look::{rounded, solid};
use std::ffi::c_void;
use windows::core::w;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::Controls::{DRAWITEMSTRUCT, MEASUREITEMSTRUCT, ODS_SELECTED, ODT_MENU};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::*;

/// What the first letter of a line says: a menu inside, its end, a line with a
/// mark, one that cannot be picked.
const INSIDE: char = '\u{1}';
const OUTSIDE: char = '\u{2}';
const MARKED: char = '\u{3}';
const DEAD: char = '\u{4}';

const BACK: u32 = 0xFF111113;
const LIT: u32 = 0xFF2A2A2E;
const EDGE: u32 = 0xFF2B2B2F;
const TEXT: u32 = 0xFFF3F0EE;
const FAINT: u32 = 0xFF948E93;
const OFF: u32 = 0xFF69646A;
const ACCENT: u32 = 0xFFE5323A;

/// Sizes at a scale of 100 %.
const LINE: i32 = 32;
const RULE: i32 = 9;
const TEXT_X: i32 = 42;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Rule,
    Plain,
    Inside,
    Marked,
    Dead,
}

/// Windows keeps the address of one of these for each line. The first three
/// are what it reads to a screen reader, which cannot see what is drawn.
#[repr(C)]
struct Item {
    signature: u32,
    len: u32,
    said: *const u16,
    name: Vec<u16>,
    key: Vec<u16>,
    glyph: Option<char>,
    kind: Kind,
}

/// A line of `bb_menu` without what opens and closes other menus.
fn item(line: &str) -> Item {
    let kind = match line.chars().next() {
        None => Kind::Rule,
        Some(INSIDE) => Kind::Inside,
        Some(MARKED) => Kind::Marked,
        Some(DEAD) => Kind::Dead,
        Some(_) => Kind::Plain,
    };
    let words = line.trim_start_matches([INSIDE, OUTSIDE, MARKED, DEAD]);
    let glyph = words.chars().next().filter(|c| ('\u{E700}'..='\u{F8FF}').contains(c));
    let words = &words[glyph.map_or(0, char::len_utf8)..];
    let (name, key) = words.split_once('\t').unwrap_or((words, ""));
    let key = if key == "apagada" { crate::words::t(key).to_string() } else { crate::words::keys(key) };
    let name: Vec<u16> = crate::words::t(name).encode_utf16().chain([0]).collect();
    // The words do not move when the item does.
    Item { signature: 0xAA0DF00D, len: name.len() as u32 - 1, said: name.as_ptr(), name, key: key.encode_utf16().collect(), glyph, kind }
}

fn color(argb: u32) -> COLORREF {
    COLORREF((argb & 0xFF) << 16 | argb & 0xFF00 | argb >> 16 & 0xFF)
}

unsafe fn font(size: i32, symbols: bool) -> HFONT {
    let face = if symbols { w!("Segoe Fluent Icons") } else { w!("Segoe UI") };
    CreateFontW(-size, 0, 0, 0, 400, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, 0, face)
}

unsafe fn wide(dc: HDC, text: &[u16]) -> i32 {
    let mut size = SIZE::default();
    let _ = GetTextExtentPoint32W(dc, text, &mut size);
    size.cx
}

/// Writes in the middle of the height of `r`; `how` says on which side.
unsafe fn write(dc: HDC, font: HFONT, text: &[u16], r: RECT, ink: u32, how: DRAW_TEXT_FORMAT) {
    let (mut r, mut text) = (r, text.to_vec());
    let old = SelectObject(dc, font.into());
    SetBkMode(dc, TRANSPARENT);
    SetTextColor(dc, color(ink));
    if !text.is_empty() && smooth(dc, &text, r, how).is_none() {
        DrawTextW(dc, &mut text, &mut r, how | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | DT_END_ELLIPSIS);
    }
    SelectObject(dc, old);
}

/// The same with `letters.rs`, if it fits.
unsafe fn smooth(dc: HDC, text: &[u16], r: RECT, how: DRAW_TEXT_FORMAT) -> Option<()> {
    let (mut ends, mut size, mut about) = (vec![0i32; text.len()], SIZE::default(), TEXTMETRICW::default());
    if !GetTextExtentExPointW(dc, windows::core::PCWSTR(text.as_ptr()), text.len() as i32, 0, None, Some(ends.as_mut_ptr()), &mut size).as_bool() || !GetTextMetricsW(dc, &mut about).as_bool() || size.cx > r.right - r.left {
        return None;
    }
    for i in (1..ends.len()).rev() {
        ends[i] -= ends[i - 1];
    }
    let room = r.right - r.left - size.cx;
    let x = r.left + if how == DT_CENTER { room / 2 } else if how == DT_RIGHT { room } else { 0 };
    crate::letters::write(dc, text, &ends, x, r.top + (r.bottom - r.top - about.tmHeight) / 2 + about.tmAscent)
}

unsafe fn measure(window: HWND, m: &mut MEASUREITEMSTRUCT) {
    let item = &*(m.itemData as *const Item);
    let at = |v: i32| v * GetDpiForWindow(window).max(96) as i32 / 96;
    if item.kind == Kind::Rule {
        m.itemHeight = at(RULE) as u32;
        m.itemWidth = at(60) as u32;
        return;
    }
    let dc = GetDC(Some(window));
    let made = font(at(13), false);
    let old = SelectObject(dc, made.into());
    let name = wide(dc, &item.name[..item.len as usize]);
    let key = if item.key.is_empty() { 0 } else { wide(dc, &item.key) + at(36) };
    SelectObject(dc, old);
    let _ = DeleteObject(made.into());
    ReleaseDC(Some(window), dc);
    m.itemHeight = at(LINE) as u32;
    m.itemWidth = (at(TEXT_X) + name + key + at(if item.kind == Kind::Inside { 40 } else { 18 })) as u32;
}

unsafe fn draw(window: HWND, d: &DRAWITEMSTRUCT) {
    let item = &*(d.itemData as *const Item);
    let at = |v: i32| v * GetDpiForWindow(window).max(96) as i32 / 96;
    let (screen, r) = (d.hDC, d.rcItem);
    let (wide, tall) = (r.right - r.left, r.bottom - r.top);
    // On a picture of its own, so that the letters can be mixed into it.
    let head = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: wide, biHeight: -tall, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
    let mut bits = std::ptr::null_mut();
    let own = CreateDIBSection(None, &head, DIB_RGB_COLORS, &mut bits, None, 0).ok().map(|picture| {
        let own = CreateCompatibleDC(None);
        let old = SelectObject(own, picture.into());
        let _ = SetWindowOrgEx(own, r.left, r.top, None);
        (own, picture, old)
    });
    let dc = own.as_ref().map_or(screen, |o| o.0);
    let state = SaveDC(dc);
    solid(dc, r, BACK);
    if item.kind == Kind::Rule {
        let y = (r.top + r.bottom) / 2;
        solid(dc, RECT { left: r.left + at(12), top: y, right: r.right - at(12), bottom: y + 1 }, EDGE);
    } else {
        let dead = item.kind == Kind::Dead;
        if d.itemState.0 & ODS_SELECTED.0 != 0 && !dead {
            rounded(dc, RECT { left: r.left + at(4), top: r.top + at(1), right: r.right - at(4), bottom: r.bottom - at(1) }, at(5) as f32, LIT);
        }
        let (words, symbols, small) = (font(at(13), false), font(at(16), true), font(at(10), true));
        let glyph = |c: char| -> Vec<u16> { c.encode_utf16(&mut [0; 2]).to_vec() };
        let column = RECT { left: r.left + at(6), right: r.left + at(TEXT_X - 2), ..r };
        // A mark takes the place of the picture.
        if item.kind == Kind::Marked {
            write(dc, symbols, &glyph('\u{E73E}'), column, ACCENT, DT_CENTER);
        } else if let Some(g) = item.glyph {
            write(dc, symbols, &glyph(g), column, if dead { OFF } else { TEXT }, DT_CENTER);
        }
        let place = RECT { left: r.left + at(TEXT_X), right: r.right - at(18), ..r };
        write(dc, words, &item.name[..item.len as usize], place, if dead { FAINT } else { TEXT }, DT_LEFT);
        if item.kind == Kind::Inside {
            write(dc, small, &glyph('\u{E76C}'), RECT { left: r.right - at(30), right: r.right - at(10), ..r }, FAINT, DT_CENTER);
        }
        let side = if item.kind == Kind::Inside { RECT { right: r.right - at(38), ..place } } else { place };
        write(dc, words, &item.key, side, FAINT, DT_RIGHT);
        for f in [words, symbols, small] {
            let _ = DeleteObject(f.into());
        }
    }
    let _ = RestoreDC(dc, state);
    if let Some((own, picture, old)) = own {
        let _ = BitBlt(screen, r.left, r.top, wide, tall, Some(own), r.left, r.top, SRCCOPY);
        SelectObject(own, old);
        let _ = DeleteDC(own);
        let _ = DeleteObject(picture.into());
    }
    if item.kind == Kind::Inside {
        // Windows would draw its own arrow over this one.
        ExcludeClipRect(screen, r.left, r.top, r.right, r.bottom);
    }
}

/// The line that a letter goes to, and whether it is the only one: the next one
/// after `from` that starts with it.
fn starting(names: &[String], letter: char, from: Option<usize>) -> Option<(usize, bool)> {
    let same = |n: &String| n.chars().next().is_some_and(|c| c.to_lowercase().eq(letter.to_lowercase()));
    let all: Vec<usize> = names.iter().enumerate().filter(|(_, n)| same(n)).map(|(i, _)| i).collect();
    let next = all.iter().find(|i| from.is_none_or(|f| **i > f)).or(all.first())?;
    Some((*next, all.len() == 1))
}

unsafe fn letter(menu: HMENU, letter: char) -> Option<LRESULT> {
    let (mut names, mut from) = (Vec::new(), None);
    for i in 0..GetMenuItemCount(Some(menu)).max(0) as u32 {
        let mut about = MENUITEMINFOW { cbSize: size_of::<MENUITEMINFOW>() as u32, fMask: MIIM_DATA | MIIM_STATE, ..Default::default() };
        GetMenuItemInfoW(menu, i, true, &mut about).ok()?;
        // Not one of ours.
        let item = (about.dwItemData as *const Item).as_ref().filter(|i| i.signature == 0xAA0DF00D)?;
        names.push(if matches!(item.kind, Kind::Dead | Kind::Rule) { String::new() } else { String::from_utf16_lossy(&item.name) });
        if about.fState.0 & MFS_HILITE.0 != 0 {
            from = Some(i as usize);
        }
    }
    // 2 picks the line, 3 only goes to it.
    starting(&names, letter, from).map(|(i, only)| LRESULT((i as isize & 0xFFFF) | if only { 2 << 16 } else { 3 << 16 }))
}

/// What Windows asks the owner of a menu, or None if it is about something else.
///
/// # Safety
/// It must be a message that `window` got.
pub unsafe fn message(window: HWND, msg: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
    match msg {
        WM_MEASUREITEM => {
            let m = (l.0 as *mut MEASUREITEMSTRUCT).as_mut().filter(|m| m.CtlType == ODT_MENU && m.itemData != 0)?;
            measure(window, m);
        }
        WM_DRAWITEM => {
            let d = (l.0 as *const DRAWITEMSTRUCT).as_ref().filter(|d| d.CtlType == ODT_MENU && d.itemData != 0)?;
            draw(window, d);
        }
        // A letter while a menu is open.
        WM_MENUCHAR if (w.0 >> 16) as u32 & MF_SYSMENU.0 == 0 => return letter(HMENU(l.0 as *mut c_void), char::from_u32(w.0 as u32 & 0xFFFF)?),
        _ => return None,
    }
    Some(LRESULT(1))
}

unsafe fn text<'a>(p: *const u8, len: u64) -> &'a str {
    std::str::from_utf8(std::slice::from_raw_parts(p, len as usize)).unwrap_or("")
}

/// Shows a menu with one line of `lines` per item whose right edge is at `x`,
/// `y` of the window, or its left edge if `left` is not 0. An empty line is a
/// separator; what follows a tab is the shortcut, and a symbol of Windows' font at
/// the start is its picture. Returns the line picked,
/// from 1, or 0.
///
/// # Safety
/// `lines` must point to `len` bytes.
#[no_mangle]
pub unsafe extern "C" fn bb_menu(window: u64, lines: *const u8, len: u64, x: i32, y: i32, left: u32) -> u32 {
    let window = HWND(window as *mut _);
    let back = CreateSolidBrush(color(BACK));
    let new = || {
        let menu = CreatePopupMenu().ok()?;
        let _ = SetMenuInfo(menu, &MENUINFO { cbSize: size_of::<MENUINFO>() as u32, fMask: MIM_STYLE | MIM_BACKGROUND, dwStyle: MNS_NOCHECK, hbrBack: back, ..Default::default() });
        Some(menu)
    };
    let Some(menu) = new() else { return 0 };
    crate::drop::hide();
    let mut open = vec![menu];
    // In boxes, so that they stay where Windows looks for them.
    let mut items: Vec<Box<Item>> = Vec::new();
    for (i, line) in text(lines, len).split('\n').enumerate() {
        if line.starts_with(OUTSIDE) {
            if open.len() > 1 {
                open.pop();
            }
            continue;
        }
        let one = Box::new(item(line));
        let here = open[open.len() - 1];
        let data = windows::core::PCWSTR(&*one as *const Item as *const u16);
        let _ = match one.kind {
            Kind::Rule => AppendMenuW(here, MF_OWNERDRAW | MF_SEPARATOR, 0, data),
            Kind::Inside => {
                let Some(inside) = new() else { continue };
                open.push(inside);
                AppendMenuW(here, MF_OWNERDRAW | MF_POPUP, inside.0 as usize, data)
            }
            Kind::Dead => AppendMenuW(here, MF_OWNERDRAW | MF_GRAYED, i + 1, data),
            Kind::Marked => AppendMenuW(here, MF_OWNERDRAW | MF_CHECKED, i + 1, data),
            Kind::Plain => AppendMenuW(here, MF_OWNERDRAW, i + 1, data),
        };
        items.push(one);
    }
    let mut p = POINT { x, y };
    let _ = ClientToScreen(window, &mut p);
    let side = if left != 0 { TPM_LEFTALIGN } else { TPM_RIGHTALIGN };
    let picked = TrackPopupMenu(menu, side | TPM_TOPALIGN | TPM_RETURNCMD, p.x, p.y, None, window, None);
    let _ = DestroyMenu(menu);
    let _ = DeleteObject(back.into());
    picked.0 as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(i: &Item) -> (String, String, Option<char>, Kind) {
        (String::from_utf16_lossy(&i.name[..i.len as usize]), String::from_utf16_lossy(&i.key), i.glyph, i.kind)
    }

    #[test]
    fn lines_of_a_menu() {
        assert_eq!(said(&item("\u{E710}Nueva pestaña\tCtrl+T")), ("Nueva pestaña".into(), "Ctrl+T".into(), Some('\u{E710}'), Kind::Plain));
        assert_eq!(said(&item("\u{1}\u{E8B7}R & D")), ("R & D".into(), "".into(), Some('\u{E8B7}'), Kind::Inside));
        assert_eq!((item("").kind, item("\u{3}Sí").kind, item("\u{4}No").kind), (Kind::Rule, Kind::Marked, Kind::Dead));
        let i = Box::new(item("año"));
        assert_eq!((i.len, i.said, unsafe { *i.said.add(3) }), (3, i.name.as_ptr(), 0));
    }

    #[test]
    fn letters_go_around() {
        let names: Vec<String> = ["Nueva pestaña", "", "Zoom", "nueva ventana", "Ñandú"].map(String::from).into();
        assert_eq!(starting(&names, 'n', None), Some((0, false)));
        assert_eq!((starting(&names, 'N', Some(0)), starting(&names, 'n', Some(3))), (Some((3, false)), Some((0, false))));
        assert_eq!((starting(&names, 'z', Some(4)), starting(&names, 'ñ', None), starting(&names, 'x', None)), (Some((2, true)), Some((4, true)), None));
    }

    /// Draws a menu into the file that `ISORA_MENU` names, to look at it.
    #[test]
    #[ignore]
    fn a_picture_of_a_menu() {
        let Some(file) = std::env::var_os("ISORA_MENU") else { return };
        let (w, line) = (330, LINE);
        let lines = ["\u{E710}Nueva pestaña\tCtrl+T", "\u{E727}Nueva ventana de incógnito\tCtrl+Mayús+N", "", "\u{1}\u{E734}Marcadores", "\u{3}Mostrar la barra de favoritos\tCtrl+Mayús+B", "\u{4}Pegar\tCtrl+V", "\u{E713}Configuración"];
        let tall = line * lines.len() as i32;
        unsafe {
            let head = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -tall, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
            let mut bits = std::ptr::null_mut();
            let picture = CreateDIBSection(None, &head, DIB_RGB_COLORS, &mut bits, None, 0).unwrap();
            let dc = CreateCompatibleDC(None);
            SelectObject(dc, picture.into());
            for (i, l) in lines.iter().enumerate() {
                let it = item(l);
                let d = DRAWITEMSTRUCT { CtlType: ODT_MENU, hDC: dc, rcItem: RECT { left: 0, top: i as i32 * line, right: w, bottom: (i as i32 + 1) * line }, itemData: &it as *const Item as usize, itemState: if i == 1 { ODS_SELECTED } else { Default::default() }, ..Default::default() };
                SelectClipRgn(dc, None);
                draw(HWND::default(), &d);
            }
            let _ = GdiFlush();
            let dots = std::slice::from_raw_parts(bits.cast::<u8>(), (w * tall * 4) as usize);
            let mut out = b"BM".to_vec();
            for n in [54 + dots.len() as u32, 0, 54, 40, w as u32, -tall as u32, 1 | 32 << 16, 0, 0, 0, 0, 0, 0] {
                out.extend(n.to_le_bytes());
            }
            out.extend(dots);
            std::fs::write(file, out).unwrap();
        }
    }

    #[test]
    fn colours_for_windows() {
        assert_eq!(color(0xFFE5323A).0, 0x3A32E5);
    }
}
