use std::collections::HashMap;
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;

use dioxus::desktop::wry::http::{Response, StatusCode};
use dioxus::desktop::{AssetRequest, RequestAsyncResponder};
use mihiraki_core::image_info::{probe, ImageFormat};
use mihiraki_core::source::{RawPage, Source};
use mihiraki_core::Settings;
use mihiraki_imaging::{thumbnail_jpeg, Optimizer};

use crate::books::BookId;

pub const PROTOCOL: &str = "pages";
const MAX_HEIGHT: u32 = 2400;
const KEPT_COMPARISONS: usize = 6;

#[derive(Clone, Debug, PartialEq)]
pub struct Comparison {
    pub key: String,
    pub original_bytes: u64,
    pub optimized_bytes: u64,
    pub original_size: (u32, u32),
    pub optimized_size: (u32, u32),
    pub ssim: f64,
    pub psnr: f64,
    pub millis: u64,
}

#[derive(Debug, PartialEq)]
enum Asset {
    Thumbnail(u32),
    Original,
    Optimized(String),
}

type Optimized = (BookId, usize, String, Arc<Vec<u8>>);

fn optimized() -> &'static Mutex<Vec<Optimized>> {
    static OPTIMIZED: OnceLock<Mutex<Vec<Optimized>>> = OnceLock::new();
    OPTIMIZED.get_or_init(Default::default)
}

struct Book {
    source: Mutex<Source>,
    names: Vec<String>,
}

fn library() -> &'static Mutex<HashMap<BookId, Arc<Book>>> {
    static LIBRARY: OnceLock<Mutex<HashMap<BookId, Arc<Book>>>> = OnceLock::new();
    LIBRARY.get_or_init(Default::default)
}

pub fn register(id: BookId, source: Source, names: Vec<String>) {
    let book = Arc::new(Book {
        source: Mutex::new(source),
        names,
    });
    if let Ok(mut library) = library().lock() {
        library.insert(id, book);
    }
}

pub fn forget(id: BookId) {
    if let Ok(mut library) = library().lock() {
        library.remove(&id);
    }
    if let Ok(mut cache) = optimized().lock() {
        cache.retain(|(book, ..)| *book != id);
    }
}

pub fn forget_all() {
    if let Ok(mut library) = library().lock() {
        library.clear();
    }
    if let Ok(mut cache) = optimized().lock() {
        cache.clear();
    }
}

pub fn url(book: BookId, page: usize, height: u32) -> String {
    format!("/{PROTOCOL}/{book}/{page}/{height}.jpg")
}

pub fn original_url(book: BookId, page: usize) -> String {
    format!("/{PROTOCOL}/{book}/{page}/original")
}

pub fn optimized_url(book: BookId, page: usize, key: &str) -> String {
    format!("/{PROTOCOL}/{book}/{page}/optimized-{key}")
}

pub fn settings_key(settings: &Settings) -> String {
    format!(
        "{}-{}-{}{}",
        settings.image_mode.name(),
        settings.compression.name(),
        u8::from(settings.denoise),
        u8::from(settings.extra_compression)
    )
}

fn parse(path: &str) -> Option<(BookId, usize, Asset)> {
    let mut parts = path.strip_prefix(&format!("/{PROTOCOL}/"))?.split('/');
    let book = parts.next()?.parse().ok()?;
    let page = parts.next()?.parse().ok()?;
    let last = parts.next()?;
    let asset = if last == "original" {
        Asset::Original
    } else if let Some(key) = last.strip_prefix("optimized-") {
        Asset::Optimized(key.to_string())
    } else {
        let height: u32 = last.strip_suffix(".jpg")?.parse().ok()?;
        Asset::Thumbnail(height.clamp(16, MAX_HEIGHT))
    };
    parts.next().is_none().then_some((book, page, asset))
}

fn read(book: &Book, page: usize) -> Option<RawPage> {
    let name = book.names.get(page)?;
    book.source.lock().ok()?.read_raw(name).ok()
}

fn render(book: &Book, page: usize, asset: &Asset) -> Option<Vec<u8>> {
    let bytes = read(book, page)?.decode().ok()?;
    match asset {
        Asset::Thumbnail(height) => thumbnail_jpeg(&bytes, *height as usize).ok(),
        _ => Some(bytes),
    }
}

