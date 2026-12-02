use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Write;
use std::panic::{self, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Mutex};
use std::thread;

use crate::comicinfo;
use crate::epub::{Chapter, EpubBook, EpubImage, Writer};
use crate::error::{Error, Result};
use crate::image_info::{probe, ImageInfo};
use crate::metadata::{Metadata, Role};
use crate::names;
use crate::plan::{plan_pages, LayoutOptions, PlannedPage};
use crate::process::{Page, PageProcessor};
use crate::settings::Settings;
use crate::source::{parallelism, RawPage, Source};

pub struct Detected {
    pub metadata: Metadata,
    pub image_names: Vec<String>,
    pub chapter_labels: Vec<Option<String>>,
}

pub struct ConvertRequest<'a> {
    pub input: &'a Path,
    pub output: &'a Path,
    pub settings: &'a Settings,
    pub overrides: &'a Metadata,
    pub processor: &'a dyn PageProcessor,
    pub cancel: &'a AtomicBool,
}

pub struct Summary {
    pub output: PathBuf,
    pub title: String,
    pub metadata: Metadata,
    pub pages: usize,
    pub double_pages: usize,
    pub blank_pages: usize,
    pub chapters: usize,
    pub skipped: Vec<String>,
    pub notes: Vec<String>,
    pub input_bytes: u64,
    pub output_bytes: u64,
}

pub fn book_name(input: &Path) -> String {
    let name = if input.is_dir() {
        input.file_name()
    } else {
        input.file_stem()
    };
    name.map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "Comic".to_string())
}

pub fn unique_output_path(directory: &Path, name: &str) -> PathBuf {
    let mut candidate = directory.join(format!("{name}.epub"));
    let mut counter = 2;
    while candidate.exists() {
        candidate = directory.join(format!("{name} ({counter}).epub"));
        counter += 1;
    }
    candidate
}

pub fn open_in_apple_books(path: &Path) -> Result<()> {
    let status = std::process::Command::new("open")
        .arg("-a")
        .arg("Books")
        .arg(path)
        .status()?;
    if status.success() {
        Ok(())
    } else {
        Err(Error::new(format!(
            "Apple Books could not open {}",
            path.display()
        )))
    }
}

pub fn human_size(bytes: u64) -> String {
    let megabytes = bytes as f64 / (1024.0 * 1024.0);
    if megabytes >= 100.0 {
        format!("{megabytes:.0} MB")
    } else {
        format!("{megabytes:.1} MB")
    }
}

fn stem_of(relative: &str) -> String {
    let file = relative.rsplit('/').next().unwrap_or(relative);
    match file.rfind('.') {
        Some(dot) if dot > 0 => file[..dot].to_string(),
        _ => file.to_string(),
    }
}

fn outline_chapters(outline: &[(String, usize)], pages: usize) -> Vec<(usize, String)> {
    if outline.len() < 2 || outline.len() * 2 > pages {
        return Vec::new();
    }
    outline
        .iter()
        .map(|(title, page)| (*page, title.clone()))
        .collect()
}

fn labels_from_marks(marks: &[(usize, String)], pages: usize) -> Vec<Option<String>> {
    let mut sorted = marks.to_vec();
    sorted.sort_by_key(|(page, _)| *page);
    let mut labels = vec![None; pages];
    for (index, (start, label)) in sorted.iter().enumerate() {
        let end = sorted
            .get(index + 1)
            .map_or(pages, |(next, _)| *next)
            .min(pages);
        for slot in labels.iter_mut().take(end).skip(*start) {
            *slot = Some(label.clone());
        }
    }
    labels
}

fn folder_label(relative: &str) -> Option<String> {
    let folder = relative.rfind('/').map(|slash| &relative[..slash])?;
    folder
        .rsplit('/')
        .next()
        .filter(|label| !label.is_empty())
        .map(String::from)
}

pub fn detect(input: &Path) -> Result<Detected> {
    let mut source = Source::open(input)?;
    detect_in(&mut source, input)
}

