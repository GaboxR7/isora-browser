//! Writes the logo as an `.ico` with the sizes that Windows uses.
//!   cargo run --release --example icon -- isora.ico

use bloodbridge::look::logo;
use image::codecs::ico::{IcoEncoder, IcoFrame};
use image::ExtendedColorType::Rgba8;

fn main() {
    let path = std::env::args().nth(1).expect("the file to write");
    let frames: Vec<IcoFrame> = [16u32, 20, 24, 32, 40, 48, 64, 128, 256]
        .iter()
        .map(|&size| {
            let mut bytes = Vec::new();
            for p in logo(size as i32, true) {
                let a = p >> 24;
                // PNG keeps colours without the alpha in them.
                let c = |shift: u32| ((p >> shift & 255) * 255 / a.max(1)).min(255) as u8;
                bytes.extend([c(16), c(8), c(0), a as u8]);
            }
            IcoFrame::as_png(&bytes, size, size, Rgba8).expect("a frame")
        })
        .collect();
    IcoEncoder::new(std::fs::File::create(path).expect("the file")).encode_images(&frames).expect("the icon");
}