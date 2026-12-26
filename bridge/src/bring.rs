//! Brings what the user has in the other browsers of this PC: bookmarks,
//! history, downloads, icons and the names of the extensions. Only when it is
//! asked for, and nothing of the other browser is ever written. Passwords and
//! sessions stay where they are: each browser locks its own on purpose.

use crate::extensions::{is_id, json, said, Store};
use crate::history::{self, file, Visit};
use crate::user::{self, hidden, plain, Mark};
use crate::words::{t, with};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::ffi::{c_char, c_void, CString};
use std::path::{Path, PathBuf};
use windows::core::{s, w, HSTRING};
use windows::Win32::Foundation::{FreeLibrary, HMODULE};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};
use windows::Win32::UI::Input::KeyboardAndMouse::GetActiveWindow;
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{FileOpenDialog, IFileOpenDialog, SIGDN_FILESYSPATH};

/// Name for the links, name for people, whether it is in the roaming folder,
/// and where. The last one keeps its things in another way.
const BROWSERS: [(&str, &str, bool, &str); 8] = [
    ("edge", "Edge", false, "Microsoft\\Edge\\User Data"),
    ("chrome", "Chrome", false, "Google\\Chrome\\User Data"),
    ("brave", "Brave", false, "BraveSoftware\\Brave-Browser\\User Data"),
    ("vivaldi", "Vivaldi", false, "Vivaldi\\User Data"),
    ("opera", "Opera", true, "Opera Software\\Opera Stable"),
    ("operagx", "Opera GX", true, "Opera Software\\Opera GX Stable"),
    ("chromium", "Chromium", false, "Chromium\\User Data"),
    ("firefox", "Firefox", true, "Mozilla\\Firefox\\Profiles"),
];

/// Icons brought at once.
const MOST_ICONS: usize = 400;
const MOST_LOADS: usize = 500;
const MOST_FILE: u64 = 64 * 1024 * 1024;

/// A profile of another browser.
pub struct Source {
    pub key: String,
    pub name: &'static str,
    /// Its name, if the browser has more than one.
    pub who: String,
    folder: PathBuf,
    pub fox: bool,
}

pub fn sources() -> Vec<Source> {
    let mut out = Vec::new();
    for (key, name, roaming, place) in BROWSERS {
        let Some(root) = std::env::var_os(if roaming { "APPDATA" } else { "LOCALAPPDATA" }).map(|d| PathBuf::from(d).join(place)) else { continue };
        let fox = key == "firefox";
        let mut names: Vec<String> = std::fs::read_dir(&root).into_iter().flatten().flatten().filter_map(|e| e.file_name().into_string().ok()).filter(|n| fox || n == "Default" || n.starts_with("Profile ")).collect();
        names.sort();
        if !fox {
            // Opera had no profiles for years.
            names.insert(0, String::new());
        }
        names.retain(|n| {
            let there = |f: &str| root.join(n).join(f).is_file();
            if fox { there("places.sqlite") } else { there("Bookmarks") || there("History") }
        });
        let called = if names.len() > 1 && !fox { std::fs::read(root.join("Local State")).ok().and_then(|d| json(&d)).unwrap_or_default() } else { Value::Null };
        for n in &names {
            let who = if names.len() < 2 {
                String::new()
            } else if fox {
                n.split_once('.').map_or(n.as_str(), |(_, who)| who).to_string()
            } else {
                plain(called["profile"]["info_cache"][n.as_str()]["name"].as_str().unwrap_or(n))
            };
            out.push(Source { key: format!("{key}|{n}"), name, who, folder: root.join(n), fox });
        }
    }
    out
}

// ---- SQLite, the one that Windows brings ----

type Base = *mut c_void;
type Asked = *mut c_void;

