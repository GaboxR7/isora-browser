//! Cells: processes that Windows keeps shut in, where what comes from the
//! internet is opened. Pages without scripts, pictures and fonts share one; each page with scripts of
//! our own engine has its own. A cell has no network, files, windows or
//! children: it can only answer, and ask the browser for downloads, which are
//! checked in `asks.rs`. If one cannot be shut in, it is not started.

use crate::asks::{self, Ask};
use crate::wire::{self, Parts};
use std::collections::{HashMap, VecDeque};
use std::fs::File;
use std::io::Write;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};
use windows::core::{w, HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::{SetHandleInformation, HANDLE, HANDLE_FLAGS, HANDLE_FLAG_INHERIT, HWND, LPARAM, WPARAM};
use windows::Win32::Security::Isolation::{CreateAppContainerProfile, DeriveAppContainerSidFromAppContainerName};
use windows::Win32::Security::{PSID, SECURITY_ATTRIBUTES, SECURITY_CAPABILITIES};
use windows::Win32::System::JobObjects::*;
use windows::Win32::System::Pipes::CreatePipe;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

const WAKE: u32 = 0x8002;
/// Downloads that a page may have under way.
const MOST_ASKED: usize = 48;

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

// ---- Starting one ----

/// The program of the cells, next to the browser's.
fn program() -> Option<PathBuf> {
    let own = std::env::current_exe().ok()?;
    let beside = own.with_file_name("ISORA.celda.exe");
    if beside.exists() {
        return Some(beside);
    }
    // For the checks, where cargo leaves it.
    #[cfg(test)]
    {
        if let Some(built) = own.ancestors().skip(1).take(8).map(|p| p.join("celda.exe")).find(|p| p.exists()) {
            return Some(built);
        }
    }
    None
}

// What Windows forbids to a cell from its first instruction (winbase.h).
const FORBIDDEN: u64 = 0x01 // no execution of data
    | 1 << 8 // images are always moved
    | 1 << 12 // the heap ends the process if it is damaged
    | 1 << 16 | 1 << 20 // random addresses
    | 1 << 24 // wrong handles end the process
    | 1 << 28 // nothing from the windows part of the kernel
    | 1 << 32 // no add-ons of other programs
    | 1 << 36 // no code made at run time
    | 1 << 48 // no fonts that are not the system's
    | 1 << 52 | 1 << 56 | 1 << 60; // no libraries from the network, or downloaded

struct Attributes(#[allow(dead_code)] Vec<usize>, LPPROC_THREAD_ATTRIBUTE_LIST);

impl Drop for Attributes {
    fn drop(&mut self) {
        unsafe { DeleteProcThreadAttributeList(self.1) }
    }
}

unsafe fn owned(h: HANDLE) -> OwnedHandle {
    OwnedHandle::from_raw_handle(h.0)
}

/// Its name for Windows, which decides what it may touch: nothing. Windows
/// has to know the name, so the first time it is written down.
fn identity() -> Option<PSID> {
    static KNOWN: OnceLock<usize> = OnceLock::new();
    let name = w!("Isora.Celda");
    let made = || unsafe { CreateAppContainerProfile(name, name, name, None).or_else(|_| DeriveAppContainerSidFromAppContainerName(name)) };
    // Kept until the program ends.
    let sid = *KNOWN.get_or_init(|| made().map_or(0, |sid| sid.0 as usize));
    (sid != 0).then_some(PSID(sid as *mut _))
}

/// A process shut in, the job that ends it when closed, and its two pipes.
unsafe fn shut_in(how: &str, memory: usize) -> windows::core::Result<(OwnedHandle, File, File)> {
    let program = program().ok_or_else(|| windows::core::Error::from_hresult(windows::core::HRESULT(0x80070002u32 as i32)))?;
    let shared = SECURITY_ATTRIBUTES { nLength: size_of::<SECURITY_ATTRIBUTES>() as u32, bInheritHandle: true.into(), ..Default::default() };
    let (mut its_in, mut our_out, mut our_in, mut its_out) = (HANDLE::default(), HANDLE::default(), HANDLE::default(), HANDLE::default());
    CreatePipe(&mut its_in, &mut our_out, Some(&shared), 1 << 20)?;
    let (its_in, our_out) = (owned(its_in), owned(our_out));
    CreatePipe(&mut our_in, &mut its_out, Some(&shared), 1 << 20)?;
    let (our_in, its_out) = (owned(our_in), owned(its_out));
    for ours in [&our_in, &our_out] {
        SetHandleInformation(HANDLE(ours.as_raw_handle()), HANDLE_FLAG_INHERIT.0, HANDLE_FLAGS(0))?;
    }

    let job = CreateJobObjectW(None, PCWSTR::null())?;
    let kept = owned(job);
    let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE | JOB_OBJECT_LIMIT_ACTIVE_PROCESS | JOB_OBJECT_LIMIT_PROCESS_MEMORY | JOB_OBJECT_LIMIT_DIE_ON_UNHANDLED_EXCEPTION;
    limits.BasicLimitInformation.ActiveProcessLimit = 1;
    limits.ProcessMemoryLimit = memory;
    SetInformationJobObject(job, JobObjectExtendedLimitInformation, (&raw const limits).cast(), size_of_val(&limits) as u32)?;

    let sid = identity().ok_or_else(windows::core::Error::from_thread)?;
    let place = SECURITY_CAPABILITIES { AppContainerSid: sid, ..Default::default() };
    let (handles, jobs, forbidden, children) = ([HANDLE(its_in.as_raw_handle()), HANDLE(its_out.as_raw_handle())], [job], FORBIDDEN, 1u32);
    let mut size = 0;
    let _ = InitializeProcThreadAttributeList(None, 5, None, &mut size);
    let mut room = vec![0usize; size.div_ceil(size_of::<usize>())];
    let list = LPPROC_THREAD_ATTRIBUTE_LIST(room.as_mut_ptr().cast());
    InitializeProcThreadAttributeList(Some(list), 5, None, &mut size)?;
    let list = Attributes(room, list);
    let set = |what: u32, value: *const std::ffi::c_void, size: usize| UpdateProcThreadAttribute(list.1, 0, what as usize, Some(value), size, None, None);
    let done = (|| {
        set(PROC_THREAD_ATTRIBUTE_HANDLE_LIST, handles.as_ptr().cast(), size_of_val(&handles))?;
        set(PROC_THREAD_ATTRIBUTE_JOB_LIST, jobs.as_ptr().cast(), size_of_val(&jobs))?;
        set(PROC_THREAD_ATTRIBUTE_SECURITY_CAPABILITIES, (&raw const place).cast(), size_of_val(&place))?;
        set(PROC_THREAD_ATTRIBUTE_MITIGATION_POLICY, (&raw const forbidden).cast(), size_of_val(&forbidden))?;
        set(PROC_THREAD_ATTRIBUTE_CHILD_PROCESS_POLICY, (&raw const children).cast(), size_of_val(&children))?;
        let start = STARTUPINFOEXW {
            StartupInfo: STARTUPINFOW { cb: size_of::<STARTUPINFOEXW>() as u32, dwFlags: STARTF_USESTDHANDLES, hStdInput: handles[0], hStdOutput: handles[1], ..Default::default() },
            lpAttributeList: list.1,
        };
        let system = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into());
        let mut line: Vec<u16> = format!("\"{}\" {how}\0", program.display()).encode_utf16().collect();
        // It is not told about the user either; Windows wants these three to be
        // there, and changes them for the empty folder of the cells.
        let about: Vec<u16> = format!("LOCALAPPDATA={system}\0SystemRoot={system}\0TEMP={system}\0TMP={system}\0\0").encode_utf16().collect();
        let mut made = PROCESS_INFORMATION::default();
        CreateProcessW(
            &HSTRING::from(program.as_os_str()), Some(PWSTR(line.as_mut_ptr())), None, None, true,
            EXTENDED_STARTUPINFO_PRESENT | CREATE_UNICODE_ENVIRONMENT | CREATE_NO_WINDOW,
            Some(about.as_ptr().cast()), &HSTRING::from(format!("{system}\\System32")), &start.StartupInfo, &mut made,
        )?;
        drop((owned(made.hThread), owned(made.hProcess)));
        Ok(())
    })();
    done.map(|()| (kept, File::from(our_out), File::from(our_in)))
}

enum Held {
    Coming,
    Here(#[allow(dead_code)] OwnedHandle),
    Gone,
}

/// One cell. It ends when this is dropped, whatever it is doing.
pub struct Cell {
    to: Sender<Vec<u8>>,
    held: Arc<Mutex<Held>>,
}

impl Cell {
    /// Starts one without waiting for it. `hear` gets its messages, on another
    /// thread, and nothing once it is gone.
    fn start(how: &'static str, memory: usize, mut hear: impl FnMut(Option<(u8, u32, Vec<u8>)>) + Send + 'static) -> Cell {
        let (to, says) = channel::<Vec<u8>>();
        let held = Arc::new(Mutex::new(Held::Coming));
        let mine = held.clone();
        let _ = std::thread::Builder::new().spawn(move || {
            if matches!(*lock(&mine), Held::Gone) {
                return hear(None);
            }
            // Another window of the program may be writing down the name now.
            let mut made = unsafe { shut_in(how, memory) };
            for wait in [50, 250] {
                if made.is_ok() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(wait));
                made = unsafe { shut_in(how, memory) };
            }
            match made {
                Ok((job, mut out, mut from)) => {
                    {
                        let mut held = lock(&mine);
                        if matches!(*held, Held::Gone) {
                            return;
                        }
                        *held = Held::Here(job);
                    }
                    // It may not listen: only this thread waits then.
                    let _ = std::thread::Builder::new().spawn(move || while says.recv().is_ok_and(|m| out.write_all(&m).is_ok()) {});
                    while let Some(m) = wire::receive(&mut from) {
                        hear(Some(m));
                    }
                }
                Err(e) => eprintln!("celda: {e}"),
            }
            hear(None);
        });
        Cell { to, held }
    }

    fn send(&self, kind: u8, id: u32, body: &[u8]) -> bool {
        body.len() <= wire::MOST && self.to.send(wire::message(kind, id, body)).is_ok()
    }
}

impl Drop for Cell {
    fn drop(&mut self) {
        *lock(&self.held) = Held::Gone;
    }
}

// ---- Pictures and fonts ----

type Waiting = Arc<Mutex<Option<HashMap<u32, Sender<Vec<u8>>>>>>;

struct Drawer {
    cell: Cell,
    waiting: Waiting,
    next: AtomicU32,
    used: Mutex<Instant>,
}

static DRAWER: Mutex<Option<Arc<Drawer>>> = Mutex::new(None);
/// How long it stays without work: starting it again takes little.
const IDLE: Duration = Duration::from_secs(12);
const PATIENCE: Duration = Duration::from_secs(15);

fn drawer() -> Arc<Drawer> {
    let mut place = lock(&DRAWER);
    if let Some(d) = place.as_ref().filter(|d| lock(&d.waiting).is_some()) {
        *lock(&d.used) = Instant::now();
        return d.clone();
    }
    let waiting: Waiting = Arc::new(Mutex::new(Some(HashMap::new())));
    let answers = waiting.clone();
    let cell = Cell::start(wire::DRAWER, 512 << 20, move |m| match m {
        Some((wire::MADE, id, body)) => {
            if let Some(to) = lock(&answers).as_mut().and_then(|w| w.remove(&id)) {
                let _ = to.send(body);
            }
        }
        Some(_) => {}
        // Those who wait are told by losing the other end.
        None => *lock(&answers) = None,
    });
    let d = Arc::new(Drawer { cell, waiting, next: AtomicU32::new(1), used: Mutex::new(Instant::now()) });
    *place = Some(d.clone());
    let mine = Arc::downgrade(&d);
    let _ = std::thread::Builder::new().spawn(move || loop {
        std::thread::sleep(IDLE / 4);
        let Some(d) = mine.upgrade() else { return };
        if lock(&d.used).elapsed() > IDLE && lock(&d.waiting).as_ref().is_none_or(|w| w.is_empty()) {
            let mut place = lock(&DRAWER);
            if place.as_ref().is_some_and(|now| Arc::ptr_eq(now, &d)) {
                *place = None;
            }
            return;
        }
    });
    d
}

fn ask_drawer(kind: u8, body: &[u8]) -> Option<Vec<u8>> {
    let d = drawer();
    let id = d.next.fetch_add(1, Ordering::Relaxed);
    let (to, answer) = channel();
    lock(&d.waiting).as_mut()?.insert(id, to);
    d.cell.send(kind, id, body);
    let got = answer.recv_timeout(PATIENCE).ok();
    *lock(&d.used) = Instant::now();
    if got.is_none() {
        // It broke or got stuck: the next picture gets a new one.
        let mut place = lock(&DRAWER);
        if place.as_ref().is_some_and(|now| Arc::ptr_eq(now, &d)) {
            *place = None;
        }
    }
    got.filter(|g| !g.is_empty())
}

/// Whether the sizes that a picture announces are those of its pixels: Windows
/// reads as many as they say.
fn sound(data: &[u8], square: u32) -> bool {
    let mut parts = Parts(data);
    let mut next = || parts.number().unwrap_or(0) as usize;
    let (w, h, nw, nh, opaque) = (next(), next(), next(), next(), next());
    let most = if square > 1 { (square as usize, square as usize) } else { (1000, 800) };
    (1..=most.0).contains(&w) && (1..=most.1).contains(&h) && nw <= 1 << 20 && nh <= 1 << 20 && opaque <= 1 && data.len() == 20 + w * h * 4
}

/// `crate::picture`, done in the cell.
pub fn picture(data: &[u8], square: Option<u32>) -> Option<Vec<u8>> {
    let mut body = square.unwrap_or(0).to_le_bytes().to_vec();
    body.extend_from_slice(data);
    ask_drawer(wire::PICTURE, &body).filter(|p| sound(p, square.unwrap_or(0)))
}

/// `crate::font::rebuilt`, done in the cell.
pub fn font(data: &[u8], family: &str) -> Option<Vec<u8>> {
    let mut body = Vec::new();
    wire::put(&mut body, family.as_bytes());
    body.extend_from_slice(data);
    ask_drawer(wire::FONT, &body)
}

/// Whether the program of the cells is here at all: the checks of Blood run without it.
pub fn exists() -> bool {
    program().is_some()
}

/// The records of a page (`tree.rs`) and its sheets, taken apart in the cell.
pub fn tree(url: &str, source: &str) -> Option<(Vec<u8>, Vec<String>)> {
    let mut body = Vec::with_capacity(source.len() + url.len() + 4);
    wire::put(&mut body, url.as_bytes());
    body.extend_from_slice(source.as_bytes());
    let made = ask_drawer(wire::APART, &body)?;
    let mut parts = Parts(&made);
    let sheets = parts.text()?;
    // What the cell says is checked again: only the web, and not without end.
    let sheets = sheets.lines().filter(|l| l.starts_with("https://") || l.starts_with("http://")).take(crate::tree::MOST_SHEETS).map(str::to_string).collect();
    std::str::from_utf8(parts.0).ok()?;
    Some((parts.0.to_vec(), sheets))
}

// ---- Pages with scripts ----

/// The tree and the node of each record; or an address to go to.
enum News {
    Tree(Vec<u8>, Vec<u32>, usize),
    Go(String),
}

struct Host {
    session: usize,
    window: isize,
    /// The page's address, which the cell cannot change.
    page: String,
    news: Mutex<VecDeque<News>>,
    /// The nodes of the tree that the window has, and of the one before.
    shown: Mutex<Vec<u32>>,
    before: Mutex<Vec<u32>>,
    /// Times that something was typed, and how many the tree of Blood has seen.
    typed: AtomicUsize,
    drawn: AtomicUsize,
    busy: AtomicBool,
    closed: AtomicBool,
    asked: AtomicUsize,
}

impl Host {
    fn tell(&self, news: News) {
        let mut queue = lock(&self.news);
        if matches!(news, News::Tree(..)) {
            queue.retain(|n| !matches!(n, News::Tree(..)));
        }
        if queue.len() < 100 {
            queue.push_back(news);
        }
        drop(queue);
        if self.window != 0 && !self.closed.load(Ordering::Relaxed) {
            let _ = unsafe { PostMessageW(Some(HWND(self.window as *mut _)), WAKE, WPARAM(0), LPARAM(0)) };
        }
    }

    fn hear(self: &Arc<Self>, kind: u8, id: u32, body: Vec<u8>, to: &Sender<Vec<u8>>) -> Option<()> {
        let mut parts = Parts(&body);
        match kind {
            wire::BUSY => self.busy.store(body != [0], Ordering::Relaxed),
            wire::ORDER => *lock(&self.shown) = numbers(parts.bytes()?),
            wire::TREE => {
                let heard = parts.number()? as usize;
                let order = numbers(parts.bytes()?);
                let mut tree = vec![b'P'];
                tree.extend_from_slice(String::from_utf8_lossy(parts.bytes()?).as_bytes());
                self.tell(News::Tree(tree, order, heard));
            }
            wire::GO => {
                // Never to the browser's own pages.
                let url = String::from_utf8_lossy(&body).into_owned();
                if url::Url::parse(&url).is_ok_and(|u| matches!(u.scheme(), "http" | "https")) {
                    self.tell(News::Go(url));
                }
            }
            wire::ASK_FILES | wire::ASK_REQUEST => {
                let (host, to) = (self.clone(), to.clone());
                if self.asked.fetch_add(1, Ordering::Relaxed) >= MOST_ASKED || self.closed.load(Ordering::Relaxed) {
                    self.asked.fetch_sub(1, Ordering::Relaxed);
                    let _ = to.send(wire::message(wire::REPLY, id, &[]));
                    return None;
                }
                let work = move || {
                    let done = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| host.answer(kind, &body)));
                    host.asked.fetch_sub(1, Ordering::Relaxed);
                    let _ = to.send(wire::message(wire::REPLY, id, &done.ok().flatten().filter(|d| d.len() <= wire::MOST).unwrap_or_default()));
                };
                if std::thread::Builder::new().spawn(work).is_err() {
                    self.asked.fetch_sub(1, Ordering::Relaxed);
                }
            }
            _ => {}
        }
        Some(())
    }

    fn answer(&self, kind: u8, body: &[u8]) -> Option<Vec<u8>> {
        let mut parts = Parts(body);
        let mut out = Vec::new();
        if kind == wire::ASK_FILES {
            let wait = parts.number()?.min(20_000);
            let mut urls = Vec::new();
            while !parts.0.is_empty() && urls.len() < 60 {
                urls.push(parts.text()?);
            }
            for text in asks::download(self.session, &self.page, &urls, wait) {
                wire::put_number(&mut out, text.is_some() as u32);
                wire::put(&mut out, text.unwrap_or_default().as_bytes());
            }
            return Some(out);
        }
        let ask = Ask { method: parts.text()?, url: parts.text()?, headers: parts.text()?, body: parts.bytes()?.to_vec() };
        let a = asks::request(self.session, &self.page, ask)?;
        wire::put_number(&mut out, a.status);
        for text in [&a.headers, &a.text, &a.url] {
            wire::put(&mut out, text.as_bytes());
        }
        Some(out)
    }
}

