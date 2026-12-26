//! Extensions from the stores of Chrome and Edge. WebView2 runs them but has no
//! way to get them: here they are downloaded and unpacked in the user's folder,
//! and `guests.blood` gives them to Chromium. Each one is a folder with the
//! name it has in its store, and a `.txt` beside it with its store and whether
//! it is on.

use crate::history::file;
use serde_json::Value;
use sha2::{Digest, Sha256};
use crate::words::{t, with};
use std::collections::VecDeque;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::Mutex;
use windows::core::HSTRING;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Security::Cryptography::{
    BCryptDestroyKey, BCryptVerifySignature, CryptDecodeObjectEx, CryptImportPublicKeyInfoEx2, BCRYPT_KEY_HANDLE, BCRYPT_PAD_PKCS1,
    BCRYPT_PKCS1_PADDING_INFO, BCRYPT_SHA256_ALGORITHM, CRYPT_IMPORT_PUBLIC_KEY_FLAGS, X509_ASN_ENCODING, X509_PUBLIC_KEY_INFO,
};
use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, PostMessageW, IDYES, MB_ICONINFORMATION, MB_ICONQUESTION, MB_YESNO};

const COMMAND: u32 = 0x8003;
/// `EXTENSION_READY` in `chrome.blood`.
const READY: usize = 25;
const MOST: usize = 128 * 1024 * 1024;
const MOST_UNPACKED: u64 = 512 * 1024 * 1024;
/// So many fit in a box.
const TOGETHER: usize = 8;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Store {
    Chrome,
    Edge,
}

/// One that was downloaded and not yet accepted.
struct Package {
    id: String,
    store: Store,
    name: String,
    can: Vec<String>,
    files: Vec<(String, Vec<u8>)>,
    /// It comes from another browser with others: only the question is asked.
    brought: bool,
}

enum Event {
    /// One, or several that are asked about together.
    Got(Vec<Package>),
    /// For the page of importing.
    Note(String),
    Say(String),
}

static EVENTS: Mutex<VecDeque<Event>> = Mutex::new(VecDeque::new());
/// Those of another browser that wait for `bb_extension_add`.
static WANTED: Mutex<Vec<(Store, String)>> = Mutex::new(Vec::new());

pub fn want(all: Vec<(Store, String)>) {
    *WANTED.lock().unwrap_or_else(|e| e.into_inner()) = all;
}

fn tell(window: isize, event: Event) {
    EVENTS.lock().unwrap_or_else(|e| e.into_inner()).push_back(event);
    let _ = unsafe { PostMessageW(Some(HWND(window as *mut _)), COMMAND, WPARAM(READY), LPARAM(0)) };
}

pub fn is_id(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|b| (b'a'..=b'p').contains(&b))
}

/// The extension that a page of a store is about.
fn on_page(url: &str) -> Option<(Store, String)> {
    let url = url::Url::parse(url).ok()?;
    let mut parts = url.path_segments()?;
    let store = match url.host_str()? {
        "chromewebstore.google.com" => Store::Chrome,
        "chrome.google.com" if parts.next() == Some("webstore") => Store::Chrome,
        "microsoftedge.microsoft.com" if parts.next() == Some("addons") => Store::Edge,
        _ => return None,
    };
    if url.scheme() != "https" || parts.next() != Some("detail") {
        return None;
    }
    parts.find(|p| is_id(p)).map(|id| (store, id.to_string()))
}

// ---- The package ----

fn number(data: &mut &[u8]) -> Option<u64> {
    let mut n = 0;
    for shift in (0..64).step_by(7) {
        let (b, rest) = data.split_first()?;
        *data = rest;
        n |= u64::from(b & 127) << shift;
        if b & 128 == 0 {
            return Some(n);
        }
    }
    None
}

/// The fields with bytes of a protobuf message.
fn fields(mut data: &[u8]) -> Option<Vec<(u64, &[u8])>> {
    let mut out = Vec::new();
    while !data.is_empty() {
        let key = number(&mut data)?;
        match key & 7 {
            0 => {
                number(&mut data)?;
            }
            2 => {
                let len = usize::try_from(number(&mut data)?).ok()?;
                out.push((key >> 3, data.get(..len)?));
                data = &data[len..];
            }
            _ => return None,
        }
    }
    Some(out)
}

