//! Small files with what the user did: the pages visited, the tabs open when
//! the window closed, and where the window was.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use windows::Win32::Foundation::{FILETIME, SYSTEMTIME};
use windows::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};

/// Pages kept, the oldest go first.
pub const MOST: usize = 10_000;

#[derive(Clone)]
pub struct Visit {
    pub url: String,
    pub title: String,
    pub times: u32,
    /// Seconds since 1970, or 0 if it is not known.
    pub when: u64,
}

/// The same, still in the text of the file.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line<'a> {
    pub url: &'a str,
    pub title: &'a str,
    pub times: u32,
    pub when: u64,
}

thread_local! {
    /// What is looked through while an address is typed: the text of the file,
    /// the newest last, and that of the bookmarks. Thousands of pages are kept
    /// as one piece, only from the first letter until a page is opened.
    static PAST: RefCell<Option<(String, String)>> = const { RefCell::new(None) };
    /// Visits that are not in the file yet: another window may write it too.
    static NEW: RefCell<Vec<(String, String, u64)>> = const { RefCell::new(Vec::new()) };
}

pub fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

fn local(when: u64) -> SYSTEMTIME {
    // Windows counts tenths of a microsecond since 1601.
    let ticks = (when + 11_644_473_600) * 10_000_000;
    let (mut there, mut here) = (SYSTEMTIME::default(), SYSTEMTIME::default());
    unsafe {
        let _ = FileTimeToSystemTime(&FILETIME { dwLowDateTime: ticks as u32, dwHighDateTime: (ticks >> 32) as u32 }, &mut there);
        let _ = SystemTimeToTzSpecificLocalTime(None, &there, &mut here);
    }
    here
}

/// The hour of the clock, as in 14:05.
pub fn hour(when: u64) -> String {
    if when == 0 { String::new() } else { let t = local(when); format!("{}:{:02}", t.wHour, t.wMinute) }
}

/// The day as people say it.
pub fn day(when: u64, now: u64) -> String {
    use crate::words::{language, t, ENGLISH, JAPANESE};
    const DAYS: [&str; 7] = ["domingo", "lunes", "martes", "miércoles", "jueves", "viernes", "sábado"];
    const MONTHS: [&str; 12] = ["enero", "febrero", "marzo", "abril", "mayo", "junio", "julio", "agosto", "septiembre", "octubre", "noviembre", "diciembre"];
    const EN_DAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
    const EN_MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
    if when == 0 {
        return t("Antes").to_string();
    }
    let same = |a: &SYSTEMTIME, b: &SYSTEMTIME| (a.wYear, a.wMonth, a.wDay) == (b.wYear, b.wMonth, b.wDay);
    let at = local(when);
    let (week, month) = (at.wDayOfWeek as usize % 7, (at.wMonth as usize + 11) % 12);
    let name = match language() {
        ENGLISH => format!("{}, {} {}, {}", EN_DAYS[week], EN_MONTHS[month], at.wDay, at.wYear),
        JAPANESE => format!("{}年{}月{}日({})", at.wYear, at.wMonth, at.wDay, ["日", "月", "火", "水", "木", "金", "土"][week]),
        _ => format!("{}, {} de {} de {}", DAYS[week], at.wDay, MONTHS[month], at.wYear),
    };
    if same(&at, &local(now)) { format!("{} - {name}", t("Hoy")) } else if same(&at, &local(now.saturating_sub(86400))) { format!("{} - {name}", t("Ayer")) } else { name }
}

pub fn file(hidden: bool, name: &str) -> Option<PathBuf> {
    let folder = if hidden { "MotorBlood-prueba" } else { "MotorBlood" };
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join(folder).join(name))
}

/// Replaces a file. The old one stays if the new one cannot be written whole.
pub fn save(file: Option<PathBuf>, data: &[u8]) -> Option<()> {
    let file = file?;
    std::fs::create_dir_all(file.parent()?).ok()?;
    let new = file.with_extension("nuevo");
    std::fs::write(&new, data).ok()?;
    std::fs::rename(new, file).ok()
}

