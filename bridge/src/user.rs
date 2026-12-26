//! What belongs to the user besides the history: settings, bookmarks with their
//! folders, downloads and the icons of the sites. Also what kind of window
//! this is.

use crate::history::{file, now, save};
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use windows::core::{w, HSTRING};
use windows::Win32::System::LibraryLoader::{SetDefaultDllDirectories, LOAD_LIBRARY_SEARCH_SYSTEM32};
use windows::Win32::System::SystemServices::{PROCESS_MITIGATION_EXTENSION_POINT_DISABLE_POLICY, PROCESS_MITIGATION_IMAGE_LOAD_POLICY};
use windows::Win32::System::Threading::{ProcessExtensionPointDisablePolicy, ProcessImageLoadPolicy, SetProcessMitigationPolicy};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

// ---- The window ----

/// 1 a window of the checks, 2 an incognito one, 4 not the first window.
static MODE: AtomicU32 = AtomicU32::new(1);

pub fn hidden() -> bool {
    MODE.load(Ordering::Relaxed) & 1 != 0
}

/// Nothing about the pages is written.
pub fn private() -> bool {
    MODE.load(Ordering::Relaxed) & 2 != 0
}

pub fn first_window() -> bool {
    MODE.load(Ordering::Relaxed) & 6 == 0
}

/// Says what kind of window the program shows, before anything else.
#[no_mangle]
pub extern "C" fn bb_mode(mode: u32) {
    MODE.store(mode, Ordering::Relaxed);
    harden();}

/// What this program will never need, closed before anything else happens: a
/// library left in the folder of downloads or in that of another program
/// cannot take the place of one of Windows', and no other program hooks in.
fn harden() {
    let (hooks, images) = (PROCESS_MITIGATION_EXTENSION_POINT_DISABLE_POLICY::default(), PROCESS_MITIGATION_IMAGE_LOAD_POLICY::default());
    let (mut hooks, mut images) = (hooks, images);
    hooks.Anonymous.Flags = 1;
    // Not from the network nor from what a page may have written; first Windows' own.
    images.Anonymous.Flags = 1 | 2 | 4;
    unsafe {
        let _ = SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32);
        let _ = SetProcessMitigationPolicy(ProcessExtensionPointDisablePolicy, (&raw const hooks).cast(), size_of_val(&hooks));
        let _ = SetProcessMitigationPolicy(ProcessImageLoadPolicy, (&raw const images).cast(), size_of_val(&images));
    }
}

/// Starts another window: a usual one, or an incognito one.
///
/// # Safety
/// `url` must point to `len` bytes.
#[no_mangle]
pub unsafe extern "C" fn bb_new_window(private: u32, url: *const u8, len: u64) {
    if hidden() {
        return;
    }
    let Ok(program) = std::env::current_exe() else { return };
    let mut start = std::process::Command::new(program);
    start.arg(if private != 0 { "--incognito" } else { "--ventana" });
    if len > 0 {
        start.arg(text(url, len));
    }
    let _ = start.spawn();
}

unsafe fn text<'a>(p: *const u8, len: u64) -> &'a str {
    std::str::from_utf8(std::slice::from_raw_parts(p, len as usize)).unwrap_or("")
}

unsafe fn give(what: &[u8], out: *mut u8, cap: u64) -> u64 {
    if what.len() as u64 <= cap {
        std::ptr::copy_nonoverlapping(what.as_ptr(), out, what.len());
    }
    what.len() as u64
}

pub fn plain(text: &str) -> String {
    text.chars().map(|c| if c.is_control() { ' ' } else { c }).collect::<String>().trim().to_string()
}

// ---- Settings ----

/// The search engines: key, name and address up to what is searched.
pub const SEARCHES: [(&str, &str, &str); 5] = [
    ("google", "Google", "https://www.google.com/search?q="),
    ("bing", "Bing", "https://www.bing.com/search?q="),
    ("duckduckgo", "DuckDuckGo", "https://duckduckgo.com/?q="),
    ("brave", "Brave", "https://search.brave.com/search?q="),
    ("ecosia", "Ecosia", "https://www.ecosia.org/search?q="),
];

/// Each setting with its usual value.
const SETTINGS: [(&str, &str); 7] = [
    // "" is that of Windows.
    ("idioma", ""),
    // The bar of bookmarks on every page, and not only on the first one.
    ("barra", "si"),
    ("casa", "no"),
    ("inicio", "nueva"),
    ("buscador", "google"),
    ("claves", "si"),
    ("autorrelleno", "si"),
];

