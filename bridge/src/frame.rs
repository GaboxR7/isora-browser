//! The window's own frame: tabs sit where Windows would draw a title bar, so
//! the messages that decide what each point of the frame does are answered
//! here. Also menus, full screen and the small files with the user's data.

use crate::history::{file, save};
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::time::{Duration, Instant};
use windows::core::{w, HSTRING, PCSTR};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromRect, MonitorFromWindow, ScreenToClient, MONITORINFO, MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTONULL,
};
use windows::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData, COPYDATASTRUCT};
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};
use windows::Win32::UI::HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE, TME_NONCLIENT, TRACKMOUSEEVENT};
use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::*;

/// Height of the tabs and width of each window button, at a scale of 100 %.
const STRIP: i32 = 39;
const BUTTON: i32 = 46;
/// Only wakes the window's loop.
const WAKE: u32 = 0x8002;
/// Tells the window of a page to take its size again (`sheets.blood`).
const FIT: u32 = 0x8010;
/// Asks for one of the commands of `chrome.blood`.
const COMMAND: u32 = 0x8003;

thread_local! {
    /// Where the tabs end, in pixels: from there on the window can be dragged.
    static TABS_END: Cell<i32> = const { Cell::new(0) };
    /// The window button under the mouse: 1 minimize, 2 maximize, 3 close.
    static OVER: Cell<u32> = const { Cell::new(0) };
    /// Style and place to go back to from full screen.
    static BEFORE: Cell<Option<(isize, WINDOWPLACEMENT)>> = const { Cell::new(None) };
    /// While a page starts, Windows would lose the clicks and keys that arrive.
    static HOLDING: Cell<bool> = const { Cell::new(false) };
    static HELD: RefCell<Vec<(u32, WPARAM, LPARAM)>> = const { RefCell::new(Vec::new()) };
    /// Commands that came while a menu, a box or a drag had the messages.
    static LATE: RefCell<Vec<usize>> = const { RefCell::new(Vec::new()) };
    /// The border or the title is being dragged.
    static MOVING: Cell<bool> = const { Cell::new(false) };
    /// Whether the place of the window goes to the files of the checks, once known.
    static KEEP: Cell<Option<bool>> = const { Cell::new(None) };
    /// Addresses that another start of the program sent here.
    static SENT: RefCell<VecDeque<String>> = const { RefCell::new(VecDeque::new()) };
}

/// Keeps clicks, keys and commands while a page is made, and gives them back.
/// Returns whether it was doing it already.
#[no_mangle]
pub extern "C" fn bb_hold(window: u64, on: u32) -> u32 {
    let before = HOLDING.replace(on != 0);
    if on == 0 {
        for (msg, w, l) in HELD.take() {
            let _ = unsafe { PostMessageW(Some(handle(window)), msg, w, l) };
        }
    }
    before as u32
}

/// Saves the place of the window as `x y width height maximized`.
fn keep_place(window: HWND) {
    let Some(hidden) = KEEP.get() else { return };
    let mut place = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
    match BEFORE.get() {
        Some((_, before)) => place = before,
        None => if unsafe { GetWindowPlacement(window, &mut place) }.is_err() { return },
    }
    let (mut r, big) = (place.rcNormalPosition, place.showCmd == SW_SHOWMAXIMIZED.0 as u32 || place.flags.0 & WPF_RESTORETOMAXIMIZED.0 != 0);
    if !big && BEFORE.get().is_none() && !unsafe { IsIconic(window) }.as_bool() {
        // In the whole screen's terms, not in those of the area without the taskbar.
        let _ = unsafe { GetWindowRect(window, &mut r) };
    }
    let _ = save(file(hidden, "ventana.txt"), format!("{} {} {} {} {}", r.left, r.top, r.right - r.left, r.bottom - r.top, big as u8).as_bytes());
}

fn place_of(text: &str) -> Option<(RECT, bool)> {
    let n: Vec<i32> = text.split_whitespace().map(|p| p.parse().ok()).collect::<Option<_>>()?;
    let [x, y, w, h, big] = n[..] else { return None };
    if !(200..20000).contains(&w) || !(200..20000).contains(&h) || x.abs() > 60000 || y.abs() > 60000 {
        return None;
    }
    Some((RECT { left: x, top: y, right: x + w, bottom: y + h }, big != 0))
}