/// Reads a small file of the user, for Blood. Returns its size, and only writes it
/// if it fits in `cap`.
///
/// # Safety
/// `name` must point to `len` bytes and `out` have room for `cap`.
#[no_mangle]
pub unsafe extern "C" fn bb_file_read(hidden: u32, name: *const u8, len: u64, out: *mut u8, cap: u64) -> u64 {
    let name = std::str::from_utf8(std::slice::from_raw_parts(name, len as usize)).unwrap_or("");
    let data = file(hidden != 0, name).and_then(|f| std::fs::read(f).ok()).unwrap_or_default();
    if data.len() as u64 <= cap {
        std::ptr::copy_nonoverlapping(data.as_ptr(), out, data.len());
    }
    data.len() as u64
}

/// Replaces it.
///
/// # Safety
/// `name` must point to `len` bytes and `data` to `size`.
#[no_mangle]
pub unsafe extern "C" fn bb_file_write(hidden: u32, name: *const u8, len: u64, data: *const u8, size: u64) {
    let name = std::str::from_utf8(std::slice::from_raw_parts(name, len as usize)).unwrap_or("");
    if save(file(hidden != 0, name), std::slice::from_raw_parts(data, size as usize)).is_none() {
        eprintln!("{name}: no se pudo guardar");
    }
}

/// The pages in the text of the file, the newest last.
pub fn lines(text: &str) -> impl DoubleEndedIterator<Item = Line<'_>> {
    text.lines().filter_map(|l| {
        let mut parts = l.split('\t');
        let times = parts.next()?.parse().ok()?;
        Some(Line { times, url: parts.next()?, title: parts.next()?, when: parts.next().and_then(|w| w.parse().ok()).unwrap_or(0) })
    })
}

fn parse(text: &str) -> Vec<Visit> {
    lines(text).map(|l| Visit { url: l.url.to_string(), title: l.title.to_string(), times: l.times, when: l.when }).collect()
}

fn whole(data: Vec<u8>) -> String {
    String::from_utf8(data).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned())
}

fn read(hidden: bool, name: &str) -> String {
    file(hidden, name).and_then(|f| std::fs::read(f).ok()).map(whole).unwrap_or_default()
}

/// Lets go of what was read to look through it.
pub fn drop_read() {
    PAST.set(None);
}

fn with<T>(hidden: bool, f: impl FnOnce(&str, &str) -> T) -> T {
    PAST.with_borrow_mut(|past| {
        let (past, marks) = past.get_or_insert_with(|| {
            let mut past = read(hidden, "historial.txt");
            NEW.with_borrow(|new| new.iter().for_each(|(url, title, when)| add(&mut past, url, title, *when)));
            (past, read(hidden, "favoritos.txt"))
        });
        f(past, marks)
    })
}

/// The text with the pages visited, also those of other windows, for `lines`.
pub fn all() -> String {
    keep(crate::user::hidden());
    read(crate::user::hidden(), "historial.txt")
}

/// Whether nothing was visited yet.
pub fn none() -> bool {
    keep(crate::user::hidden());
    file(crate::user::hidden(), "historial.txt").and_then(|f| std::fs::metadata(f).ok()).is_none_or(|m| m.len() == 0)
}

/// Forgets a page, or all of them.
pub fn forget(url: Option<&str>) {
    let past = all();
    let left: String = past.split_inclusive('\n').filter(|l| url.is_some_and(|u| l.split('\t').nth(1) != Some(u))).collect();
    let _ = save(file(crate::user::hidden(), "historial.txt"), left.as_bytes());
}

/// Adds what is new to what the file has now, and writes it.
fn keep(hidden: bool) {
    drop_read();
    let new = NEW.take();
    if new.is_empty() || crate::user::private() {
        return;
    }
    let mut past = read(hidden, "historial.txt");
    for (url, title, when) in new {
        add(&mut past, &url, &title, when);
    }
    let _ = save(file(hidden, "historial.txt"), past.as_bytes());
}

/// Adds the pages that another browser knows, each where its date says, and
/// says how many were new.
pub fn join(found: Vec<Visit>) -> Option<usize> {
    let mut past = parse(&all());
    let new = merge(&mut past, found);
    save(file(crate::user::hidden(), "historial.txt"), write(&past).as_bytes())?;
    Some(new)
}