fn settings() -> Vec<(String, String)> {
    let text = file(hidden(), "ajustes.txt").and_then(|f| std::fs::read_to_string(f).ok()).unwrap_or_default();
    text.lines().filter_map(|l| l.split_once('\t')).map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

pub fn setting(name: &str) -> String {
    let own = settings().into_iter().find(|(k, _)| k == name).map(|(_, v)| v);
    own.or_else(|| SETTINGS.iter().find(|(k, _)| *k == name).map(|(_, v)| v.to_string())).unwrap_or_default()
}

pub fn set_setting(name: &str, value: &str) {
    if !SETTINGS.iter().any(|(k, _)| *k == name) {
        return;
    }
    let mut all = settings();
    all.retain(|(k, _)| k != name);
    all.push((name.to_string(), plain(value)));
    let text: String = all.iter().map(|(k, v)| format!("{k}\t{v}\n")).collect();
    let _ = save(file(hidden(), "ajustes.txt"), text.as_bytes());
    crate::words::renew();
}

/// Writes a setting.
///
/// # Safety
/// `name` must point to `len` bytes and `out` have room for `cap`.
#[no_mangle]
pub unsafe extern "C" fn bb_setting(name: *const u8, len: u64, out: *mut u8, cap: u64) -> u64 {
    // The address of the search engine, up to what is searched, and its name.
    let search = || SEARCHES.iter().find(|s| s.0 == setting("buscador")).unwrap_or(&SEARCHES[0]);
    let value = match text(name, len) {
        "busca" => search().2.to_string(),
        "busca-nombre" => search().1.to_string(),
        name => setting(name),
    };
    give(value.as_bytes(), out, cap)
}

/// Changes a setting, given as `name TAB value`.
///
/// # Safety
/// `line` must point to `len` bytes.
#[no_mangle]
pub unsafe extern "C" fn bb_set(line: *const u8, len: u64) {
    if let Some((name, value)) = text(line, len).split_once('\t') {
        set_setting(name, value);
    }
}

// ---- Bookmarks ----

#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    pub url: String,
    pub title: String,
    /// "" for the bar itself.
    pub folder: String,
}

fn marks_in(text: &str) -> Vec<Mark> {
    text.lines()
        .filter_map(|l| {
            let mut parts = l.split('\t');
            let url = parts.next().filter(|u| !u.is_empty())?.to_string();
            Some(Mark { url, title: parts.next()?.to_string(), folder: parts.next().unwrap_or("").to_string() })
        })
        .collect()
}

fn marks_text(marks: &[Mark]) -> String {
    marks.iter().map(|m| if m.folder.is_empty() { format!("{}\t{}\n", m.url, m.title) } else { format!("{}\t{}\t{}\n", m.url, m.title, m.folder) }).collect()
}

/// None if there are some that cannot be read: writing would lose them.
pub fn marks() -> Option<Vec<Mark>> {
    match std::fs::read(file(hidden(), "favoritos.txt")?) {
        Ok(data) => Some(marks_in(&String::from_utf8_lossy(&data))),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Some(Vec::new()),
        Err(_) => None,
    }
}

fn change_marks(f: impl FnOnce(&mut Vec<Mark>)) -> bool {
    let Some(mut all) = marks() else { return false };
    crate::history::drop_read();
    f(&mut all);
    save(file(hidden(), "favoritos.txt"), marks_text(&all).as_bytes()).is_some()
}

/// Adds those that are not there yet, and says how many were.
pub fn join_marks(found: Vec<Mark>) -> Option<usize> {
    let mut new = 0;
    change_marks(|all| {
        let mut have: std::collections::HashSet<String> = all.iter().map(|m| m.url.clone()).collect();
        for m in found {
            if have.insert(m.url.clone()) {
                all.push(m);
                new += 1;
            }
        }
    })
    .then_some(new)
}
// ---- Icons ----

fn icon_file(host: &str) -> Option<PathBuf> {
    let fine = !host.is_empty() && host.len() < 100 && !host.starts_with('.') && host.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-');
    file(hidden(), "iconos").filter(|_| fine).map(|d| d.join(format!("{host}.bin")))
}

/// The server of an address, without `www.`.
pub fn host(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    let host = rest.split(['/', '?', '#', ':']).next().unwrap_or("");
    host.strip_prefix("www.").unwrap_or(host)
}