pub fn detect_in(source: &mut Source, input: &Path) -> Result<Detected> {
    detect_named(source, &book_name(input), input.parent())
}

pub fn detect_named(source: &mut Source, name: &str, folder: Option<&Path>) -> Result<Detected> {
    let image_names = source.images().to_vec();
    if image_names.is_empty() {
        return Err(Error::NoImages);
    }
    let stems: Vec<String> = image_names.iter().map(|name| stem_of(name)).collect();
    let analysis = names::analyze_pages(&stems);
    let archive = names::parse_book_name(name, folder);

    let comic_info = source.comic_info()?;
    let mut metadata = comic_info
        .as_deref()
        .map(comicinfo::parse)
        .unwrap_or_default();
    if metadata.creators.is_empty() {
        if let Some(author) = source.document_author() {
            metadata.add_creator(author, Role::Author);
        }
    }
    metadata.merge_missing(&Metadata {
        title: source.document_title().map(String::from),
        series: archive.series,
        volume: archive.volume.map(|volume| volume.to_string()),
        date: archive.year.map(|year| year.to_string()),
        publisher: analysis.publisher.clone(),
        ..Metadata::default()
    });

    let marks = comic_info
        .as_deref()
        .map(comicinfo::bookmarks)
        .filter(|marks| !marks.is_empty())
        .unwrap_or_else(|| outline_chapters(source.outline(), image_names.len()));
    let chapter_labels = if !marks.is_empty() {
        labels_from_marks(&marks, image_names.len())
    } else if analysis.chapter_labels.iter().any(Option::is_some) {
        analysis.chapter_labels
    } else {
        let folders: Vec<Option<String>> =
            image_names.iter().map(|name| folder_label(name)).collect();
        let distinct: BTreeSet<&Option<String>> = folders.iter().collect();
        if distinct.len() > 1 {
            folders
        } else {
            vec![None; image_names.len()]
        }
    };
    Ok(Detected {
        metadata,
        image_names,
        chapter_labels,
    })
}

fn chapters_for(pages: &[PlannedPage], labels: &[Option<String>], title: &str) -> Vec<Chapter> {
    let mut chapters: Vec<Chapter> = Vec::new();
    let mut last: Option<&Option<String>> = None;
    for (index, page) in pages.iter().enumerate() {
        if page.is_blank() {
            continue;
        }
        let label = &labels[page.image];
        if last != Some(label) {
            chapters.push(Chapter {
                label: label.clone().unwrap_or_else(|| title.to_string()),
                page_index: index,
            });
            last = Some(label);
        }
    }
    if chapters.len() == 1 {
        chapters[0].label = title.to_string();
    }
    chapters
}

struct Processed {
    index: usize,
    input_bytes: u64,
    result: Result<Option<Page>>,
}

fn process_page(
    processor: &dyn PageProcessor,
    name: String,
    bytes: Vec<u8>,
) -> Result<Option<Page>> {
    let Some(info) = probe(&bytes) else {
        return Ok(None);
    };
    let page_name = name.clone();
    processor
        .process(Page {
            name,
            bytes,
            info,
            note: None,
        })
        .map(Some)
        .map_err(|error| match error {
            Error::Image { .. } => error,
            other => Error::image(page_name, other.to_string()),
        })
}