fn merge(past: &mut Vec<Visit>, found: Vec<Visit>) -> usize {
    let mut at: HashMap<String, usize> = past.iter().enumerate().map(|(i, v)| (v.url.clone(), i)).collect();
    let mut new = 0;
    for v in found {
        if !v.url.starts_with("http") || v.url.len() >= 2000 || v.url.contains(char::is_control) {
            continue;
        }
        match at.get(&v.url) {
            // Bringing the same twice does not count it twice.
            Some(i) => {
                let own = &mut past[*i];
                (own.times, own.when) = (own.times.max(v.times), own.when.max(v.when));
            }
            None => {
                at.insert(v.url.clone(), past.len());
                past.push(Visit { title: v.title.chars().filter(|c| !c.is_control()).take(200).collect(), ..v });
                new += 1;
            }
        }
    }
    past.sort_by_key(|v| v.when);
    if past.len() > MOST {
        past.drain(..past.len() - MOST);
    }
    new
}

/// The sites visited the most, as address and name.
pub fn favorites(most: usize) -> Vec<(String, String)> {
    best_of(&all(), most)
}

fn best_of(past: &str, most: usize) -> Vec<(String, String)> {
    let mut sites: Vec<(&str, &str, u32)> = Vec::new();
    let mut at: HashMap<&str, usize> = HashMap::new();
    for v in lines(past).rev() {
        let host = crate::user::host(v.url);
        let Some(end) = v.url.find("://").map(|i| i + 3 + v.url[i + 3..].find('/').unwrap_or(v.url.len() - i - 3)) else { continue };
        // Its name is what comes first or last in the title of its first page.
        let name = if &v.url[end..] == "/" { [" - ", " | ", " · ", ": "].iter().fold(v.title, |t, cut| t.split(cut).next().unwrap_or("")).trim() } else { "" };
        match at.get(host) {
            Some(i) => {
                let s = &mut sites[*i];
                s.2 = s.2.saturating_add(v.times);
                if !name.is_empty() {
                    s.1 = name;
                }
            }
            None => {
                at.insert(host, sites.len());
                sites.push((&v.url[..end], name, v.times));
            }
        }
    }
    sites.sort_by(|a, b| b.2.cmp(&a.2));
    sites.into_iter().take(most).map(|(site, name, _)| (format!("{site}/"), if name.is_empty() { crate::user::host(site) } else { name }.to_string())).collect()
}

/// Looks for words in thousands of texts without copying any: only what has
/// letters beyond those of English is put in lower case first, always in the
/// same place.
pub struct Words {
    all: Vec<String>,
    low: [String; 2],
}

impl Words {
    pub fn new(typed: &str) -> Words {
        Words { all: typed.to_lowercase().split_whitespace().map(str::to_string).collect(), low: Default::default() }
    }

    /// Whether each word is in one of the two. Without words, always.
    pub fn has(&mut self, url: &str, title: &str) -> bool {
        let [low_url, low_title] = &mut self.low;
        let (url, title) = (lower(url, low_url), lower(title, low_title));
        self.all.iter().all(|w| holds(url, w) || holds(title, w))
    }

    /// How well a page fits, or None if a word is in neither of the two.
    fn fit(&mut self, url: &str, title: &str) -> Option<u32> {
        if !self.has(bare(url), title) {
            return None;
        }
        let [low_url, low_title] = &mut self.low;
        let (url, title) = (lower(bare(url), low_url), lower(title, low_title));
        // What is typed most often starts the address or a word of the title.
        let first = self.all.first()?;
        Some(if begins(url, first) { 3 } else if title.split_whitespace().any(|t| begins(t, first)) { 2 } else { 1 })
    }
}

fn lower<'a>(text: &'a str, low: &'a mut String) -> &'a str {
    if text.is_ascii() {
        return text;
    }
    low.clear();
    low.extend(text.chars().flat_map(char::to_lowercase));
    low
}

/// Both of these take `word` in lower case.
fn begins(text: &str, word: &str) -> bool {
    text.len() >= word.len() && text.as_bytes()[..word.len()].eq_ignore_ascii_case(word.as_bytes())
}

fn holds(text: &str, word: &str) -> bool {
    let (text, word) = (text.as_bytes(), word.as_bytes());
    let Some(first) = word.first() else { return true };
    text.len() >= word.len() && (0..=text.len() - word.len()).any(|i| text[i].to_ascii_lowercase() == *first && text[i..i + word.len()].eq_ignore_ascii_case(word))
}

