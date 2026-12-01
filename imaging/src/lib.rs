mod codec;
mod compare;
mod enhance;
mod pixels;
mod png;
mod resize;
mod webp;

use mihiraki_core::image_info::{jpeg_details, jpeg_is_complete, ImageFormat, ImageInfo};
use mihiraki_core::process::{Page, PageProcessor};
use mihiraki_core::{ImageMode, Result, Settings};

pub use compare::{compare, Comparison};
pub use pixels::Pixels;

const SHARPEN_BELOW_SCALE: f64 = 0.8;
const SHARPEN_SIGMA: f32 = 0.6;
const SHARPEN_AMOUNT: f32 = 0.45;
const SHARPEN_THRESHOLD: f32 = 2.0;

const DENOISE_RADIUS: usize = 2;
const DENOISE_EPS: f32 = 16.0;

pub struct Optimizer {
    mode: ImageMode,
    quality: u8,
    denoise: bool,
    thorough: bool,
}

fn decode_scale(height: u32, target: u32) -> u8 {
    (1..=8u8)
        .find(|&eighths| (height as u64 * eighths as u64).div_ceil(8) >= target as u64)
        .unwrap_or(8)
}

impl Optimizer {
    pub fn new(settings: &Settings) -> Self {
        Optimizer {
            mode: settings.image_mode,
            quality: settings.compression.jpeg_quality(),
            denoise: settings.denoise,
            thorough: settings.extra_compression,
        }
    }

    fn keep(page: Page, note: impl Into<String>) -> Page {
        Page {
            note: Some(note.into()),
            ..page
        }
    }
}

fn decode_page(
    bytes: &[u8],
    info: &ImageInfo,
    target_height: Option<u32>,
) -> std::result::Result<Pixels, String> {
    match info.format {
        ImageFormat::Jpeg => {
            let scale = target_height.map_or(8, |target| decode_scale(info.height, target));
            codec::decode(bytes, scale)
        }
        ImageFormat::Png => png::decode(bytes),
        ImageFormat::Webp => webp::decode(bytes),
        ImageFormat::Gif => Err("GIF pages are kept as they are".into()),
    }
}

impl Optimizer {
    fn should_process(
        &self,
        page: &Page,
        target_height: u32,
    ) -> std::result::Result<(), &'static str> {
        match page.info.format {
            ImageFormat::Gif => Err(""),
            ImageFormat::Png | ImageFormat::Webp => Ok(()),
            ImageFormat::Jpeg => {
                let needs_resize = page.info.height > target_height;
                let source_quality = jpeg_details(&page.bytes)
                    .and_then(|details| details.quality)
                    .unwrap_or(100);
                if !needs_resize && source_quality <= self.quality {
                    Err("")
                } else if !jpeg_is_complete(&page.bytes) {
                    Err("kept original (the file looks truncated)")
                } else {
                    Ok(())
                }
            }
        }
    }
}

impl PageProcessor for Optimizer {
    fn process(&self, page: Page) -> Result<Page> {
        let Some(max_height) = self.mode.target_height(page.info.height) else {
            return Ok(page);
        };
        if let Err(note) = self.should_process(&page, max_height) {
            return Ok(if note.is_empty() {
                page
            } else {
                Self::keep(page, note)
            });
        }
        let needs_resize = page.info.height > max_height;
        let mut image = match decode_page(&page.bytes, &page.info, None) {
            Ok(image) => image,
            Err(error) => return Ok(Self::keep(page, format!("kept original ({error})"))),
        };
        if enhance::is_neutral_color(&image) {
            image = enhance::to_gray(&image);
        }
        if self.denoise {
            enhance::denoise(&mut image, DENOISE_RADIUS, DENOISE_EPS);
        }
        if let Some((black, white)) = enhance::levels_needed(&image) {
            enhance::apply_levels(&mut image, black, white);
        }
        let (width, height) = resize::fit_height(image.width, image.height, max_height as usize);
        if height != image.height {
            let scale = height as f64 / page.info.height as f64;
            image = resize::resize(&image, width, height);
            if scale < SHARPEN_BELOW_SCALE {
                enhance::sharpen(&mut image, SHARPEN_SIGMA, SHARPEN_AMOUNT, SHARPEN_THRESHOLD);
            }
        }

        let bytes = match codec::encode(&image, self.quality, self.thorough) {
            Ok(bytes) => bytes,
            Err(error) => return Ok(Self::keep(page, format!("kept original ({error})"))),
        };
        if !needs_resize && bytes.len() >= page.bytes.len() {
            return Ok(page);
        }
        Ok(Page {
            name: page.name,
            bytes,
            info: ImageInfo {
                format: ImageFormat::Jpeg,
                width: image.width as u32,
                height: image.height as u32,
            },
            note: None,
        })
    }
}

