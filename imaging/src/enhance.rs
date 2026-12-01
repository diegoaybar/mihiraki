use crate::pixels::Pixels;

const NEUTRAL_TOLERANCE: i32 = 8;

pub fn is_neutral_color(image: &Pixels) -> bool {
    if image.channels != 3 {
        return false;
    }
    let pixels = image.data.chunks_exact(3);
    let total = pixels.len().max(1);
    let colorful = pixels
        .filter(|p| {
            let (r, g, b) = (p[0] as i32, p[1] as i32, p[2] as i32);
            (r - g).abs().max((g - b).abs()).max((r - b).abs()) > NEUTRAL_TOLERANCE
        })
        .count();
    colorful * 1000 <= total
}

pub fn to_gray(image: &Pixels) -> Pixels {
    let data = image
        .data
        .chunks_exact(3)
        .map(|p| ((p[0] as u32 * 299 + p[1] as u32 * 587 + p[2] as u32 * 114 + 500) / 1000) as u8)
        .collect();
    Pixels::new(image.width, image.height, 1, data)
}

fn percentile(histogram: &[u64; 256], total: u64, fraction: f64) -> u8 {
    let target = (total as f64 * fraction).ceil() as u64;
    let mut seen = 0;
    for (value, &count) in histogram.iter().enumerate() {
        seen += count;
        if seen >= target.max(1) {
            return value as u8;
        }
    }
    255
}

pub fn levels_needed(gray: &Pixels) -> Option<(u8, u8)> {
    if gray.channels != 1 {
        return None;
    }
    let mut histogram = [0u64; 256];
    for &value in &gray.data {
        histogram[value as usize] += 1;
    }
    let total = gray.data.len() as u64;
    let black = percentile(&histogram, total, 0.005);
    let white = percentile(&histogram, total, 0.995);
    let faded = white < 235 || black > 20;
    (faded && white.saturating_sub(black) > 100).then_some((black, white))
}

pub fn apply_levels(gray: &mut Pixels, black: u8, white: u8) {
    let range = (white - black) as f32;
    let table: Vec<u8> = (0..=255u8)
        .map(|v| {
            (((v.saturating_sub(black)) as f32 / range) * 255.0)
                .round()
                .clamp(0.0, 255.0) as u8
        })
        .collect();
    gray.data.iter_mut().for_each(|v| *v = table[*v as usize]);
}

fn gaussian_kernel(sigma: f32) -> Vec<f32> {
    let radius = (sigma * 3.0).ceil() as i32;
    let mut kernel: Vec<f32> = (-radius..=radius)
        .map(|x| (-(x * x) as f32 / (2.0 * sigma * sigma)).exp())
        .collect();
    let total: f32 = kernel.iter().sum();
    kernel.iter_mut().for_each(|k| *k /= total);
    kernel
}

fn blur_row<const C: usize>(row: &[u8], kernel: &[f32], out: &mut [f32]) {
    let width = row.len() / C;
    let radius = kernel.len() / 2;
    for x in 0..width {
        let mut sum = [0f32; C];
        if x >= radius && x + radius < width {
            let pixels = &row[(x - radius) * C..(x + radius + 1) * C];
            for (pixel, &weight) in pixels.chunks_exact(C).zip(kernel) {
                for c in 0..C {
                    sum[c] += pixel[c] as f32 * weight;
                }
            }
        } else {
            for (k, &weight) in kernel.iter().enumerate() {
                let sx = (x + k).saturating_sub(radius).min(width - 1);
                for c in 0..C {
                    sum[c] += row[sx * C + c] as f32 * weight;
                }
            }
        }
        out[x * C..(x + 1) * C].copy_from_slice(&sum);
    }
}

pub fn sharpen(image: &mut Pixels, sigma: f32, amount: f32, threshold: f32) {
    match image.channels {
        1 => sharpen_channels::<1>(image, sigma, amount, threshold),
        3 => sharpen_channels::<3>(image, sigma, amount, threshold),
        other => unreachable!("{other}-channel images are never decoded"),
    }
}

fn sharpen_channels<const C: usize>(image: &mut Pixels, sigma: f32, amount: f32, threshold: f32) {
    let kernel = gaussian_kernel(sigma);
    let radius = kernel.len() / 2;
    let stride = image.width * C;
    let height = image.height;
    let mut ring = vec![vec![0f32; stride]; kernel.len()];
    let mut blurred_up_to = 0;
    let mut soft = vec![0f32; stride];
    for y in 0..height {
        while blurred_up_to <= (y + radius).min(height - 1) {
            let row = &image.data[blurred_up_to * stride..(blurred_up_to + 1) * stride];
            blur_row::<C>(row, &kernel, &mut ring[blurred_up_to % kernel.len()]);
            blurred_up_to += 1;
        }
        soft.fill(0.0);
        for (k, &weight) in kernel.iter().enumerate() {
            let sy = (y + k).saturating_sub(radius).min(height - 1);
            for (total, &value) in soft.iter_mut().zip(&ring[sy % kernel.len()]) {
                *total += value * weight;
            }
        }
        let row = &mut image.data[y * stride..(y + 1) * stride];
        for (value, &soft) in row.iter_mut().zip(&soft) {
            let detail = *value as f32 - soft;
            if detail.abs() > threshold {
                *value = (*value as f32 + amount * detail + 0.5).clamp(0.0, 255.0) as u8;
            }
        }
    }
}