/// A page that fits: how well, how often and how lately, then its kind, its
/// address and its title.
type Found<'a> = ((u32, u32, usize), u32, &'a str, &'a str);

/// Keeps the best ones, in order.
fn put<'a>(found: &mut Vec<Found<'a>>, most: usize, one: Found<'a>) {
    let at = found.partition_point(|f| f.0 >= one.0);
    if at < most {
        found.insert(at, one);
        found.truncate(most);
    }
}

/// Lines `kind TAB address TAB title` for the list under the address: pages of
/// the bookmarks (1) and of the history (0) with every word typed.
fn matching(past: &str, marks: &str, typed: &str, most: usize) -> Vec<String> {
    let mut words = Words::new(typed);
    if words.all.is_empty() {
        return Vec::new();
    }
    let marks: Vec<(&str, &str)> = marks.lines().filter_map(|l| {
        let mut parts = l.split('\t');
        Some((parts.next().filter(|u| !u.is_empty())?, parts.next()?))
    }).collect();
    // Each address with a bookmark, and whether it is in the list already.
    let mut marked: HashMap<&str, bool> = marks.iter().map(|m| (m.0, false)).collect();
    let mut found = Vec::with_capacity(most + 1);
    for (i, v) in lines(past).enumerate() {
        if let Some(n) = words.fit(v.url, v.title) {
            let kind = marked.get_mut(v.url).map_or(0, |there| { *there = true; 1 });
            put(&mut found, most, ((n + kind, v.times, i), kind, v.url, v.title));
        }
    }
    for (i, (url, title)) in marks.into_iter().enumerate() {
        if marked[url] {
            continue;
        }
        if let Some(n) = words.fit(url, title) {
            marked.insert(url, true);
            put(&mut found, most, ((n + 1, 1, i), 1, url, title));
        }
    }
    found.into_iter().map(|(_, kind, url, title)| format!("{kind}\t{url}\t{title}")).collect()
}

/// Writes the lines of `matching`.
///
/// # Safety
/// `typed` must point to `len` bytes and `out` have room for `cap`.
#[no_mangle]
pub unsafe extern "C" fn bb_past_match(typed: *const u8, len: u64, most: u32, out: *mut u8, cap: u64) -> u64 {
    let mut lines = with(crate::user::hidden(), |past, marks| matching(past, marks, text(typed, len), most as usize));
    while lines.iter().map(|l| l.len() as u64 + 1).sum::<u64>() > cap {
        lines.pop();
    }
    give(lines.join("\n").as_bytes(), out, cap)
}

fn write(past: &[Visit]) -> String {
    past.iter().map(|v| format!("{}\t{}\t{}\t{}\n", v.times, v.url, v.title, v.when)).collect()
}

/// Puts a page at the end of the text of the file, once.
fn add(past: &mut String, url: &str, title: &str, when: u64) {
    let title: String = title.chars().filter(|c| !c.is_control()).take(200).collect();
    let own = format!("\t{url}\t");
    // A title may say the same, but only a number comes before an address.
    let line = past.match_indices(&own).find_map(|(i, _)| {
        let start = past[..i].rfind('\n').map_or(0, |n| n + 1);
        let times: u32 = past[start..i].parse().ok()?;
        Some((start, i + past[i..].find('\n').map_or(past.len() - i, |n| n + 1), times))
    });
    let (mut times, mut at) = (1, when);
    if let Some((start, end, before)) = line {
        if end == past.len() {
            // It is the page that is there already: only its title is new.
            (times, at) = (before, lines(&past[start..]).next().map_or(when, |l| l.when));
        } else {
            times = before.saturating_add(1);
        }
        past.replace_range(start..end, "");
    }
    if !past.is_empty() && !past.ends_with('\n') {
        past.push('\n');
    }
    past.push_str(&format!("{times}\t{url}\t{title}\t{at}\n"));
    let over = past.bytes().filter(|b| *b == b'\n').count().saturating_sub(MOST);
    if over > 0 {
        let cut = past.match_indices('\n').nth(over - 1).map_or(0, |(i, _)| i + 1);
        past.drain(..cut);
    }
}

/// An address as people type it.
fn bare(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    rest.strip_prefix("www.").unwrap_or(rest)
}

