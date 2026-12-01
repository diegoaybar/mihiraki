use std::path::Path;
use std::thread;

use mihiraki_core::image_info::{probe, ImageInfo};
use mihiraki_core::plan::{side_is_right, PageKind, PlannedPage};
use mihiraki_core::source::{parallelism, Source};

use crate::books::BookId;
use crate::pages;

pub struct PreviewData {
    pub book: BookId,
    pub images: Vec<ImageInfo>,
}

impl PartialEq for PreviewData {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self, other)
    }
}

pub fn data_url(mime: &str, bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(mime.len() + 13 + bytes.len().div_ceil(3) * 4);
    out.push_str("data:");
    out.push_str(mime);
    out.push_str(";base64,");
    for chunk in bytes.chunks(3) {
        let bytes = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let group = (bytes[0] as u32) << 16 | (bytes[1] as u32) << 8 | bytes[2] as u32;
        for (position, shift) in [18, 12, 6, 0].into_iter().enumerate() {
            if position <= chunk.len() {
                out.push(ALPHABET[(group >> shift & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

pub fn build(book: BookId, path: &Path) -> Result<PreviewData, String> {
    let mut source = Source::open(path).map_err(|error| error.to_string())?;
    let names = source.images().to_vec();
    let mut images = Vec::with_capacity(names.len());
    let mut kept = Vec::with_capacity(names.len());
    for batch in names.chunks(parallelism() * 4) {
        let raw = batch
            .iter()
            .map(|name| source.read_raw(name))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| error.to_string())?;
        let probed: Vec<Option<ImageInfo>> = thread::scope(|scope| {
            let workers: Vec<_> = raw
                .into_iter()
                .map(|raw| scope.spawn(move || probe(&raw.decode().ok()?)))
                .collect();
            workers
                .into_iter()
                .map(|worker| worker.join().ok().flatten())
                .collect()
        });
        for (name, info) in batch.iter().zip(probed) {
            if let Some(info) = info {
                images.push(info);
                kept.push(name.clone());
            }
        }
    }
    if images.is_empty() {
        return Err("no pages that Apple Books can show".to_string());
    }
    pages::register(book, source, kept);
    Ok(PreviewData { book, images })
}

pub fn views(page_count: usize) -> Vec<Vec<usize>> {
    let mut views = Vec::new();
    if page_count > 0 {
        views.push(vec![0]);
    }
    let mut index = 1;
    while index < page_count {
        views.push((index..(index + 2).min(page_count)).collect());
        index += 2;
    }
    views
}

#[derive(Clone, Copy, PartialEq)]
pub struct View {
    pub left: Option<usize>,
    pub right: Option<usize>,
    pub spread: bool,
}

impl View {
    pub fn pages(self) -> impl Iterator<Item = usize> {
        [self.left, self.right].into_iter().flatten()
    }
}

pub fn layout_views(pages: &[PlannedPage], right_to_left: bool) -> Vec<View> {
    views(pages.len())
        .into_iter()
        .map(|view| View {
            left: view
                .iter()
                .copied()
                .find(|&i| !side_is_right(i, right_to_left)),
            right: view
                .iter()
                .copied()
                .find(|&i| side_is_right(i, right_to_left)),
            spread: view
                .iter()
                .any(|&i| matches!(pages[i].kind, PageKind::LeftHalf | PageKind::RightHalf)),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_page_is_alone_then_pairs() {
        assert_eq!(views(5), vec![vec![0], vec![1, 2], vec![3, 4]]);
        assert_eq!(views(4), vec![vec![0], vec![1, 2], vec![3]]);
        assert!(views(0).is_empty());
    }

    #[test]
    fn data_urls_are_standard_base64() {
        assert_eq!(data_url("image/png", b"Man"), "data:image/png;base64,TWFu");
        assert_eq!(data_url("image/png", b"Ma"), "data:image/png;base64,TWE=");
        assert_eq!(data_url("image/png", b"M"), "data:image/png;base64,TQ==");
    }
}