/// The key whose print is the extension's name, and the zip, if that key
/// signed it: Edge's store sends its packages without a secure connection.
fn open_crx<'a>(data: &'a [u8], id: &str) -> Option<(&'a [u8], &'a [u8])> {
    if data.get(..4)? != b"Cr24" || data.get(4..8)? != 3u32.to_le_bytes() {
        return None;
    }
    let len = u32::from_le_bytes(data.get(8..12)?.try_into().ok()?) as usize;
    let end = len.checked_add(12)?;
    let (all, zip) = (fields(data.get(12..end)?)?, &data[end..]);
    let head = one(&all, 10000)?;
    let mut sum = Sha256::new();
    sum.update(b"CRX3 SignedData\0");
    sum.update((head.len() as u32).to_le_bytes());
    sum.update(head);
    sum.update(zip);
    let sum = sum.finalize();
    for (_, proof) in all.iter().filter(|(f, _)| *f == 2) {
        let proof = fields(proof)?;
        let (key, signature) = (one(&proof, 1)?, one(&proof, 2)?);
        if name_of_key(key) == id {
            return signed(key, &sum, signature).then_some((key, zip));
        }
    }
    None
}

fn one<'a>(all: &[(u64, &'a [u8])], field: u64) -> Option<&'a [u8]> {
    all.iter().find(|(f, _)| *f == field).map(|(_, data)| *data)
}

/// Whether an RSA key signed a SHA-256 sum. Windows does the work.
fn signed(key: &[u8], sum: &[u8], signature: &[u8]) -> bool {
    unsafe {
        let mut size = 0;
        if CryptDecodeObjectEx(X509_ASN_ENCODING, X509_PUBLIC_KEY_INFO, key, 0, None, None, &mut size).is_err() {
            return false;
        }
        // In pieces of 8 bytes, for the pointers that Windows writes in it.
        let mut info = vec![0u64; size as usize / 8 + 1];
        let mut handle = BCRYPT_KEY_HANDLE::default();
        if CryptDecodeObjectEx(X509_ASN_ENCODING, X509_PUBLIC_KEY_INFO, key, 0, None, Some(info.as_mut_ptr().cast()), &mut size).is_err()
            || CryptImportPublicKeyInfoEx2(X509_ASN_ENCODING, info.as_ptr().cast(), CRYPT_IMPORT_PUBLIC_KEY_FLAGS(0), None, &mut handle).is_err()
        {
            return false;
        }
        let padding = BCRYPT_PKCS1_PADDING_INFO { pszAlgId: BCRYPT_SHA256_ALGORITHM };
        let good = BCryptVerifySignature(handle, Some((&padding as *const BCRYPT_PKCS1_PADDING_INFO).cast()), sum, signature, BCRYPT_PAD_PKCS1).is_ok();
        let _ = BCryptDestroyKey(handle);
        good
    }
}

fn name_of_key(key: &[u8]) -> String {
    Sha256::digest(key)[..16].iter().flat_map(|b| [b >> 4, b & 15]).map(|n| (b'a' + n) as char).collect()
}

/// Whether a name in a zip stays inside its folder.
fn stays(name: &str) -> bool {
    !name.contains(['\\', ':', '\0']) && name.split('/').all(|p| !p.is_empty() && p != "." && p != "..")
}

fn unzip(data: &[u8]) -> Option<Vec<(String, Vec<u8>)>> {
    let short = |at: usize| Some(u16::from_le_bytes(data.get(at..at + 2)?.try_into().ok()?) as usize);
    let long = |at: usize| Some(u32::from_le_bytes(data.get(at..at + 4)?.try_into().ok()?) as usize);
    let end = (0..=data.len().checked_sub(22)?).rev().take(65536 + 22).find(|&i| data[i..].starts_with(b"PK\x05\x06"))?;
    let (count, mut at) = (short(end + 10)?, long(end + 16)?);
    let (mut out, mut left) = (Vec::new(), MOST_UNPACKED);
    for _ in 0..count {
        if data.get(at..at + 4)? != b"PK\x01\x02" {
            return None;
        }
        let (method, packed, size) = (short(at + 10)?, long(at + 20)?, long(at + 24)?);
        let (name_len, start) = (short(at + 28)?, long(at + 42)?);
        let name = std::str::from_utf8(data.get(at + 46..at + 46 + name_len)?).ok()?;
        at += 46 + name_len + short(at + 30)? + short(at + 32)?;
        // Chromium makes `_metadata` itself and refuses one that comes made.
        if name.ends_with('/') || name.starts_with("_metadata/") {
            continue;
        }
        if !stays(name) {
            return None;
        }
        let from = start + 30 + short(start + 26)? + short(start + 28)?;
        let body = data.get(from..from.checked_add(packed)?)?;
        let mut file = Vec::new();
        match method {
            0 => file.extend_from_slice(body),
            8 => {
                flate2::read::DeflateDecoder::new(body).take(left + 1).read_to_end(&mut file).ok()?;
            }
            _ => return None,
        }
        if file.len() != size {
            return None;
        }
        left = left.checked_sub(size as u64)?;
        out.push((name.to_string(), file));
    }
    Some(out)
}