/// Puts the window where it was the last time, if that is still on a screen,
/// and from now on remembers where it is. Returns 1 if it was maximized.
#[no_mangle]
pub extern "C" fn bb_frame_place(window: u64, hidden: u32) -> u32 {
    let window = handle(window);
    KEEP.set(Some(hidden != 0));
    let Some((r, big)) = file(hidden != 0, "ventana.txt").and_then(|f| std::fs::read_to_string(f).ok()).and_then(|t| place_of(&t)) else { return 0 };
    unsafe {
        let title = RECT { bottom: r.top + 40, ..r };
        if MonitorFromRect(&title, MONITOR_DEFAULTTONULL).is_invalid() {
            return 0;
        }
        let _ = SetWindowPos(window, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
    }
    big as u32
}

/// Brings forward the window of the program that is open already, and gives it
/// an address if there is one. Returns 0 if there is no such window.
///
/// # Safety
/// `url` must point to `len` bytes.
#[no_mangle]
pub unsafe extern "C" fn bb_frame_other(url: *const u8, len: u64) -> u32 {
    let mut last = None;
    while let Ok(found) = FindWindowExW(None, last, w!("ISORA"), None) {
        last = Some(found);
        // An incognito window only opens what is asked for in it.
        if !IsWindowVisible(found).as_bool() || !GetPropW(found, w!("ISORA.incognito")).is_invalid() {
            continue;
        }
        if len > 0 {
            let data = COPYDATASTRUCT { dwData: 1, cbData: len as u32, lpData: url as *mut _ };
            if SendMessageTimeoutW(found, WM_COPYDATA, WPARAM(0), LPARAM(&data as *const _ as isize), SMTO_ABORTIFHUNG, 5000, None).0 == 0 {
                return 0;
            }
        }
        if IsIconic(found).as_bool() {
            let _ = ShowWindow(found, SW_RESTORE);
        }
        let _ = SetForegroundWindow(found);
        return 1;
    }
    0
}

/// Writes the next address that another start of the program sent, or 0.
///
/// # Safety
/// `out` must have room for `cap` bytes.
#[no_mangle]
pub unsafe extern "C" fn bb_frame_sent(out: *mut u8, cap: u64) -> u64 {
    let Some(url) = SENT.with_borrow_mut(|s| s.pop_front()).filter(|u| u.len() as u64 <= cap) else { return 0 };
    std::ptr::copy_nonoverlapping(url.as_ptr(), out, url.len());
    url.len() as u64
}

/// Sleeps until there is a message or `ms` pass. Those that something else
/// already looked at count too: without that flag Windows only wakes for new
/// ones, and an answer of Chromium could wait until the mouse moves.
#[no_mangle]
pub extern "C" fn bb_wait(ms: u32) {
    let _ = unsafe { MsgWaitForMultipleObjectsEx(None, ms, QS_ALLINPUT, MWMO_INPUTAVAILABLE) };
}

/// Milliseconds since Windows started.
#[no_mangle]
pub extern "C" fn bb_now() -> u64 {
    unsafe { windows::Win32::System::SystemInformation::GetTickCount64() }
}

/// Waits until the screen shows what was drawn, so that each step of a movement
/// is seen for as long as the others. Returns how many microseconds have passed
/// since the last time, to move by as much.
#[no_mangle]
pub extern "C" fn bb_frame_next() -> u32 {
    thread_local!(static LAST: Cell<Option<Instant>> = const { Cell::new(None) });
    let start = Instant::now();
    let shown = unsafe { DwmFlush() }.is_ok();
    // Without a screen it does not wait.
    if !shown || start.elapsed() < Duration::from_micros(500) {
        std::thread::sleep(Duration::from_millis(4));
    }
    let now = Instant::now();
    let passed = LAST.replace(Some(now)).map_or(u128::MAX, |t| now.duration_since(t).as_micros());
    // More than that is another movement, or a pause that is not made up for.
    if passed > 50_000 { 16_000 } else { passed as u32 }
}

/// Copies text to the clipboard.
///
/// # Safety
/// `data` must point to `len` bytes.
#[no_mangle]
pub unsafe extern "C" fn bb_copy(window: u64, data: *const u8, len: u64) {
    let units: Vec<u16> = text(data, len).encode_utf16().chain([0]).collect();
    if OpenClipboard(Some(handle(window))).is_err() {
        return;
    }
    let _ = EmptyClipboard();
    if let Ok(memory) = GlobalAlloc(GMEM_MOVEABLE, units.len() * 2) {
        let to = GlobalLock(memory);
        if !to.is_null() {
            std::ptr::copy_nonoverlapping(units.as_ptr(), to.cast(), units.len());
            let _ = GlobalUnlock(memory);
            // 13 is text in UTF-16. The memory is the clipboard's from here.
            let _ = SetClipboardData(13, Some(windows::Win32::Foundation::HANDLE(memory.0)));
        }
    }
    let _ = CloseClipboard();
}

fn handle(window: u64) -> HWND {
    HWND(window as *mut _)
}

fn scaled(window: HWND, v: i32) -> i32 {
    v * unsafe { GetDpiForWindow(window) }.max(96) as i32 / 96
}

/// Thickness of the border that resizes the window.
fn border(window: HWND) -> i32 {
    unsafe {
        let dpi = GetDpiForWindow(window).max(96);
        GetSystemMetricsForDpi(SM_CYSIZEFRAME, dpi) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi)
    }
}