/// A database that is only read, and the library while it is open.
struct Database {
    module: HMODULE,
    base: Base,
    prepare: unsafe extern "system" fn(Base, *const c_char, i32, *mut Asked, *mut *const c_char) -> i32,
    step: unsafe extern "system" fn(Asked) -> i32,
    number: unsafe extern "system" fn(Asked, i32) -> i64,
    blob: unsafe extern "system" fn(Asked, i32) -> *const u8,
    bytes: unsafe extern "system" fn(Asked, i32) -> i32,
    finish: unsafe extern "system" fn(Asked) -> i32,
    close: unsafe extern "system" fn(Base) -> i32,
    /// Where it was copied to, if it was.
    copy: Option<PathBuf>,
}

struct Row<'a>(&'a Database, Asked);

impl Row<'_> {
    fn number(&self, i: i32) -> i64 {
        unsafe { (self.0.number)(self.1, i) }
    }
    fn data(&self, i: i32) -> Vec<u8> {
        unsafe {
            let (p, n) = ((self.0.blob)(self.1, i), (self.0.bytes)(self.1, i));
            if p.is_null() || n <= 0 { Vec::new() } else { std::slice::from_raw_parts(p, n as usize).to_vec() }
        }
    }
    fn text(&self, i: i32) -> String {
        String::from_utf8_lossy(&self.data(i)).into_owned()
    }
}