fn numbers(bytes: &[u8]) -> Vec<u32> {
    bytes.as_chunks::<4>().0.iter().map(|c| u32::from_le_bytes(*c)).collect()
}

pub struct Live {
    cell: Cell,
    host: Arc<Host>,
    /// What was announced and did not fit.
    waiting: Option<Vec<u8>>,
}

pub fn open(session: usize, url: &str, source: &str, width: u32, window: isize) -> Live {
    let host = Arc::new(Host {
        session, window, page: url.to_string(), news: Mutex::default(), shown: Mutex::default(), before: Mutex::default(),
        typed: AtomicUsize::new(0), drawn: AtomicUsize::new(0), busy: AtomicBool::new(true), closed: AtomicBool::new(false), asked: AtomicUsize::new(0),
    });
    let (mine, slot) = (host.clone(), Arc::new(Mutex::new(None::<Sender<Vec<u8>>>)));
    let back = slot.clone();
    let cell = Cell::start(wire::PAGES, 768 << 20, move |m| match m {
        Some((kind, id, body)) => {
            let to = lock(&back).clone();
            if let Some(to) = to {
                mine.hear(kind, id, body, &to);
            }
        }
        // The page stays as it was, without scripts.
        None => mine.busy.store(true, Ordering::Relaxed),
    });
    *lock(&slot) = Some(cell.to.clone());
    let mut body = Vec::new();
    wire::put_number(&mut body, width);
    wire::put(&mut body, url.as_bytes());
    wire::put(&mut body, source.as_bytes());
    cell.send(wire::PAGE, 0, &body);
    Live { cell, host, waiting: None }
}