fn button(hit: u32) -> u32 {
    match hit {
        HTMINBUTTON => 1,
        HTMAXBUTTON => 2,
        HTCLOSE => 3,
        _ => 0,
    }
}

fn hover(window: HWND, over: u32) {
    if OVER.replace(over) != over {
        let _ = unsafe { PostMessageW(Some(window), WAKE, WPARAM(0), LPARAM(0)) };
    }
}

/// What the point `x`, `y` of the client area is part of.
fn part(x: i32, y: i32, wide: i32, tabs_end: i32, strip: i32, button: i32, edge: i32) -> u32 {
    if y < 0 || y >= strip {
        return HTCLIENT;
    }
    let right = wide - x;
    if right > 0 && right <= button * 3 {
        return if right <= button { HTCLOSE } else if right <= button * 2 { HTMAXBUTTON } else { HTMINBUTTON };
    }
    if y < edge {
        return HTTOP;
    }
    if x < tabs_end { HTCLIENT } else { HTCAPTION }
}

unsafe extern "system" fn frame(window: HWND, msg: u32, w: WPARAM, l: LPARAM, _: usize, _: usize) -> LRESULT {
    let full = BEFORE.get().is_some();
    if let Some(answer) = crate::menu::message(window, msg, w, l) {
        return answer;
    }
    if HOLDING.get() {
        match msg {
            WM_LBUTTONDOWN | WM_MBUTTONDOWN | WM_KEYDOWN | WM_SYSKEYDOWN | COMMAND => {
                HELD.with_borrow_mut(|h| h.push((msg, w, l)));
                return LRESULT(0);
            }
            // It comes again from the key.
            WM_CHAR => return LRESULT(0),
            _ => {}
        }
    }
    let command = |what| {
        let _ = PostMessageW(Some(window), COMMAND, WPARAM(what), LPARAM(0));
    };
    match msg {
        // The page takes the keyboard again when the window comes forward.
        WM_ACTIVATE if w.0 & 0xFFFF != 0 && w.0 >> 16 == 0 => {
            let result = DefSubclassProc(window, msg, w, l);
            command(22);
            return result;
        }
        WM_ACTIVATE => crate::drop::hide(),
        // The window's own loop takes these before they get here. They only
        // arrive through the loop of a menu, a box or a drag, and would be lost.
        COMMAND => {
            LATE.with_borrow_mut(|l| l.push(w.0));
            return LRESULT(0);
        }
        WM_CLOSE if !crate::user::hidden() && crate::user::going() > 0 => {
            let ask = HSTRING::from(crate::words::t("Hay descargas sin terminar. Si cierras la ventana se cancelan.\n\n¿Cerrar de todos modos?"));
            if MessageBoxW(Some(window), &ask, w!("Isora Browser"), MB_YESNO | MB_ICONWARNING) != IDYES {
                return LRESULT(0);
            }
        }
        WM_ENTERSIZEMOVE => {
            crate::drop::hide();
            MOVING.set(true);
        }
        WM_EXITSIZEMOVE => {
            MOVING.set(false);
            command(23);
            keep_place(window);
        }
        // The window's own loop does not run now: `isora_shell` in Blood does it.
        WM_SIZE if MOVING.get() => {
            let shown = GetPropW(window, w!("isora.hoja"));
            if !shown.is_invalid() {
                SendMessageW(HWND(shown.0), FIT, None, None);
            }
        }
        WM_DESTROY => keep_place(window),
        WM_COPYDATA => {
            let data = &*(l.0 as *const COPYDATASTRUCT);
            if data.dwData == 1 && data.cbData <= 65536 && !data.lpData.is_null() {
                if let Ok(url) = std::str::from_utf8(std::slice::from_raw_parts(data.lpData as *const u8, data.cbData as usize)) {
                    SENT.with_borrow_mut(|s| s.push_back(url.to_string()));
                    let _ = PostMessageW(Some(window), WAKE, WPARAM(0), LPARAM(0));
                }
            }
            return LRESULT(1);
        }
        WM_NCCALCSIZE if w.0 != 0 => {
            if full {
                return LRESULT(0);
            }
            let area = &mut *(l.0 as *mut NCCALCSIZE_PARAMS);
            let top = area.rgrc[0].top;
            let result = DefSubclassProc(window, msg, w, l);
            // Keep the borders, drop the title bar. A maximized window sticks
            // out of the screen by its border.
            area.rgrc[0].top = top + if IsZoomed(window).as_bool() { border(window) } else { 0 };
            return result;
        }
        WM_NCHITTEST if !full => {
            let hit = DefSubclassProc(window, msg, w, l);
            if hit.0 as u32 != HTCLIENT {
                return hit;
            }
            let mut p = POINT { x: l.0 as i16 as i32, y: (l.0 >> 16) as i16 as i32 };
            let mut r = RECT::default();
            let _ = ScreenToClient(window, &mut p);
            let _ = GetClientRect(window, &mut r);
            let edge = if IsZoomed(window).as_bool() { 0 } else { border(window) / 2 };
            let hit = part(p.x, p.y, r.right, TABS_END.get(), scaled(window, STRIP), scaled(window, BUTTON), edge);
            return LRESULT(hit as isize);
        }
        WM_NCMOUSEMOVE => {
            hover(window, button(w.0 as u32));
            let mut track = TRACKMOUSEEVENT {
                cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE | TME_NONCLIENT,
                hwndTrack: window,
                dwHoverTime: 0,
            };
            let _ = TrackMouseEvent(&mut track);
        }
        WM_NCMOUSELEAVE => hover(window, 0),
        // Windows would draw its own old buttons on a press.
        WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK if button(w.0 as u32) != 0 => return LRESULT(0),
        WM_NCLBUTTONUP if button(w.0 as u32) != 0 => {
            let what = match button(w.0 as u32) {
                1 => SC_MINIMIZE,
                2 if IsZoomed(window).as_bool() => SC_RESTORE,
                2 => SC_MAXIMIZE,
                _ => SC_CLOSE,
            };
            hover(window, 0);
            let _ = PostMessageW(Some(window), WM_SYSCOMMAND, WPARAM(what as usize), LPARAM(0));
            return LRESULT(0);
        }
        WM_NCACTIVATE => return DefSubclassProc(window, msg, w, LPARAM(-1)),
        WM_GETMINMAXINFO => {
            let info = &mut *(l.0 as *mut MINMAXINFO);
            info.ptMinTrackSize = POINT { x: scaled(window, 480), y: scaled(window, 240) };
            return LRESULT(0);
        }
        _ => {}
    }
    DefSubclassProc(window, msg, w, l)
}

