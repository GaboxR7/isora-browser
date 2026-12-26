//! The list of suggestions under the address. It is a small window of its own
//! that never takes the keyboard: Chromium's page would cover anything drawn
//! in the main one. `drop.blood` draws it; this shows it and tells where the
//! mouse is.

use std::cell::Cell;
use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND};
use windows::Win32::Graphics::Gdi::{BeginPaint, BitBlt, ClientToScreen, EndPaint, GetDC, ReleaseDC, RestoreDC, SaveDC, SetMapMode, HDC, MM_TEXT, PAINTSTRUCT, SRCCOPY};
use windows::Win32::UI::WindowsAndMessaging::*;

const COMMAND: u32 = 0x8003;
/// Commands of `chrome.blood`: the mouse is on a line, or a line was clicked.
const OVER_LINE: usize = 6000;
const TAKE_LINE: usize = 6100;

thread_local! {
    /// The list, its owner, what it shows, its size and the height of a line.
    static LIST: Cell<(isize, isize)> = const { Cell::new((0, 0)) };
    static SHOWS: Cell<(u64, i32, i32, i32)> = const { Cell::new((0, 0, 0, 1)) };
}

unsafe fn copy(to: HDC) {
    let (dc, w, h, _) = SHOWS.get();
    let from = HDC(dc as *mut _);
    // Real pixels, without the scale.
    let state = SaveDC(from);
    SetMapMode(from, MM_TEXT);
    let _ = BitBlt(to, 0, 0, w, h, Some(from), 0, 0, SRCCOPY);
    // Asking for the old mode again would lose the scale, not bring it back.
    let _ = RestoreDC(from, state);
}

unsafe extern "system" fn list(window: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let line = || ((l.0 >> 16) as i16 as i32).max(0) as usize / SHOWS.get().3.max(1) as usize;
    let tell = |what: usize| {
        let _ = PostMessageW(Some(HWND(LIST.get().1 as *mut _)), COMMAND, WPARAM(what), LPARAM(0));
    };
    match msg {
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_MOUSEMOVE => tell(OVER_LINE + line().min(50)),
        WM_LBUTTONUP => tell(TAKE_LINE + line().min(50)),
        WM_PAINT => {
            let mut paint = PAINTSTRUCT::default();
            let dc = BeginPaint(window, &mut paint);
            copy(dc);
            let _ = EndPaint(window, &paint);
            return LRESULT(0);
        }
        _ => {}
    }
    DefWindowProcW(window, msg, w, l)
}

/// Takes the list away.
pub fn hide() {
    let (window, _) = LIST.get();
    if window != 0 {
        let _ = unsafe { ShowWindow(HWND(window as *mut _), SW_HIDE) };
    }
}

/// Shows what `dc` has at `x`, `y` of `owner`, all in real pixels; `line` is the
/// height of each line. With no height the list goes away.
///
/// # Safety
/// `owner` must be a window of this thread and `dc` stay while the list is shown.
#[no_mangle]
pub unsafe extern "C" fn bb_drop(owner: u64, dc: u64, x: i32, y: i32, w: i32, h: i32, line: i32) {
    if h <= 0 {
        hide();
        // Nothing is being looked for any more.
        crate::history::drop_read();
        return;
    }
    let owner = HWND(owner as *mut _);
    if !IsWindowVisible(owner).as_bool() {
        return;
    }
    if LIST.get().0 == 0 {
        let class = WNDCLASSW { lpfnWndProc: Some(list), lpszClassName: w!("ISORA.lista"), hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), ..Default::default() };
        RegisterClassW(&class);
        let Ok(new) = CreateWindowExW(WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW, w!("ISORA.lista"), w!(""), WS_POPUP, 0, 0, 1, 1, Some(owner), None, None, None) else { return };
        let round = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(new, DWMWA_WINDOW_CORNER_PREFERENCE, (&round as *const windows::Win32::Graphics::Dwm::DWM_WINDOW_CORNER_PREFERENCE).cast(), size_of_val(&round) as u32);
        LIST.set((new.0 as isize, owner.0 as isize));
    }
    SHOWS.set((dc, w, h, line));
    let window = HWND(LIST.get().0 as *mut _);
    let mut p = POINT { x, y };
    let _ = ClientToScreen(owner, &mut p);
    let _ = SetWindowPos(window, Some(HWND_TOP), p.x, p.y, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW);
    let to = GetDC(Some(window));
    copy(to);
    ReleaseDC(Some(window), to);
}
