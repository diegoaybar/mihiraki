use std::panic::{catch_unwind, AssertUnwindSafe};

use avif_serialize::constants::MatrixCoefficients as AvifMatrix;
use avif_serialize::Aviffy;
use rav1e::prelude::*;

use crate::pixels::Pixels;

const NEUTRAL_CHROMA: u16 = 512;
const SPEED: u8 = 6;

pub struct Encoded {
    pub bytes: Vec<u8>,
    pub luma: Pixels,
}

fn to_ten(value: u8) -> u16 {
    (u16::from(value) << 2) | (u16::from(value) >> 6)
}

fn to_eight(value: u16) -> u8 {
    ((u32::from(value.min(1023)) * 255 + 511) / 1023) as u8
}

struct Planes {
    luma: Vec<u16>,
    blue: Vec<u16>,
    red: Vec<u16>,
    chroma_width: usize,
}

fn planes(image: &Pixels) -> Planes {
    let (width, height) = (image.width, image.height);
    let (chroma_width, chroma_height) = (width.div_ceil(2), height.div_ceil(2));
    if image.channels == 1 {
        return Planes {
            luma: image.data.iter().map(|&value| to_ten(value)).collect(),
            blue: vec![NEUTRAL_CHROMA; chroma_width * chroma_height],
            red: vec![NEUTRAL_CHROMA; chroma_width * chroma_height],
            chroma_width,
        };
    }
    let scale = 1023.0 / 255.0;
    let mut luma = Vec::with_capacity(width * height);
    let mut blue_full = Vec::with_capacity(width * height);
    let mut red_full = Vec::with_capacity(width * height);
    for pixel in image.data.chunks_exact(3) {
        let (r, g, b) = (
            f32::from(pixel[0]) * scale,
            f32::from(pixel[1]) * scale,
            f32::from(pixel[2]) * scale,
        );
        let y = 0.299 * r + 0.587 * g + 0.114 * b;
        luma.push(y.round().clamp(0.0, 1023.0) as u16);
        blue_full.push((b - y) / 1.772 + 512.0);
        red_full.push((r - y) / 1.402 + 512.0);
    }
    let subsample = |full: &[f32]| -> Vec<u16> {
        let mut plane = Vec::with_capacity(chroma_width * chroma_height);
        for row in 0..chroma_height {
            for column in 0..chroma_width {
                let (mut sum, mut count) = (0.0, 0.0);
                for y in row * 2..(row * 2 + 2).min(height) {
                    for x in column * 2..(column * 2 + 2).min(width) {
                        sum += full[y * width + x];
                        count += 1.0;
                    }
                }
                plane.push((sum / count).round().clamp(0.0, 1023.0) as u16);
            }
        }
        plane
    };
    Planes {
        blue: subsample(&blue_full),
        red: subsample(&red_full),
        luma,
        chroma_width,
    }
}

fn native_bytes(plane: &[u16]) -> Vec<u8> {
    plane.iter().flat_map(|value| value.to_ne_bytes()).collect()
}

fn speed_settings() -> SpeedSettings {
    let mut settings = SpeedSettings::from_preset(SPEED);
    settings.multiref = false;
    settings.rdo_lookahead_frames = 1;
    settings.scene_detection_mode = SceneDetectionSpeed::None;
    settings.motion.include_near_mvs = false;
    settings.motion.use_satd_subpel = false;
    settings.partition.partition_range =
        PartitionRange::new(BlockSize::BLOCK_8X8, BlockSize::BLOCK_16X16);
    settings.partition.encode_bottomup = false;
    settings.prediction.prediction_modes = PredictionModesSetting::Simple;
    settings.prediction.fine_directional_intra = true;
    settings.transform.rdo_tx_decision = false;
    settings.transform.reduced_tx_set = false;
    settings.transform.enable_inter_tx_split = false;
    settings.transform.tx_domain_rate = false;
    settings.sgr_complexity = SGRComplexityLevel::Reduced;
    settings.fast_deblock = false;
    settings.cdef = false;
    settings.lrf = false;
    settings
}