impl Database {
    /// Works while the other browser is open: its locks are not asked for. What
    /// it has not yet put in the file waits beside it, and then a copy is read.
    fn open(path: &Path) -> Option<Self> {
        if !path.is_file() {
            return None;
        }
        let beside = |p: &Path| PathBuf::from(format!("{}-wal", p.display()));
        let copy = std::fs::metadata(beside(path)).is_ok_and(|m| m.len() > 0).then(|| {
            let folder = file(hidden(), "importar.tmp")?;
            std::fs::create_dir_all(&folder).ok()?;
            let to = folder.join("base");
            std::fs::copy(path, &to).ok()?;
            std::fs::copy(beside(path), beside(&to)).ok()?;
            Some(folder)
        });
        let copy = match copy {
            Some(None) => return None,
            Some(folder) => folder,
            None => None,
        };
        let from = copy.as_ref().map_or(path.to_path_buf(), |c| c.join("base"));
        let mut address = url::Url::from_file_path(&from).ok()?;
        if copy.is_none() {
            address.set_query(Some("immutable=1"));
        }
        let address = CString::new(address.as_str()).ok()?;
        unsafe {
            let module = LoadLibraryExW(w!("winsqlite3.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
            macro_rules! get {
                ($name:literal) => {
                    match GetProcAddress(module, s!($name)) {
                        Some(f) => std::mem::transmute(f),
                        None => {
                            let _ = FreeLibrary(module);
                            return None;
                        }
                    }
                };
            }
            let open: unsafe extern "system" fn(*const c_char, *mut Base, i32, *const c_char) -> i32 = get!("sqlite3_open_v2");
            let mut all = Database {
                module,
                base: std::ptr::null_mut(),
                prepare: get!("sqlite3_prepare_v2"),
                step: get!("sqlite3_step"),
                number: get!("sqlite3_column_int64"),
                blob: get!("sqlite3_column_blob"),
                bytes: get!("sqlite3_column_bytes"),
                finish: get!("sqlite3_finalize"),
                close: get!("sqlite3_close"),
                copy,
            };
            // The address is a URI; only its own copy may be written.
            let how = 0x40 | if all.copy.is_some() { 2 } else { 1 };
            (open(address.as_ptr(), &mut all.base, how, std::ptr::null()) == 0).then_some(all)
        }
    }

    /// Whether the question was understood and answered to the end.
    fn each(&self, ask: &str, mut take: impl FnMut(Row)) -> bool {
        let Ok(ask) = CString::new(ask) else { return false };
        let mut asked: Asked = std::ptr::null_mut();
        unsafe {
            if (self.prepare)(self.base, ask.as_ptr(), -1, &mut asked, std::ptr::null_mut()) != 0 {
                return false;
            }
            let mut now = (self.step)(asked);
            while now == 100 {
                take(Row(self, asked));
                now = (self.step)(asked);
            }
            (self.finish)(asked);
            now == 101
        }
    }
}

impl Drop for Database {
    fn drop(&mut self) {
        unsafe {
            (self.close)(self.base);
            let _ = FreeLibrary(self.module);
        }
        if let Some(folder) = &self.copy {
            let _ = std::fs::remove_dir_all(folder);
        }
    }
}

// ---- What there is ----

/// The bookmarks in the file where Chrome and its relatives keep theirs.
fn foreign(text: &str) -> Vec<Mark> {
    fn walk(node: &Value, folder: &str, out: &mut Vec<Mark>) {
        for one in node["children"].as_array().into_iter().flatten() {
            let name = plain(one["name"].as_str().unwrap_or(""));
            match one["url"].as_str() {
                Some(url) => out.extend(mark(url, &name, folder)),
                None => walk(one, &name, out),
            }
        }
    }
    let all: Value = serde_json::from_str(text).unwrap_or_default();
    let mut out = Vec::new();
    walk(&all["roots"]["bookmark_bar"], "", &mut out);
    walk(&all["roots"]["other"], t("Otros marcadores"), &mut out);
    walk(&all["roots"]["synced"], t("Marcadores del móvil"), &mut out);
    out
}

/// Only pages: a bookmark may also be a program or a file.
fn mark(url: &str, title: &str, folder: &str) -> Option<Mark> {
    let fine = (url.starts_with("http://") || url.starts_with("https://")) && url.len() < 8000 && !url.contains(char::is_control);
    fine.then(|| Mark { url: url.to_string(), title: plain(title), folder: folder.to_string() })
}

/// Those of Firefox, a tree in a table.
fn fox_marks(base: &Database) -> Vec<Mark> {
    // Each folder with the one it is in, and its name.
    let mut folders: HashMap<i64, (i64, String)> = HashMap::new();
    let mut out = Vec::new();
    base.each("SELECT id, parent, guid, title FROM moz_bookmarks WHERE type = 2", |r| {
        let name = match r.text(2).as_str() {
            "toolbar_____" => String::new(),
            "menu________" | "unfiled_____" => t("Otros marcadores").to_string(),
            "mobile______" => t("Marcadores del móvil").to_string(),
            // Its labels are kept as folders with the same pages again.
            "tags________" => "\0".to_string(),
            _ => plain(&r.text(3)),
        };
        folders.insert(r.number(0), (r.number(1), name));
    });
    base.each("SELECT b.parent, b.title, p.url FROM moz_bookmarks b JOIN moz_places p ON p.id = b.fk WHERE b.type = 1 ORDER BY b.parent, b.position", |r| {
        let Some((up, folder)) = folders.get(&r.number(0)) else { return };
        if folder != "\0" && folders.get(up).is_none_or(|f| f.1 != "\0") {
            out.extend(mark(&r.text(2), &r.text(1), folder));
        }
    });
    out
}

fn decoded(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let known = rest.find(';').filter(|e| *e < 12).and_then(|end| {
            let c = match &rest[1..end] {
                "amp" => '&',
                "lt" => '<',
                "gt" => '>',
                "quot" => '"',
                "apos" => '\'',
                "nbsp" => ' ',
                name => {
                    let n = name.strip_prefix('#')?;
                    char::from_u32(match n.strip_prefix(['x', 'X']) { Some(h) => u32::from_str_radix(h, 16), None => n.parse() }.ok()?)?
                }
            };
            Some((c, end + 1))
        });
        let (c, n) = known.unwrap_or(('&', 1));
        out.push(c);
        rest = &rest[n..];
    }
    out + rest
}

/// The value of `name` in what a tag has after its own name.
fn attribute(tag: &str, name: &str) -> Option<String> {
    let mut rest = tag;
    loop {
        rest = rest.trim_start_matches(|c: char| c.is_whitespace() || c == '/');
        if rest.is_empty() {
            return None;
        }
        let end = rest.find(|c: char| c == '=' || c.is_whitespace()).unwrap_or(rest.len());
        let (here, after) = rest.split_at(end);
        rest = after.trim_start();
        let mut value = "";
        if let Some(after) = rest.strip_prefix('=') {
            let after = after.trim_start();
            let (v, more) = match after.chars().next().filter(|c| *c == '"' || *c == '\'') {
                Some(q) => after[1..].split_once(q).unwrap_or((&after[1..], "")),
                None => after.split_at(after.find(char::is_whitespace).unwrap_or(after.len())),
            };
            (value, rest) = (v, more);
        }
        if here.eq_ignore_ascii_case(name) {
            return Some(decoded(value));
        }
        if end == 0 && value.is_empty() {
            // A stray sign: go past it.
            rest = rest.get(1..).unwrap_or("");
        }
    }
}

/// The bookmarks of a file as every browser can save them: a page with a list
/// (DL) for each folder, whose name (H3) comes just before.
fn page_marks(text: &str) -> Vec<Mark> {
    let low = text.to_ascii_lowercase();
    let other = if low.contains("personal_toolbar_folder") { t("Otros marcadores") } else { "" };
    let (mut out, mut inside, mut next) = (Vec::new(), Vec::<String>::new(), None);
    let mut at = 0;
    while let Some(open) = low[at..].find('<').map(|i| at + i) {
        // Its end, not counting what is between quotes.
        let mut quote = None;
        let Some(end) = low.as_bytes()[open..].iter().position(|b| match quote {
            Some(q) => {
                if *b == q {
                    quote = None;
                }
                false
            }
            None => {
                if *b == b'"' || *b == b'\'' {
                    quote = Some(*b);
                }
                *b == b'>'
            }
        }).map(|i| open + i) else {
            // A quote that never ends is not one.
            at = open + 1;
            continue;
        };
        let name = low[open + 1..end].split(|c: char| c.is_whitespace()).next().unwrap_or("");
        let has = |what: &str| attribute(&text[open + 1 + name.len()..end], what);
        at = end + 1;
        // What is written up to where the tag closes.
        let said = |close: &str| low[at..].find(close).map(|i| {
            let mut out = String::new();
            let mut tag = false;
            for c in text[at..at + i].chars() {
                match c { '<' => tag = true, '>' if tag => tag = false, c if !tag => out.push(c), _ => {} }
            }
            plain(&decoded(&out))
        });
        match name {
            "h3" => {
                let name = said("</h3").unwrap_or_default();
                next = Some(if has("personal_toolbar_folder").is_some_and(|v| v != "false") {
                    String::new()
                } else if has("unfiled_bookmarks_folder").is_some() {
                    other.to_string()
                } else {
                    name
                });
            }
            "dl" => {
                let folder = next.take().or_else(|| inside.last().cloned()).unwrap_or_else(|| other.to_string());
                inside.push(folder);
            }
            "/dl" => {
                inside.pop();
            }
            "a" => out.extend(has("href").and_then(|url| mark(&url, &said("</a").unwrap_or_default(), inside.last().map_or(other, |f| f)))),
            _ => {}
        }
    }
    out
}

/// Seconds since 1970, from the clock of Chrome or from that of Firefox.
fn seconds(when: i64, fox: bool) -> u64 {
    (when / 1_000_000 - if fox { 0 } else { 11_644_473_600 }).max(0) as u64
}

fn visits(base: &Database, fox: bool) -> Vec<Visit> {
    let (table, times, when) = if fox { ("moz_places", "visit_count", "last_visit_date") } else { ("urls", "visit_count", "last_visit_time") };
    let mut out = Vec::new();
    base.each(&format!("SELECT url, title, {times}, {when} FROM {table} WHERE hidden = 0 AND {when} > 0 AND url LIKE 'http%' ORDER BY {when} DESC LIMIT {}", history::MOST), |r| {
        out.push(Visit { url: r.text(0), title: r.text(1), times: r.number(2).clamp(1, 1_000_000) as u32, when: seconds(r.number(3), fox) });
    });
    out
}

/// When, size, place and address of the files that were downloaded whole.
fn loads(base: &Database) -> Vec<(u64, i64, String, String)> {
    let mut out = Vec::new();
    base.each(&format!("SELECT d.start_time, d.total_bytes, d.target_path, (SELECT c.url FROM downloads_url_chains c WHERE c.id = d.id ORDER BY c.chain_index DESC LIMIT 1) FROM downloads d WHERE d.state = 1 AND d.target_path <> '' ORDER BY d.start_time DESC LIMIT {MOST_LOADS}"), |r| {
        out.push((seconds(r.number(0), false), r.number(1), r.text(2), r.text(3)));
    });
    out
}

/// Keeps the icons of the sites that the user now has and Isora does not know.
fn icons(from: &Source, sites: &HashSet<String>) {
    let Some(base) = Database::open(&from.folder.join(if from.fox { "favicons.sqlite" } else { "Favicons" })) else { return };
    // The size that is nearest to Isora's comes last, and stays.
    let (all, one) = if from.fox {
        ("SELECT p.page_url, i.id FROM moz_pages_w_icons p JOIN moz_icons_to_pages t ON t.page_id = p.id JOIN moz_icons i ON i.id = t.icon_id WHERE i.width BETWEEN 16 AND 256 ORDER BY abs(i.width - 32) DESC", "SELECT data FROM moz_icons WHERE id = ")
    } else {
        ("SELECT m.page_url, b.id FROM icon_mapping m JOIN favicon_bitmaps b ON b.icon_id = m.icon_id WHERE length(b.image_data) > 0 ORDER BY abs(b.width - 32) DESC", "SELECT image_data FROM favicon_bitmaps WHERE id = ")
    };
    let mut found: HashMap<String, i64> = HashMap::new();
    base.each(all, |r| {
        let url = r.text(0);
        let host = user::host(&url);
        if sites.contains(host) {
            found.insert(host.to_string(), r.number(1));
        }
    });
    found.retain(|host, _| !user::has_icon(host));
    for (host, id) in found.into_iter().take(MOST_ICONS) {
        base.each(&format!("{one}{id}"), |r| {
            // Someone else's picture: it is taken apart in the cell.
            if let Some(made) = crate::cell::picture(&r.data(0), Some(32)) {
                user::keep_icon(&host, &made);
            }
        });
    }
}

pub struct Addon {
    pub id: String,
    pub name: String,
    pub store: Store,
}

/// The extensions that the user added there from a store and are on.
pub fn addons(from: &Source) -> Vec<Addon> {
    let mut out: Vec<Addon> = Vec::new();
    if from.fox {
        return out;
    }
    for name in ["Secure Preferences", "Preferences"] {
        let all = std::fs::read(from.folder.join(name)).ok().and_then(|d| json(&d)).unwrap_or_default();
        for (id, one) in all["extensions"]["settings"].as_object().into_iter().flatten() {
            let off = one["state"] == 0 || one["disable_reasons"].as_u64().unwrap_or(0) != 0 || one["disable_reasons"].as_array().is_some_and(|a| !a.is_empty());
            // 1 is what the user added; the others come with the browser.
            if one["location"] != 1 || one["was_installed_by_default"] == true || off || !is_id(id) || out.iter().any(|a| a.id == *id) {
                continue;
            }
            let Some(folder) = std::fs::read_dir(from.folder.join("Extensions").join(id)).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.join("manifest.json").is_file()).max() else { continue };
            let read = |name: &str| std::fs::read(folder.join(name)).ok();
            let Some(manifest) = read("manifest.json").and_then(|d| json(&d)) else { continue };
            // Not themes, nor what Chromium no longer runs or no store has.
            let Some(store) = manifest["update_url"].as_str().filter(|_| manifest["theme"].is_null() && manifest["manifest_version"].as_u64() >= Some(3)) else { continue };
            let store = if store.contains("edge.microsoft.com") { Store::Edge } else { Store::Chrome };
            out.push(Addon { id: id.clone(), name: plain(&said(manifest["name"].as_str().unwrap_or(id), &manifest, &read)), store });
        }
    }
    out.sort_by_key(|a| a.name.to_lowercase());
    out
}