/// What is missing after `typed`: the rest of the server's name, or of the
/// address once there is a slash. The most visited wins, then the most recent.
fn complete(past: &str, typed: &str) -> String {
    let low = typed.to_ascii_lowercase();
    let start = bare(&low);
    if start.len() < 2 || start.contains(char::is_whitespace) || start != low {
        return String::new();
    }
    let mut counts: HashMap<&str, (u32, std::cmp::Reverse<usize>)> = HashMap::new();
    for (i, v) in lines(past).rev().enumerate() {
        let url = bare(v.url);
        let what = if start.contains('/') { url } else { url.split(['/', '?', '#']).next().unwrap_or("") };
        if what.len() > start.len() && what.is_char_boundary(start.len()) && what[..start.len()].eq_ignore_ascii_case(start) {
            let count = counts.entry(what).or_insert((0, std::cmp::Reverse(i)));
            count.0 = count.0.saturating_add(v.times);
        }
    }
    counts.into_iter().max_by_key(|c| c.1).map_or(String::new(), |c| c.0[start.len()..].to_string())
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

/// Remembers a page, given as `address TAB title`. The file is written by
/// `bb_past_save`.
///
/// # Safety
/// `page` must point to `len` bytes.
#[no_mangle]
pub unsafe extern "C" fn bb_past_add(_hidden: u32, page: *const u8, len: u64) {
    if let Some((url, title)) = text(page, len).split_once('\t') {
        if url.starts_with("http") && url.len() < 2000 {
            if crate::user::private() {
                return;
            }
            NEW.with_borrow_mut(|new| new.push((url.to_string(), title.to_string(), now())));
            drop_read();
        }
    }
}

/// Writes the pages visited to their file, or with `clear` forgets them all.
#[no_mangle]
pub extern "C" fn bb_past_save(hidden: u32, clear: u32) {
    if clear != 0 {
        forget(None);
    } else {
        keep(hidden != 0);
    }
}

/// Writes how the text typed in the address box would go on.
///
/// # Safety
/// `typed` must point to `len` bytes and `out` have room for `cap`.
#[no_mangle]
pub unsafe extern "C" fn bb_past_complete(hidden: u32, typed: *const u8, len: u64, out: *mut u8, cap: u64) -> u64 {
    let rest = with(hidden != 0, |past, _| complete(past, text(typed, len)));
    if rest.len() as u64 > cap { 0 } else { give(rest.as_bytes(), out, cap) }
}

/// Writes the last pages visited, the newest first, as lines `address TAB title`.
///
/// # Safety
/// `out` must have room for `cap` bytes.
#[no_mangle]
pub unsafe extern "C" fn bb_past_list(hidden: u32, most: u32, out: *mut u8, cap: u64) -> u64 {
    let list = with(hidden != 0, |past, _| {
        let mut list = String::new();
        for v in lines(past).rev().take(most as usize) {
            if (list.len() + v.url.len() + v.title.len() + 2) as u64 > cap {
                break;
            }
            list.push_str(&format!("{}\t{}\n", v.url, v.title));
        }
        list
    });
    drop_read();
    give(list.as_bytes(), out, cap)
}

/// Reads the addresses of the tabs of the last time, one per line.
///
/// # Safety
/// `out` must have room for `cap` bytes.
#[no_mangle]
pub unsafe extern "C" fn bb_session_read(hidden: u32, out: *mut u8, cap: u64) -> u64 {
    let data = file(hidden != 0, "sesion.txt").and_then(|f| std::fs::read(f).ok()).unwrap_or_default();
    if data.len() as u64 > cap { 0 } else { give(&data, out, cap) }
}

/// Saves the addresses of the tabs.
///
/// # Safety
/// `data` must point to `len` bytes.
#[no_mangle]
pub unsafe extern "C" fn bb_session_write(hidden: u32, data: *const u8, len: u64) {
    if !crate::user::first_window() {
        return;
    }
    let _ = save(file(hidden != 0, "sesion.txt"), std::slice::from_raw_parts(data, len as usize));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remembers_and_completes() {
        let mut past = String::new();
        for (url, title) in [("https://www.youtube.com/", "YouTube"), ("https://es.wikipedia.org/wiki/Gato", "https://yolo.com/"), ("https://es.wikipedia.org/wiki/Gato", "Gato"), ("https://yolo.com/", "Y"), ("https://www.youtube.com/", "YouTube")] {
            add(&mut past, url, title, 7);
        }
        assert_eq!(past, "1\thttps://es.wikipedia.org/wiki/Gato\tGato\t7\n1\thttps://yolo.com/\tY\t7\n2\thttps://www.youtube.com/\tYouTube\t7\n");
        assert_eq!(parse("2\thttps://a.b/\tSin fecha\n")[0].when, 0);
        let marks = "https://otro.es/\tMi YOGUR\nhttps://yolo.com/\tOtro nombre\tCarpeta\n";
        assert_eq!(matching(&past, marks, "yo", 5), ["1\thttps://yolo.com/\tY", "0\thttps://www.youtube.com/\tYouTube", "1\thttps://otro.es/\tMi YOGUR"]);
        assert_eq!(matching(&past, marks, "yo", 1), ["1\thttps://yolo.com/\tY"]);
        // The name of the bookmark counts too, once.
        assert_eq!(matching(&past, marks, "otro nombre", 5), ["1\thttps://yolo.com/\tOtro nombre"]);
        assert!(matching(&past, "", "gato wikipedia", 5).len() == 1 && matching(&past, "", " ", 5).is_empty());
        assert_eq!(matching("1\thttps://a.es/\tCAÑÓN Ártico\t1\n", "", "ártico CAÑ", 5).len(), 1);
        assert_eq!(complete(&past, "yo"), "utube.com");
        assert_eq!(complete(&past, "YOL"), "o.com");
        assert_eq!(complete(&past, "es.wikipedia.org/w"), "iki/Gato");
        assert_eq!(complete(&past, "y"), "");
        assert_eq!(complete(&past, "yo no"), "");
        assert_eq!(complete(&past, "https://yo"), "");
        assert_eq!(write(&parse(&past)), past);
        assert_eq!(best_of(&past, 2), [("https://www.youtube.com/".to_string(), "YouTube".to_string()), ("https://yolo.com/".into(), "Y".into())]);
    }

    #[test]
    fn a_page_is_kept_once_and_only_so_many() {
        let mut past: String = (0..MOST).map(|i| format!("1\thttps://x.es/{i}\thttps://x.es/7\t{i}\n")).collect();
        add(&mut past, "https://x.es/7", "Siete", 9);
        assert!(past.ends_with("\n2\thttps://x.es/7\tSiete\t9\n") && lines(&past).count() == MOST);
        // Its title comes later than its address.
        add(&mut past, "https://x.es/7", "Siete y medio", 20);
        assert!(past.ends_with("\n2\thttps://x.es/7\tSiete y medio\t9\n") && lines(&past).count() == MOST);
        add(&mut past, "https://nueva.es/", "", 21);
        assert!(lines(&past).count() == MOST && lines(&past).next().unwrap().url == "https://x.es/1");
    }

    #[test]
    fn what_others_know_is_joined() {
        let one = |url: &str, times, when| Visit { url: url.into(), title: "a\tb".into(), times, when };
        let mut past = vec![one("https://a.es/", 5, 10), one("https://b.es/", 1, 30)];
        assert_eq!(merge(&mut past, vec![one("https://c.es/", 2, 20), one("https://a.es/", 3, 40), one("ftp://d.es/", 1, 1)]), 1);
        assert_eq!(past.iter().map(|v| (v.url.as_str(), v.times, v.when)).collect::<Vec<_>>(), [("https://c.es/", 2, 20), ("https://b.es/", 1, 30), ("https://a.es/", 5, 40)]);
        assert_eq!(past[0].title, "ab");
        assert_eq!(merge(&mut past, (0..MOST as u64).map(|i| one(&format!("https://x.es/{i}"), 1, 25 + i)).collect()), MOST);
        assert!(past.len() == MOST && past.iter().all(|v| v.when >= 25));
    }

    #[test]
    fn days_have_names() {
        let noon = 1_766_577_600;
        assert!(day(noon, noon).starts_with("Hoy - ") && day(noon, noon).ends_with(" de 2025"));
        assert!(day(noon - 86400, noon).starts_with("Ayer - ") && !day(noon - 3 * 86400, noon).contains(" - "));
        assert_eq!((day(0, noon).as_str(), hour(0).as_str()), ("Antes", ""));
    }
}