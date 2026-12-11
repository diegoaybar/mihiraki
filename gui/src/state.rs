use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use dioxus::prelude::*;
use mihiraki_core::check::check_epub;
use mihiraki_core::source::expand_inputs;

use crate::books::{Book, BookId, Lookup, Preview, Status};
use crate::i18n::text;
use crate::store::{self, Preferences};
use crate::tasks::{ConvertJob, ConvertOptions, Event, Tasks};
use crate::update::{self, Release};
use crate::{pages, platform};

pub const APP_NAME: &str = "Mihiraki";
const NOTIFY_AFTER: Duration = Duration::from_secs(10);

#[derive(Clone)]
pub struct Running {
    pub cancel: Arc<AtomicBool>,
    pub current: Option<BookId>,
    pub started: Instant,
}

impl PartialEq for Running {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.cancel, &other.cancel) && self.current == other.current
    }
}

impl Running {
    pub fn is_stopping(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }
}

#[derive(Clone, PartialEq)]
pub struct Note {
    pub text: String,
    pub good: bool,
}

#[derive(Clone, PartialEq)]
pub enum UpdateNotice {
    Hidden,
    Available(Release),
    Installing(Release),
    Failed(String),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ViewMode {
    Spread,
    Single,
    Compare,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum InspectorTab {
    Output,
    Details,
    Chapters,
}

#[derive(Clone, Copy)]
pub struct AppState {
    pub books: Signal<Vec<Book>>,
    pub selected: Signal<Option<BookId>>,
    pub preferences: Signal<Preferences>,
    pub running: Signal<Option<Running>>,
    pub progress: Signal<(usize, usize)>,
    pub notes: Signal<Vec<Note>>,
    pub last_output: Signal<Option<PathBuf>>,
    pub position: Signal<usize>,
    pub view_mode: Signal<ViewMode>,
    pub zoom: Signal<f64>,
    pub tab: Signal<InspectorTab>,
    pub update: Signal<UpdateNotice>,
    next_id: Signal<BookId>,
    tasks: Signal<Tasks>,
}

fn is_epub(path: &Path) -> bool {
    path.extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("epub"))
}

impl AppState {
    pub fn new(tasks: Tasks) -> Self {
        AppState {
            books: Signal::new(Vec::new()),
            selected: Signal::new(None),
            preferences: Signal::new(store::load()),
            running: Signal::new(None),
            progress: Signal::new((0, 0)),
            notes: Signal::new(Vec::new()),
            last_output: Signal::new(None),
            position: Signal::new(0),
            view_mode: Signal::new(ViewMode::Spread),
            zoom: Signal::new(1.0),
            tab: Signal::new(InspectorTab::Output),
            update: Signal::new(UpdateNotice::Hidden),
            next_id: Signal::new(1),
            tasks: Signal::new(tasks),
        }
    }

    pub fn tasks(&self) -> Tasks {
        self.tasks.peek().clone()
    }

    pub fn is_running(&self) -> bool {
        self.running.peek().is_some()
    }

    pub fn update_preferences(&mut self, change: impl FnOnce(&mut Preferences)) {
        let mut preferences = self.preferences.peek().clone();
        change(&mut preferences);
        if preferences == *self.preferences.peek() {
            return;
        }
        if let Err(error) = store::save(&preferences) {
            self.note(text().could_not_save_settings(&error.to_string()), false);
        }
        self.preferences.set(preferences);
    }

    pub fn is_updating(&self) -> bool {
        matches!(*self.update.peek(), UpdateNotice::Installing(_))
    }

    pub fn check_for_update(&mut self) {
        if self.preferences.peek().check_updates {
            self.tasks().check_for_update();
        }
    }

    pub fn set_check_updates(&mut self, on: bool) {
        self.update_preferences(|p| p.check_updates = on);
        if on {
            self.check_for_update();
        } else if !self.is_updating() {
            self.update.set(UpdateNotice::Hidden);
        }
    }

    pub fn install_update(&mut self) {
        let UpdateNotice::Available(release) = self.update.peek().clone() else {
            return;
        };
        if self.is_running() {
            return;
        }
        self.tasks().install_update(release.clone());
        self.update.set(UpdateNotice::Installing(release));
    }

