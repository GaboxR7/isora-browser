//! C interface between the Blood engine and Rust web libraries.
//!
//! The document is returned as records separated by 0x1E, fields by 0x1F,
//! in document order:
//!   E <depth> <name> [<attribute> <value>]...
//!   T <depth> <text>

pub mod ahead;
pub mod asks;
pub mod bring;
pub mod cell;
#[cfg(test)]
mod draw;
pub mod drop;
pub mod extensions;
pub mod fetch;
pub mod font;
pub mod frame;
pub mod history;
pub mod letters;
pub mod look;
pub mod menu;
pub mod told;
// Taking a page apart is for the cells.
#[allow(dead_code)]
mod tree;
pub mod user;
pub mod video;
pub mod com;
#[cfg(test)]
mod slots;
pub mod wire;
pub mod words;

// Microsoft's library that finds and starts WebView2: Blood calls it.
extern crate webview2_com_sys as _;

use tree::serialize;

/// Bytes of a `data:` address, or of a drawing of the page itself, which comes
/// as `svg:RRGGBB:fill:markup` with the colours that its styles gave it.
fn inside_address(url: &str) -> Option<Vec<u8>> {
    if let Some(rest) = url.strip_prefix("svg:") {
        let mut parts = rest.splitn(3, ':');
        let (color, fill, text) = (parts.next()?, parts.next()?, parts.next()?);
        let head = &text[..text.find('>')?];
        let mut extra = format!(" color=\"#{color}\"");
        if !fill.is_empty() && !head.contains(" fill=") {
            extra.push_str(&if fill == "none" { " fill=\"none\"".to_string() } else { format!(" fill=\"#{fill}\"") });
        }
        return Some(format!("<svg{extra}{}", text.strip_prefix("<svg")?).into_bytes());
    }
    let (head, body) = url.strip_prefix("data:")?.split_once(',')?;
    let mut plain = Vec::with_capacity(body.len());
    let b = body.as_bytes();
    let mut i = 0;
    while i < b.len() {
        let hex = (b[i] == b'%').then(|| body.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok())).flatten();
        plain.push(hex.unwrap_or(b[i]));
        i += if hex.is_some() { 3 } else { 1 };
    }
    if !head.to_ascii_lowercase().ends_with(";base64") {
        return Some(plain);
    }
    let (mut out, mut bits, mut n) = (Vec::with_capacity(plain.len() * 3 / 4), 0u32, 0);
    for c in plain {
        let v = match c { b'A'..=b'Z' => c - b'A', b'a'..=b'z' => c - b'a' + 26, b'0'..=b'9' => c - b'0' + 52, b'+' | b'-' => 62, b'/' | b'_' => 63, _ => continue };
        bits = bits << 6 | v as u32;
        n += 6;
        if n >= 8 {
            n -= 8;
            out.push((bits >> n) as u8);
        }
    }
    Some(out)
}

/// Parses `len` bytes of HTML. Writes the result to `out` when it fits in
/// `cap` and returns its size either way. Returns 0 if parsing failed.
///
/// # Safety
/// `input` must point to `len` readable bytes and `out` to `cap` writable ones.
#[no_mangle]
pub unsafe extern "C" fn bb_parse(input: *const u8, len: usize, out: *mut u8, cap: usize) -> usize {
    if input.is_null() || out.is_null() {
        return 0;
    }
    let bytes = std::slice::from_raw_parts(input, len);
    let result = std::panic::catch_unwind(|| {
        // Those of the browser itself need no cell.
        if told::own(bytes) || !cell::exists() {
            return serialize(&String::from_utf8_lossy(bytes));
        }
        ahead::parsed(bytes).or_else(|| String::from_utf8(cell::tree("", &String::from_utf8_lossy(bytes))?.0).ok()).unwrap_or_default()
    });
    match result {
        Ok(text) => {
            if text.len() <= cap {
                std::ptr::copy_nonoverlapping(text.as_ptr(), out, text.len());
            }
            text.len()
        }
        Err(_) => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::picture;

    #[test]
    fn draws_svg() {
        let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="4"><path fill="#f00" d="M0 0h5v4h-5z"/></svg>"##;
        let out = picture(svg, None).unwrap();
        let word = |i: usize| u32::from_le_bytes(out[i * 4..i * 4 + 4].try_into().unwrap());
        assert_eq!([word(0), word(1), word(2), word(3)], [20, 8, 10, 4]);
        assert_eq!(out[20..24], [0, 0, 255, 255]);
        assert_eq!(out[20 + 19 * 4..24 + 19 * 4], [0, 0, 0, 0]);
        assert!(picture(b"<html>", None).is_none());
    }

    #[test]
    fn drawings_and_addresses_with_their_own_bytes() {
        let out = serialize("<svg><symbol id=a viewBox='0 0 4 4'><path d='M0 0h4v4z'/></symbol></svg><svg viewBox='0 0 4 4'><use href='#a'/></svg>");
        let last = out.rsplit("isora-svg\x1f").next().unwrap().trim_end_matches('\x1e');
        assert!(last.contains("<symbol id=\"a\"") && last.contains("xmlns=") && last.contains("viewBox"));
        let picture = picture(&inside_address(&format!("svg:ff0000::{last}")).unwrap(), None).unwrap();
        assert_eq!(picture[0], 8);
        assert_eq!(inside_address("data:text/plain;base64,aG9sYQ==").unwrap(), b"hola");
        assert_eq!(inside_address("data:image/svg+xml,%3Csvg%20a").unwrap(), b"<svg a");
    }

    #[test]
    fn keeps_structure_and_attributes() {
        let out = serialize("<p><a href=x>uno</p>");
        assert!(out.contains("E\x1f3\x1fa\x1fhref\x1fx\x1e"));
        assert!(out.contains("T\x1f4\x1funo\x1e"));
    }
}

/// Largest size an image is kept at.
const MAX_WIDTH: u32 = 640;
const MAX_HEIGHT: u32 = 480;

fn decode(bytes: &[u8]) -> Option<Vec<u8>> {
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(96 * 1024 * 1024);
    reader.limits(limits);
    let mut picture = reader.decode().ok()?;
    if picture.width() > MAX_WIDTH || picture.height() > MAX_HEIGHT {
        picture = picture.thumbnail(MAX_WIDTH, MAX_HEIGHT);
    }
    let pixels = picture.to_rgba8();
    let mut out = Vec::with_capacity(8 + pixels.as_raw().len());
    out.extend_from_slice(&pixels.width().to_le_bytes());
    out.extend_from_slice(&pixels.height().to_le_bytes());
    out.extend_from_slice(pixels.as_raw());
    Some(out)
}

/// Decodes PNG, JPEG, GIF or WebP into width, height (little endian u32) and
/// RGBA pixels. Returns the size, or 0 if it cannot or `cap` is too small.
///
/// # Safety
/// `input` must point to `len` readable bytes and `out` to `cap` writable ones.
#[no_mangle]
pub unsafe extern "C" fn bb_image(input: *const u8, len: usize, out: *mut u8, cap: usize) -> usize {
    if input.is_null() || out.is_null() {
        return 0;
    }
    let bytes = std::slice::from_raw_parts(input, len);
    match std::panic::catch_unwind(|| decode(bytes)) {
        Ok(Some(data)) if data.len() <= cap => {
            std::ptr::copy_nonoverlapping(data.as_ptr(), out, data.len());
            data.len()
        }
        _ => 0,
    }
}