fn box_row(source: impl Fn(usize) -> f32, width: usize, radius: usize, out: &mut [f32]) {
    for (x, slot) in out.iter_mut().enumerate().take(width) {
        let mut sum = 0.0;
        for k in 0..=2 * radius {
            sum += source((x + k).saturating_sub(radius).min(width - 1));
        }
        *slot = sum;
    }
}

fn column_sum(ring: &[Vec<f32>], rows: impl Iterator<Item = usize>, x: usize) -> f32 {
    let size = ring.len();
    rows.map(|row| ring[row % size][x]).sum()
}

pub fn denoise(image: &mut Pixels, radius: usize, eps: f32) {
    if image.channels != 1 || image.width == 0 || image.height == 0 {
        return;
    }
    let (width, height) = (image.width, image.height);
    let size = 2 * radius + 1;
    let area = (size * size) as f32;
    let window = |y: usize| (0..size).map(move |k| (y + k).saturating_sub(radius).min(height - 1));
    let ring = || vec![vec![0f32; width]; size];
    let (mut sums, mut squares, mut a_sums, mut b_sums) = (ring(), ring(), ring(), ring());
    let (mut a_row, mut b_row) = (vec![0f32; width], vec![0f32; width]);
    let (mut summed, mut solved) = (0, 0);

    for y in 0..height {
        while solved <= (y + radius).min(height - 1) {
            while summed <= (solved + radius).min(height - 1) {
                let row = &image.data[summed * width..(summed + 1) * width];
                box_row(|x| row[x] as f32, width, radius, &mut sums[summed % size]);
                box_row(
                    |x| (row[x] as f32).powi(2),
                    width,
                    radius,
                    &mut squares[summed % size],
                );
                summed += 1;
            }
            for x in 0..width {
                let mean = column_sum(&sums, window(solved), x) / area;
                let variance =
                    (column_sum(&squares, window(solved), x) / area - mean * mean).max(0.0);
                let a = variance / (variance + eps);
                a_row[x] = a;
                b_row[x] = mean - a * mean;
            }
            box_row(|x| a_row[x], width, radius, &mut a_sums[solved % size]);
            box_row(|x| b_row[x], width, radius, &mut b_sums[solved % size]);
            solved += 1;
        }
        let row = &mut image.data[y * width..(y + 1) * width];
        for (x, pixel) in row.iter_mut().enumerate() {
            let a = column_sum(&a_sums, window(y), x) / area;
            let b = column_sum(&b_sums, window(y), x) / area;
            *pixel = (a * *pixel as f32 + b + 0.5).clamp(0.0, 255.0) as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_gray_pages_saved_as_color() {
        let gray: Vec<u8> = (0..100u8)
            .flat_map(|v| [v, v.saturating_add(2), v])
            .collect();
        assert!(is_neutral_color(&Pixels::new(10, 10, 3, gray)));
        let red: Vec<u8> = (0..100u8).flat_map(|_| [220, 30, 30]).collect();
        assert!(!is_neutral_color(&Pixels::new(10, 10, 3, red)));
    }

    #[test]
    fn clean_pages_need_no_levels() {
        let mut data = vec![255u8; 1000];
        data[..300].fill(0);
        assert_eq!(levels_needed(&Pixels::new(100, 10, 1, data)), None);
    }

    #[test]
    fn yellowed_paper_becomes_white() {
        let mut data = vec![210u8; 1000];
        data[..300].fill(40);
        let mut page = Pixels::new(100, 10, 1, data);
        let (black, white) = levels_needed(&page).unwrap();
        apply_levels(&mut page, black, white);
        assert_eq!(page.data[999], 255);
        assert_eq!(page.data[0], 0);
    }

    #[test]
    fn sharpening_steepens_edges_and_leaves_flat_areas() {
        let mut data = vec![200u8; 20 * 20];
        for row in 0..20 {
            for column in 0..10 {
                data[row * 20 + column] = 60;
            }
        }
        let mut image = Pixels::new(20, 20, 1, data.clone());
        sharpen(&mut image, 0.6, 0.45, 2.0);
        assert_eq!(image.data[10 * 20 + 2], 60);
        assert_eq!(image.data[10 * 20 + 17], 200);
        assert!(image.data[10 * 20 + 9] < 60);
        assert!(image.data[10 * 20 + 10] > 200);
    }

    #[test]
    fn denoise_keeps_edges_and_flattens_grain() {
        let width = 40;
        let data: Vec<u8> = (0..width * 40)
            .map(|i| {
                let x = i % width;
                let grain = if (i * 7919) % 3 == 0 { 3 } else { 0 };
                if x < 20 {
                    20 + grain
                } else {
                    235 + grain
                }
            })
            .collect();
        let mut image = Pixels::new(width, 40, 1, data);
        denoise(&mut image, 2, 16.0);
        let row = &image.data[20 * width..21 * width];
        assert!(row[2..17].iter().all(|&v| (20..=24).contains(&v)));
        assert!(row[23..38].iter().all(|&v| (235..=239).contains(&v)));
        assert!(row[17] < 60 && row[22] > 200);
        let spread = |r: &[u8]| r.iter().max().unwrap() - r.iter().min().unwrap();
        assert!(spread(&row[2..17]) <= 1);
    }
}