pub fn json(data: &[u8]) -> Option<Value> {
    serde_json::from_slice(data.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(data)).ok()
}

/// A text of the manifest, which may be a name to look up in the languages.
pub fn said(text: &str, manifest: &Value, read: &dyn Fn(&str) -> Option<Vec<u8>>) -> String {
    let Some(key) = text.strip_prefix("__MSG_").and_then(|t| t.strip_suffix("__")) else { return text.to_string() };
    let mine = match crate::words::language() { crate::words::ENGLISH => ["en", "en_US"], crate::words::JAPANESE => ["ja"; 2], _ => ["es", "es_419"] };
    for language in [mine[0], mine[1], manifest["default_locale"].as_str().unwrap_or("en"), "en"] {
        let words = read(&format!("_locales/{language}/messages.json")).and_then(|d| json(&d));
        let found = words.as_ref().and_then(Value::as_object).and_then(|w| w.iter().find(|(k, _)| k.eq_ignore_ascii_case(key)));
        if let Some(text) = found.and_then(|(_, v)| v["message"].as_str()) {
            return text.to_string();
        }
    }
    key.to_string()
}

fn plain(text: &str) -> String {
    text.chars().filter(|c| !c.is_control()).take(100).collect()
}

/// What it will be able to do, in words.
fn abilities(manifest: &Value) -> Vec<String> {
    let list = |v: &Value| v.as_array().into_iter().flatten().filter_map(|v| v.as_str().map(str::to_string)).collect::<Vec<_>>();
    let mut sites = list(&manifest["host_permissions"]);
    for script in manifest["content_scripts"].as_array().into_iter().flatten() {
        sites.extend(list(&script["matches"]));
    }
    let mut out = Vec::new();
    if sites.iter().any(|s| s == "<all_urls>" || s.split("://").nth(1).is_some_and(|h| h.starts_with("*/"))) {
        out.push(t("Leer y cambiar lo que ves y escribes en todas las webs").to_string());
    } else {
        let mut hosts: Vec<_> = sites.iter().filter_map(|s| s.split("://").nth(1)?.split('/').next()).collect();
        hosts.sort_unstable();
        hosts.dedup();
        let shown = hosts.len().min(6);
        if shown > 0 {
            let mut names = hosts[..shown].join(", ");
            if hosts.len() > shown {
                names = with("{0} y {1} más", &[&names, &(hosts.len() - shown).to_string()]);
            }
            out.push(with("Leer y cambiar lo que ves en: {0}", &[&names]));
        }
    }
    for permission in list(&manifest["permissions"]) {
        let words = match permission.as_str() {
            "tabs" | "webNavigation" => "Ver qué páginas abres",
            "history" => "Leer y cambiar el historial",
            "cookies" => "Leer y cambiar las cookies",
            "downloads" => "Manejar las descargas",
            "clipboardRead" => "Leer lo que copias",
            "declarativeNetRequest" | "declarativeNetRequestWithHostAccess" | "webRequest" | "webRequestBlocking" => "Bloquear o cambiar lo que cargan las webs",
            "nativeMessaging" => "Hablar con otros programas de tu PC",
            "proxy" => "Cambiar por dónde sale tu conexión",
            "debugger" => "Controlar las páginas por completo",
            "geolocation" => "Saber dónde estás",
            "management" => "Manejar otras extensiones",
            _ => continue,
        };
        let words = t(words);
        if !out.iter().any(|o| o == words) {
            out.push(words.to_string());
        }
    }
    out
}

