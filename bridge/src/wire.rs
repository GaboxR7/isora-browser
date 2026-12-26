//! What the browser and its cells say to each other through two pipes. Each
//! message is its length, its kind, a number to tell answers apart, and bytes.
//! Both ends check what they read: neither trusts the other to be well.

use std::io::{Read, Write};

/// Largest message.
pub const MOST: usize = 64 * 1024 * 1024;

// To a cell.
pub const PICTURE: u8 = 1;
pub const FONT: u8 = 2;
pub const PAGE: u8 = 3;
pub const CLICK: u8 = 4;
pub const INPUT: u8 = 5;
pub const REPLY: u8 = 6;
pub const APART: u8 = 7;

// From a cell.
pub const MADE: u8 = 1;
pub const ORDER: u8 = 2;
pub const TREE: u8 = 3;
pub const GO: u8 = 4;
pub const BUSY: u8 = 5;
/// Scripts to download.
pub const ASK_FILES: u8 = 6;
/// A request made by a script.
pub const ASK_REQUEST: u8 = 7;

/// How a cell is started.
pub const DRAWER: &str = "dibujos";
pub const PAGES: &str = "pagina";
pub const TRIAL: &str = "prueba";

pub fn message(kind: u8, id: u32, body: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(9 + body.len());
    out.extend_from_slice(&(body.len() as u32).to_le_bytes());
    out.push(kind);
    out.extend_from_slice(&id.to_le_bytes());
    out.extend_from_slice(body);
    out
}

pub fn send(to: &mut impl Write, kind: u8, id: u32, body: &[u8]) -> bool {
    body.len() <= MOST && to.write_all(&message(kind, id, body)).is_ok()
}

/// The next message, or nothing if the other end is gone or makes no sense.
pub fn receive(from: &mut impl Read) -> Option<(u8, u32, Vec<u8>)> {
    let mut head = [0u8; 9];
    from.read_exact(&mut head).ok()?;
    let size = u32::from_le_bytes(head[..4].try_into().ok()?) as usize;
    if size > MOST {
        return None;
    }
    // Room is made as it arrives, not as it is promised.
    let mut body = Vec::with_capacity(size.min(1 << 20));
    let got = from.by_ref().take(size as u64).read_to_end(&mut body).ok()?;
    (got == size).then(|| (head[4], u32::from_le_bytes(head[5..9].try_into().unwrap_or_default()), body))
}

pub fn put(out: &mut Vec<u8>, part: &[u8]) {
    out.extend_from_slice(&(part.len() as u32).to_le_bytes());
    out.extend_from_slice(part);
}

pub fn put_number(out: &mut Vec<u8>, n: u32) {
    out.extend_from_slice(&n.to_le_bytes());
}

/// Reads what `put` and `put_number` wrote.
pub struct Parts<'a>(pub &'a [u8]);

impl<'a> Parts<'a> {
    pub fn number(&mut self) -> Option<u32> {
        let (head, rest) = self.0.split_first_chunk::<4>()?;
        self.0 = rest;
        Some(u32::from_le_bytes(*head))
    }

    pub fn bytes(&mut self) -> Option<&'a [u8]> {
        let size = self.number()? as usize;
        let (part, rest) = self.0.split_at_checked(size)?;
        self.0 = rest;
        Some(part)
    }

    pub fn text(&mut self) -> Option<String> {
        Some(String::from_utf8_lossy(self.bytes()?).into_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_come_out_as_they_went_in() {
        let mut body = Vec::new();
        put(&mut body, b"uno");
        put_number(&mut body, 7);
        let mut pipe = Vec::new();
        assert!(send(&mut pipe, TREE, 9, &body));
        let (kind, id, got) = receive(&mut &pipe[..]).unwrap();
        let mut parts = Parts(&got);
        assert_eq!((kind, id, parts.text().unwrap().as_str(), parts.number()), (TREE, 9, "uno", Some(7)));
        assert!(parts.bytes().is_none());
    }

    #[test]
    fn nonsense_is_refused() {
        assert!(receive(&mut &[255u8; 40][..]).is_none());
        assert!(receive(&mut &message(1, 1, b"cortado")[..12]).is_none());
        assert!(Parts(&[200, 0, 0, 0, 1]).bytes().is_none());
    }
}
