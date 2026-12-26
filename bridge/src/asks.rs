//! What the pages in cells ask the browser to download. The browser knows which
//! page each one is and decides, whatever the cell says.

use std::ffi::c_void;
use std::net::IpAddr;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::channel;
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Networking::WinHttp::*;

const MAX_BYTES: usize = 8 * 1024 * 1024;
/// As many as browsers open to one server.
const THREADS: usize = 6;

/// Whether a server is of this computer or of the house: the router, a printer.
fn at_home(to: &url::Url) -> bool {
    let Some(host) = to.host_str() else { return true };
    let bare = host.trim_start_matches('[').trim_end_matches(']').trim_end_matches('.');
    let four = |ip: std::net::Ipv4Addr| ip.is_private() || ip.is_loopback() || ip.is_link_local() || ip.is_unspecified() || ip.is_broadcast() || (ip.octets()[0] == 100 && ip.octets()[1] & 0xC0 == 64);
    match bare.parse::<IpAddr>() {
        Ok(IpAddr::V4(ip)) => four(ip),
        Ok(IpAddr::V6(ip)) => ip.to_ipv4_mapped().is_some_and(four) || ip.is_loopback() || ip.is_unspecified() || ip.is_unique_local() || ip.is_unicast_link_local(),
        Err(_) => !bare.contains('.') || [".localhost", ".local", ".lan", ".home", ".internal", ".home.arpa"].iter().any(|s| bare.ends_with(s)),
    }
}

/// Whether `page` may ask for that at all: nothing without protection from a
/// protected page, and nothing of the house from a page of the internet.
fn reachable(page: &str, to: &url::Url) -> bool {
    let Ok(from) = url::Url::parse(page) else { return false };
    (to.scheme() == "https" || (to.scheme() == "http" && from.scheme() == "http")) && (at_home(&from) || !at_home(to))
}

/// Whether the answer to a script's address may be given to a page of another
/// site. Pages and data are not scripts: they could be private.
fn script(headers: &str) -> bool {
    let kind = header(headers, "content-type").unwrap_or_default().to_ascii_lowercase();
    kind.contains("javascript") || kind.contains("ecmascript") || !["html", "json", "xml", "image/", "video/", "audio/", "pdf", "zip"].iter().any(|k| kind.contains(k))
}

/// A script for `page`, from any site, but without the user's cookies there.
fn file(session: usize, page: &str, url: &str) -> Option<String> {
    let origin = url::Url::parse(page).ok()?.origin();
    let mut to = url::Url::parse(url).ok()?;
    let ask = Ask { method: "GET".into(), url: String::new(), headers: String::new(), body: Vec::new() };
    let mut crossed = false;
    for _ in 0..6 {
        if !reachable(page, &to) {
            return None;
        }
        crossed |= to.origin() != origin;
        let (status, got, text) = unsafe { once(session, &to, &ask, "", crossed)? };
        if matches!(status, 301 | 302 | 303 | 307 | 308) {
            to = to.join(&header(&got, "location")?).ok()?;
            continue;
        }
        return (status == 200 && (!crossed || script(&got))).then(|| text.trim_start_matches('\u{feff}').to_string());
    }
    None
}

/// Downloads scripts at the same time. None waits for more than `wait`.
pub fn download(session: usize, page: &str, urls: &[String], wait: u32) -> Vec<Option<String>> {
    let mut out = vec![None; urls.len()];
    let end = Instant::now() + Duration::from_millis(wait.into());
    let (say, hear) = channel();
    let work = Arc::new((page.to_string(), urls.to_vec(), AtomicUsize::new(0)));
    for _ in 0..urls.len().min(THREADS) {
        let (say, work) = (say.clone(), work.clone());
        let _ = std::thread::Builder::new().spawn(move || loop {
            let i = work.2.fetch_add(1, Ordering::Relaxed);
            let Some(url) = work.1.get(i) else { return };
            let got = std::panic::catch_unwind(|| file(session, &work.0, url)).ok().flatten();
            if Instant::now() >= end || say.send((i, got)).is_err() {
                return;
            }
        });
    }
    drop(say);
    while let Ok((i, got)) = hear.recv_timeout(end.saturating_duration_since(Instant::now())) {
        out[i] = got;
    }
    out
}