/// Makes a package of what a store sent. The key goes into the manifest, so
/// that Chromium gives it the same name as the store.
fn package(data: &[u8], store: Store, id: &str) -> Result<Package, String> {
    let bad = || t("Lo que mandó la tienda no es una extensión que Isora entienda.").to_string();
    let (key, zip) = open_crx(data, id).ok_or_else(bad)?;
    let mut files = unzip(zip).ok_or_else(bad)?;
    let at = files.iter().position(|(n, _)| n == "manifest.json").ok_or_else(bad)?;
    let mut manifest = json(&files[at].1).filter(Value::is_object).ok_or_else(bad)?;
    let read = |name: &str| files.iter().find(|(n, _)| n == name).map(|(_, d)| d.clone());
    let name = plain(&said(manifest["name"].as_str().unwrap_or(id), &manifest, &read));
    if manifest["manifest_version"].as_u64() < Some(3) {
        return Err(with("«{0}» es de un tipo antiguo que Chromium ya no admite.", &[&name]));
    }
    let can = abilities(&manifest);
    manifest["key"] = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, key).into();
    files[at].1 = serde_json::to_vec_pretty(&manifest).map_err(|_| bad())?;
    Ok(Package { id: id.to_string(), store, name, can, files, brought: false })
}

/// `version` is that of the Chromium that Windows has.
fn download(session: usize, version: &str, store: Store, id: &str) -> Result<Package, String> {
    let version = version.split(' ').next().unwrap_or("");
    let url = match store {
        Store::Chrome => format!("https://clients2.google.com/service/update2/crx?response=redirect&prodversion={version}&acceptformat=crx3&x=id%3D{id}%26uc"),
        Store::Edge => format!("https://edge.microsoft.com/extensionwebstorebase/v1/crx?response=redirect&prodversion={version}&x=id%3D{id}%26installsource%3Dondemand%26uc"),
    };
    let data = crate::fetch::read(session, &url, true, true, MOST, &AtomicBool::new(false)).ok_or(t("No se pudo descargar la extensión."))?;
    match data.get(..4).map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]])) {
        Some(200) if data.len() > 4 => package(&data[4..], store, id),
        _ => Err(t("La tienda no da esta extensión para Isora.").to_string()),
    }
}

// ---- The user's folder ----

fn root(hidden: bool) -> Option<PathBuf> {
    file(hidden, "extensiones")
}

/// Its store and `si`, `no` or `fuera`: that one waits for Chromium to forget it.
fn state(root: &Path, id: &str) -> Option<(Store, String)> {
    let text = std::fs::read_to_string(root.join(format!("{id}.txt"))).ok()?;
    let (store, on) = text.trim().split_once(' ')?;
    Some((if store == "edge" { Store::Edge } else { Store::Chrome }, on.to_string()))
}

fn set_state(root: &Path, id: &str, store: Store, on: &str) -> std::io::Result<()> {
    let store = if store == Store::Edge { "edge" } else { "chrome" };
    std::fs::write(root.join(format!("{id}.txt")), format!("{store} {on}\n"))
}

fn ids(root: &Path) -> Vec<String> {
    let entries = std::fs::read_dir(root).into_iter().flatten().flatten();
    let mut out: Vec<String> = entries.filter_map(|e| e.file_name().to_str()?.strip_suffix(".txt").filter(|n| is_id(n)).map(str::to_string)).collect();
    out.sort();
    out
}

/// The names of those that are here.
pub fn here(hidden: bool) -> Vec<String> {
    root(hidden).map(|r| ids(&r).into_iter().filter(|id| state(&r, id).is_some_and(|(_, on)| on != "fuera")).collect()).unwrap_or_default()
}

/// Puts the files in place. What was there waits in `.viejo`.
fn unpack(root: &Path, p: &Package) -> std::io::Result<()> {
    let (new, old, place) = (root.join(format!("{}.nuevo", p.id)), root.join(format!("{}.viejo", p.id)), root.join(&p.id));
    for folder in [&new, &old] {
        if folder.exists() {
            std::fs::remove_dir_all(folder)?;
        }
    }
    for (name, data) in &p.files {
        let to = new.join(name);
        std::fs::create_dir_all(to.parent().unwrap_or(&new))?;
        std::fs::write(to, data)?;
    }
    if place.exists() {
        std::fs::rename(&place, &old)?;
    }
    std::fs::rename(&new, &place)?;
    set_state(root, &p.id, p.store, "si")
}

