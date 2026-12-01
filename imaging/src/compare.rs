use std::time::Instant;

use mihiraki_core::image_info::{probe, ImageFormat};
use mihiraki_core::process::Page;

use crate::{decode_page, enhance, resize, Optimizer, Pixels};

const WINDOW: usize = 8;

#[derive(Clone, Debug, PartialEq)]
pub struct Comparison {
    pub optimized: Vec<u8>,
    pub optimized_format: ImageFormat,
    pub original_bytes: u64,
    pub original_size: (u32, u32),
    pub optimized_size: (u32, u32),
    pub ssim: f64,
    pub psnr: f64,
    pub millis: u64,
}

fn reference_luma(image: Pixels) -> Pixels {
    let tone_mapped = image.channels == 1 || enhance::is_neutral_color(&image);
    let mut gray = if image.channels == 3 {
        enhance::to_gray(&image)
    } else {
        image
    };
    if let Some((black, white)) = tone_mapped.then(|| enhance::levels_needed(&gray)).flatten() {
        enhance::apply_levels(&mut gray, black, white);
    }
    gray
}

fn luma(image: Pixels) -> Pixels {
    if image.channels == 3 {
        enhance::to_gray(&image)
    } else {
        image
    }
}

pub fn psnr(a: &[u8], b: &[u8]) -> f64 {
    let error: f64 = a
        .iter()
        .zip(b)
        .map(|(&x, &y)| (x as f64 - y as f64).powi(2))
        .sum::<f64>()
        / a.len().max(1) as f64;
    if error == 0.0 {
        f64::INFINITY
    } else {
        10.0 * (255.0f64.powi(2) / error).log10()
    }
}

pub fn ssim(a: &Pixels, b: &Pixels) -> f64 {
    let (c1, c2) = ((0.01f64 * 255.0).powi(2), (0.03f64 * 255.0).powi(2));
    let (mut total, mut windows) = (0.0, 0usize);
    for top in (0..a.height.saturating_sub(WINDOW - 1)).step_by(WINDOW) {
        for left in (0..a.width.saturating_sub(WINDOW - 1)).step_by(WINDOW) {
            let (mut sa, mut sb, mut saa, mut sbb, mut sab) = (0.0, 0.0, 0.0, 0.0, 0.0);
            for y in top..top + WINDOW {
                let row = y * a.width + left;
                for (&x, &z) in a.data[row..row + WINDOW]
                    .iter()
                    .zip(&b.data[row..row + WINDOW])
                {
                    let (x, z) = (x as f64, z as f64);
                    sa += x;
                    sb += z;
                    saa += x * x;
                    sbb += z * z;
                    sab += x * z;
                }
            }
            let n = (WINDOW * WINDOW) as f64;
            let (ma, mb) = (sa / n, sb / n);
            let (va, vb, cov) = (saa / n - ma * ma, sbb / n - mb * mb, sab / n - ma * mb);
            total += ((2.0 * ma * mb + c1) * (2.0 * cov + c2))
                / ((ma * ma + mb * mb + c1) * (va + vb + c2));
            windows += 1;
        }
    }
    if windows == 0 {
        1.0
    } else {
        total / windows as f64
    }
}

pub fn compare(optimizer: &Optimizer, name: &str, bytes: Vec<u8>) -> Result<Comparison, String> {
    let info = probe(&bytes).ok_or("not an image")?;
    let original_bytes = bytes.len() as u64;
    let started = Instant::now();
    let optimized = optimizer
        .optimize(Page {
            name: name.to_string(),
            bytes: bytes.clone(),
            info,
            note: None,
        })
        .map_err(|error| error.to_string())?;
    let page = optimized.page;
    let millis = started.elapsed().as_millis() as u64;
    let unchanged = page.bytes == bytes;
    let (ssim, psnr) = if unchanged {
        (1.0, f64::INFINITY)
    } else {
        let optimized = match optimized.luma {
            Some(reconstruction) => reconstruction,
            None => luma(decode_page(&page.bytes, &page.info, None)?),
        };
        let mut original = reference_luma(decode_page(&bytes, &info, None)?);
        if (original.width, original.height) != (optimized.width, optimized.height) {
            original = resize::resize(&original, optimized.width, optimized.height);
        }
        (
            ssim(&original, &optimized),
            psnr(&original.data, &optimized.data),
        )
    };
    Ok(Comparison {
        optimized_format: page.info.format,
        optimized_size: (page.info.width, page.info.height),
        optimized: page.bytes,
        original_bytes,
        original_size: (info.width, info.height),
        ssim,
        psnr,
        millis,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identical_images_score_perfectly() {
        let image = Pixels::new(16, 16, 1, (0..=255).collect());
        assert!((ssim(&image, &image) - 1.0).abs() < 1e-9);
        assert!(psnr(&image.data, &image.data).is_infinite());
    }

    #[test]
    fn noise_lowers_both_scores() {
        let clean = Pixels::new(16, 16, 1, (0..=255).collect());
        let noisy = Pixels::new(
            16,
            16,
            1,
            clean
                .data
                .iter()
                .enumerate()
                .map(|(i, &v)| v.wrapping_add((i % 7) as u8 * 6))
                .collect(),
        );
        assert!(ssim(&clean, &noisy) < 0.99);
        let score = psnr(&clean.data, &noisy.data);
        assert!(score.is_finite() && score < 40.0);
    }
}
