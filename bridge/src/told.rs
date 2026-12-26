//! What the browser's own pages tell, as lines with tabs between their parts.
//! `pages.blood` makes the pages with it.

use crate::history::{all as past, day, hour, lines, now, Words};
use crate::user::{self, plain};
use std::cell::RefCell;

/// The answer to `<what>?<values>`, or "" if there is nothing to say.
fn told(what: &str) -> String {
    let (name, query) = what.split_once('?').unwrap_or((what, ""));
    let values = user::values(query);
    let get = |k: &str| values.iter().find(|(n, _)| n == k).map_or("", |(_, v)| v.as_str());
    let most: usize = get("n").parse().unwrap_or(0);
    let mut words = Words::new(get("q"));
    let mut out = String::new();
    match name {
        "aviso" => out = user::take_notice(),
        "idioma" => out = crate::words::language().to_string(),
        "ajuste" => out = user::setting(get("n")),
        "icono" => out = (user::has_icon(get("h")) as u8).to_string(),
        "extensiones" => out = crate::extensions::list(user::hidden()),
        "estado" => {
            let fresh = !user::private() && crate::history::none() && user::marks().is_some_and(|m| m.is_empty());
            out = format!("{}\t{}", user::private() as u8, fresh as u8);
        }
        "buscadores" => out = user::SEARCHES.iter().map(|s| format!("{}\t{}\t{}\n", s.0, s.1, s.2)).collect(),
        "sitios" if !user::private() => {
            out = crate::history::favorites(8).iter().filter(|(url, _)| !user::SEARCHES.iter().any(|s| s.2.starts_with(url.as_str()))).map(|(url, title)| format!("{url}\t{title}\n")).collect();
        }
        "pasado" => {
            let (past, now) = (past(), now());
            for (i, v) in lines(&past).rev().filter(|v| words.has(v.url, v.title)).enumerate() {
                if i == most {
                    out.push('+');
                    break;
                }
                let host = user::host(v.url);
                out.push_str(&format!("{}\t{}\t{}\t{}\t{host}\t{}\n", hour(v.when), day(v.when, now), v.url, v.title, user::has_icon(host) as u8));
            }
        }
        "marcas" => match user::marks() {
            Some(all) => out = all.iter().map(|m| format!("{}\t{}\t{}\t{}\n", words.has(&m.url, &m.title) as u8, m.url, m.title, m.folder)).collect(),
            None => out.push('!'),
        },
        "bajadas" => user::downloads(|all| {
            for (i, d) in all.iter().rev().filter(|d| words.has(&d.url, &d.path)).enumerate() {
                if i == most {
                    out.push('+');
                    break;
                }
                let name = plain(d.path.rsplit(['\\', '/']).next().unwrap_or(""));
                let there = d.state == user::DONE && std::path::Path::new(&d.path).exists();
                out.push_str(&format!("{}\t{}\t{}\t{}\t{}\t{}\t{name}\t{}\t{}\n", d.id, day(d.when, now()), d.state, d.paused as u8, d.got.max(0), d.total.max(0), plain(user::host(&d.url)), there as u8));
            }
        }),
        "navegadores" => {
            let have = crate::extensions::here(user::hidden());
            for from in crate::bring::sources() {
                let who = if from.who.is_empty() { String::new() } else { format!(" · {}", plain(&from.who)) };
                out.push_str(&format!("-\t{}\t{}{who}\t{}\n", from.key, from.name, from.fox as u8));
                for a in crate::bring::addons(&from) {
                    out.push_str(&format!("+\t{}\t{}\t{}\n", a.id, plain(&a.name), have.contains(&a.id) as u8));
                }
            }
        }
        _ => {}
    }
    out
}

thread_local! {
    static MADE: RefCell<String> = const { RefCell::new(String::new()) };
    /// The last page of ours, to know it again.
    static LAST: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

/// Asks for something, and returns its length. `bb_told_take` copies it.
///
/// # Safety
/// `what` must point to `len` bytes.
#[no_mangle]
pub unsafe extern "C" fn bb_told(what: *const u8, len: u64) -> u64 {
    let what = std::str::from_utf8(std::slice::from_raw_parts(what, len as usize)).unwrap_or("");
    let made = std::panic::catch_unwind(|| told(what)).unwrap_or_default();
    MADE.with_borrow_mut(|m| {
        *m = made;
        m.len() as u64
    })
}

/// # Safety
/// `out` must have room for `cap` bytes.
#[no_mangle]
pub unsafe extern "C" fn bb_told_take(out: *mut u8, cap: u64) {
    let made = MADE.take();
    std::ptr::copy_nonoverlapping(made.as_ptr(), out, made.len().min(cap as usize));
}

/// Says that this source was made by `pages.blood`.
///
/// # Safety
/// `source` must point to `len` bytes.
#[no_mangle]
pub unsafe extern "C" fn bb_ours(source: *const u8, len: u64) {
    LAST.set(std::slice::from_raw_parts(source, len as usize).to_vec());
}

/// Whether this source is a page of ours, or the empty one under a page of `Web`.
pub fn own(source: &[u8]) -> bool {
    // As in `load.blood`.
    source == b"<body style='background:#0a0a0b'>" || (!source.is_empty() && LAST.with_borrow(|l| l == source))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tells_only_what_it_knows() {
        assert!(told("nada").is_empty() && told("").is_empty());
        assert_eq!(told("buscadores").lines().count(), user::SEARCHES.len());
        assert_eq!((told("idioma").as_str(), told("ajuste?n=nada").as_str(), told("icono?h=..%2Fx").as_str()), ("1", "", "0"));
        let source = b"<p>de Isora</p>";
        assert!(!own(source) && !own(b""));
        unsafe { bb_ours(source.as_ptr(), source.len() as u64) };
        assert!(own(source) && !own(b"<p>de otro</p>"));
        let mut words = Words::new("gato wiki");
        assert!(words.has("https://es.wikipedia.org/", "Gato") && !Words::new("perro").has("https://a.b/", "Gato") && Words::new("").has("", ""));
    }
}