/// Goes back to what was before `unpack`.
fn undo(root: &Path, id: &str) {
    let old = root.join(format!("{id}.viejo"));
    if old.exists() {
        let _ = std::fs::remove_dir_all(root.join(id));
        let _ = std::fs::rename(old, root.join(id));
    } else if !root.join(format!("{id}.nuevo")).exists() {
        forget(root, id);
    }
}

fn forget(root: &Path, id: &str) {
    let _ = std::fs::remove_dir_all(root.join(id));
    let _ = std::fs::remove_file(root.join(format!("{id}.txt")));
}

/// The files of the ad blocker that Isora used to bring.
fn old_blocker(root: &Path) {
    if let Some(data) = root.parent() {
        let _ = std::fs::remove_dir_all(data.join("adguard-ligero"));
        let _ = std::fs::remove_file(data.join("anuncios.txt"));
    }
}

// ---- For `guests.blood` ----

/// Those that were given to Chromium and wait for its answer: name in the store,
/// name, and whether they come from another browser.
static GIVEN: Mutex<Vec<(String, String, bool)>> = Mutex::new(Vec::new());

/// Writes the name of each one and `si`, `no` or `fuera`, a line for each.
///
/// # Safety
/// `out` must have room for `cap` bytes.
#[no_mangle]
pub unsafe extern "C" fn bb_extension_kept(hidden: u32, out: *mut u8, cap: u64) -> u64 {
    let Some(root) = root(hidden != 0) else { return 0 };
    let all: String = ids(&root).iter().filter_map(|id| Some(format!("{id}\t{}\n", state(&root, id)?.1))).collect();
    give(&all, out, cap)
}

/// Chromium does not have this one anymore; without a name, the ad blocker that
/// Isora used to bring.
///
/// # Safety
/// `id` must point to `len` bytes.
#[no_mangle]
pub unsafe extern "C" fn bb_extension_gone(hidden: u32, id: *const u8, len: u64) {
    let (id, Some(root)) = (text(id, len), root(hidden != 0)) else { return };
    if id.is_empty() {
        old_blocker(&root);
    } else if is_id(id) {
        forget(&root, id);
    }
}

/// What Chromium said of one that the user added: 0 it does not want it, 1 it
/// has it, 2 it could not be asked.
///
/// # Safety
/// `id` must point to `len` bytes.
#[no_mangle]
pub unsafe extern "C" fn bb_extension_came(hidden: u32, window: u64, id: *const u8, len: u64, how: u32) {
    let (id, Some(root)) = (text(id, len), root(hidden != 0)) else { return };
    let mut given = GIVEN.lock().unwrap_or_else(|e| e.into_inner());
    let Some(at) = given.iter().position(|g| g.0 == id) else { return };
    let (id, name, brought) = given.remove(at);
    drop(given);
    let text = match how {
        1 => {
            let _ = std::fs::remove_dir_all(root.join(format!("{id}.viejo")));
            with("«{0}» ya está en Isora. Las páginas abiertas la usan al recargarlas.", &[&name])
        }
        0 => with("Chromium no acepta «{0}» fuera de su propio navegador.", &[&name]),
        _ => t("No se pudo agregar la extensión.").to_string(),
    };
    if how != 1 {
        undo(&root, &id);
    }
    tell(window as isize, if brought { Event::Note(text) } else { Event::Say(text) });
}

/// Writes a text if it fits, and returns its size, or 0.
unsafe fn give(text: &str, out: *mut u8, cap: u64) -> u64 {
    if text.len() as u64 > cap {
        return 0;
    }
    std::ptr::copy_nonoverlapping(text.as_ptr(), out, text.len());
    text.len() as u64
}

// ---- For the window ----

unsafe fn text<'a>(p: *const u8, len: u64) -> &'a str {
    std::str::from_utf8(std::slice::from_raw_parts(p, len as usize)).unwrap_or("")
}

/// Whether `url` is the page of an extension in a store: 1, or 2 if it is
/// already here.
///
/// # Safety
/// `url` must point to `len` bytes.
#[no_mangle]
pub unsafe extern "C" fn bb_extension_here(hidden: u32, url: *const u8, len: u64) -> u32 {
    let Some((_, id)) = on_page(text(url, len)) else { return 0 };
    let there = root(hidden != 0).and_then(|r| state(&r, &id)).is_some_and(|(_, on)| on != "fuera");
    1 + there as u32
}