const REFRAME: SET_WINDOW_POS_FLAGS = SET_WINDOW_POS_FLAGS(
    SWP_FRAMECHANGED.0 | SWP_NOMOVE.0 | SWP_NOSIZE.0 | SWP_NOZORDER.0 | SWP_NOACTIVATE.0,
);

/// Takes over the frame of a window of this thread, and makes menus dark.
#[no_mangle]
pub extern "C" fn bb_frame_take(window: u64) {
    let window = handle(window);
    unsafe {
        // The only way Windows has for dark menus is these unnamed functions;
        // without them menus are just light.
        if let Ok(library) = LoadLibraryExW(w!("uxtheme.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32) {
            if let Some(mode) = GetProcAddress(library, PCSTR(135 as *const u8)) {
                let mode: extern "system" fn(i32) -> i32 = std::mem::transmute(mode);
                mode(2);
            }
            if let Some(flush) = GetProcAddress(library, PCSTR(136 as *const u8)) {
                let flush: extern "system" fn() = std::mem::transmute(flush);
                flush();
            }
        }
        if crate::user::private() {
            let _ = SetPropW(window, w!("ISORA.incognito"), Some(windows::Win32::Foundation::HANDLE(1 as *mut _)));
        }
        let _ = SetWindowSubclass(window, Some(frame), 1, 0);
        let _ = SetWindowPos(window, None, 0, 0, 0, 0, REFRAME);
    }
}

/// Tells where the tabs end, in pixels. Returns the window button under the
/// mouse (1 minimize, 2 maximize, 3 close), plus 4 if the window is maximized.
/// The window's loop asks for it in each round, so it is also where commands
/// that came while it was stopped are given back.
#[no_mangle]
pub extern "C" fn bb_frame_state(window: u64, tabs_end: i32) -> u32 {
    for what in LATE.take() {
        let _ = unsafe { PostMessageW(Some(handle(window)), COMMAND, WPARAM(what), LPARAM(0)) };
    }
    TABS_END.set(tabs_end);
    OVER.get() + if unsafe { IsZoomed(handle(window)) }.as_bool() { 4 } else { 0 }
}

/// Asks for a WM_MOUSELEAVE when the mouse leaves the window's own area.
#[no_mangle]
pub extern "C" fn bb_frame_watch(window: u64) {
    let mut track = TRACKMOUSEEVENT {
        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
        dwFlags: TME_LEAVE,
        hwndTrack: handle(window),
        dwHoverTime: 0,
    };
    let _ = unsafe { TrackMouseEvent(&mut track) };
}

/// Covers the whole screen, or goes back.
#[no_mangle]
pub extern "C" fn bb_frame_full(window: u64, on: u32) {
    let window = handle(window);
    unsafe {
        if on != 0 && BEFORE.get().is_none() {
            let mut place = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
            let mut screen = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            if GetWindowPlacement(window, &mut place).is_err()
                || !GetMonitorInfoW(MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST), &mut screen).as_bool()
            {
                return;
            }
            let style = GetWindowLongPtrW(window, GWL_STYLE);
            BEFORE.set(Some((style, place)));
            SetWindowLongPtrW(window, GWL_STYLE, style & !(WS_OVERLAPPEDWINDOW.0 as isize));
            let r = screen.rcMonitor;
            let flags = SWP_FRAMECHANGED | SWP_NOACTIVATE;
            let _ = SetWindowPos(window, Some(HWND_TOP), r.left, r.top, r.right - r.left, r.bottom - r.top, flags);
        } else if on == 0 {
            if let Some((style, place)) = BEFORE.take() {
                // A window that is not shown stays that way.
                let seen = IsWindowVisible(window).as_bool();
                SetWindowLongPtrW(window, GWL_STYLE, style);
                if seen {
                    let _ = SetWindowPlacement(window, &place);
                    let _ = SetWindowPos(window, None, 0, 0, 0, 0, REFRAME);
                } else {
                    let r = place.rcNormalPosition;
                    let flags = SWP_FRAMECHANGED | SWP_NOACTIVATE | SWP_NOZORDER;
                    let _ = SetWindowPos(window, None, r.left, r.top, r.right - r.left, r.bottom - r.top, flags);
                }
            }
        }
    }
}