pub fn thumbnail_jpeg(bytes: &[u8], max_height: usize) -> std::result::Result<Vec<u8>, String> {
    let image = thumbnail(bytes, max_height)?;
    codec::encode(&image, 80, false)
}

pub fn thumbnail(bytes: &[u8], max_height: usize) -> std::result::Result<Pixels, String> {
    let info = mihiraki_core::image_info::probe(bytes).ok_or("not an image")?;
    let image = decode_page(bytes, &info, Some(max_height as u32))?;
    let (width, height) = resize::fit_height(image.width, image.height, max_height);
    Ok(if height == image.height {
        image
    } else {
        resize::resize(&image, width, height)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use mihiraki_core::Compression;

    fn optimizer(mode: ImageMode) -> Optimizer {
        Optimizer::new(&Settings {
            image_mode: mode,
            compression: Compression::Balanced,
            ..Settings::default()
        })
    }

    fn page_with(width: usize, height: usize, channels: usize, quality: u8) -> Page {
        let data: Vec<u8> = (0..width * height)
            .flat_map(|i| {
                let (x, y) = (i % width, i / width);
                let v = if (x / 7 + y / 5) % 3 == 0 { 30 } else { 230 };
                std::iter::repeat_n(v, channels)
            })
            .collect();
        let bytes =
            codec::encode(&Pixels::new(width, height, channels, data), quality, true).unwrap();
        let info = mihiraki_core::image_info::probe(&bytes).unwrap();
        Page {
            name: "page.jpg".into(),
            bytes,
            info,
            note: None,
        }
    }

    #[test]
    fn pages_are_scaled_by_the_mode_percent() {
        let optimizer = optimizer(ImageMode::Scale60);
        let page = optimizer.process(page_with(300, 2400, 1, 95)).unwrap();
        assert_eq!(page.info.height, 1440);
        assert_eq!(page.info.width, 180);
        assert_eq!(jpeg_details(&page.bytes).unwrap().components, 1);
    }

    #[test]
    fn small_low_quality_pages_are_left_alone() {
        let original = page_with(400, 600, 1, 80);
        let bytes = original.bytes.clone();
        let page = optimizer(ImageMode::Scale80).process(original).unwrap();
        assert_eq!(page.bytes, bytes);
    }

    #[test]
    fn gray_pages_saved_as_color_become_single_channel() {
        let page = optimizer(ImageMode::Scale80)
            .process(page_with(200, 3000, 3, 97))
            .unwrap();
        assert_eq!(jpeg_details(&page.bytes).unwrap().components, 1);
    }

    #[test]
    fn original_mode_changes_nothing() {
        let original = page_with(200, 3000, 3, 97);
        let bytes = original.bytes.clone();
        assert_eq!(
            optimizer(ImageMode::Original)
                .process(original)
                .unwrap()
                .bytes,
            bytes
        );
    }

    #[test]
    fn undecodable_jpegs_are_kept_with_a_note() {
        let mut page = page_with(100, 3000, 1, 97);
        page.bytes.truncate(200);
        let original = page.bytes.clone();
        let page = optimizer(ImageMode::Scale80).process(page).unwrap();
        assert_eq!(page.bytes, original);
        assert!(page.note.unwrap().starts_with("kept original"));
    }

    #[test]
    fn decode_scale_never_undershoots_the_target() {
        assert_eq!(decode_scale(3056, 2752), 8);
        assert_eq!(decode_scale(3713, 2752), 6);
        assert_eq!(decode_scale(3712, 1856), 4);
        assert_eq!(decode_scale(3056, 1856), 5);
        for height in [1857u32, 2000, 3000, 4999, 8000] {
            let eighths = decode_scale(height, 1856) as u32;
            assert!((height * eighths).div_ceil(8) >= 1856);
        }
    }

    #[test]
    fn thumbnails_fit_the_requested_height() {
        let page = page_with(300, 2400, 1, 90);
        let thumb = thumbnail(&page.bytes, 200).unwrap();
        assert_eq!(thumb.height, 200);
    }
}