/// Downloads the extension of a store's page, or the one here with that name,
/// and tells the window when it is ready. With `importadas` it does so with
/// those of `want`, one after the other.
///
/// # Safety
/// `url` must point to `len` bytes and `version` to `size`; `session` must be a
/// WinHTTP session that stays open.
#[no_mangle]
pub unsafe extern "C" fn bb_extension_add(session: u64, window: u64, hidden: u32, url: *const u8, len: u64, version: *const u8, size: u64) {
    let (url, version) = (text(url, len), text(version, size).to_string());
    if url == "importadas" {
        let all = std::mem::take(&mut *WANTED.lock().unwrap_or_else(|e| e.into_inner()));
        let _ = std::thread::Builder::new().spawn(move || {
            let mut ready = Vec::new();
            for (i, (store, id)) in all.iter().enumerate() {
                match std::panic::catch_unwind(|| download(session as usize, &version, *store, id)) {
                    Ok(Ok(package)) => ready.push(Package { brought: true, ..package }),
                    Ok(Err(why)) => tell(window as isize, Event::Note(why)),
                    Err(_) => tell(window as isize, Event::Note(t("No se pudo leer la extensión.").to_string())),
                }
                if ready.len() == TOGETHER || (i + 1 == all.len() && !ready.is_empty()) {
                    tell(window as isize, Event::Got(std::mem::take(&mut ready)));
                }
            }
        });
        return;
    }
    let known = || if is_id(url) { Some((state(&root(hidden != 0)?, url)?.0, url.to_string())) } else { None };
    let Some((store, id)) = on_page(url).or_else(known) else { return };
    let _ = std::thread::Builder::new().spawn(move || {
        let got = std::panic::catch_unwind(|| download(session as usize, &version, store, &id));
        tell(window as isize, match got {
            Ok(Ok(package)) => Event::Got(vec![package]),
            Ok(Err(why)) => Event::Say(why),
            Err(_) => Event::Say(t("No se pudo leer la extensión.").to_string()),
        });
    });
}

/// What to ask before adding these: the question, and what each one could do.
fn question(all: &[Package]) -> String {
    let can = |p: &Package, before: &str| if p.can.is_empty() { t("No pide permisos especiales.").to_string() } else { format!("{before}• {}", p.can.join("\n• ")) };
    match all {
        [p] => format!("{}\n\n{}", with("¿Agregar «{0}» a Isora?", &[&p.name]), can(p, &format!("{}\n", t("Podrá:")))),
        _ => {
            let each: Vec<String> = all.iter().map(|p| format!("{}\n{}", p.name, can(p, ""))).collect();
            format!("{}\n\n{}", with("¿Agregar estas {0} extensiones a Isora? Esto es lo que podrá hacer cada una:", &[&all.len().to_string()]), each.join("\n\n"))
        }
    }
}

