use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use futures_channel::mpsc::UnboundedSender;
use mihiraki_anilist::{exact_match, to_metadata, AniList, Manga, SearchResult};
use mihiraki_core::check::check_epub;
use mihiraki_core::source::Source;
use mihiraki_core::{
    book_name, convert, detect_in, open_in_apple_books, unique_output_path, ConvertRequest,
    Metadata, Settings,
};
use mihiraki_imaging::Optimizer;

use crate::books::{BookId, ChapterMark, Stats, Status};
use crate::pages;
use crate::preview::{self, PreviewData};
use crate::update::{self, Release};

const PROGRESS_INTERVAL: Duration = Duration::from_millis(100);

pub struct DetectInfo {
    pub metadata: Metadata,
    pub page_count: usize,
    pub input_bytes: u64,
    pub chapters: Vec<ChapterMark>,
}

pub enum Event {
    Detected(BookId, Result<DetectInfo, String>),
    Searched(BookId, Result<Vec<SearchResult>, String>),
    Chosen(BookId, Result<(String, Option<String>, Metadata), String>),
    Unmatched(BookId),
    Previewed(BookId, Result<PreviewData, String>),
    Started(BookId),
    Progress(usize, usize),
    Finished(BookId, Status),
    BatchDone {
        converted: usize,
        failed: usize,
        stopped: bool,
    },
    UpdateFound(Release),
    UpdateInstalled(Result<PathBuf, String>),
}

pub struct ConvertJob {
    pub id: BookId,
    pub input: PathBuf,
    pub overrides: Metadata,
}

pub struct ConvertOptions {
    pub settings: Settings,
    pub output_folder: Option<PathBuf>,
    pub add_to_books: bool,
}

#[derive(Clone)]
pub struct Tasks {
    sender: UnboundedSender<Event>,
}

impl Tasks {
    pub fn new(sender: UnboundedSender<Event>) -> Self {
        Tasks { sender }
    }

    fn spawn(&self, work: impl FnOnce() -> Event + Send + 'static) {
        let sender = self.sender.clone();
        thread::spawn(move || {
            let _ = sender.unbounded_send(work());
        });
    }

    pub fn detect(&self, id: BookId, input: PathBuf) {
        self.spawn(move || Event::Detected(id, detect_book(id, &input)));
    }

    pub fn search(&self, id: BookId, text: String) {
        self.spawn(move || {
            Event::Searched(
                id,
                AniList::new()
                    .search(&text)
                    .map_err(|error| error.to_string()),
            )
        });
    }

    pub fn choose(&self, id: BookId, anilist_id: u64, prefer_english: bool) {
        self.spawn(move || chosen(id, AniList::new().manga(anilist_id), prefer_english));
    }

    pub fn match_series(&self, id: BookId, text: String, prefer_english: bool) {
        self.spawn(move || {
            let anilist = AniList::new();
            match anilist.search(&text) {
                Ok(results) => match exact_match(&results, &text) {
                    Some(result) => chosen(id, anilist.manga(result.id), prefer_english),
                    None if results.is_empty() => Event::Unmatched(id),
                    None => Event::Searched(id, Ok(results)),
                },
                Err(_) => Event::Unmatched(id),
            }
        });
    }

    pub fn check_for_update(&self) {
        let sender = self.sender.clone();
        thread::spawn(move || {
            if let Ok(Some(release)) = update::check() {
                let _ = sender.unbounded_send(Event::UpdateFound(release));
            }
        });
    }

    pub fn install_update(&self, release: Release) {
        self.spawn(move || Event::UpdateInstalled(update::install(&release)));
    }

    pub fn preview(&self, id: BookId, input: PathBuf) {
        self.spawn(move || Event::Previewed(id, preview::build(id, &input)));
    }