fn for_each_processed(
    source: &mut Source,
    names: &[String],
    processor: &dyn PageProcessor,
    cancel: &AtomicBool,
    mut consume: impl FnMut(usize, u64, Option<Page>) -> Result<()>,
) -> Result<()> {
    let workers = parallelism().min(names.len()).max(1);
    if workers == 1 {
        return process_in_order(source, names, processor, cancel, consume);
    }
    let window = workers * 3;
    let (job_tx, job_rx) = mpsc::sync_channel::<(usize, RawPage)>(workers);
    let job_rx = Mutex::new(job_rx);
    let (done_tx, done_rx) = mpsc::channel::<Processed>();
    let (slot_tx, slot_rx) = mpsc::sync_channel::<()>(window);
    for _ in 0..window {
        slot_tx
            .send(())
            .expect("slot channel has room for the whole window");
    }

    thread::scope(|scope| {
        let reader_done = done_tx.clone();
        scope.spawn(move || {
            for (index, name) in names.iter().enumerate() {
                if slot_rx.recv().is_err() || cancel.load(Ordering::Relaxed) {
                    return;
                }
                match source.read_raw(name) {
                    Ok(raw) => {
                        if job_tx.send((index, raw)).is_err() {
                            return;
                        }
                    }
                    Err(error) => {
                        let _ = reader_done.send(Processed {
                            index,
                            input_bytes: 0,
                            result: Err(error),
                        });
                        return;
                    }
                }
            }
        });
        for _ in 0..workers {
            let done = done_tx.clone();
            let jobs = &job_rx;
            scope.spawn(move || loop {
                let job = jobs.lock().map(|queue| queue.recv());
                let Ok(Ok((index, raw))) = job else {
                    return;
                };
                let outcome = panic::catch_unwind(AssertUnwindSafe(|| {
                    let bytes = raw.decode()?;
                    let input_bytes = bytes.len() as u64;
                    Ok((
                        input_bytes,
                        process_page(processor, names[index].clone(), bytes)?,
                    ))
                }));
                let processed = match outcome {
                    Ok(Ok((input_bytes, page))) => Processed {
                        index,
                        input_bytes,
                        result: Ok(page),
                    },
                    Ok(Err(error)) => Processed {
                        index,
                        input_bytes: 0,
                        result: Err(error),
                    },
                    Err(_) => Processed {
                        index,
                        input_bytes: 0,
                        result: Err(Error::image(
                            names[index].clone(),
                            "page processing crashed",
                        )),
                    },
                };
                if done.send(processed).is_err() {
                    return;
                }
            });
        }
        drop(done_tx);

        let mut pending: BTreeMap<usize, Processed> = BTreeMap::new();
        let mut next = 0;
        while next < names.len() {
            if cancel.load(Ordering::Relaxed) {
                return Err(Error::Cancelled);
            }
            let Ok(processed) = done_rx.recv() else {
                return Err(Error::new("page workers stopped unexpectedly"));
            };
            pending.insert(processed.index, processed);
            while let Some(processed) = pending.remove(&next) {
                consume(next, processed.input_bytes, processed.result?)?;
                next += 1;
                let _ = slot_tx.send(());
            }
        }
        Ok(())
    })
}

fn process_in_order(
    source: &mut Source,
    names: &[String],
    processor: &dyn PageProcessor,
    cancel: &AtomicBool,
    mut consume: impl FnMut(usize, u64, Option<Page>) -> Result<()>,
) -> Result<()> {
    for (index, name) in names.iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            return Err(Error::Cancelled);
        }
        let bytes = source.read_raw(name)?.decode()?;
        let input_bytes = bytes.len() as u64;
        consume(
            index,
            input_bytes,
            process_page(processor, name.clone(), bytes)?,
        )?;
    }
    Ok(())
}

pub fn convert(
    request: &ConvertRequest,
    progress: &mut dyn FnMut(usize, usize),
) -> Result<Summary> {
    let partial = request.output.with_extension("epub.part");
    match write_book(request, &partial, progress) {
        Ok(mut summary) => {
            fs::rename(&partial, request.output)
                .map_err(|error| Error::from(error).at(request.output))?;
            summary.output = request.output.to_path_buf();
            summary.output_bytes = fs::metadata(request.output).map(|m| m.len()).unwrap_or(0);
            Ok(summary)
        }
        Err(error) => {
            let _ = fs::remove_file(&partial);
            Err(error)
        }
    }
}

