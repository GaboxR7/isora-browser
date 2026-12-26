//! The fonts that pages bring, unpacked (WOFF and WOFF2 by the `wuff` crate) and
//! rebuilt with only the tables that drawing needs. Only the cells do it.

/// Largest font, unpacked.
const MAX_FONT: usize = 8 * 1024 * 1024;
/// Without the tables of variable fonts, what is left is their usual shape.
const KEPT: [&[u8; 4]; 19] = [
    b"cmap", b"glyf", b"loca", b"head", b"hhea", b"hmtx", b"maxp", b"cvt ", b"fpgm", b"prep", b"OS/2", b"post", b"CFF ", b"gasp", b"kern", b"GDEF",
    b"GPOS", b"GSUB", b"VORG",
];

fn be16(data: &[u8], at: usize) -> Option<usize> {
    Some(u16::from_be_bytes(data.get(at..at + 2)?.try_into().ok()?) as usize)
}

fn be32(data: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_be_bytes(data.get(at..at + 4)?.try_into().ok()?) as usize)
}

fn unpacked(data: &[u8]) -> Option<Vec<u8>> {
    let magic = data.get(..4)?;
    let packed = magic == b"wOFF" || magic == b"wOF2";
    if data.len() > MAX_FONT || (packed && be32(data, 16)? > MAX_FONT) {
        return None;
    }
    let out = match magic {
        b"wOFF" => wuff::decompress_woff1(data).ok()?,
        b"wOF2" => wuff::decompress_woff2(data).ok()?,
        _ => data.to_vec(),
    };
    (out.len() <= MAX_FONT).then_some(out)
}

/// A `name` table that only says `family`.
fn names(family: &str) -> Vec<u8> {
    let texts = [(1u16, family), (2, "Regular"), (3, family), (4, family), (6, family)];
    let (mut head, mut body) = (Vec::new(), Vec::new());
    for v in [0u16, texts.len() as u16, 6 + 12 * texts.len() as u16] {
        head.extend(v.to_be_bytes());
    }
    for (id, text) in texts {
        let wide: Vec<u8> = text.encode_utf16().flat_map(u16::to_be_bytes).collect();
        for v in [3u16, 1, 0x409, id, wide.len() as u16, body.len() as u16] {
            head.extend(v.to_be_bytes());
        }
        body.extend(wide);
    }
    head.extend(body);
    head
}

fn sum(data: &[u8]) -> u32 {
    data.chunks(4).fold(0u32, |n, c| {
        let mut word = [0u8; 4];
        word[..c.len()].copy_from_slice(c);
        n.wrapping_add(u32::from_be_bytes(word))
    })
}

/// The same font as an upright, regular one called `family`. The page says
/// which weight each file is, so Windows must not guess from the file.
fn renamed(font: &[u8], family: &str) -> Option<Vec<u8>> {
    let kind = font.get(..4)?;
    if kind != [0, 1, 0, 0] && kind != b"OTTO" && kind != b"true" {
        return None;
    }
    let mut tables: Vec<([u8; 4], Vec<u8>)> = vec![(*b"name", names(family))];
    for i in 0..be16(font, 4)? {
        let at = 12 + 16 * i;
        let tag: [u8; 4] = font.get(at..at + 4)?.try_into().ok()?;
        if !KEPT.contains(&&tag) || tables.iter().any(|t| t.0 == tag) {
            continue;
        }
        let from = be32(font, at + 8)?;
        let mut data = font.get(from..from.checked_add(be32(font, at + 12)?)?)?.to_vec();
        if &tag == b"OS/2" {
            data.get_mut(4..6)?.copy_from_slice(&400u16.to_be_bytes());
            // No restriction on embedding, and neither bold nor italic.
            data.get_mut(8..10)?.fill(0);
            let marks = be16(&data, 62)? as u16 & !0x21 | 0x40;
            data.get_mut(62..64)?.copy_from_slice(&marks.to_be_bytes());
        }
        if &tag == b"head" {
            data.get_mut(8..12)?.fill(0);
            data.get_mut(44..46)?.fill(0);
        }
        tables.push((tag, data));
    }
    for needed in [b"cmap", b"head", b"hhea", b"hmtx", b"maxp", b"OS/2"] {
        tables.iter().find(|t| &t.0 == needed)?;
    }
    tables.sort_by_key(|t| t.0);
    let count = tables.len();
    let power = usize::BITS - 1 - count.leading_zeros();
    let range = 16usize << power;
    let mut out = kind.to_vec();
    for v in [count, range, power as usize, count * 16 - range] {
        out.extend((v as u16).to_be_bytes());
    }
    let mut at = 12 + 16 * count;
    let mut head = 0;
    for (tag, data) in &tables {
        if tag == b"head" {
            head = at;
        }
        out.extend(tag);
        for v in [sum(data), at as u32, data.len() as u32] {
            out.extend(v.to_be_bytes());
        }
        at += data.len().next_multiple_of(4);
    }
    for (_, data) in &tables {
        out.extend(data);
        out.resize(out.len().next_multiple_of(4), 0);
    }
    let all = 0xB1B0AFBAu32.wrapping_sub(sum(&out));
    out[head + 8..head + 12].copy_from_slice(&all.to_be_bytes());
    Some(out)
}

/// What Windows gets of a font.
pub fn rebuilt(data: &[u8], family: &str) -> Option<Vec<u8>> {
    renamed(&unpacked(data)?, family)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_font_gets_its_own_name() {
        let arial = std::fs::read("C:/Windows/Fonts/arialbd.ttf").unwrap();
        assert_eq!(sum(&renamed(&arial, "Isora0").unwrap()), 0xB1B0AFBA);
    }

    #[test]
    fn broken_fonts_are_refused() {
        let arial = std::fs::read("C:/Windows/Fonts/arial.ttf").unwrap();
        for data in [&b""[..], b"wOF2", b"wOFF\0\0\0\0", b"<html>", &arial[..300], &arial[..40000]] {
            assert!(std::panic::catch_unwind(|| rebuilt(data, "a")).ok().flatten().is_none());
        }
    }
}
