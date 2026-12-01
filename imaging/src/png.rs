use mihiraki_core::inflate::inflate;

use crate::pixels::Pixels;

const SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";
const ADAM7: [(usize, usize, usize, usize); 7] = [
    (0, 0, 8, 8),
    (4, 0, 8, 8),
    (0, 4, 4, 8),
    (2, 0, 4, 4),
    (0, 2, 2, 4),
    (1, 0, 2, 2),
    (0, 1, 1, 2),
];

struct Header {
    width: usize,
    height: usize,
    depth: u8,
    color: u8,
    interlaced: bool,
}

impl Header {
    fn samples(&self) -> usize {
        match self.color {
            0 | 3 => 1,
            4 => 2,
            2 => 3,
            _ => 4,
        }
    }

    fn bits_per_pixel(&self) -> usize {
        self.samples() * self.depth as usize
    }

    fn row_bytes(&self, width: usize) -> usize {
        (width * self.bits_per_pixel()).div_ceil(8)
    }

    fn filter_stride(&self) -> usize {
        self.bits_per_pixel().div_ceil(8)
    }
}

fn be32(data: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(data.get(at..at + 4)?.try_into().ok()?))
}

fn paeth(a: u8, b: u8, c: u8) -> u8 {
    let p = a as i16 + b as i16 - c as i16;
    let (pa, pb, pc) = (
        (p - a as i16).abs(),
        (p - b as i16).abs(),
        (p - c as i16).abs(),
    );
    if pa <= pb && pa <= pc {
        a
    } else if pb <= pc {
        b
    } else {
        c
    }
}

fn unfilter(
    rows: &[u8],
    row_bytes: usize,
    height: usize,
    stride: usize,
) -> Result<Vec<u8>, String> {
    let mut out = vec![0u8; row_bytes * height];
    for y in 0..height {
        let line = &rows[y * (row_bytes + 1)..(y + 1) * (row_bytes + 1)];
        let (filter, line) = (line[0], &line[1..]);
        let (done, rest) = out.split_at_mut(y * row_bytes);
        let previous = if y == 0 {
            None
        } else {
            Some(&done[(y - 1) * row_bytes..])
        };
        let current = &mut rest[..row_bytes];
        for x in 0..row_bytes {
            let left = if x >= stride { current[x - stride] } else { 0 };
            let up = previous.map_or(0, |row| row[x]);
            let up_left = match previous {
                Some(row) if x >= stride => row[x - stride],
                _ => 0,
            };
            current[x] = match filter {
                0 => line[x],
                1 => line[x].wrapping_add(left),
                2 => line[x].wrapping_add(up),
                3 => line[x].wrapping_add(((left as u16 + up as u16) / 2) as u8),
                4 => line[x].wrapping_add(paeth(left, up, up_left)),
                other => return Err(format!("unknown PNG row filter {other}")),
            };
        }
    }
    Ok(out)
}

fn sample(row: &[u8], index: usize, depth: u8, palette: bool) -> u8 {
    match depth {
        8 => row[index],
        16 => row[index * 2],
        _ => {
            let per_byte = 8 / depth as usize;
            let byte = row[index / per_byte];
            let shift = 8 - depth as usize * (index % per_byte + 1);
            let value = (byte >> shift) & ((1u8 << depth) - 1);
            if palette {
                value
            } else {
                value * (255 / ((1u8 << depth) - 1))
            }
        }
    }
}

fn over_white(value: u8, alpha: u8) -> u8 {
    ((value as u32 * alpha as u32 + 255 * (255 - alpha as u32) + 127) / 255) as u8
}

struct Image<'a> {
    header: &'a Header,
    palette: &'a [u8],
    palette_alpha: &'a [u8],
    key: Option<[u16; 3]>,
}

impl Image<'_> {
    fn rgb(&self, row: &[u8], x: usize) -> [u8; 3] {
        let header = self.header;
        let depth = header.depth;
        let samples = header.samples();
        let raw16 = |i: usize| -> u16 {
            if depth == 16 {
                u16::from_be_bytes([row[i * 2], row[i * 2 + 1]])
            } else {
                sample(row, i, depth, false) as u16
            }
        };
        match header.color {
            3 => {
                let index = sample(row, x, depth, true) as usize;
                let rgb = [0, 1, 2].map(|c| *self.palette.get(index * 3 + c).unwrap_or(&0));
                let alpha = *self.palette_alpha.get(index).unwrap_or(&255);
                rgb.map(|v| over_white(v, alpha))
            }
            0 | 4 => {
                let gray = sample(row, x * samples, depth, false);
                let alpha = if header.color == 4 {
                    sample(row, x * samples + 1, depth, false)
                } else if self.key.is_some_and(|key| key[0] == raw16(x)) {
                    0
                } else {
                    255
                };
                [over_white(gray, alpha); 3]
            }
            _ => {
                let rgb = [0, 1, 2].map(|c| sample(row, x * samples + c, depth, false));
                let alpha = if header.color == 6 {
                    sample(row, x * samples + 3, depth, false)
                } else if self
                    .key
                    .is_some_and(|key| (0..3).all(|c| key[c] == raw16(x * 3 + c)))
                {
                    0
                } else {
                    255
                };
                rgb.map(|v| over_white(v, alpha))
            }
        }
    }
}

