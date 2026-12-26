//! Downloads several files at once on threads of their own, so that the window
//! never waits for them. TLS, redirects and connections are WinHTTP's.

use std::collections::VecDeque;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Networking::WinHttp::*;
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

/// Same limit as `net.blood`.
const MAX_BYTES: usize = 4 * 1024 * 1024;
/// As many as browsers open to one server.
const THREADS: usize = 6;
/// Only wakes the window; it carries nothing.
const WAKE: u32 = 0x8002;
const PAGE: u32 = u32::MAX;

struct Shared {
    session: usize,
    urls: Vec<String>,
    /// 0 for the bytes as they are, 1 for pictures, or the side of an icon.
    /// `PAGE` for the server's code in 4 bytes and then the bytes.
    pictures: u32,
    window: isize,
    next: AtomicUsize,
    stop: AtomicBool,
    ready: Mutex<VecDeque<(usize, Vec<u8>)>>,
    arrived: Condvar,
    /// One picture at a time goes to its cell: large ones need a lot of memory.
    decoding: Mutex<()>,
}

pub struct Fetch {
    shared: Arc<Shared>,
    left: usize,
    since: Instant,
    taken: Vec<u8>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

struct Handle(*mut c_void);

impl Drop for Handle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            let _ = unsafe { WinHttpCloseHandle(self.0) };
        }
    }
}

/// Splits an address into secure, host, port and path.
fn split(url: &str) -> Option<(bool, &str, u16, String)> {
    let (secure, rest) = match url.strip_prefix("https://") {
        Some(rest) => (true, rest),
        None => (false, url.strip_prefix("http://")?),
    };
    let rest = rest.split('#').next()?;
    let end = rest.find(['/', '?']).unwrap_or(rest.len());
    let (authority, path) = rest.split_at(end);
    let (host, port) = match authority.split_once(':') {
        Some((host, port)) => (host, port.parse().ok()?),
        None => (authority, if secure { 443 } else { 80 }),
    };
    if host.is_empty() || host.contains(['@', ' ']) {
        return None;
    }
    let path = if path.starts_with('/') { path.to_string() } else { format!("/{path}") };
    Some((secure, host, port, path))
}

fn get(shared: &Shared, url: &str) -> Option<Vec<u8>> {
    read(shared.session, url, shared.pictures == PAGE, false, MAX_BYTES, &shared.stop)
}

/// What an address has, after the server's code in 4 bytes if `status`. With
/// `loose` it may be sent on to a server without a secure connection: only for
/// what is checked afterwards.
pub fn read(session: usize, url: &str, status: bool, loose: bool, most: usize, stop: &AtomicBool) -> Option<Vec<u8>> {
    let (secure, host, port, path) = split(url)?;
    unsafe {
        let connection = Handle(WinHttpConnect(session as *mut c_void, &HSTRING::from(host), port, 0));
        if connection.0.is_null() {
            return None;
        }
        let flags = if secure { WINHTTP_FLAG_SECURE } else { WINHTTP_OPEN_REQUEST_FLAGS(0) };
        let request = Handle(WinHttpOpenRequest(
            connection.0, w!("GET"), &HSTRING::from(path), PCWSTR::null(), PCWSTR::null(), std::ptr::null(), flags,
        ));
        if request.0.is_null() {
            return None;
        }
        if loose {
            WinHttpSetOption(Some(request.0), WINHTTP_OPTION_REDIRECT_POLICY, Some(&WINHTTP_OPTION_REDIRECT_POLICY_ALWAYS.to_ne_bytes())).ok()?;
        }
        WinHttpSendRequest(request.0, None, None, 0, 0, 0).ok()?;
        WinHttpReceiveResponse(request.0, std::ptr::null_mut()).ok()?;
        let mut data = Vec::new();
        if status {
            let (mut status, mut size) = (0u32, 4u32);
            WinHttpQueryHeaders(request.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, PCWSTR::null(), Some((&mut status as *mut u32).cast()), &mut size, std::ptr::null_mut()).ok()?;
            data.extend_from_slice(&status.to_le_bytes());
        }
        let mut chunk = [0u8; 16384];
        loop {
            let mut got = 0u32;
            WinHttpReadData(request.0, chunk.as_mut_ptr().cast(), chunk.len() as u32, &mut got).ok()?;
            if got == 0 {
                return Some(data);
            }
            data.extend_from_slice(&chunk[..got as usize]);
            if data.len() > most || stop.load(Ordering::Relaxed) {
                return None;
            }
        }
    }
}

/// The shape of a picture in one colour: `mask:RRGGBB:address`.
fn painted(shared: &Shared, rest: &str) -> Option<Vec<u8>> {
    let (color, url) = rest.split_once(':')?;
    let color = u32::from_str_radix(color, 16).ok()?;
    let data = match crate::inside_address(url) { Some(data) => data, None => get(shared, url)? };
    let _turn = lock(&shared.decoding);
    let mut out = crate::cell::picture(&data, None)?;
    for p in out[20..].chunks_exact_mut(4) {
        for (k, shift) in [0, 8, 16].into_iter().enumerate() {
            p[k] = ((color >> shift & 255) * p[3] as u32 / 255) as u8;
        }
    }
    Some(out)
}