impl Drop for Live {
    fn drop(&mut self) {
        self.host.closed.store(true, Ordering::Relaxed);
    }
}

unsafe fn text<'a>(p: *const u8, len: u64) -> &'a str {
    std::str::from_utf8(std::slice::from_raw_parts(p, len as usize)).unwrap_or("")
}

/// Starts the scripts of a page. Returns 0 if it has none.
///
/// # Safety
/// `url` and `source` must point to that many bytes; `session` must be a
/// WinHTTP session that stays open.
#[no_mangle]
pub unsafe extern "C" fn bb_live_open(session: u64, url: *const u8, url_len: u64, source: *const u8, len: u64, width: u32, window: u64) -> u64 {
    let source = text(source, len);
    if !source.as_bytes().windows(7).any(|w| w.eq_ignore_ascii_case(b"<script")) {
        return 0;
    }
    Box::into_raw(Box::new(open(session as usize, text(url, url_len), source, width, window as isize))) as u64
}

/// Tells the page of a click on a node, by its place in the last tree taken.
/// Returns 0 if its scripts are busy or gone: the window does what the click
/// means itself.
///
/// # Safety
/// `live` must come from `bb_live_open`.
#[no_mangle]
pub unsafe extern "C" fn bb_live_click(live: u64, node: u64, x: i64, y: i64) -> u32 {
    let live = &*(live as *const Live);
    if node == 0 || live.host.busy.load(Ordering::Relaxed) {
        return 0;
    }
    let Some(n) = lock(&live.host.shown).get(node as usize - 1).copied() else { return 0 };
    let mut body = n.to_le_bytes().to_vec();
    wire::put_number(&mut body, x as i32 as u32);
    wire::put_number(&mut body, y as i32 as u32);
    live.cell.send(wire::CLICK, 0, &body) as u32
}