/// Closes the window, as its cross does.
#[no_mangle]
pub extern "C" fn bb_frame_close(window: u64) {
    let _ = unsafe { SendMessageW(handle(window), WM_CLOSE, None, None) };
}

/// Keeps the mouse for the window while a tab is dragged, or lets it go.
#[no_mangle]
pub extern "C" fn bb_frame_hold(window: u64, on: u32) {
    unsafe {
        if on != 0 {
            SetCapture(handle(window));
        } else {
            let _ = ReleaseCapture();
        }
    }
}

/// The window's own command for a key, or 0. `page` is 1 when Chromium has the
/// keyboard: it keeps those it already does the same.
#[no_mangle]
pub extern "C" fn bb_shortcut(key: u32, page: u32) -> u32 {
    let down = |k| unsafe { GetKeyState(k) } < 0;
    shortcut(key, down(17), down(16), down(18), page != 0)
}

pub fn shortcut(key: u32, ctrl: bool, shift: bool, alt: bool, page: bool) -> u32 {
    let own = match (key, ctrl, shift, alt) {
        // T, W, F4, Tab, Page Up and Down
        (0x54, true, false, false) => 1,
        (0x57 | 0x73, true, false, false) => 2,
        (0x09, true, false, false) | (0x22, true, false, false) => 3,
        (0x09, true, true, false) | (0x21, true, false, false) => 4,
        (0x54, true, true, false) => 5,
        // L, K, E, Alt+D, F6
        (0x4C | 0x4B | 0x45, true, false, false) | (0x44, false, false, true) | (0x75, false, false, false) => 6,
        (0x44, true, false, false) => 7,
        (0x24, false, false, true) => 8,
        (0x57, true, true, false) => 9,
        (0x4A, true, false, false) => 12,
        (0x39, true, false, false) => 13,
        (0x48, true, false, false) => 14,
        (0x7A, false, false, false) => 24,
        (0x31..=0x38, true, false, false) => 3000 + (key - 0x31),
        // N, B, O, Delete, A
        (0x4E, true, false, false) => 30,
        (0x4E, true, true, false) => 31,
        (0x42, true, true, false) => 32,
        (0x4F, true, true, false) => 33,
        (0x2E, true, true, false) => 34,
        (0x41, true, true, false) => 35,
        // Alt+F, F10
        (0x46 | 0x45, false, false, true) | (0x79, false, false, false) => 36,
        (0x1B, false, true, false) => 37,
        (0x55, true, false, false) => 38,
        _ => 0,
    };
    if own != 0 || page {
        return own;
    }
    match (key, ctrl, shift, alt) {
        (0x46, true, false, false) | (0x72, false, false, false) => 40,
        (0x50, true, false, false) => 41,
        (0x53, true, false, false) => 42,
        (0x7B, false, false, false) | (0x49, true, true, false) => 43,
        (0xBB | 0x6B, true, _, false) => 44,
        (0xBD | 0x6D, true, _, false) => 45,
        (0x30 | 0x60, true, false, false) => 46,
        _ => 0,
    }
}