// ---- What the page of importing does ----

/// `what` is `marcadores`, `historial`, `todo` or the name of an extension.
/// Returns what to tell, and whether there are extensions to download.
pub fn bring(key: &str, what: &str) -> (String, bool) {
    let Some(from) = sources().into_iter().find(|s| s.key == key) else { return (t("Ese navegador ya no está ahí.").to_string(), false) };
    let all = what == "todo";
    let mut told = Vec::new();
    let mut sites = HashSet::new();
    let base = if all || what == "historial" || from.fox { Database::open(&from.folder.join(if from.fox { "places.sqlite" } else { "History" })) } else { None };
    if all || what == "marcadores" {
        let found = if from.fox { base.as_ref().map(fox_marks).unwrap_or_default() } else { std::fs::read(from.folder.join("Bookmarks")).map(|d| foreign(&String::from_utf8_lossy(&d))).unwrap_or_default() };
        sites.extend(found.iter().map(|m| user::host(&m.url).to_string()));
        told.push(marks_told(found));
    }
    if all || what == "historial" {
        let found = base.as_ref().map(|b| visits(b, from.fox)).unwrap_or_default();
        sites.extend(found.iter().filter(|v| v.times > 1).map(|v| user::host(&v.url).to_string()));
        if let Some(base) = base.as_ref().filter(|_| !from.fox) {
            user::join_downloads(loads(base));
        }
        told.push(match history::join(found) {
            Some(n) => with("Páginas nuevas en el historial: {0}.", &[&n.to_string()]),
            None => t("No se pudo guardar el historial.").to_string(),
        });
    }
    drop(base);
    if !sites.is_empty() {
        icons(&from, &sites);
    }
    let have = crate::extensions::here(hidden());
    let wanted: Vec<(Store, String)> = if all || is_id(what) { addons(&from).into_iter().filter(|a| !have.contains(&a.id) && (all || a.id == what)).map(|a| (a.store, a.id)).collect() } else { Vec::new() };
    let some = !wanted.is_empty();
    if some {
        told.push(t("Descargando las extensiones: enseguida te pregunto si las agrego.").to_string());
        crate::extensions::want(wanted);
    }
    (told.join(" "), some)
}