/// Asks the user about what was downloaded and puts it in the folder. Writes the
/// names of those to give to Chromium, a line for each, if there is a page to do
/// it through. The hidden window of the checks says yes.
///
/// # Safety
/// `window` must be of this thread and `out` have room for `cap` bytes.
#[no_mangle]
pub unsafe extern "C" fn bb_extension_ready(there: u32, window: u64, hidden: u32, out: *mut u8, cap: u64) -> u64 {
    let mut names = String::new();
    let (hidden, owner) = (hidden != 0, Some(HWND(window as *mut _)));
    let say = |text: &str| {
        if hidden {
            eprintln!("extensiones: {text}");
        } else {
            MessageBoxW(owner, &HSTRING::from(text), &HSTRING::from(t("Extensiones")), MB_ICONINFORMATION);
        }
    };
    let mut ready: VecDeque<Package> = VecDeque::new();
    // Those that wait for a page.
    let mut later: Vec<String> = Vec::new();
    loop {
        let event = if ready.is_empty() { EVENTS.lock().unwrap_or_else(|e| e.into_inner()).pop_front() } else { None };
        let p = match event {
            None => match ready.pop_front() {
                Some(p) => p,
                None => {
                    match &later[..] {
                        [] => {}
                        [one] => crate::user::notice_more(&with("«{0}» ya está en Isora y funcionará en la próxima página que abras.", &[one])),
                        all => crate::user::notice_more(&with("Ya están en Isora y funcionarán en la próxima página que abras: {0}.", &[&all.join(", ")])),
                    }
                    return give(&names, out, cap);
                }
            },
            Some(Event::Say(text)) => {
                say(&text);
                continue;
            }
            Some(Event::Note(text)) => {
                crate::user::notice_more(&text);
                continue;
            }
            Some(Event::Got(all)) => {
                if !hidden && MessageBoxW(owner, &HSTRING::from(question(&all)), &HSTRING::from(t("Extensiones")), MB_YESNO | MB_ICONQUESTION) == IDYES || hidden {
                    ready.extend(all);
                } else if all.iter().any(|p| p.brought) {
                    // Without this it would look as if nothing had come.
                    let names: Vec<&str> = all.iter().map(|p| p.name.as_str()).collect();
                    crate::user::notice_more(&with("No se agregaron: {0}. Puedes importarlas aquí cuando quieras.", &[&names.join(", ")]));
                }
                continue;
            }
        };
        let Some(root) = root(hidden) else { continue };
        if let Err(e) = unpack(&root, &p) {
            eprintln!("extensiones: {e}");
            undo(&root, &p.id);
            say(t("No se pudo guardar la extensión."));
            continue;
        }
        if there == 0 {
            // `guests.blood` gives it to Chromium when there is a page.
            let _ = std::fs::remove_dir_all(root.join(format!("{}.viejo", p.id)));
            later.push(p.name);
            continue;
        }
        names.push_str(&p.id);
        names.push('\n');
        let mut given = GIVEN.lock().unwrap_or_else(|e| e.into_inner());
        given.retain(|g| g.0 != p.id);
        given.push((p.id, p.name, p.brought));
    }
}

/// Writes that an extension is on (0) or off (1), or that it has to go (2).
///
/// # Safety
/// `id` must point to `len` bytes.
#[no_mangle]
pub unsafe extern "C" fn bb_extension_do(hidden: u32, id: *const u8, len: u64, what: u32) {
    let (id, Some(root)) = (text(id, len), root(hidden != 0)) else { return };
    let Some((store, _)) = Some(id).filter(|id| is_id(id)).and_then(|id| state(&root, id)) else { return };
    let _ = set_state(&root, id, store, match what { 0 => "si", 1 => "no", _ => "fuera" });
}

/// The extensions, one per line: name in the store, name, 1 if it is on, and
/// its pages of options and of its button.
pub fn list(hidden: bool) -> String {
    let Some(root) = root(hidden) else { return String::new() };
    let mut all = String::new();
    for id in ids(&root) {
        let Some((_, on)) = state(&root, &id).filter(|(_, on)| on != "fuera") else { continue };
        let folder = root.join(&id);
        let read = |name: &str| std::fs::read(folder.join(name)).ok();
        let manifest = read("manifest.json").and_then(|d| json(&d)).unwrap_or(Value::Null);
        let name = plain(&said(manifest["name"].as_str().unwrap_or(&id), &manifest, &read));
        let page = |v: &Value| v.as_str().map(|p| plain(p.trim_start_matches('/'))).unwrap_or_default();
        let options = if manifest["options_page"].is_string() { page(&manifest["options_page"]) } else { page(&manifest["options_ui"]["page"]) };
        all.push_str(&format!("{id}\t{name}\t{}\t{options}\t{}\n", (on == "si") as u32, page(&manifest["action"]["default_popup"])));
    }
    all
}