pub fn icon(host: &str) -> Option<Vec<u8>> {
    // Not a server: ours.
    if host == "isora" {
        return Some(crate::look::emblem(56));
    }
    std::fs::read(icon_file(host)?).ok().filter(|d| d.len() > 24)
}

pub fn has_icon(host: &str) -> bool {
    icon_file(host).is_some_and(|f| f.exists())
}

/// Keeps the icon of a server, decoded as `bb_picture` does.
pub fn keep_icon(host: &str, data: &[u8]) {
    let _ = save(icon_file(host), data);
}

/// The same, for the server of `url` and only outside of incognito.
///
/// # Safety
/// `url` and `data` must point to as many bytes as they say.
#[no_mangle]
pub unsafe extern "C" fn bb_icon_keep(url: *const u8, len: u64, data: *const u8, size: u64) {
    if !private() {
        keep_icon(host(text(url, len)), std::slice::from_raw_parts(data, size as usize));
    }
}

/// Writes the icon of the server of `url`. Returns its size, or 0.
///
/// # Safety
/// `url` must point to `len` bytes and `out` have room for `cap`.
#[no_mangle]
pub unsafe extern "C" fn bb_icon_kept(url: *const u8, len: u64, out: *mut u8, cap: u64) -> u64 {
    icon(host(text(url, len))).filter(|d| d.len() as u64 <= cap).map_or(0, |d| give(&d, out, cap))
}

// ---- Downloads ----

pub const GOING: u8 = 0;
pub const DONE: u8 = 1;
pub const STOPPED: u8 = 2;

pub struct Download {
    pub id: u64,
    pub url: String,
    pub path: String,
    pub got: i64,
    /// Less than 1 if it is not known.
    pub total: i64,
    pub state: u8,
    pub when: u64,
    /// The user stopped it to go on later.
    pub paused: bool,
}

thread_local! {
    /// Once read, the newest last.
    static DOWNLOADS: RefCell<Option<Vec<Download>>> = const { RefCell::new(None) };
    /// Whether something was downloaded since the window opened.
    static SOME: Cell<bool> = const { Cell::new(false) };
    /// What the next page says at its top, once.
    static NOTICE: RefCell<String> = const { RefCell::new(String::new()) };
}

fn downloads_in(text: &str) -> Vec<Download> {
    text.lines()
        .filter_map(|l| {
            let p: Vec<&str> = l.split('\t').collect();
            let [when, state, total, path, url] = p[..] else { return None };
            Some(Download { id: 0, url: url.to_string(), path: path.to_string(), got: 0, total: total.parse().ok()?, state: state.parse().ok()?, when: when.parse().ok()?, paused: false })
        })
        .collect()
}

pub fn downloads<T>(f: impl FnOnce(&mut Vec<Download>) -> T) -> T {
    DOWNLOADS.with_borrow_mut(|all| {
        f(all.get_or_insert_with(|| {
            let mut all = if private() { Vec::new() } else { file(hidden(), "descargas.txt").and_then(|f| std::fs::read_to_string(f).ok()).map(|t| downloads_in(&t)).unwrap_or_default() };
            for (i, d) in all.iter_mut().enumerate() {
                d.id = i as u64 + 1;
            }
            all
        }))
    })
}

fn keep_downloads() {
    if private() {
        return;
    }
    let text: String = downloads(|all| {
        all.iter().filter(|d| d.state != GOING).map(|d| format!("{}\t{}\t{}\t{}\t{}\n", d.when, d.state, d.total, d.path, plain(&d.url))).collect()
    });
    let _ = save(file(hidden(), "descargas.txt"), text.as_bytes());
}

/// Adds files that another browser downloaded: when, size, place and address.
pub fn join_downloads(found: Vec<(u64, i64, String, String)>) {
    downloads(|all| {
        for (when, total, path, url) in found {
            let (path, url) = (plain(&path), if url.len() > 2000 { String::new() } else { plain(&url) });
            if !all.iter().any(|d| d.path == path) {
                let id = all.iter().map(|d| d.id).max().unwrap_or(0) + 1;
                all.push(Download { id, url, path, got: 0, total, state: DONE, when, paused: false });
            }
        }
        all.sort_by_key(|d| d.when);
    });
    keep_downloads();
}

