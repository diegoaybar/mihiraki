#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImageFormat {
    Jpeg,
    Png,
    Gif,
    Webp,
}

impl ImageFormat {
    pub fn media_type(self) -> &'static str {
        match self {
            ImageFormat::Jpeg => "image/jpeg",
            ImageFormat::Png => "image/png",
            ImageFormat::Gif => "image/gif",
            ImageFormat::Webp => "image/webp",
        }
    }

    pub fn extension(self) -> &'static str {
        match self {
            ImageFormat::Jpeg => "jpg",
            ImageFormat::Png => "png",
            ImageFormat::Gif => "gif",
            ImageFormat::Webp => "webp",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ImageInfo {
    pub format: ImageFormat,
    pub width: u32,
    pub height: u32,
}

impl ImageInfo {
    pub fn is_double_page(&self) -> bool {
        self.width as u64 * 100 >= self.height as u64 * 115
    }
}

fn be16(data: &[u8], offset: usize) -> Option<u32> {
    data.get(offset..offset + 2)
        .map(|b| u16::from_be_bytes([b[0], b[1]]) as u32)
}

fn le16(data: &[u8], offset: usize) -> Option<u32> {
    data.get(offset..offset + 2)
        .map(|b| u16::from_le_bytes([b[0], b[1]]) as u32)
}

fn le24(data: &[u8], offset: usize) -> Option<u32> {
    data.get(offset..offset + 3)
        .map(|b| b[0] as u32 | (b[1] as u32) << 8 | (b[2] as u32) << 16)
}

fn be32(data: &[u8], offset: usize) -> Option<u32> {
    data.get(offset..offset + 4)
        .map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
}

fn sized(format: ImageFormat, width: u32, height: u32) -> Option<ImageInfo> {
    (width > 0 && height > 0).then_some(ImageInfo {
        format,
        width,
        height,
    })
}

pub fn probe(data: &[u8]) -> Option<ImageInfo> {
    if data.starts_with(&[0xFF, 0xD8]) {
        probe_jpeg(data)
    } else if data.starts_with(b"\x89PNG\r\n\x1a\n") && data.get(12..16) == Some(b"IHDR") {
        sized(ImageFormat::Png, be32(data, 16)?, be32(data, 20)?)
    } else if data.starts_with(b"GIF87a") || data.starts_with(b"GIF89a") {
        sized(ImageFormat::Gif, le16(data, 6)?, le16(data, 8)?)
    } else if data.starts_with(b"RIFF") && data.get(8..12) == Some(b"WEBP") {
        probe_webp(data)
    } else {
        None
    }
}

fn probe_jpeg(data: &[u8]) -> Option<ImageInfo> {
    let mut position = 2;
    loop {
        while *data.get(position)? != 0xFF {
            position += 1;
        }
        while *data.get(position)? == 0xFF {
            position += 1;
        }
        let marker = *data.get(position)?;
        position += 1;
        match marker {
            0xD8 | 0x01 | 0xD0..=0xD7 => continue,
            0xD9 | 0xDA => return None,
            _ => {}
        }
        let length = be16(data, position)? as usize;
        let is_frame = matches!(marker, 0xC0..=0xCF) && !matches!(marker, 0xC4 | 0xC8 | 0xCC);
        if is_frame {
            return sized(
                ImageFormat::Jpeg,
                be16(data, position + 5)?,
                be16(data, position + 3)?,
            );
        }
        position += length;
    }
}

fn probe_webp(data: &[u8]) -> Option<ImageInfo> {
    match data.get(12..16)? {
        b"VP8 " => sized(
            ImageFormat::Webp,
            le16(data, 26)? & 0x3FFF,
            le16(data, 28)? & 0x3FFF,
        ),
        b"VP8L" => {
            let bits = data.get(21..25)?;
            let width = 1 + (bits[0] as u32 | (bits[1] as u32 & 0x3F) << 8);
            let height =
                1 + (bits[1] as u32 >> 6 | (bits[2] as u32) << 2 | (bits[3] as u32 & 0x0F) << 10);
            sized(ImageFormat::Webp, width, height)
        }
        b"VP8X" => sized(ImageFormat::Webp, 1 + le24(data, 24)?, 1 + le24(data, 27)?),
        _ => None,
    }
}

const STANDARD_LUMA: [u16; 64] = [
    16, 11, 10, 16, 24, 40, 51, 61, 12, 12, 14, 19, 26, 58, 60, 55, 14, 13, 16, 24, 40, 57, 69, 56,
    14, 17, 22, 29, 51, 87, 80, 62, 18, 22, 37, 56, 68, 109, 103, 77, 24, 35, 55, 64, 81, 104, 113,
    92, 49, 64, 78, 87, 103, 121, 120, 101, 72, 92, 95, 98, 112, 100, 103, 99,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct JpegDetails {
    pub quality: Option<u8>,
    pub components: u8,
    pub progressive: bool,
}

pub fn jpeg_details(data: &[u8]) -> Option<JpegDetails> {
    if !data.starts_with(&[0xFF, 0xD8]) {
        return None;
    }
    let mut quality = None;
    let mut position = 2;
    loop {
        while *data.get(position)? != 0xFF {
            position += 1;
        }
        while *data.get(position)? == 0xFF {
            position += 1;
        }
        let marker = *data.get(position)?;
        position += 1;
        if matches!(marker, 0xD8 | 0x01 | 0xD0..=0xD7) {
            continue;
        }
        if matches!(marker, 0xD9 | 0xDA) {
            return None;
        }
        let length = be16(data, position)? as usize;
        let segment = data.get(position + 2..position + length)?;
        if marker == 0xDB {
            quality = quality.or_else(|| luma_quality(segment));
        }
        let is_frame = matches!(marker, 0xC0..=0xCF) && !matches!(marker, 0xC4 | 0xC8 | 0xCC);
        if is_frame {
            return Some(JpegDetails {
                quality,
                components: *segment.get(5)?,
                progressive: matches!(marker, 0xC2 | 0xC6 | 0xCA | 0xCE),
            });
        }
        position += length;
    }
}

pub fn jpeg_is_complete(data: &[u8]) -> bool {
    let tail = &data[data.len().saturating_sub(4096)..];
    tail.windows(2).any(|pair| pair == [0xFF, 0xD9])
}

fn luma_quality(segment: &[u8]) -> Option<u8> {
    let mut offset = 0;
    while offset < segment.len() {
        let precision_and_id = segment[offset];
        let sixteen_bit = precision_and_id >> 4 != 0;
        let id = precision_and_id & 0x0F;
        let size = if sixteen_bit { 128 } else { 64 };
        let table = segment.get(offset + 1..offset + 1 + size)?;
        if id == 0 {
            let values: Vec<u32> = if sixteen_bit {
                table
                    .chunks_exact(2)
                    .map(|pair| u16::from_be_bytes([pair[0], pair[1]]) as u32)
                    .collect()
            } else {
                table.iter().map(|&v| v as u32).collect()
            };
            let total: u32 = values.iter().sum();
            let standard: u32 = STANDARD_LUMA.iter().map(|&v| v as u32).sum();
            let scale = 100.0 * total as f64 / standard as f64;
            let quality = if scale <= 100.0 {
                (200.0 - scale) / 2.0
            } else {
                5000.0 / scale
            };
            return Some(quality.round().clamp(1.0, 100.0) as u8);
        }
        offset += 1 + size;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_png_size() {
        let mut data = b"\x89PNG\r\n\x1a\n\x00\x00\x00\x0dIHDR".to_vec();
        data.extend_from_slice(&1200u32.to_be_bytes());
        data.extend_from_slice(&1800u32.to_be_bytes());
        assert_eq!(
            probe(&data),
            Some(ImageInfo {
                format: ImageFormat::Png,
                width: 1200,
                height: 1800
            })
        );
    }

    #[test]
    fn reads_jpeg_size_after_app_segments() {
        let data = [
            0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x04, 0x4A, 0x46, 0xFF, 0xC2, 0x00, 0x0B, 0x08, 0x07,
            0x08, 0x0A, 0x00, 0x01, 0x01, 0x11, 0x00,
        ];
        let info = probe(&data).unwrap();
        assert_eq!((info.width, info.height), (2560, 1800));
        assert!(info.is_double_page());
    }

    fn jpeg_with_quality(quality: u32, components: u8) -> Vec<u8> {
        let scale = if quality < 50 {
            5000 / quality
        } else {
            200 - 2 * quality
        };
        let mut data = vec![0xFF, 0xD8, 0xFF, 0xDB, 0x00, 0x43, 0x00];
        data.extend(
            STANDARD_LUMA
                .iter()
                .map(|&v| ((v as u32 * scale + 50) / 100).clamp(1, 255) as u8),
        );
        data.extend_from_slice(&[
            0xFF,
            0xC2,
            0x00,
            0x08 + 3 * components,
            0x08,
            0x0B,
            0xF0,
            0x08,
            0x80,
            components,
        ]);
        data.extend(std::iter::repeat_n(0u8, 3 * components as usize));
        data
    }

    #[test]
    fn estimates_jpeg_quality_and_channels() {
        for quality in [50, 75, 85, 90, 92, 95] {
            let details = jpeg_details(&jpeg_with_quality(quality, 1)).unwrap();
            let estimate = details.quality.unwrap() as i32;
            assert!(
                (estimate - quality as i32).abs() <= 2,
                "quality {quality} estimated as {estimate}"
            );
            assert_eq!(details.components, 1);
            assert!(details.progressive);
        }
        assert_eq!(
            jpeg_details(&jpeg_with_quality(85, 3)).unwrap().components,
            3
        );
    }

    #[test]
    fn notices_truncated_jpegs() {
        let mut data = jpeg_with_quality(90, 1);
        assert!(!jpeg_is_complete(&data));
        data.extend_from_slice(&[0x12, 0x34, 0xFF, 0xD9]);
        assert!(jpeg_is_complete(&data));
    }

    #[test]
    fn rejects_unknown_data() {
        assert_eq!(probe(b"not an image"), None);
    }
}