/// Writes `list`. Returns the length; more than `cap` is not written.
///
/// # Safety
/// `out` must have room for `cap` bytes.
#[no_mangle]
pub unsafe extern "C" fn bb_extensions(hidden: u32, out: *mut u8, cap: u64) -> u64 {
    let all = list(hidden != 0);
    if all.len() as u64 <= cap {
        std::ptr::copy_nonoverlapping(all.as_ptr(), out, all.len());
        all.len() as u64
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "abcdefghijklmnopabcdefghijklmnop";

    #[test]
    fn pages_of_the_stores() {
        let chrome = Some((Store::Chrome, ID.to_string()));
        assert_eq!(on_page(&format!("https://chromewebstore.google.com/detail/un-nombre/{ID}?hl=es")), chrome);
        assert_eq!(on_page(&format!("https://chrome.google.com/webstore/detail/x/{ID}")), chrome);
        assert_eq!(on_page(&format!("https://microsoftedge.microsoft.com/addons/detail/x/{ID}")), Some((Store::Edge, ID.to_string())));
        assert_eq!(on_page(&format!("https://chromewebstore.google.com.malo.com/detail/x/{ID}")), None);
        assert_eq!(on_page("https://chromewebstore.google.com/category/extensions"), None);
        assert!(!is_id("../abcdefghijklmnopabcdefghijklm") && !is_id("abc"));
    }

    fn zip(files: &[(&str, &[u8])]) -> Vec<u8> {
        let (mut out, mut list) = (Vec::new(), Vec::new());
        for (name, data) in files {
            let start = out.len() as u32;
            let sizes = [(data.len() as u32).to_le_bytes(), (data.len() as u32).to_le_bytes()].concat();
            let n = (name.len() as u16).to_le_bytes();
            out.extend([&b"PK\x03\x04"[..], &[0; 14], &sizes, &n, &[0; 2], name.as_bytes(), data].concat());
            list.extend([&b"PK\x01\x02"[..], &[0; 16], &sizes, &n, &[0; 12], &start.to_le_bytes(), name.as_bytes()].concat());
        }
        let (n, size, at) = ((files.len() as u16).to_le_bytes(), (list.len() as u32).to_le_bytes(), (out.len() as u32).to_le_bytes());
        [&out[..], &list, b"PK\x05\x06", &[0; 4], &n, &n, &size, &at, &[0; 2]].concat()
    }

    #[test]
    fn a_package_is_read() {
        // Made and signed for this test, with a key that was thrown away.
        let data = include_bytes!("prueba.crx");
        let len = u32::from_le_bytes(data[8..12].try_into().unwrap()) as usize;
        let proof = fields(fields(&data[12..12 + len]).unwrap()[0].1).unwrap();
        let id = name_of_key(proof[0].1);
        let p = package(data, Store::Chrome, &id).ok().unwrap();
        assert_eq!((p.name.as_str(), p.files.len(), p.can.len()), ("Prueba", 2, 2));
        assert!(json(&p.files[0].1).unwrap()["key"].as_str().unwrap().starts_with("MIIB"));
        assert!(package(data, Store::Chrome, ID).is_err());
        // Nothing cut or changed passes.
        for i in 0..data.len() {
            let mut other = data.to_vec();
            other[i] ^= 1;
            assert!(open_crx(&other, &id).is_none() && open_crx(&data[..i], &id).is_none(), "{i}");
        }
    }

    #[test]
    fn several_are_asked_about_together() {
        let made = |name: &str, can: &[&str]| Package { id: ID.into(), store: Store::Edge, name: name.into(), can: can.iter().map(|c| c.to_string()).collect(), files: vec![], brought: true };
        assert_eq!(question(&[made("Uno", &["Ver", "Oír"])]), "¿Agregar «Uno» a Isora?\n\nPodrá:\n• Ver\n• Oír");
        assert_eq!(question(&[made("Uno", &["Ver"]), made("Dos", &[])]), "¿Agregar estas 2 extensiones a Isora? Esto es lo que podrá hacer cada una:\n\nUno\n• Ver\n\nDos\nNo pide permisos especiales.");
    }

    #[test]
    fn files_stay_in_their_folder() {
        for name in ["../x", "a/../../x", "C:x", "a\\x", "/x"] {
            assert!(unzip(&zip(&[(name, b"x")])).is_none(), "{name}");
        }
    }

    #[test]
    fn files_go_in_and_back() {
        let root = std::env::temp_dir().join(format!("isora-ext-{}", std::process::id()));
        let made = |text: &str| Package { id: ID.into(), store: Store::Edge, name: "x".into(), can: vec![], files: vec![("a/b.txt".into(), text.into())], brought: false };
        unpack(&root, &made("uno")).unwrap();
        unpack(&root, &made("dos")).unwrap();
        assert_eq!(ids(&root), [ID]);
        undo(&root, ID);
        assert_eq!(std::fs::read_to_string(root.join(ID).join("a/b.txt")).unwrap(), "uno");
        assert_eq!(state(&root, ID), Some((Store::Edge, "si".to_string())));
        undo(&root, ID);
        assert!(ids(&root).is_empty() && !root.join(ID).exists());
        std::fs::remove_dir_all(&root).unwrap();
    }
}