fn write_book(
    request: &ConvertRequest,
    destination: &Path,
    progress: &mut dyn FnMut(usize, usize),
) -> Result<Summary> {
    let source = Source::open(request.input)?;
    let book = BookRequest {
        name: &book_name(request.input),
        folder: request.input.parent(),
        settings: request.settings,
        overrides: request.overrides,
        processor: request.processor,
        cancel: request.cancel,
    };
    let (mut summary, _) = write_epub(source, &book, Writer::create(destination)?, progress)?;
    summary.output = destination.to_path_buf();
    Ok(summary)
}

pub struct BookRequest<'a> {
    pub name: &'a str,
    pub folder: Option<&'a Path>,
    pub settings: &'a Settings,
    pub overrides: &'a Metadata,
    pub processor: &'a dyn PageProcessor,
    pub cancel: &'a AtomicBool,
}

pub fn write_epub<W: Write>(
    mut source: Source,
    request: &BookRequest,
    mut writer: Writer<W>,
    progress: &mut dyn FnMut(usize, usize),
) -> Result<(Summary, W)> {
    let detected = detect_named(&mut source, request.name, request.folder)?;
    let mut metadata = request.overrides.clone();
    metadata.merge_missing(&detected.metadata);

    let settings = request.settings;
    let right_to_left = settings.direction.resolve(metadata.right_to_left);
    let title = metadata.display_title(request.name);
    let language = metadata
        .language
        .clone()
        .unwrap_or_else(|| settings.language.clone());

    let mut images: Vec<EpubImage> = Vec::new();
    let mut labels: Vec<Option<String>> = Vec::new();
    let mut skipped = Vec::new();
    let mut notes = Vec::new();
    let mut input_bytes = 0u64;
    let total = detected.image_names.len();
    let mut done = 0;
    progress(done, total);

    for_each_processed(
        &mut source,
        &detected.image_names,
        request.processor,
        request.cancel,
        |index, page_input_bytes, page| {
            let name = &detected.image_names[index];
            done += 1;
            progress(done, total);
            input_bytes += page_input_bytes;
            let Some(page) = page else {
                skipped.push(name.clone());
                return Ok(());
            };
            if let Some(note) = &page.note {
                notes.push(format!("{}: {note}", stem_of(name)));
            }
            let id = format!("img{:04}", images.len() + 1);
            let href = format!("images/{id}.{}", page.info.format.extension());
            writer.add_image(&href, &page.bytes)?;
            images.push(EpubImage {
                id,
                href,
                name: stem_of(name),
                info: page.info,
            });
            labels.push(detected.chapter_labels[index].clone());
            Ok(())
        },
    )?;
    if images.is_empty() {
        return Err(Error::NoImages);
    }

    let infos: Vec<ImageInfo> = images.iter().map(|image| image.info).collect();
    let layout = LayoutOptions {
        right_to_left,
        spreads: settings.spreads,
        cover_page: settings.cover_page,
    };
    let pages = plan_pages(&infos, &layout);
    let chapters = chapters_for(&pages, &labels, &title);
    let identifier = metadata.identifier(&format!("{title}|{}", images.len()));
    let output = writer.finish(&EpubBook {
        title: &title,
        language: &language,
        identifier: &identifier,
        metadata: &metadata,
        right_to_left,
        show_spine: settings.show_spine,
        images: &images,
        pages: &pages,
        chapters: &chapters,
    })?;

    let summary = Summary {
        output: PathBuf::new(),
        title,
        double_pages: infos.iter().filter(|info| info.is_double_page()).count(),
        blank_pages: pages.iter().filter(|page| page.is_blank()).count(),
        chapters: chapters.len(),
        pages: pages.len(),
        metadata,
        skipped,
        notes,
        input_bytes,
        output_bytes: 0,
    };
    Ok((summary, output))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::PageKind;

    #[test]
    fn chapters_start_at_each_new_label() {
        let pages: Vec<PlannedPage> = (0..4)
            .map(|image| PlannedPage {
                image,
                kind: PageKind::Full,
            })
            .collect();
        let labels = vec![
            Some("Chapter 1".to_string()),
            Some("Chapter 1".to_string()),
            Some("Chapter 2".to_string()),
            None,
        ];
        let chapters = chapters_for(&pages, &labels, "Book");
        let found: Vec<(&str, usize)> = chapters
            .iter()
            .map(|c| (c.label.as_str(), c.page_index))
            .collect();
        assert_eq!(found, vec![("Chapter 1", 0), ("Chapter 2", 2), ("Book", 3)]);
    }

    #[test]
    fn a_single_chapter_is_named_after_the_book() {
        let pages = vec![PlannedPage {
            image: 0,
            kind: PageKind::Full,
        }];
        let chapters = chapters_for(&pages, &[None], "Made in Abyss Vol. 02");
        assert_eq!(chapters[0].label, "Made in Abyss Vol. 02");
    }

    fn png_header(width: u32, height: u32) -> Vec<u8> {
        let mut bytes = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
        bytes.extend_from_slice(&width.to_be_bytes());
        bytes.extend_from_slice(&height.to_be_bytes());
        bytes.extend_from_slice(&[8, 0, 0, 0, 0, 0, 0, 0, 0]);
        bytes
    }

    fn comic_in_memory() -> Vec<u8> {
        let mut zip = crate::zip::ZipWriter::new(Vec::new(), 0, 0x21);
        zip.add_stored("p001.png", &png_header(800, 1200)).unwrap();
        zip.add_stored("p002.png", &png_header(800, 1200)).unwrap();
        zip.add_stored("p003.png", &png_header(1600, 1200)).unwrap();
        zip.add_stored("p004.png", &png_header(800, 1200)).unwrap();
        zip.finish().unwrap()
    }

    #[test]
    fn books_convert_from_memory_to_memory() {
        let source = Source::from_input(
            "Dorohedoro v01.cbz",
            Box::new(std::io::Cursor::new(comic_in_memory())),
        )
        .unwrap();
        let cancel = AtomicBool::new(false);
        let request = BookRequest {
            name: "Dorohedoro v01",
            folder: None,
            settings: &Settings::default(),
            overrides: &Metadata::default(),
            processor: &crate::process::Passthrough,
            cancel: &cancel,
        };
        let mut steps = Vec::new();
        let (summary, bytes) = write_epub(
            source,
            &request,
            Writer::new(Vec::new()).unwrap(),
            &mut |done, total| steps.push((done, total)),
        )
        .unwrap();
        assert_eq!(summary.title, "Dorohedoro Vol. 01");
        assert_eq!(summary.double_pages, 1);
        assert_eq!(steps.last(), Some(&(4, 4)));
        let report = crate::check::check_input(Box::new(std::io::Cursor::new(bytes))).unwrap();
        assert_eq!(report.pages, summary.pages);
        assert_eq!(report.spreads.len(), 1);
        assert!(report.broken().is_empty());
    }

    #[test]
    fn pages_come_out_in_order_without_threads() {
        let mut source = Source::from_input(
            "book.cbz",
            Box::new(std::io::Cursor::new(comic_in_memory())),
        )
        .unwrap();
        let names = source.images().to_vec();
        let mut seen = Vec::new();
        process_in_order(
            &mut source,
            &names,
            &crate::process::Passthrough,
            &AtomicBool::new(false),
            |index, _, page| {
                seen.push((index, page.map(|page| page.info.width)));
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(
            seen,
            vec![
                (0, Some(800)),
                (1, Some(800)),
                (2, Some(1600)),
                (3, Some(800))
            ]
        );
    }

    #[test]
    fn sizes_read_naturally() {
        assert_eq!(human_size(447_000_000), "426 MB");
        assert_eq!(human_size(52_428_800), "50.0 MB");
    }

    #[test]
    fn stems_drop_folders_and_extensions() {
        assert_eq!(stem_of("Chapter 1/p001 [dig].jpg"), "p001 [dig]");
        assert_eq!(
            folder_label("Chapter 1/p001.jpg").as_deref(),
            Some("Chapter 1")
        );
        assert_eq!(folder_label("p001.jpg"), None);
    }
}