/// Adds a download that starts, given as `address TAB path`, and returns its
/// number. `loads.blood` follows it.
///
/// # Safety
/// `line` must point to `len` bytes.
#[no_mangle]
pub unsafe extern "C" fn bb_load_new(line: *const u8, len: u64, total: u64) -> u64 {
    let (url, path) = text(line, len).split_once('\t').unwrap_or(("", ""));
    SOME.set(true);
    downloads(|all| {
        let id = all.iter().map(|d| d.id).max().unwrap_or(0) + 1;
        all.push(Download { id, url: url.to_string(), path: path.to_string(), got: 0, total: total as i64, state: GOING, when: now(), paused: false });
        id
    })
}

/// How many bytes of it have come.
#[no_mangle]
pub extern "C" fn bb_load_grew(id: u64, got: u64) {
    downloads(|all| {
        if let Some(d) = all.iter_mut().find(|d| d.id == id) {
            d.got = got as i64;
        }
    });
}

/// That it ended, waits or goes on, and where it is.
///
/// # Safety
/// `path` must point to `len` bytes.
#[no_mangle]
pub unsafe extern "C" fn bb_load_told(id: u64, state: u32, paused: u32, path: *const u8, len: u64) {
    downloads(|all| {
        // Once it ended, nothing changes that: after a cancellation WebView2 may
        // still say that it goes on.
        let Some(d) = all.iter_mut().find(|d| d.id == id && d.state == GOING) else { return };
        (d.path, d.state, d.paused) = (text(path, len).to_string(), state as u8, paused != 0);
        if d.state == DONE {
            d.total = d.total.max(d.got);
        }
    });
    keep_downloads();
}

pub fn going() -> usize {
    downloads(|all| all.iter().filter(|d| d.state == GOING).count())
}

/// 0 if nothing was downloaded since the window opened, 101 if all of it is
/// done, else how much is, up to 100, plus 1.
#[no_mangle]
pub extern "C" fn bb_downloads_state() -> u32 {
    if !SOME.get() {
        return 0;
    }
    downloads(|all| {
        let (mut got, mut total, mut some) = (0, 0, false);
        for d in all.iter().filter(|d| d.state == GOING) {
            some = true;
            got += d.got;
            total += d.total.max(d.got);
        }
        if !some { 101 } else { 1 + (got * 99 / total.max(1)).clamp(0, 99) as u32 }
    })
}

/// Opens a file that was downloaded, or its folder.
fn open(path: &str, folder: bool) {
    if hidden() {
        return;
    }
    if !std::path::Path::new(path).exists() {
        notice("Ese archivo ya no está ahí.");
        return;
    }
    if folder {
        use std::os::windows::process::CommandExt;
        let _ = std::process::Command::new(PathBuf::from(std::env::var_os("SystemRoot").unwrap_or("C:\\Windows".into())).join("explorer.exe")).raw_arg(format!("/select,\"{path}\"")).spawn();
    } else {
        unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(path), None, None, SW_SHOWNORMAL) };
    }
}

// ---- What the pages of the browser ask for ----

pub fn notice(text: &str) {
    NOTICE.set(crate::words::t(text).to_string());
}

/// Says it after what is waiting to be said.
pub fn notice_more(text: &str) {
    NOTICE.with_borrow_mut(|n| {
        if !n.is_empty() {
            n.push(' ');
        }
        n.push_str(text);
    });
}

pub fn take_notice() -> String {
    NOTICE.take()
}

pub fn values(query: &str) -> Vec<(String, String)> {
    url::form_urlencoded::parse(query.as_bytes()).into_owned().collect()
}

/// What the window has to do after `bb_do`.
const MARKS: u32 = 1;
const CHANGED: u32 = 2;
/// The page of bookmarks, without what was being edited.
const TO_MARKS: u32 = 4;
const COOKIES: u32 = 8;
const CACHE: u32 = 16;
/// There are extensions of another browser to download.
const ADDONS: u32 = 32;
/// What there is to say is at the top of the page.
const TOP: u32 = 64;