/// Tells the page what was typed in a field; `done` is for the Enter key.
/// Returns as `bb_live_click`, but typing also waits for a busy page.
///
/// # Safety
/// As `bb_live_click`; `value` must point to `len` bytes.
#[no_mangle]
pub unsafe extern "C" fn bb_live_input(live: u64, node: u64, value: *const u8, len: u64, done: u32) -> u32 {
    let live = &*(live as *const Live);
    if node == 0 || (done != 0 && live.host.busy.load(Ordering::Relaxed)) {
        return 0;
    }
    let Some(n) = lock(&live.host.shown).get(node as usize - 1).copied() else { return 0 };
    live.host.typed.fetch_add(1, Ordering::Relaxed);
    let mut body = n.to_le_bytes().to_vec();
    wire::put_number(&mut body, (done != 0) as u32);
    wire::put(&mut body, text(value, len).as_bytes());
    live.cell.send(wire::INPUT, 0, &body) as u32
}

/// The next news: `P` and the tree, or `G` and an address. Returns the size, and
/// keeps it for the next call if it is more than `cap`. Returns 0 if there is none.
///
/// # Safety
/// As `bb_live_click`; `out` must have room for `cap` bytes.
#[no_mangle]
pub unsafe extern "C" fn bb_live_news(live: u64, out: *mut u8, cap: u64) -> u64 {
    let live = &mut *(live as *mut Live);
    if live.waiting.is_none() {
        let next = lock(&live.host.news).pop_front();
        live.waiting = match next {
            Some(News::Tree(tree, order, heard)) => {
                live.host.drawn.store(heard, Ordering::Relaxed);
                let old = std::mem::replace(&mut *lock(&live.host.shown), order);
                *lock(&live.host.before) = old;
                Some(tree)
            }
            Some(News::Go(url)) => Some(format!("G{url}").into_bytes()),
            None => None,
        };
    }
    let Some(data) = &live.waiting else { return 0 };
    let size = data.len();
    if size as u64 <= cap {
        std::ptr::copy_nonoverlapping(data.as_ptr(), out, size);
        live.waiting = None;
    }
    size as u64
}