fn encode_frame(image: &Pixels, quantizer: u8) -> Result<Encoded, String> {
    let (width, height) = (image.width, image.height);
    let config = Config::new()
        .with_encoder_config(EncoderConfig {
            width,
            height,
            bit_depth: 10,
            chroma_sampling: ChromaSampling::Cs420,
            pixel_range: PixelRange::Full,
            color_description: Some(ColorDescription {
                color_primaries: ColorPrimaries::BT709,
                transfer_characteristics: TransferCharacteristics::SRGB,
                matrix_coefficients: MatrixCoefficients::BT601,
            }),
            still_picture: true,
            quantizer: usize::from(quantizer),
            min_quantizer: quantizer,
            tune: Tune::Psychovisual,
            speed_settings: speed_settings(),
            ..Default::default()
        })
        .with_threads(1);
    let mut context: Context<u16> = config.new_context().map_err(|error| error.to_string())?;
    let planes = planes(image);
    let mut frame = context.new_frame();
    frame.planes[0].copy_from_raw_u8(&native_bytes(&planes.luma), width * 2, 2);
    frame.planes[1].copy_from_raw_u8(&native_bytes(&planes.blue), planes.chroma_width * 2, 2);
    frame.planes[2].copy_from_raw_u8(&native_bytes(&planes.red), planes.chroma_width * 2, 2);
    context
        .send_frame(frame)
        .map_err(|error| error.to_string())?;
    context.flush();

    let mut av1 = Vec::new();
    let mut reconstruction = None;
    loop {
        match context.receive_packet() {
            Ok(mut packet) => {
                av1.append(&mut packet.data);
                if packet.rec.is_some() {
                    reconstruction = packet.rec;
                }
            }
            Err(EncoderStatus::Encoded) => continue,
            Err(EncoderStatus::LimitReached) => break,
            Err(error) => return Err(error.to_string()),
        }
    }
    let reconstruction = reconstruction.ok_or("the AV1 encoder returned no picture")?;
    let luma = reconstruction.planes[0]
        .rows_iter()
        .take(height)
        .flat_map(|row| row[..width].iter().map(|&value| to_eight(value)))
        .collect();

    let mut container = Aviffy::new();
    container
        .set_full_color_range(true)
        .set_chroma_subsampling((true, true))
        .set_matrix_coefficients(AvifMatrix::Bt601);
    Ok(Encoded {
        bytes: container.to_vec(&av1, None, width as u32, height as u32, 10),
        luma: Pixels::new(width, height, 1, luma),
    })
}

pub fn encode(image: &Pixels, quantizer: u8) -> Result<Encoded, String> {
    match catch_unwind(AssertUnwindSafe(|| encode_frame(image, quantizer))) {
        Ok(result) => result,
        Err(_) => Err("AV1 encoder error".to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mihiraki_core::image_info::{probe, ImageFormat};

    fn pattern(width: usize, height: usize, channels: usize) -> Pixels {
        let data = (0..width * height)
            .flat_map(|i| {
                let (x, y) = (i % width, i / width);
                let v = if (x / 6 + y / 4) % 3 == 0 { 20 } else { 235 };
                std::iter::repeat_n(v, channels)
            })
            .collect();
        Pixels::new(width, height, channels, data)
    }

    #[test]
    fn gray_pages_encode_to_a_readable_avif() {
        let image = pattern(97, 131, 1);
        let encoded = encode(&image, 134).unwrap();
        let info = probe(&encoded.bytes).unwrap();
        assert_eq!(
            (info.format, info.width, info.height),
            (ImageFormat::Avif, 97, 131)
        );
        assert_eq!((encoded.luma.width, encoded.luma.height), (97, 131));
        let worst_mean = image
            .data
            .iter()
            .zip(&encoded.luma.data)
            .map(|(a, b)| (*a as i32 - *b as i32).unsigned_abs() as u64)
            .sum::<u64>()
            / image.data.len() as u64;
        assert!(worst_mean <= 12, "mean difference {worst_mean}");
    }

    #[test]
    fn color_pages_keep_their_luma() {
        let mut image = pattern(64, 48, 3);
        for pixel in image.data.chunks_exact_mut(3) {
            pixel[0] = pixel[0].saturating_add(10);
        }
        let encoded = encode(&image, 134).unwrap();
        assert_eq!(probe(&encoded.bytes).unwrap().format, ImageFormat::Avif);
        let expected = crate::enhance::to_gray(&image);
        let mean = expected
            .data
            .iter()
            .zip(&encoded.luma.data)
            .map(|(a, b)| (*a as i32 - *b as i32).unsigned_abs() as u64)
            .sum::<u64>()
            / expected.data.len() as u64;
        assert!(mean <= 12, "mean difference {mean}");
    }

    #[test]
    fn ten_bit_round_trip_is_exact() {
        for value in 0..=255u8 {
            assert_eq!(to_eight(to_ten(value)), value);
        }
    }
}