pub fn compare(id: BookId, page: usize, settings: &Settings) -> Result<Comparison, String> {
    let book = library()
        .lock()
        .ok()
        .and_then(|library| library.get(&id).cloned())
        .ok_or("the book is no longer open")?;
    let name = book.names.get(page).ok_or("no such page")?.clone();
    let bytes = read(&book, page)
        .ok_or("cannot read the page")?
        .decode()
        .map_err(|error| error.to_string())?;
    let result = mihiraki_imaging::compare(&Optimizer::new(settings), &name, bytes)?;
    let key = settings_key(settings);
    let comparison = Comparison {
        key: key.clone(),
        original_bytes: result.original_bytes,
        optimized_bytes: result.optimized.len() as u64,
        original_size: result.original_size,
        optimized_size: result.optimized_size,
        ssim: result.ssim,
        psnr: result.psnr,
        millis: result.millis,
    };
    if let Ok(mut cache) = optimized().lock() {
        cache.retain(|(book, index, cached, _)| (*book, *index, cached) != (id, page, &key));
        if cache.len() >= KEPT_COMPARISONS {
            cache.remove(0);
        }
        cache.push((id, page, key, Arc::new(result.optimized)));
    }
    Ok(comparison)
}

fn cached(id: BookId, page: usize, key: &str) -> Option<Vec<u8>> {
    let cache = optimized().lock().ok()?;
    cache
        .iter()
        .find(|(book, index, cached, _)| (*book, *index, cached.as_str()) == (id, page, key))
        .map(|(.., bytes)| bytes.to_vec())
}

fn mime(bytes: &[u8]) -> &'static str {
    match probe(bytes).map(|info| info.format) {
        Some(ImageFormat::Png) => "image/png",
        Some(ImageFormat::Webp) => "image/webp",
        Some(ImageFormat::Gif) => "image/gif",
        Some(ImageFormat::Avif) => "image/avif",
        _ => "image/jpeg",
    }
}

fn reply(responder: RequestAsyncResponder, image: Option<Vec<u8>>) {
    let response = match image {
        Some(bytes) => Response::builder()
            .header("Content-Type", mime(&bytes))
            .header("Cache-Control", "max-age=31536000, immutable")
            .body(bytes),
        None => Response::builder()
            .status(StatusCode::NOT_FOUND)
            .body(Vec::new()),
    };
    if let Ok(response) = response {
        responder.respond(response);
    }
}

type Job = Box<dyn FnOnce() + Send>;

fn run(job: Job) {
    static POOL: OnceLock<Mutex<Sender<Job>>> = OnceLock::new();
    let pool = POOL.get_or_init(|| {
        let (sender, receiver) = mpsc::channel::<Job>();
        let receiver = Arc::new(Mutex::new(receiver));
        for _ in 0..mihiraki_core::source::parallelism() {
            let receiver = Arc::clone(&receiver);
            thread::spawn(move || loop {
                let job = receiver.lock().map(|queue| queue.recv());
                match job {
                    Ok(Ok(job)) => job(),
                    _ => return,
                }
            });
        }
        Mutex::new(sender)
    });
    if let Ok(sender) = pool.lock() {
        let _ = sender.send(job);
    }
}

pub fn serve(request: AssetRequest, responder: RequestAsyncResponder) {
    let Some((id, page, asset)) = parse(request.uri().path()) else {
        return reply(responder, None);
    };
    if let Asset::Optimized(key) = &asset {
        return reply(responder, cached(id, page, key));
    }
    let book = library()
        .lock()
        .ok()
        .and_then(|library| library.get(&id).cloned());
    let Some(book) = book else {
        return reply(responder, None);
    };
    run(Box::new(move || {
        reply(responder, render(&book, page, &asset))
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urls_round_trip() {
        assert_eq!(
            parse(&url(7, 12, 240)),
            Some((7, 12, Asset::Thumbnail(240)))
        );
        assert_eq!(
            parse("/pages/7/12/99999.jpg"),
            Some((7, 12, Asset::Thumbnail(MAX_HEIGHT)))
        );
        assert_eq!(parse(&original_url(7, 12)), Some((7, 12, Asset::Original)));
        assert_eq!(
            parse(&optimized_url(7, 12, "70-compact-0")),
            Some((7, 12, Asset::Optimized("70-compact-0".into())))
        );
        assert_eq!(parse("/pages/7/12.jpg"), None);
        assert_eq!(parse("/other/7/12/240.jpg"), None);
    }
}