    pub fn convert(&self, jobs: Vec<ConvertJob>, options: ConvertOptions, cancel: Arc<AtomicBool>) {
        let sender = self.sender.clone();
        thread::spawn(move || {
            let send = |event| {
                let _ = sender.unbounded_send(event);
            };
            let settings = &options.settings;
            let optimizer = Optimizer::new(settings);
            let (mut converted, mut failed) = (0, 0);
            for job in jobs {
                if cancel.load(Ordering::Relaxed) {
                    break;
                }
                send(Event::Started(job.id));
                let folder = options
                    .output_folder
                    .clone()
                    .or_else(|| job.input.parent().map(PathBuf::from))
                    .unwrap_or_default();
                let status = match std::fs::create_dir_all(&folder) {
                    Err(error) => {
                        Status::Failed(format!("cannot create {}: {error}", folder.display()))
                    }
                    Ok(()) => {
                        let output = unique_output_path(&folder, &book_name(&job.input));
                        let request = ConvertRequest {
                            input: &job.input,
                            output: &output,
                            settings,
                            overrides: &job.overrides,
                            processor: &optimizer,
                            cancel: &cancel,
                        };
                        let mut last = Instant::now() - PROGRESS_INTERVAL;
                        let result = convert(&request, &mut |done, total| {
                            if done == total || last.elapsed() >= PROGRESS_INTERVAL {
                                last = Instant::now();
                                send(Event::Progress(done, total));
                            }
                        });
                        finished_status(result, options.add_to_books)
                    }
                };
                match status {
                    Status::Done { .. } => converted += 1,
                    Status::Failed(_) => failed += 1,
                    Status::Waiting | Status::Converting => {}
                }
                send(Event::Finished(job.id, status));
            }
            send(Event::BatchDone {
                converted,
                failed,
                stopped: cancel.load(Ordering::Relaxed),
            });
        });
    }
}

fn chosen(id: BookId, manga: mihiraki_core::Result<Manga>, prefer_english: bool) -> Event {
    let result = manga.map(|manga| {
        (
            manga.titles.preferred(prefer_english),
            manga.site_url.clone(),
            to_metadata(&manga, prefer_english),
        )
    });
    Event::Chosen(id, result.map_err(|error| error.to_string()))
}

fn detect_book(id: BookId, input: &Path) -> Result<DetectInfo, String> {
    let mut source = Source::open(input).map_err(|error| error.to_string())?;
    let detected = detect_in(&mut source, input).map_err(|error| error.to_string())?;
    let mut chapters: Vec<ChapterMark> = Vec::new();
    let mut last: Option<&Option<String>> = None;
    for (image, label) in detected.chapter_labels.iter().enumerate() {
        if last != Some(label) {
            if let Some(text) = label {
                chapters.push(ChapterMark {
                    label: text.clone(),
                    image,
                });
            }
            last = Some(label);
        }
    }
    let input_bytes = folder_or_file_size(input);
    let page_count = detected.image_names.len();
    pages::register(id, source, detected.image_names);
    Ok(DetectInfo {
        metadata: detected.metadata,
        page_count,
        input_bytes,
        chapters,
    })
}

fn folder_or_file_size(path: &Path) -> u64 {
    let Ok(metadata) = std::fs::metadata(path) else {
        return 0;
    };
    if metadata.is_file() {
        return metadata.len();
    }
    std::fs::read_dir(path)
        .map(|entries| {
            entries
                .flatten()
                .map(|entry| folder_or_file_size(&entry.path()))
                .sum()
        })
        .unwrap_or(0)
}

fn finished_status(
    result: mihiraki_core::Result<mihiraki_core::Summary>,
    add_to_books: bool,
) -> Status {
    let summary = match result {
        Ok(summary) => summary,
        Err(mihiraki_core::Error::Cancelled) => return Status::Waiting,
        Err(error) => return Status::Failed(error.to_string()),
    };
    let (check, ok) = match check_epub(&summary.output) {
        Ok(report) => (report.summary(), report.is_ok()),
        Err(error) => (format!("could not check the EPUB: {error}"), false),
    };
    if add_to_books && ok {
        let _ = open_in_apple_books(&summary.output);
    }
    Status::Done {
        stats: Stats {
            input_bytes: summary.input_bytes,
            output_bytes: summary.output_bytes,
            pages: summary.pages,
            double_pages: summary.double_pages,
            blank_pages: summary.blank_pages,
            chapters: summary.chapters,
            check,
            kept_pages: summary.notes.len(),
            skipped_pages: summary.skipped.len(),
        },
        output: summary.output,
        ok,
    }
}
