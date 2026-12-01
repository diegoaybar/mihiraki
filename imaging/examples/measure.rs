use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use mihiraki_core::source::{parallelism, Source};
use mihiraki_core::{Compression, PageFormat, Settings};
use mihiraki_imaging::{compare, Optimizer};

#[derive(Default)]
struct Totals {
    pages: usize,
    original_bytes: u64,
    optimized_bytes: u64,
    ssim: f64,
    psnr: f64,
    millis: u64,
}

fn main() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let input = PathBuf::from(
        args.next()
            .ok_or("usage: measure <book> [every-nth-page]")?,
    );
    let step: usize = args
        .next()
        .map_or(Ok(1), |n| n.parse())
        .map_err(|_| "step must be a number")?;

    let mut source = Source::open(&input).map_err(|error| error.to_string())?;
    let names: Vec<String> = source
        .images()
        .iter()
        .step_by(step.max(1))
        .cloned()
        .collect();
    let pages: Vec<(String, Vec<u8>)> = names
        .into_iter()
        .map(|name| source.read(&name).map(|bytes| (name, bytes)))
        .collect::<Result<_, _>>()
        .map_err(|error| error.to_string())?;

    println!("{} pages of {}", pages.len(), input.display());
    println!("format compression     original   optimized  ssim    psnr     ms/page");
    for format in PageFormat::ALL {
        for compression in Compression::ALL {
            let optimizer = Optimizer::new(&Settings {
                page_format: format,
                compression,
                ..Settings::default()
            });
            let totals = Mutex::new(Totals::default());
            let next = AtomicUsize::new(0);
            std::thread::scope(|scope| {
                for _ in 0..parallelism() {
                    scope.spawn(|| loop {
                        let index = next.fetch_add(1, Ordering::Relaxed);
                        let Some((name, bytes)) = pages.get(index) else {
                            break;
                        };
                        let Ok(result) = compare(&optimizer, name, bytes.clone()) else {
                            continue;
                        };
                        let mut totals = totals.lock().unwrap_or_else(|poison| poison.into_inner());
                        totals.pages += 1;
                        totals.original_bytes += result.original_bytes;
                        totals.optimized_bytes += result.optimized.len() as u64;
                        totals.ssim += result.ssim;
                        totals.psnr += result.psnr.min(99.0);
                        totals.millis += result.millis;
                    });
                }
            });
            let totals = totals
                .into_inner()
                .unwrap_or_else(|poison| poison.into_inner());
            let pages = totals.pages.max(1) as f64;
            println!(
                "{:<6} {:<13} {:>8.1} MB {:>8.1} MB  {:.4}  {:>5.1} dB  {:>6.0}",
                format.name(),
                compression.name(),
                totals.original_bytes as f64 / 1e6,
                totals.optimized_bytes as f64 / 1e6,
                totals.ssim / pages,
                totals.psnr / pages,
                totals.millis as f64 / pages,
            );
        }
    }
    Ok(())
}