    pub fn dismiss_update(&mut self) {
        if !self.is_updating() {
            self.update.set(UpdateNotice::Hidden);
        }
    }

    pub fn update_book(&mut self, id: BookId, change: impl FnOnce(&mut Book)) {
        if let Some(book) = self.books.write().iter_mut().find(|book| book.id == id) {
            change(book);
        }
    }

    fn note(&mut self, text: String, good: bool) {
        self.notes.write().push(Note { text, good });
    }

    pub fn add_paths(&mut self, paths: Vec<PathBuf>) {
        if self.is_running() {
            return;
        }
        let (epubs, others): (Vec<PathBuf>, Vec<PathBuf>) =
            paths.into_iter().partition(|path| is_epub(path));
        self.check_epubs(&epubs);
        let (inputs, problems) = expand_inputs(&others);
        let tasks = self.tasks();
        for input in inputs {
            if self.books.peek().iter().any(|book| book.input == input) {
                continue;
            }
            let id = *self.next_id.peek();
            self.next_id.set(id + 1);
            tasks.detect(id, input.clone());
            self.books.write().push(Book::new(id, input));
            if self.selected.peek().is_none() {
                self.selected.set(Some(id));
            }
        }
        for problem in problems {
            self.note(text().skipped(&problem), false);
        }
    }

    pub fn check_epubs(&mut self, paths: &[PathBuf]) {
        for path in paths {
            let name = path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default();
            match check_epub(path) {
                Ok(report) => self.note(text().checked(&name, &report.summary()), report.is_ok()),
                Err(error) => self.note(text().checked(&name, &error.to_string()), false),
            }
        }
    }

    pub fn select(&mut self, id: BookId) {
        if *self.selected.peek() != Some(id) {
            self.position.set(0);
            self.zoom.set(1.0);
        }
        self.selected.set(Some(id));
        self.ensure_preview(id);
    }

    fn ensure_preview(&mut self, id: BookId) {
        let ready = self
            .books
            .peek()
            .iter()
            .find(|book| book.id == id)
            .is_some_and(|book| book.detected.is_some() && book.preview == Preview::Hidden);
        if ready {
            self.preview(id);
        }
    }

    pub fn remove(&mut self, id: BookId) {
        pages::forget(id);
        self.books.write().retain(|book| book.id != id);
        if *self.selected.peek() == Some(id) {
            let first = self.books.peek().first().map(|book| book.id);
            match first {
                Some(first) => self.select(first),
                None => self.selected.set(None),
            }
        }
    }

    pub fn clear(&mut self) {
        pages::forget_all();
        self.books.write().clear();
        self.notes.write().clear();
        self.selected.set(None);
    }

    pub fn search(&mut self, id: BookId) {
        let Some(text) = self.book_search_text(id) else {
            return;
        };
        self.tasks().search(id, text);
        self.update_book(id, |book| book.lookup = Lookup::Searching);
    }

    fn match_series(&mut self, id: BookId) {
        let Some(text) = self.book_search_text(id) else {
            return;
        };
        let prefer_english = self.preferences.peek().prefer_english;
        self.tasks().match_series(id, text, prefer_english);
        self.update_book(id, |book| book.lookup = Lookup::Searching);
    }

    fn book_search_text(&self, id: BookId) -> Option<String> {
        self.books
            .peek()
            .iter()
            .find(|book| book.id == id)
            .map(Book::search_text)
    }

    pub fn choose(&mut self, id: BookId, anilist_id: u64) {
        let prefer_english = self.preferences.peek().prefer_english;
        self.tasks().choose(id, anilist_id, prefer_english);
        self.update_book(id, |book| book.lookup = Lookup::Loading);
    }

    pub fn preview(&mut self, id: BookId) {
        let Some(input) = self
            .books
            .peek()
            .iter()
            .find(|book| book.id == id)
            .map(|book| book.input.clone())
        else {
            return;
        };
        self.tasks().preview(id, input);
        self.update_book(id, |book| book.preview = Preview::Loading);
    }

