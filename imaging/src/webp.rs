use std::io::Cursor;

use image_webp::WebPDecoder;

use crate::pixels::Pixels;

const MAX_PIXELS: u64 = 200_000_000;

pub fn decode(data: &[u8]) -> Result<Pixels, String> {
    let mut decoder = WebPDecoder::new(Cursor::new(data)).map_err(|error| error.to_string())?;
    if decoder.is_animated() {
        return Err("animated WebP".into());
    }
    let (width, height) = decoder.dimensions();
    if width as u64 * height as u64 > MAX_PIXELS {
        return Err("WebP is too large".into());
    }
    let size = decoder.output_buffer_size().ok_or("WebP is too large")?;
    let mut buffer = vec![0u8; size];
    decoder
        .read_image(&mut buffer)
        .map_err(|error| error.to_string())?;
    let (width, height) = (width as usize, height as usize);
    let channels = size / (width * height).max(1);
    let rgb: Vec<u8> = match channels {
        3 => buffer,
        4 => buffer
            .chunks_exact(4)
            .flat_map(|p| {
                let alpha = p[3] as u32;
                [0, 1, 2].map(|c| ((p[c] as u32 * alpha + 255 * (255 - alpha) + 127) / 255) as u8)
            })
            .collect(),
        other => return Err(format!("unexpected {other}-channel WebP output")),
    };
    Ok(Pixels::new(width, height, 3, rgb))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> Vec<u8> {
        std::fs::read(format!(
            "{}/tests/fixtures/{name}",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap()
    }

    #[test]
    fn transparency_becomes_white_paper() {
        let image = decode(&fixture("half_red_transparent.webp")).unwrap();
        assert_eq!((image.width, image.height, image.channels), (40, 30, 3));
        assert_eq!(&image.data[..3], &[200, 30, 30]);
        let last = image.data.len() - 3;
        assert_eq!(&image.data[last..], &[255, 255, 255]);
    }

    #[test]
    fn lossy_pages_decode() {
        let image = decode(&fixture("gray_lossy.webp")).unwrap();
        assert_eq!((image.width, image.height), (64, 48));
    }

    #[test]
    fn damaged_files_are_errors() {
        assert!(decode(b"RIFF\0\0\0\0WEBPVP8 ").is_err());
    }
}
