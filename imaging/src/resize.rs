use std::collections::VecDeque;
use std::f32::consts::PI;

use crate::pixels::Pixels;

const LOBES: f32 = 3.0;

fn sinc(x: f32) -> f32 {
    if x.abs() < 1e-6 {
        1.0
    } else {
        let px = PI * x;
        px.sin() / px
    }
}

fn lanczos(x: f32) -> f32 {
    if x.abs() < LOBES {
        sinc(x) * sinc(x / LOBES)
    } else {
        0.0
    }
}

struct Taps {
    start: usize,
    weights: Vec<f32>,
}

fn taps(source: usize, target: usize) -> Vec<Taps> {
    let scale = target as f32 / source as f32;
    let filter_scale = scale.min(1.0);
    let support = LOBES / filter_scale;
    (0..target)
        .map(|index| {
            let center = (index as f32 + 0.5) / scale - 0.5;
            let first = (center - support).floor().max(0.0) as usize;
            let last = ((center + support).ceil() as usize).min(source - 1);
            let mut weights: Vec<f32> = (first..=last)
                .map(|s| lanczos((s as f32 - center) * filter_scale))
                .collect();
            let total: f32 = weights.iter().sum();
            if total.abs() > 1e-6 {
                weights.iter_mut().for_each(|w| *w /= total);
            }
            Taps {
                start: first,
                weights,
            }
        })
        .collect()
}

fn filter_row<const C: usize>(source: &[u8], taps: &[Taps], target: &mut [f32]) {
    for (tap, out) in taps.iter().zip(target.chunks_exact_mut(C)) {
        let pixels = &source[tap.start * C..(tap.start + tap.weights.len()) * C];
        let mut sum = [0f32; C];
        for (pixel, &weight) in pixels.chunks_exact(C).zip(&tap.weights) {
            for channel in 0..C {
                sum[channel] += pixel[channel] as f32 * weight;
            }
        }
        out.copy_from_slice(&sum);
    }
}

pub fn resize(image: &Pixels, width: usize, height: usize) -> Pixels {
    match image.channels {
        1 => resize_channels::<1>(image, width, height),
        3 => resize_channels::<3>(image, width, height),
        other => unreachable!("{other}-channel images are never decoded"),
    }
}

fn resize_channels<const C: usize>(image: &Pixels, width: usize, height: usize) -> Pixels {
    let horizontal = taps(image.width, width);
    let vertical = taps(image.height, height);
    let source_stride = image.width * C;
    let stride = width * C;

    let mut window: VecDeque<(usize, Vec<f32>)> = VecDeque::new();
    let mut spare: Vec<Vec<f32>> = Vec::new();
    let mut sum = vec![0f32; stride];
    let mut output = vec![0u8; height * stride];

    for (tap, out) in vertical.iter().zip(output.chunks_exact_mut(stride)) {
        let end = tap.start + tap.weights.len();
        while window.front().is_some_and(|(row, _)| *row < tap.start) {
            if let Some((_, buffer)) = window.pop_front() {
                spare.push(buffer);
            }
        }
        let mut next = window.back().map_or(tap.start, |(row, _)| row + 1);
        while next < end {
            let mut buffer = spare.pop().unwrap_or_else(|| vec![0f32; stride]);
            let source = &image.data[next * source_stride..(next + 1) * source_stride];
            filter_row::<C>(source, &horizontal, &mut buffer);
            window.push_back((next, buffer));
            next += 1;
        }

        sum.fill(0.0);
        for ((_, row), &weight) in window.iter().zip(&tap.weights) {
            for (total, &value) in sum.iter_mut().zip(row) {
                *total += value * weight;
            }
        }
        for (pixel, &value) in out.iter_mut().zip(&sum) {
            *pixel = (value + 0.5).clamp(0.0, 255.0) as u8;
        }
    }
    Pixels::new(width, height, C, output)
}

pub fn fit_height(width: usize, height: usize, max_height: usize) -> (usize, usize) {
    if height <= max_height {
        return (width, height);
    }
    let new_width = ((width as f64 * max_height as f64 / height as f64).round() as usize).max(1);
    (new_width, max_height)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flat_images_stay_flat() {
        let image = Pixels::new(40, 30, 1, vec![137; 1200]);
        let small = resize(&image, 17, 13);
        assert_eq!((small.width, small.height), (17, 13));
        assert!(small.data.iter().all(|&v| v == 137));
    }

    #[test]
    fn keeps_a_hard_edge_in_the_right_place() {
        let mut data = vec![255u8; 100 * 10];
        for row in 0..10 {
            for column in 0..50 {
                data[row * 100 + column] = 0;
            }
        }
        let small = resize(&Pixels::new(100, 10, 1, data), 50, 5);
        let row = &small.data[..50];
        assert!(row[..20].iter().all(|&v| v < 10));
        assert!(row[30..].iter().all(|&v| v > 245));
    }

    #[test]
    fn color_channels_stay_separate() {
        let data: Vec<u8> = (0..16 * 16).flat_map(|_| [200u8, 40, 90]).collect();
        let small = resize(&Pixels::new(16, 16, 3, data), 8, 8);
        assert!(small.data.chunks(3).all(|p| p == [200, 40, 90]));
    }

    #[test]
    fn fits_to_height_keeping_aspect() {
        assert_eq!(fit_height(2176, 3056, 2752), (1960, 2752));
        assert_eq!(fit_height(4352, 3056, 2752), (3919, 2752));
        assert_eq!(fit_height(1000, 1500, 2752), (1000, 1500));
    }
}