fn one(shared: &Shared, url: &str) -> Option<Vec<u8>> {
    if let Some(url) = url.strip_prefix("font:") {
        return crate::inside_address(url).or_else(|| get(shared, url));
    }
    // Kept by the browser, already decoded; only its own pages name them.
    if let Some(host) = url.strip_prefix("icono:") {
        return crate::user::icon(host);
    }
    if let Some(rest) = url.strip_prefix("mask:") {
        return painted(shared, rest);
    }
    if shared.pictures == 0 {
        if let Some(sheet) = crate::ahead::sheet(url) {
            return Some(sheet);
        }
    }
    let data = match crate::inside_address(url) { Some(data) => data, None => get(shared, url)? };
    if shared.pictures == PAGE {
        crate::ahead::page(shared.session, url, data.get(4..)?, &shared.stop);
    }
    if shared.pictures == 0 || shared.pictures == PAGE {
        return Some(data);
    }
    let _turn = lock(&shared.decoding);
    if shared.stop.load(Ordering::Relaxed) { None } else { crate::cell::picture(&data, Some(shared.pictures).filter(|n| *n > 1)) }
}

fn work(shared: &Shared) {
    while !shared.stop.load(Ordering::Relaxed) {
        let i = shared.next.fetch_add(1, Ordering::Relaxed);
        let Some(url) = shared.urls.get(i) else { return };
        // Every address gets an answer, also when it fails: it is empty then.
        let data = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| one(shared, url)));
        lock(&shared.ready).push_back((i, data.ok().flatten().unwrap_or_default()));
        shared.arrived.notify_one();
        if shared.window != 0 && !shared.stop.load(Ordering::Relaxed) {
            let _ = unsafe { PostMessageW(Some(HWND(shared.window as *mut _)), WAKE, WPARAM(0), LPARAM(0)) };
        }
    }
}

pub fn open(session: usize, urls: &str, pictures: u32, window: isize) -> Fetch {
    let urls: Vec<String> = urls.split('\n').map(str::to_string).collect();
    let left = urls.len();
    let shared = Arc::new(Shared {
        session, urls, pictures, window,
        next: AtomicUsize::new(0),
        stop: AtomicBool::new(false),
        ready: Mutex::default(),
        arrived: Condvar::new(),
        decoding: Mutex::new(()),
    });
    let mut started = 0;
    for _ in 0..left.min(THREADS) {
        let mine = shared.clone();
        started += std::thread::Builder::new().spawn(move || work(&mine)).is_ok() as usize;
    }
    Fetch { shared, left: if started == 0 { 0 } else { left }, since: Instant::now(), taken: Vec::new() }
}

impl Fetch {
    /// What `next` announced.
    pub fn take(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.taken)
    }

    /// Waits until `wait` milliseconds after the start, not after now.
    pub fn next(&mut self, wait: u32) -> Option<usize> {
        if self.left == 0 {
            return None;
        }
        let mut ready = lock(&self.shared.ready);
        let end = self.since + Duration::from_millis(wait as u64);
        while ready.is_empty() {
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            ready = self.shared.arrived.wait_timeout(ready, left).unwrap_or_else(|e| e.into_inner()).0;
        }
        let (i, data) = ready.pop_front()?;
        self.left -= 1;
        self.taken = data;
        Some(i)
    }
}

/// Starts downloading the addresses in `urls`, one per line. With `pictures`
/// they are decoded as `bb_picture` does; more than 1 is the side of an icon. `window`, if not 0, is woken each
/// time one is ready.
///
/// # Safety
/// `urls` must point to `len` bytes; `session` must be a WinHTTP session that
/// stays open.
#[no_mangle]
pub unsafe extern "C" fn bb_fetch_open(session: u64, urls: *const u8, len: u64, pictures: u32, window: u64) -> u64 {
    let urls = std::str::from_utf8(std::slice::from_raw_parts(urls, len as usize)).unwrap_or("");
    Box::into_raw(Box::new(open(session as usize, urls, pictures, window as isize))) as u64
}

/// The next finished one, as (its line, from 1) * 2^32 + its size, which is 0
/// if it failed. Returns 0 if none is ready `wait` milliseconds after the start,
/// or none is left.
///
/// # Safety
/// `fetch` must come from `bb_fetch_open`.
#[no_mangle]
pub unsafe extern "C" fn bb_fetch_next(fetch: u64, wait: u32) -> u64 {
    let fetch = &mut *(fetch as *mut Fetch);
    match fetch.next(wait) {
        Some(i) => ((i as u64 + 1) << 32) | fetch.taken.len() as u64,
        None => 0,
    }
}

/// Copies what `bb_fetch_next` announced.
///
/// # Safety
/// `fetch` must come from `bb_fetch_open`; `out` must have room for `cap` bytes.
#[no_mangle]
pub unsafe extern "C" fn bb_fetch_take(fetch: u64, out: *mut u8, cap: u64) {
    let fetch = &mut *(fetch as *mut Fetch);
    let data = std::mem::take(&mut fetch.taken);
    std::ptr::copy_nonoverlapping(data.as_ptr(), out, data.len().min(cap as usize));
}

/// Forgets the downloads. Those under way end on their own.
///
/// # Safety
/// `fetch` must come from `bb_fetch_open` and not be used again.
#[no_mangle]
pub unsafe extern "C" fn bb_fetch_close(fetch: u64) {
    drop(Box::from_raw(fetch as *mut Fetch));
}

impl Drop for Fetch {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_addresses() {
        assert_eq!(split("https://a.org:443/x?y#z"), Some((true, "a.org", 443, "/x?y".into())));
        assert_eq!(split("http://a.org?q"), Some((false, "a.org", 80, "/?q".into())));
        assert_eq!(split("ftp://a.org/"), None);
        assert_eq!(split("https://u@a.org/"), None);
    }

    #[test]
    fn every_address_gets_one_answer() {
        // No session: all fail, and none may be lost.
        let mut f = open(0, "https://a.invalid/1\nnada\nhttps://a.invalid/2", 1, 0);
        let mut seen: Vec<usize> = std::iter::from_fn(|| f.next(u32::MAX)).collect();
        seen.sort();
        assert_eq!(seen, [0, 1, 2]);
        assert!(f.taken.is_empty());
    }
}