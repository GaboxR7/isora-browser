//! What a page of our own engine will need at once, done while it is still on
//! its way: taking its HTML apart and downloading its style sheets. The window
//! would have to stop for both.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// How long something waits to be used.
const FRESH: Duration = Duration::from_secs(20);
struct Kept {
    since: Instant,
    /// The address of a sheet, or the source of a page.
    what: Vec<u8>,
    made: Vec<u8>,
}

static SHEETS: Mutex<Vec<Kept>> = Mutex::new(Vec::new());
static PAGES: Mutex<Vec<Kept>> = Mutex::new(Vec::new());

fn lock(m: &Mutex<Vec<Kept>>) -> MutexGuard<'_, Vec<Kept>> {
    let mut all = m.lock().unwrap_or_else(|e| e.into_inner());
    all.retain(|k| k.since.elapsed() < FRESH);
    all
}

fn keep(place: &Mutex<Vec<Kept>>, what: Vec<u8>, made: Vec<u8>) {
    let mut all = lock(place);
    all.retain(|k| k.what != what);
    all.push(Kept { since: Instant::now(), what, made });
}

fn take(place: &Mutex<Vec<Kept>>, what: &[u8]) -> Option<Vec<u8>> {
    let mut all = lock(place);
    let i = all.iter().position(|k| k.what == what)?;
    Some(all.swap_remove(i).made)
}

/// Blood writes the usual port and this does not.
fn name(url: &str) -> Vec<u8> {
    url::Url::parse(url).map_or_else(|_| url.to_string(), |u| u.to_string()).into_bytes()
}

/// Prepares the page that has just arrived from `url`.
pub fn page(session: usize, url: &str, source: &[u8], stop: &AtomicBool) {
    // The rest is for Blood, which reads it another way.
    let Ok(text) = std::str::from_utf8(source) else { return };
    let Some((made, urls)) = crate::cell::tree(url, text) else { return };
    keep(&PAGES, source.to_vec(), made);
    if urls.is_empty() {
        return;
    }
    let mut all = crate::fetch::open(session, &urls.join("\n"), 0, 0);
    // One that takes longer is asked for again by the window, as before.
    while let Some(i) = all.next(3000) {
        let sheet = all.take();
        if stop.load(Ordering::Relaxed) {
            return;
        }
        if !sheet.is_empty() {
            keep(&SHEETS, name(&urls[i]), sheet);
        }
    }
}

pub fn sheet(url: &str) -> Option<Vec<u8>> {
    take(&SHEETS, &name(url))
}

/// The records of a page whose source is exactly this.
pub fn parsed(source: &[u8]) -> Option<String> {
    take(&PAGES, source).and_then(|m| String::from_utf8(m).ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_sheets_of_a_page() {
        let page = scraper::Html::parse_document("<link rel=stylesheet href=/a.css><link rel='Alternate stylesheet' href=b.css><link rel=stylesheet media=print href=c.css><link rel=icon href=d.png><link rel='preload stylesheet' href='//e.org/e.css?x'><link rel=stylesheet href=/a.css>");
        assert_eq!(crate::tree::sheets(&page, "https://a.org:443/x/y"), ["https://a.org/a.css", "https://e.org/e.css?x"]);
    }

    #[test]
    fn a_page_is_taken_once() {
        let source = b"<p>una sola vez</p>";
        page(0, "https://a.org/", source, &AtomicBool::new(false));
        assert_eq!(parsed(source).unwrap(), crate::tree::serialize("<p>una sola vez</p>"));
        assert!(parsed(source).is_none());
        keep(&SHEETS, name("https://a.org/z.css"), b"z".to_vec());
        assert_eq!(sheet("https://a.org:443/z.css").unwrap(), b"z");
        assert!(sheet("https://a.org/z.css").is_none());
    }
}