fn act(query: &str) -> u32 {
    let all = values(query);
    let get = |k: &str| all.iter().find(|(n, _)| n == k).map_or("", |(_, v)| v.as_str());
    let id: u64 = get("i").parse().unwrap_or(0);
    let path = || downloads(|all| all.iter().find(|d| d.id == id).map(|d| d.path.clone())).unwrap_or_default();
    match get("que") {
        "visita-fuera" => crate::history::forget(Some(get("u"))),
        "borrar" => {
            let (what, mut told) = (get("cosa"), 0);
            if what == "historial" || what == "todo" {
                crate::history::forget(None);
                downloads(|all| all.retain(|d| d.state == GOING));
                keep_downloads();
            }
            if what == "cookies" || what == "todo" {
                told |= COOKIES;
            }
            if what == "cache" || what == "todo" {
                if let Some(icons) = file(hidden(), "iconos") {
                    let _ = std::fs::remove_dir_all(icons);
                }
                told |= CACHE;
            }
            notice("Listo, borrado.");
            return told;
        }
        "marca-fuera" => {
            change_marks(|all| all.retain(|m| m.url != get("u")));
            return MARKS;
        }
        "marca" => {
            let (old, title, folder) = (get("u"), plain(get("nombre")), plain(get("carpeta")));
            let mut url = plain(get("direccion"));
            if !url.is_empty() && !url.contains("://") {
                url = format!("https://{url}");
            }
            if !url.starts_with("http://") && !url.starts_with("https://") {
                notice("Esa dirección no sirve para un marcador.");
                return TO_MARKS;
            }
            change_marks(|all| {
                let new = Mark { title: if title.is_empty() { url.clone() } else { title }, url, folder };
                all.retain(|m| m.url != new.url || m.url == old);
                match all.iter_mut().find(|m| m.url == old) {
                    Some(m) => *m = new,
                    None => all.push(new),
                }
            });
            return MARKS | TO_MARKS;
        }
        "importar" => {
            let (told, addons) = crate::bring::bring(get("de"), get("cosa"));
            notice(&told);
            return MARKS | TOP | if addons { ADDONS } else { 0 };
        }
        "importar-archivo" => {
            notice(&crate::bring::bring_file());
            return MARKS | TOP;
        }
        "ajuste" => {
            set_setting(get("n"), get("v"));
            return CHANGED;
        }
        "bajada-abrir" => open(&path(), false),
        "bajada-carpeta" => open(&path(), true),
        "bajada-fuera" => {
            downloads(|all| all.retain(|d| d.id != id || d.state == GOING));
            keep_downloads();
        }
        "bajadas-fuera" => {
            downloads(|all| all.retain(|d| d.state == GOING));
            keep_downloads();
        }
        _ => {}
    }
    0
}

/// Does what a link of the browser's own pages says, given as a query. Returns
/// what the window has to do after it: the numbers above.
///
/// # Safety
/// `query` must point to `len` bytes.
#[no_mangle]
pub unsafe extern "C" fn bb_do(query: *const u8, len: u64) -> u32 {
    let query = text(query, len);
    std::panic::catch_unwind(|| act(query)).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bookmarks_go_and_come_back() {
        let text = "https://a.b/\tA\nhttps://c.d/\tC\tCosas\nmal\n";
        let all = marks_in(text);
        assert_eq!((all.len(), all[0].folder.as_str(), all[1].folder.as_str()), (2, "", "Cosas"));
        assert_eq!(marks_text(&all), "https://a.b/\tA\nhttps://c.d/\tC\tCosas\n");
    }

    #[test]
    fn icons_only_go_to_their_folder() {
        assert_eq!(host("https://www.a.com:443/x"), "a.com");
        assert!(icon_file("a.com").is_some());
        for bad in ["", "..", "a/b", "a\\b", "a:b"] {
            assert!(icon_file(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn a_download_grows_and_ends() {
        let line = "https://a.b/x.zip\tC:\\x.zip";
        let id = unsafe { bb_load_new(line.as_ptr(), line.len() as u64, u64::MAX) };
        bb_load_grew(id, 70);
        let seen = |id| downloads(|all| all.iter().find(|d| d.id == id).map(|d| (d.path.clone(), d.got, d.total, d.state, d.paused)).unwrap());
        assert_eq!((seen(id), going()), (("C:\\x.zip".into(), 70, -1, GOING, false), 1));
        assert_eq!(bb_downloads_state(), 100);
        // `bb_load_told` would write the list of the checks.
        downloads(|all| all.last_mut().unwrap().state = DONE);
        assert_eq!((going(), bb_downloads_state()), (0, 101));
    }

    #[test]
    fn downloads_are_read() {
        let all = downloads_in("5\t1\t100\tC:\\a b.zip\thttps://a.b/a.zip\nmal\n");
        assert_eq!((all.len(), all[0].total, all[0].path.as_str()), (1, 100, "C:\\a b.zip"));
    }
}