pub struct Ask {
    pub method: String,
    pub url: String,
    pub headers: String,
    pub body: Vec<u8>,
}

pub struct Answer {
    pub status: u32,
    pub headers: String,
    pub text: String,
    pub url: String,
}

struct Handle(*mut c_void);

impl Drop for Handle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            let _ = unsafe { WinHttpCloseHandle(self.0) };
        }
    }
}

fn header(all: &str, name: &str) -> Option<String> {
    all.split("\r\n").filter_map(|l| l.split_once(':')).find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.trim().to_string())
}

/// The headers that a page may set. For another site only the plain ones are
/// allowed: anything else needs a permission that we do not ask for.
fn allowed(headers: &str, cross: bool) -> Option<String> {
    let mut out = String::new();
    for line in headers.split("\r\n").filter(|l| !l.is_empty()) {
        let (name, value) = line.split_once(':')?;
        let name = name.trim().to_ascii_lowercase();
        if !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') || value.contains(['\r', '\n', '\0']) {
            return None;
        }
        let ours = ["host", "cookie", "origin", "referer", "content-length", "connection", "transfer-encoding", "upgrade", "te", "expect", "keep-alive", "date", "via"];
        if ours.contains(&name.as_str()) || name.starts_with("sec-") || name.starts_with("proxy-") {
            continue;
        }
        let value = value.trim();
        let plain = matches!(name.as_str(), "accept" | "accept-language" | "content-language")
            || (name == "content-type" && ["application/x-www-form-urlencoded", "multipart/form-data", "text/plain"].contains(&value.split(';').next().unwrap_or("").trim().to_ascii_lowercase().as_str()));
        if cross && !plain {
            return None;
        }
        out.push_str(&format!("{name}: {value}\r\n"));
    }
    Some(out)
}

/// One request for the page `page`. Another site gets no cookies, and has to
/// allow the page to read its answer. Each redirect is checked again.
pub fn request(session: usize, page: &str, mut ask: Ask) -> Option<Answer> {
    let origin = url::Url::parse(page).ok()?.origin().ascii_serialization();
    let mut crossed = false;
    for _ in 0..6 {
        let to = url::Url::parse(&ask.url).ok()?;
        if !reachable(page, &to) {
            return None;
        }
        crossed |= to.origin().ascii_serialization() != origin;
        let plain = matches!(ask.method.as_str(), "GET" | "HEAD" | "POST");
        if (crossed && !plain) || !ask.method.bytes().all(|b| b.is_ascii_uppercase()) {
            return None;
        }
        let mut headers = allowed(&ask.headers, crossed)?;
        if crossed || ask.method != "GET" {
            headers.push_str(&format!("origin: {origin}\r\n"));
        }
        headers.push_str(&format!("referer: {origin}/\r\n"));
        let (status, got, text) = unsafe { once(session, &to, &ask, &headers, crossed)? };
        if matches!(status, 301 | 302 | 303 | 307 | 308) {
            if let Some(next) = header(&got, "location") {
                ask.url = to.join(&next).ok()?.to_string();
                if status < 307 && ask.method != "HEAD" {
                    ask.method = "GET".into();
                    ask.body.clear();
                }
                continue;
            }
        }
        if crossed && !header(&got, "access-control-allow-origin").is_some_and(|v| v == "*" || v == origin) {
            return None;
        }
        // Cookies are not for scripts.
        let headers = got.split("\r\n").filter(|l| !l.to_ascii_lowercase().starts_with("set-cookie")).collect::<Vec<_>>().join("\r\n");
        return Some(Answer { status, headers, text, url: ask.url });
    }
    None
}