pub fn decode(data: &[u8]) -> Result<Pixels, String> {
    if !data.starts_with(SIGNATURE) {
        return Err("not a PNG".into());
    }
    let mut header = None;
    let mut palette = Vec::new();
    let mut transparency = Vec::new();
    let mut compressed = Vec::new();
    let mut at = SIGNATURE.len();
    while let Some(length) = be32(data, at) {
        let length = length as usize;
        let kind = data.get(at + 4..at + 8).ok_or("truncated PNG")?;
        let body = data.get(at + 8..at + 8 + length).ok_or("truncated PNG")?;
        match kind {
            b"IHDR" if body.len() >= 13 => {
                header = Some(Header {
                    width: be32(body, 0).ok_or("bad header")? as usize,
                    height: be32(body, 4).ok_or("bad header")? as usize,
                    depth: body[8],
                    color: body[9],
                    interlaced: body[12] == 1,
                })
            }
            b"PLTE" => palette = body.to_vec(),
            b"tRNS" => transparency = body.to_vec(),
            b"IDAT" => compressed.extend_from_slice(body),
            b"IEND" => break,
            _ => {}
        }
        at += 12 + length;
    }
    let header = header.ok_or("PNG has no header")?;
    let valid_depth = match header.color {
        0 => matches!(header.depth, 1 | 2 | 4 | 8 | 16),
        3 => matches!(header.depth, 1 | 2 | 4 | 8),
        2 | 4 | 6 => matches!(header.depth, 8 | 16),
        _ => false,
    };
    if !valid_depth || header.width == 0 || header.height == 0 {
        return Err("unsupported PNG format".into());
    }
    if header.width.saturating_mul(header.height) > 200_000_000 {
        return Err("PNG is too large".into());
    }
    if compressed.len() < 6 || compressed[0] & 0x0F != 8 || compressed[1] & 0x20 != 0 {
        return Err("PNG data is not a plain zlib stream".into());
    }

    let passes: Vec<(usize, usize, usize, usize)> = if header.interlaced {
        ADAM7.to_vec()
    } else {
        vec![(0, 0, 1, 1)]
    };
    let pass_size = |&(x0, y0, dx, dy): &(usize, usize, usize, usize)| {
        let width = header.width.saturating_sub(x0).div_ceil(dx);
        let height = header.height.saturating_sub(y0).div_ceil(dy);
        (width, height)
    };
    let expected: usize = passes
        .iter()
        .map(|pass| {
            let (width, height) = pass_size(pass);
            if width == 0 {
                0
            } else {
                height * (header.row_bytes(width) + 1)
            }
        })
        .sum();
    let raw = inflate(&compressed[2..], expected).map_err(|error| error.to_string())?;
    if raw.len() < expected {
        return Err("PNG data is truncated".into());
    }

    let key = match (header.color, transparency.len()) {
        (0, 2..) => Some([u16::from_be_bytes([transparency[0], transparency[1]]), 0, 0]),
        (2, 6..) => {
            Some([0, 2, 4].map(|i| u16::from_be_bytes([transparency[i], transparency[i + 1]])))
        }
        _ => None,
    };
    let image = Image {
        header: &header,
        palette: &palette,
        palette_alpha: if header.color == 3 {
            &transparency
        } else {
            &[]
        },
        key,
    };

    let mut rgb = vec![255u8; header.width * header.height * 3];
    let mut offset = 0;
    for pass in &passes {
        let (width, height) = pass_size(pass);
        if width == 0 || height == 0 {
            continue;
        }
        let row_bytes = header.row_bytes(width);
        let size = height * (row_bytes + 1);
        let rows = unfilter(
            &raw[offset..offset + size],
            row_bytes,
            height,
            header.filter_stride(),
        )?;
        offset += size;
        let (x0, y0, dx, dy) = *pass;
        for (y, row) in rows.chunks_exact(row_bytes).enumerate() {
            let target_y = y0 + y * dy;
            for x in 0..width {
                let target = (target_y * header.width + x0 + x * dx) * 3;
                rgb[target..target + 3].copy_from_slice(&image.rgb(row, x));
            }
        }
    }

    let gray = header.color == 0
        || header.color == 4
        || rgb.chunks_exact(3).all(|p| p[0] == p[1] && p[1] == p[2]);
    Ok(if gray {
        Pixels::new(
            header.width,
            header.height,
            1,
            rgb.chunks_exact(3).map(|p| p[0]).collect(),
        )
    } else {
        Pixels::new(header.width, header.height, 3, rgb)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> Vec<u8> {
        let path = format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
        std::fs::read(&path).unwrap_or_else(|error| panic!("{path}: {error}"))
    }

    #[test]
    fn decodes_every_color_type_depth_filter_and_interlace() {
        for name in [
            "gray1",
            "gray2",
            "gray4",
            "gray8",
            "gray16",
            "gray8_key",
            "rgb8",
            "rgb16",
            "palette4_alpha",
            "palette8",
            "gray_alpha8",
            "rgba8",
            "rgba16",
            "rgb8_interlaced",
            "palette2_interlaced",
        ] {
            let image = decode(&fixture(&format!("{name}.png"))).unwrap();
            let expected = fixture(&format!("{name}.rgb"));
            assert_eq!((image.width, image.height), (13, 11), "{name}");
            let worst = image
                .to_rgb()
                .iter()
                .zip(&expected)
                .map(|(a, b)| (*a as i32 - *b as i32).abs())
                .max()
                .unwrap();
            assert!(worst <= 1, "{name}: off by {worst}");
        }
    }

    #[test]
    fn gray_content_comes_out_single_channel() {
        assert_eq!(decode(&fixture("gray8.png")).unwrap().channels, 1);
        assert_eq!(decode(&fixture("rgb8.png")).unwrap().channels, 3);
    }

    #[test]
    fn damaged_files_are_errors() {
        let mut data = fixture("rgb8.png");
        data.truncate(60);
        assert!(decode(&data).is_err());
        assert!(decode(b"not a png").is_err());
    }
}
