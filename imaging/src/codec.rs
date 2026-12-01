use std::io;
use std::panic::{catch_unwind, AssertUnwindSafe};

use mozjpeg::qtable::NRobidoux;
use mozjpeg::{ColorSpace, Compress, Decompress, Format};

use crate::pixels::Pixels;

fn guarded<T>(work: impl FnOnce() -> io::Result<T>) -> Result<T, String> {
    match catch_unwind(AssertUnwindSafe(work)) {
        Ok(Ok(value)) => Ok(value),
        Ok(Err(error)) => Err(error.to_string()),
        Err(panic) => Err(panic
            .downcast_ref::<String>()
            .cloned()
            .or_else(|| panic.downcast_ref::<&str>().map(|s| s.to_string()))
            .unwrap_or_else(|| "JPEG library error".to_string())),
    }
}

pub fn decode(bytes: &[u8], scale_eighths: u8) -> Result<Pixels, String> {
    guarded(|| {
        let mut decompress = Decompress::new_mem(bytes)?;
        if scale_eighths < 8 {
            decompress.scale(scale_eighths);
        }
        match decompress.image()? {
            Format::Gray(mut started) => {
                let (width, height) = (started.width(), started.height());
                let data = started.read_scanlines::<u8>()?;
                started.finish()?;
                Ok(Pixels::new(width, height, 1, data))
            }
            Format::RGB(mut started) => {
                let (width, height) = (started.width(), started.height());
                let data = started.read_scanlines::<u8>()?;
                started.finish()?;
                Ok(Pixels::new(width, height, 3, data))
            }
            Format::CMYK(_) => Err(io::Error::new(io::ErrorKind::Unsupported, "CMYK JPEG")),
        }
    })
}

pub fn encode(image: &Pixels, quality: u8, thorough: bool) -> Result<Vec<u8>, String> {
    guarded(|| {
        let color_space = if image.channels == 1 {
            ColorSpace::JCS_GRAYSCALE
        } else {
            ColorSpace::JCS_RGB
        };
        let mut compress = Compress::new(color_space);
        if thorough {
            compress.set_quality(quality as f32);
            compress.set_optimize_scans(false);
        } else {
            compress.set_fastest_defaults();
            let table = NRobidoux.scaled(quality as f32, quality as f32);
            compress.set_luma_qtable(&table);
            compress.set_chroma_qtable(&table);
        }
        compress.set_size(image.width, image.height);
        compress.set_optimize_coding(true);
        compress.set_progressive_mode();
        let mut started = compress.start_compress(Vec::with_capacity(image.data.len() / 4))?;
        started.write_scanlines(&image.data)?;
        started.finish()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gradient(width: usize, height: usize, channels: usize) -> Pixels {
        let data = (0..width * height)
            .flat_map(|i| {
                let v = ((i % width) * 255 / width) as u8;
                std::iter::repeat_n(v, channels)
            })
            .collect();
        Pixels::new(width, height, channels, data)
    }

    #[test]
    fn gray_round_trip_stays_gray_and_close() {
        let image = gradient(64, 48, 1);
        let bytes = encode(&image, 92, true).unwrap();
        let decoded = decode(&bytes, 8).unwrap();
        assert_eq!(
            (decoded.width, decoded.height, decoded.channels),
            (64, 48, 1)
        );
        let worst = image
            .data
            .iter()
            .zip(&decoded.data)
            .map(|(a, b)| (*a as i32 - *b as i32).abs())
            .max()
            .unwrap();
        assert!(worst <= 6, "max difference {worst}");
    }

    #[test]
    fn color_round_trip_and_scaled_decode() {
        let image = gradient(64, 48, 3);
        let bytes = encode(&image, 90, true).unwrap();
        assert_eq!(decode(&bytes, 8).unwrap().channels, 3);
        let half = decode(&bytes, 4).unwrap();
        assert_eq!((half.width, half.height), (32, 24));
    }

    #[test]
    fn broken_data_is_an_error_not_a_crash() {
        assert!(decode(b"\xFF\xD8 definitely not a jpeg", 8).is_err());
    }
}