/// Where a node of the tree before the last one is now, times 2, or 0 if it is
/// gone; plus 1 if the last tree has not seen all that was typed.
///
/// # Safety
/// As `bb_live_click`.
#[no_mangle]
pub unsafe extern "C" fn bb_live_place(live: u64, node: u64) -> u64 {
    let live = &*(live as *const Live);
    let Some(n) = (node as usize).checked_sub(1).and_then(|i| lock(&live.host.before).get(i).copied()) else { return 0 };
    let place = lock(&live.host.shown).iter().position(|m| *m == n).map_or(0, |i| i as u64 + 1);
    place * 2 + (live.host.typed.load(Ordering::Relaxed) > live.host.drawn.load(Ordering::Relaxed)) as u64
}

/// Waits up to `ms` for news. For drawing to a file, without a window.
///
/// # Safety
/// As `bb_live_click`.
#[no_mangle]
pub unsafe extern "C" fn bb_live_wait(live: u64, ms: u32) -> u32 {
    let live = &*(live as *const Live);
    let end = Instant::now() + Duration::from_millis(ms.into());
    while lock(&live.host.news).is_empty() {
        if Instant::now() >= end {
            return 0;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    1
}

/// Ends the page and its cell, also in the middle of a script.
///
/// # Safety
/// `live` must come from `bb_live_open` and not be used again.
#[no_mangle]
pub unsafe extern "C" fn bb_live_close(live: u64) {
    drop(Box::from_raw(live as *mut Live));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_must_be_those_of_the_pixels() {
        let make = |w: u32, h: u32, bytes: usize| {
            let mut d: Vec<u8> = [w, h, w, h, 1].into_iter().flat_map(u32::to_le_bytes).collect();
            d.resize(20 + bytes, 0);
            d
        };
        assert!(sound(&make(2, 3, 24), 0) && sound(&make(32, 32, 4096), 32));
        // A cell that was taken over would lie about them.
        assert!(!sound(&make(1000, 800, 24), 0) && !sound(&make(0, 0, 0), 0) && !sound(&make(5000, 1, 20000), 0) && !sound(&make(64, 64, 16384), 32) && !sound(b"", 0));
    }

    #[test]
    fn a_cell_is_shut_in() {
        let door = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let folder = std::env::temp_dir().join("isora-celda");
        std::fs::create_dir_all(&folder).unwrap();
        let secret = folder.join("secreto.txt");
        std::fs::write(&secret, "x").unwrap();
        let (say, hear) = channel();
        let cell = Cell::start(wire::TRIAL, 64 << 20, move |m| { let _ = say.send(m); });
        let mut body = Vec::new();
        for part in [secret.to_str().unwrap(), folder.to_str().unwrap(), &door.local_addr().unwrap().port().to_string()] {
            wire::put(&mut body, part.as_bytes());
        }
        assert!(cell.send(0, 0, &body));
        let (_, _, said) = hear.recv_timeout(Duration::from_secs(30)).unwrap().expect("la celda no arranca");
        let _ = std::fs::remove_dir_all(&folder);
        assert_eq!(String::from_utf8(said).unwrap(), "hecho:");
    }

    #[test]
    fn pictures_and_fonts_come_from_a_cell() {
        let drawing = br##"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="4"><path fill="#f00" d="M0 0h5v4h-5z"/></svg>"##;
        assert!(picture(drawing, None) == crate::draw::picture(drawing, None));
        assert!(picture(b"<html>", None).is_none());
        assert!(font(&std::fs::read("C:/Windows/Fonts/arial.ttf").unwrap(), "Isora0").is_some() && font(b"wOF2", "Isora0").is_none());
        // One that breaks its cell does not stop the next.
        let deep = format!("<svg xmlns=\"http://www.w3.org/2000/svg\">{}", "<g>".repeat(300_000));
        assert!(picture(deep.as_bytes(), None).is_none());
        assert!(picture(drawing, None).is_some());
    }

    #[test]
    fn closing_ends_the_cell_in_the_middle_of_a_script() {
        let (l, start) = (page("<script>for(;;){try{for(;;);}catch(e){}}</script>"), Instant::now());
        std::thread::sleep(Duration::from_millis(500));
        let held = l.cell.held.clone();
        drop(l);
        assert!(matches!(*lock(&held), Held::Gone) && start.elapsed() < Duration::from_secs(5));
    }
    /// Runs a page until its tree has `want`.
    fn page(html: &str) -> Live {
        open(0, "https://a.test/x/?q=1", html, 1200, 0)
    }

    fn next(l: &mut Live) -> String {
        let end = Instant::now() + Duration::from_secs(20);
        let mut out = vec![0u8; 1 << 20];
        while Instant::now() < end {
            let n = unsafe { bb_live_news(l as *mut Live as u64, out.as_mut_ptr(), out.len() as u64) };
            if n > 0 {
                return String::from_utf8_lossy(&out[..n as usize]).into_owned();
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!("sin noticias");
    }

    fn until(l: &mut Live, want: &str) -> String {
        for _ in 0..20 {
            let t = next(l);
            if t.contains(want) {
                return t;
            }
        }
        panic!("falta {want}");
    }

    /// Waits until the page listens, then clicks on the element with this id.
    fn click(l: &mut Live, tree: &str, id: &str) {
        let place = tree.split('\x1e').position(|r| r.contains(&format!("\x1fid\x1f{id}"))).unwrap() as u64 + 1;
        for _ in 0..2000 {
            if unsafe { bb_live_click(l as *mut Live as u64, place, 5, 5) } == 1 {
                return;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!("no escucha");
    }

    fn type_in(l: &mut Live, place: u64, done: u32) {
        for _ in 0..2000 {
            if unsafe { bb_live_input(l as *mut Live as u64, place, b"gato".as_ptr(), 4, done) } == 1 {
                return;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!("no escucha");
    }

    #[test]
    fn scripts_change_the_page() {
        let mut l = page(r#"<title>a</title><ul id=l></ul><script>
            const ul = document.getElementById('l');
            for (const x of ['uno', 'dos']) { const li = document.createElement('li'); li.textContent = x; li.classList.add('c', x); li.style.backgroundColor = 'red'; ul.append(li); }
            document.title = [document.querySelectorAll('li.c').length, ul.children[1].matches('ul > .dos'), location.pathname, new URL('../y?a=1#z', location).href].join('|');
        </script>"#);
        let t = until(&mut l, "dos");
        assert!(t.contains("2|true|/x/|https://a.test/y?a=1#z"), "{t}");
        assert!(t.contains("background-color: red") && t.contains("c uno"));
    }

    #[test]
    fn the_screen_is_dark() {
        let mut l = page(r#"<p id=p></p><script>(function () {
            let t; try { t = localStorage.getItem('theme'); } catch (e) {}
            const q = window.matchMedia('(prefers-color-scheme: dark)');
            document.documentElement.classList.add(!t && q.matches ? 'dark' : 'light');
            document.documentElement.setAttribute('lang', 'es'); document.documentElement.setAttribute('dir', 'ltr');
            document.documentElement.classList.add('fin');
        })();</script>"#);
        let t = until(&mut l, "fin");
        assert!(t.contains("dark fin"), "{t}");
    }

    #[test]
    fn clicks_timers_and_promises() {
        let mut l = page(r#"<div id=d><button id=b type=button>0</button></div><a id=e href="/otra">x</a><p id=p></p><script>
            let n = 0; const log = [];
            d.addEventListener('click', (e) => log.push('sube' + e.eventPhase));
            d.addEventListener('click', () => log.push('baja'), true);
            b.onclick = async () => { n++; await null; setTimeout(() => { b.textContent = 'van ' + n; p.textContent = log.join(); }, 10); };
            p.innerHTML = '<b>lista</b>';
        </script>"#);
        let t = until(&mut l, "lista");
        click(&mut l, &t, "b");
        let t = until(&mut l, "van 1");
        assert!(t.contains("baja,sube3"), "{t}");
        click(&mut l, &t, "e");
        assert_eq!(until(&mut l, "otra"), "Ghttps://a.test/otra");
    }

    #[test]
    fn faults_stay_inside() {
        // One that throws, one that never ends and one that calls itself, and the next still runs.
        let mut l = page("<p id=p></p><script>nada.x</script><script>for(;;);</script><script>(function f(){f()})()</script><script>p.textContent='sigo'</script>");
        until(&mut l, "sigo");
    }

    #[test]
    fn typing_and_forms() {
        let mut l = page(r#"<form action="/busca"><input id=i name=q></form><p id=p>-</p><script>i.addEventListener('input', () => { p.textContent = 'vi ' + i.value; });</script>"#);
        let place = 5; // html, head, body, form, input
        type_in(&mut l, place, 0);
        until(&mut l, "vi gato");
        type_in(&mut l, place, 1);
        assert_eq!(until(&mut l, "busca?"), "Ghttps://a.test/busca?q=gato");
    }

    #[test]
    fn custom_elements_and_templates() {
        let mut l = page(r#"<x-a n=2></x-a><template id=t><i>dentro</i></template><script>
            customElements.define('x-a', class extends HTMLElement { static observedAttributes = ['n']; attributeChangedCallback(k, a, b) { this.v = b; } connectedCallback() { this.innerHTML = 'soy ' + this.v; this.append(t.content.cloneNode(true)); } });
            new MutationObserver((r) => { document.title = 'vi ' + r.length; }).observe(document.body, { childList: true });
            document.body.append('fin');
        </script>"#);
        let t = until(&mut l, "vi 1");
        assert!(t.contains("soy 2") && t.contains("dentro"), "{t}");
    }
}