unsafe fn text<'a>(p: *const u8, len: u64) -> &'a str {
    std::str::from_utf8(std::slice::from_raw_parts(p, len as usize)).unwrap_or("")
}

/// Reads the user's favorites. Returns the size, 0 if there are none, more
/// than `cap` if they do not fit, or the largest number if they cannot be read.
///
/// # Safety
/// `out` must have room for `cap` bytes.
#[no_mangle]
pub unsafe extern "C" fn bb_marks_read(hidden: u32, out: *mut u8, cap: u64) -> u64 {
    let Some(file) = file(hidden != 0, "favoritos.txt") else { return 0 };
    let data = match std::fs::read(file) {
        Ok(data) => String::from_utf8_lossy(&data).into_owned(),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return 0,
        Err(_) => return u64::MAX,
    };
    if data.len() as u64 <= cap {
        std::ptr::copy_nonoverlapping(data.as_ptr(), out, data.len());
    }
    data.len() as u64
}

/// Saves the user's favorites. Returns 1 if it could.
///
/// # Safety
/// `data` must point to `len` bytes.
#[no_mangle]
pub unsafe extern "C" fn bb_marks_write(hidden: u32, data: *const u8, len: u64) -> u32 {
    crate::history::drop_read();
    save(file(hidden != 0, "favoritos.txt"), std::slice::from_raw_parts(data, len as usize)).is_some() as u32
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_sensible_places() {
        assert_eq!(place_of("10 20 800 600 1"), Some((RECT { left: 10, top: 20, right: 810, bottom: 620 }, true)));
        assert_eq!(place_of("10 20 8 600 1"), None);
        assert_eq!(place_of("10 20 800 600"), None);
        assert_eq!(place_of("x"), None);
    }

    #[test]
    fn keys_of_the_window() {
        assert_eq!((shortcut(0x54, true, false, false, true), shortcut(0x54, false, false, false, true)), (1, 0));
        // Chromium finds, prints and zooms by itself.
        assert_eq!((shortcut(0x46, true, false, false, true), shortcut(0x46, true, false, false, false)), (0, 40));
        assert_eq!((shortcut(0x33, true, false, false, true), shortcut(0x4E, true, true, false, true)), (3002, 31));
        // Ctrl+Alt writes letters on many keyboards.
        assert_eq!((shortcut(0x45, true, false, true, false), shortcut(0x32, true, false, true, false)), (0, 0));
    }

    #[test]
    fn parts_of_the_frame() {
        let at = |x, y| part(x, y, 1000, 300, 39, 46, 4);
        assert_eq!(at(990, 0), HTCLOSE);
        assert_eq!(at(920, 20), HTMAXBUTTON);
        assert_eq!(at(870, 20), HTMINBUTTON);
        assert_eq!(at(100, 2), HTTOP);
        assert_eq!(at(100, 20), HTCLIENT);
        assert_eq!(at(500, 20), HTCAPTION);
        assert_eq!(at(500, 39), HTCLIENT);
    }
}