/// One request, without following where it leads.
unsafe fn once(session: usize, to: &url::Url, ask: &Ask, headers: &str, crossed: bool) -> Option<(u32, String, String)> {
    let (secure, host) = (to.scheme() == "https", to.host_str()?);
    let connection = Handle(WinHttpConnect(session as *mut c_void, &HSTRING::from(host), to.port_or_known_default()?, 0));
    if connection.0.is_null() {
        return None;
    }
    let path = &to[url::Position::BeforePath..url::Position::AfterQuery];
    let flags = if secure { WINHTTP_FLAG_SECURE } else { WINHTTP_OPEN_REQUEST_FLAGS(0) };
    let request = Handle(WinHttpOpenRequest(connection.0, &HSTRING::from(ask.method.as_str()), &HSTRING::from(path), PCWSTR::null(), PCWSTR::null(), std::ptr::null(), flags));
    if request.0.is_null() {
        return None;
    }
    let set = |option: u32, value: u32| WinHttpSetOption(Some(request.0 as *const c_void), option, Some(&value.to_le_bytes())).ok();
    set(WINHTTP_OPTION_REDIRECT_POLICY, WINHTTP_OPTION_REDIRECT_POLICY_NEVER)?;
    if crossed {
        set(WINHTTP_OPTION_DISABLE_FEATURE, WINHTTP_DISABLE_COOKIES)?;
    }
    if !headers.is_empty() {
        let headers: Vec<u16> = headers.encode_utf16().collect();
        WinHttpAddRequestHeaders(request.0, &headers, WINHTTP_ADDREQ_FLAG_ADD | WINHTTP_ADDREQ_FLAG_REPLACE).ok()?;
    }
    let body = (!ask.body.is_empty()).then_some(ask.body.as_ptr() as *const c_void);
    WinHttpSendRequest(request.0, None, body, ask.body.len() as u32, ask.body.len() as u32, 0).ok()?;
    WinHttpReceiveResponse(request.0, std::ptr::null_mut()).ok()?;
    let mut raw = vec![0u16; 32768];
    let mut size = raw.len() as u32 * 2;
    WinHttpQueryHeaders(request.0, WINHTTP_QUERY_RAW_HEADERS_CRLF, PCWSTR::null(), Some(raw.as_mut_ptr().cast()), &mut size, std::ptr::null_mut()).ok()?;
    let got = String::from_utf16_lossy(&raw[..size as usize / 2]);
    let status = got.split_whitespace().nth(1)?.parse().ok()?;
    let mut data = Vec::new();
    let mut chunk = [0u8; 16384];
    loop {
        let mut n = 0u32;
        WinHttpReadData(request.0, chunk.as_mut_ptr().cast(), chunk.len() as u32, &mut n).ok()?;
        if n == 0 {
            return Some((status, got, String::from_utf8_lossy(&data).into_owned()));
        }
        data.extend_from_slice(&chunk[..n as usize]);
        if data.len() > MAX_BYTES {
            return None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn other_sites_are_kept_apart() {
        assert_eq!(allowed("Cookie: a\r\nX-A: b", false).as_deref(), Some("x-a: b\r\n"));
        assert!(allowed("X-A: b", true).is_none());
        assert!(allowed("Content-Type: application/json", true).is_none());
        assert!(allowed("Content-Type: text/plain;charset=UTF-8", true).is_some());
        assert_eq!(header("HTTP/1.1 200 OK\r\nAccess-Control-Allow-Origin: *\r\n", "access-control-allow-origin").as_deref(), Some("*"));
    }

    #[test]
    fn the_house_is_out_of_reach() {
        let may = |page: &str, to: &str| reachable(page, &url::Url::parse(to).unwrap());
        assert!(may("https://a.org/", "https://b.org/x.js") && may("http://a.org/", "http://b.org/"));
        assert!(!may("https://a.org/", "http://b.org/") && !may("http://a.org/", "file:///C:/x") && !may("http://a.org/", "ftp://b.org/"));
        for home in ["http://192.168.1.1/", "http://127.0.0.1:9222/", "http://2130706433/", "http://0x7f.1/", "http://localhost/", "http://router/", "http://nas.local/", "http://[::1]/", "http://[::ffff:10.0.0.1]/", "http://169.254.169.254/"] {
            assert!(!may("http://a.org/", home), "{home}");
        }
        // One's own server may use itself.
        assert!(may("http://127.0.0.1:8000/", "http://127.0.0.1:8000/a.js") && may("http://localhost:3000/", "http://192.168.1.5/"));
    }

    #[test]
    fn only_scripts_of_other_sites() {
        let kind = |k: &str| script(&format!("HTTP/1.1 200 OK\r\nContent-Type: {k}\r\n"));
        assert!(kind("application/javascript") && kind("text/javascript; charset=utf-8") && kind("text/plain") && script("HTTP/1.1 200 OK\r\n"));
        assert!(!kind("text/html; charset=utf-8") && !kind("application/json") && !kind("image/svg+xml"));
    }
}
