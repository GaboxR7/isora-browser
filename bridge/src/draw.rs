//! Pictures into pixels. Only the cells do it: these files come from anywhere.

/// Largest size a picture is kept at.
const PICTURE_WIDTH: u32 = 1000;
const PICTURE_HEIGHT: u32 = 800;

/// An SVG in the form of `picture`, drawn at twice its size to be sharp on
/// scaled screens. It reads no other file: neither fonts nor pictures.
fn drawing(bytes: &[u8], square: Option<u32>) -> Option<Vec<u8>> {
    let start = String::from_utf8_lossy(&bytes[..bytes.len().min(1024)]);
    if !start.trim_start_matches('\u{feff}').trim_start().starts_with('<') || !start.contains("<svg") {
        return None;
    }
    let tree = resvg::usvg::Tree::from_data_nested(bytes, &Default::default(), &Default::default()).ok()?;
    let (w, h) = (tree.size().width(), tree.size().height());
    // Those that fill their box are drawn as big as they may be.
    let wide = bytes.get(..200).unwrap_or(bytes).windows(10).any(|w| w == b"isora-wide");
    let scale = (if wide { 1000.0 / w } else { 2.0f32 }).max(2.0).min(PICTURE_WIDTH as f32 / w).min(PICTURE_HEIGHT as f32 / h);
    let side = |v: f32| square.unwrap_or(((v * scale).round() as u32).max(1));
    let mut canvas = resvg::tiny_skia::Pixmap::new(side(w), side(h))?;
    let fit = resvg::tiny_skia::Transform::from_scale(canvas.width() as f32 / w, canvas.height() as f32 / h);
    resvg::render(&tree, fit, &mut canvas.as_mut());
    let mut out = Vec::with_capacity(20 + canvas.data().len());
    for v in [canvas.width(), canvas.height(), w.round().max(1.0) as u32, h.round().max(1.0) as u32, 0] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    // Already premultiplied; only the order of the colours changes.
    for p in canvas.data().chunks_exact(4) {
        out.extend_from_slice(&[p[2], p[1], p[0], p[3]]);
    }
    Some(out)
}

/// Header (width, height, natural width, natural height, 1 if opaque; little
/// endian u32) and top-down BGRA pixels with premultiplied alpha.
/// With `square` it is made that many pixels wide and high.
pub fn picture(bytes: &[u8], square: Option<u32>) -> Option<Vec<u8>> {
    if let Some(out) = drawing(bytes, square) {
        return Some(out);
    }
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(96 * 1024 * 1024);
    reader.limits(limits);
    let mut picture = reader.decode().ok()?;
    let natural = (picture.width(), picture.height());
    if let Some(side) = square {
        picture = picture.resize_exact(side, side, image::imageops::FilterType::Triangle);
    } else if natural.0 > PICTURE_WIDTH || natural.1 > PICTURE_HEIGHT {
        picture = picture.thumbnail(PICTURE_WIDTH, PICTURE_HEIGHT);
    }
    let pixels = picture.into_rgba8();
    let opaque = pixels.pixels().all(|p| p.0[3] == 255);
    let mut out = Vec::with_capacity(20 + pixels.as_raw().len());
    for v in [pixels.width(), pixels.height(), natural.0, natural.1, opaque as u32] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    for p in pixels.pixels() {
        let [r, g, b, a] = p.0;
        let mix = |c: u8| (c as u16 * a as u16 / 255) as u8;
        out.extend_from_slice(&[mix(b), mix(g), mix(r), a]);
    }
    Some(out)
}