    pub fn start(&mut self) {
        if self.is_updating() {
            return;
        }
        let jobs: Vec<ConvertJob> = self
            .books
            .write()
            .iter_mut()
            .filter(|book| book.is_pending())
            .map(|book| {
                book.status = Status::Waiting;
                ConvertJob {
                    id: book.id,
                    input: book.input.clone(),
                    overrides: book.overrides(),
                }
            })
            .collect();
        if jobs.is_empty() {
            return;
        }
        let preferences = self.preferences.peek().clone();
        let cancel = Arc::new(AtomicBool::new(false));
        self.tasks().convert(
            jobs,
            ConvertOptions {
                settings: preferences.settings,
                output_folder: preferences.output,
                add_to_books: preferences.add_to_books,
            },
            Arc::clone(&cancel),
        );
        self.running.set(Some(Running {
            cancel,
            current: None,
            started: Instant::now(),
        }));
        self.progress.set((0, 0));
    }

    pub fn stop(&mut self) {
        if let Some(running) = &mut *self.running.write() {
            running.cancel.store(true, Ordering::Relaxed);
        }
    }

    pub fn apply(&mut self, event: Event, window_focused: bool) {
        match event {
            Event::Detected(id, result) => {
                let wants_match = self.preferences.peek().auto_anilist
                    && result
                        .as_ref()
                        .is_ok_and(|info| info.metadata.creators.is_empty());
                self.update_book(id, |book| match result {
                    Ok(info) => {
                        book.detected = Some(info.metadata);
                        book.page_count = Some(info.page_count);
                        book.input_bytes = info.input_bytes;
                        book.chapters = info.chapters;
                    }
                    Err(error) => book.detect_error = Some(error),
                });
                if wants_match {
                    self.match_series(id);
                }
                if *self.selected.peek() == Some(id) {
                    self.ensure_preview(id);
                }
            }
            Event::Unmatched(id) => self.update_book(id, |book| book.lookup = Lookup::Idle),
            Event::Searched(id, result) => self.update_book(id, |book| {
                book.lookup = match result {
                    Ok(results) if results.is_empty() => {
                        Lookup::Failed(text().anilist_found_nothing.into())
                    }
                    Ok(results) => Lookup::Results(results),
                    Err(error) => Lookup::Failed(error),
                }
            }),
            Event::Chosen(id, result) => self.update_book(id, |book| match result {
                Ok((label, url, metadata)) => {
                    book.online = Some(metadata);
                    book.lookup = Lookup::Chosen { label, url };
                }
                Err(error) => book.lookup = Lookup::Failed(error),
            }),
            Event::Previewed(id, result) => self.update_book(id, |book| {
                book.preview = match result {
                    Ok(data) => Preview::Ready(Rc::new(data)),
                    Err(error) => Preview::Failed(error),
                }
            }),
            Event::Started(id) => {
                if let Some(running) = &mut *self.running.write() {
                    running.current = Some(id);
                }
                self.progress.set((0, 0));
                self.update_book(id, |book| book.status = Status::Converting);
            }
            Event::Progress(done, total) => self.progress.set((done, total)),
            Event::Finished(id, status) => {
                if let Status::Done { output, .. } = &status {
                    self.last_output.set(Some(output.clone()));
                }
                self.update_book(id, |book| book.status = status);
            }
            Event::BatchDone {
                converted,
                failed,
                stopped,
            } => {
                let long = self
                    .running
                    .peek()
                    .as_ref()
                    .is_some_and(|running| running.started.elapsed() > NOTIFY_AFTER);
                if long || !window_focused {
                    let message = text().batch_finished(converted, failed, stopped);
                    platform::notify(APP_NAME, &message);
                }
                self.running.set(None);
            }
            Event::UpdateFound(release) => {
                if *self.update.peek() == UpdateNotice::Hidden {
                    self.update.set(UpdateNotice::Available(release));
                }
            }
            Event::UpdateInstalled(result) => {
                let page = match &*self.update.peek() {
                    UpdateNotice::Installing(release) => release.page.clone(),
                    _ => update::RELEASES_PAGE.to_string(),
                };
                match result {
                    Ok(bundle) => update::relaunch(&bundle),
                    Err(error) => {
                        platform::open_url(&page);
                        self.update.set(UpdateNotice::Failed(error));
                    }
                }
            }
        }
    }
}