fn marks_told(found: Vec<Mark>) -> String {
    match user::join_marks(found) {
        Some(n) => with("Marcadores nuevos: {0}.", &[&n.to_string()]),
        None => t("No se pudieron guardar los marcadores.").to_string(),
    }
}

/// The file that the user chooses, or None. The checks take theirs.
fn choose() -> Option<PathBuf> {
    if hidden() {
        return file(true, "importar.html");
    }
    unsafe {
        let began = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        let chosen = dialog().and_then(|d| {
            d.Show(Some(GetActiveWindow())).ok()?;
            let name = d.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
            let path = name.to_string().ok().map(PathBuf::from);
            CoTaskMemFree(Some(name.0 as *const c_void));
            path
        });
        if began {
            CoUninitialize();
        }
        chosen
    }
}

unsafe fn dialog() -> Option<IFileOpenDialog> {
    let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
    let name = HSTRING::from(t("Archivo de marcadores (HTML)"));
    dialog.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: windows::core::PCWSTR(name.as_ptr()), pszSpec: w!("*.html;*.htm") }]).ok()?;
    Some(dialog)
}

/// Brings the bookmarks of a file that the user chooses. "" if none was.
pub fn bring_file() -> String {
    let Some(path) = choose() else { return String::new() };
    let small = std::fs::metadata(&path).is_ok_and(|m| m.len() <= MOST_FILE);
    let found = std::fs::read(path).ok().filter(|_| small).map(|d| page_marks(&String::from_utf8_lossy(&d))).unwrap_or_default();
    if found.is_empty() { t("Ese archivo no tiene marcadores.").to_string() } else { marks_told(found) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(all: &[Mark]) -> Vec<(&str, &str, &str)> {
        all.iter().map(|m| (m.url.as_str(), m.title.as_str(), m.folder.as_str())).collect()
    }

    #[test]
    fn bookmarks_of_other_browsers() {
        let all = foreign(r#"{"roots":{"bookmark_bar":{"children":[{"name":"Uno","type":"url","url":"https://uno.es/"},{"name":"Cosas","type":"folder","children":[{"name":"Dos","url":"https://dos.es/"},{"name":"x","url":"javascript:alert(1)"}]}]},"other":{"children":[{"name":"Tres","url":"http://tres.es/"}]}}}"#);
        assert_eq!(seen(&all), [("https://uno.es/", "Uno", ""), ("https://dos.es/", "Dos", "Cosas"), ("http://tres.es/", "Tres", "Otros marcadores")]);
        assert!(foreign("no").is_empty());
    }

    #[test]
    fn bookmarks_of_a_file() {
        let all = page_marks("<!DOCTYPE NETSCAPE-Bookmark-file-1>\n<TITLE>Bookmarks</TITLE><H1>Bookmarks</H1>\n<DL><p>\n<DT><H3 ADD_DATE=\"1\" PERSONAL_TOOLBAR_FOLDER=\"true\">Barra</H3>\n<DL><p>\n<DT><A HREF=\"https://a.es/?x=1&amp;y=%20\" ICON=\"data:image/png;base64,AA>A=\">Pan &amp; <b>vino</b> &#241; &#x27;</A>\n<DT><H3>Café</H3><DL><p><DT><a href='http://b.es/'>B</a></DL><p>\n<DT><A HREF=\"javascript:alert(1)\">malo</A></DL><p>\n<DT><A HREF=\"https://c.es/\">C</A></DL>");
        assert_eq!(seen(&all), [("https://a.es/?x=1&y=%20", "Pan & vino ñ '", ""), ("http://b.es/", "B", "Café"), ("https://c.es/", "C", "Otros marcadores")]);
        // Without a bar they all go to it; and nothing breaks with rubbish.
        assert_eq!(seen(&page_marks("<dl><dt><a href=https://a.es/>A</a></dl>")), [("https://a.es/", "A", "")]);
        let whole = "<DL><H3 a = 'x' ==>Ñ</H3><DL><A x HREF=\"https://a.es/\" y=>ñ&amp;&#;&zz;</A></DL>";
        for i in (0..whole.len()).filter(|i| whole.is_char_boundary(*i)) {
            page_marks(&whole[..i]);
            page_marks(&whole[i..]);
        }
        assert_eq!(page_marks(whole)[0].title, "ñ&&#;&zz;");
    }

    #[test]
    fn clocks_are_told_apart() {
        assert_eq!((seconds(13_410_000_000_000_000, false), seconds(1_766_000_000_000_000, true), seconds(5, false)), (1_765_526_400, 1_766_000_000, 0));
    }

    /// Makes a database with the library of Windows.
    fn made(path: &Path, orders: &str) {
        unsafe {
            let module = LoadLibraryExW(w!("winsqlite3.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).unwrap();
            let open: unsafe extern "system" fn(*const c_char, *mut Base) -> i32 = std::mem::transmute(GetProcAddress(module, s!("sqlite3_open")).unwrap());
            let exec: unsafe extern "system" fn(Base, *const c_char, *const c_void, *const c_void, *const c_void) -> i32 = std::mem::transmute(GetProcAddress(module, s!("sqlite3_exec")).unwrap());
            let close: unsafe extern "system" fn(Base) -> i32 = std::mem::transmute(GetProcAddress(module, s!("sqlite3_close")).unwrap());
            let (path, orders, mut base) = (CString::new(path.to_str().unwrap()).unwrap(), CString::new(orders).unwrap(), std::ptr::null_mut());
            assert_eq!(open(path.as_ptr(), &mut base), 0);
            assert_eq!(exec(base, orders.as_ptr(), std::ptr::null(), std::ptr::null(), std::ptr::null()), 0);
            close(base);
        }
    }

    #[test]
    fn databases_are_read() {
        let folder = std::env::temp_dir().join(format!("isora ñ-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let (chrome, fox) = (folder.join("History"), folder.join("places.sqlite"));
        made(&chrome, "CREATE TABLE urls(url, title, visit_count, last_visit_time, hidden); CREATE TABLE downloads(id, start_time, total_bytes, target_path, state); CREATE TABLE downloads_url_chains(id, chain_index, url);
            INSERT INTO urls VALUES('https://a.es/','Á',3,13410000000000000,0),('https://b.es/','B',1,13410000000000001,1),('file:///x','F',1,13410000000000002,0),('https://c.es/',NULL,0,13410000001000000,0);
            INSERT INTO downloads VALUES(1,13410000000000000,7,'C:\\x.zip',1),(2,1,1,'C:\\y',2); INSERT INTO downloads_url_chains VALUES(1,0,'https://uno/'),(1,1,'https://dos/');");
        made(&fox, "CREATE TABLE moz_places(id, url, title, visit_count, last_visit_date, hidden); CREATE TABLE moz_bookmarks(id, parent, type, guid, title, fk, position);
            INSERT INTO moz_places VALUES(1,'https://a.es/','A',2,1766000000000000,0),(2,'https://b.es/','B',0,NULL,0);
            INSERT INTO moz_bookmarks VALUES(1,0,2,'root________','',NULL,0),(2,1,2,'menu________','',NULL,0),(3,1,2,'toolbar_____','',NULL,1),(4,1,2,'tags________','',NULL,2),(5,4,2,'x','etiqueta',NULL,0),(6,3,2,'y','Cosas',NULL,1),
            (7,3,1,'a','Uno',1,0),(8,6,1,'b','Dos',2,0),(9,5,1,'c',NULL,1,0),(10,2,1,'d','Tres',2,0);");
        {
            let base = Database::open(&chrome).unwrap();
            let all = visits(&base, false);
            assert_eq!(all.iter().map(|v| (v.url.as_str(), v.title.as_str(), v.times, v.when)).collect::<Vec<_>>(), [("https://c.es/", "", 1, 1_765_526_401), ("https://a.es/", "Á", 3, 1_765_526_400)]);
            assert_eq!(loads(&base), [(1_765_526_400, 7, "C:\\x.zip".to_string(), "https://dos/".to_string())]);
            assert!(!base.each("SELECT nada FROM urls", |_| {}) && !base.each("DELETE FROM urls", |_| {}));
            let base = Database::open(&fox).unwrap();
            assert_eq!(visits(&base, true).len(), 1);
            assert_eq!(seen(&fox_marks(&base)), [("https://b.es/", "Tres", "Otros marcadores"), ("https://a.es/", "Uno", ""), ("https://b.es/", "Dos", "Cosas")]);
        }
        std::fs::write(folder.join("rota"), b"esto no es una base").unwrap();
        assert!(Database::open(&folder.join("rota")).is_none_or(|b| visits(&b, false).is_empty()) && Database::open(&folder.join("falta")).is_none());
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn the_dialog_can_be_made() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            assert!(dialog().is_some());
        }
    }

    /// Opens it for real, closed as the program is, and cancels it. Not among
    /// the usual ones: it shows a window. `--ignored`, on a desktop of its own.
    #[test]
    #[ignore]
    fn the_dialog_opens_and_closes() {
        use windows::Win32::Foundation::{LPARAM, WPARAM};
        use windows::Win32::UI::WindowsAndMessaging::{FindWindowExW, GetWindowThreadProcessId, PostMessageW, WM_COMMAND};
        crate::user::bb_mode(4);
        let seen = std::thread::spawn(|| {
            for _ in 0..200 {
                std::thread::sleep(std::time::Duration::from_millis(50));
                let mut last = None;
                while let Ok(window) = unsafe { FindWindowExW(None, last, w!("#32770"), None) } {
                    let mut of = 0;
                    unsafe { GetWindowThreadProcessId(window, Some(&mut of)) };
                    if of == std::process::id() {
                        std::thread::sleep(std::time::Duration::from_millis(1500));
                        // 2 is Cancel.
                        let _ = unsafe { PostMessageW(Some(window), WM_COMMAND, WPARAM(2), LPARAM(0)) };
                        return true;
                    }
                    last = Some(window);
                }
            }
            false
        });
        assert!(choose().is_none() && seen.join().unwrap());
    }
}
