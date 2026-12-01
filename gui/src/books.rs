use std::path::PathBuf;
use std::rc::Rc;

use mihiraki_anilist::SearchResult;
use mihiraki_core::{book_name, Metadata, Role};

use crate::preview::PreviewData;

pub type BookId = u64;

#[derive(Clone, PartialEq)]
pub struct Stats {
    pub input_bytes: u64,
    pub output_bytes: u64,
    pub pages: usize,
    pub double_pages: usize,
    pub blank_pages: usize,
    pub chapters: usize,
    pub check: String,
    pub kept_pages: usize,
    pub skipped_pages: usize,
}

impl Stats {
    pub fn saving(&self) -> f64 {
        if self.input_bytes == 0 {
            0.0
        } else {
            (1.0 - self.output_bytes as f64 / self.input_bytes as f64).clamp(0.0, 1.0)
        }
    }
}

#[derive(Clone, PartialEq)]
pub enum Status {
    Waiting,
    Converting,
    Done {
        output: PathBuf,
        ok: bool,
        stats: Stats,
    },
    Failed(String),
}

#[derive(Clone, PartialEq)]
pub struct ChapterMark {
    pub label: String,
    pub image: usize,
}

#[derive(Clone, PartialEq)]
pub enum Lookup {
    Idle,
    Searching,
    Results(Vec<SearchResult>),
    Loading,
    Chosen { label: String, url: Option<String> },
    Failed(String),
}

#[derive(Clone, PartialEq)]
pub enum Preview {
    Hidden,
    Loading,
    Ready(Rc<PreviewData>),
    Failed(String),
}

#[derive(Clone, Default, PartialEq, Eq)]
pub struct MetadataForm {
    pub title: String,
    pub series: String,
    pub volume: String,
    pub authors: String,
    pub publisher: String,
    pub date: String,
    pub language: String,
    pub summary: String,
}

fn filled(text: &str) -> Option<String> {
    let trimmed = text.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_string())
}

impl MetadataForm {
    pub fn to_metadata(&self) -> Metadata {
        let mut metadata = Metadata {
            title: filled(&self.title),
            series: filled(&self.series),
            volume: filled(&self.volume),
            publisher: filled(&self.publisher),
            date: filled(&self.date),
            language: filled(&self.language),
            summary: filled(&self.summary),
            ..Metadata::default()
        };
        for name in self.authors.split(',') {
            metadata.add_creator(name, Role::Author);
            metadata.add_creator(name, Role::Artist);
        }
        metadata
    }
}

#[derive(Clone, PartialEq)]
pub struct Book {
    pub id: BookId,
    pub input: PathBuf,
    pub detected: Option<Metadata>,
    pub detect_error: Option<String>,
    pub form: MetadataForm,
    pub online: Option<Metadata>,
    pub lookup: Lookup,
    pub status: Status,
    pub preview: Preview,
    pub page_count: Option<usize>,
    pub input_bytes: u64,
    pub chapters: Vec<ChapterMark>,
}

impl Book {
    pub fn new(id: BookId, input: PathBuf) -> Self {
        Book {
            id,
            input,
            detected: None,
            detect_error: None,
            form: MetadataForm::default(),
            online: None,
            lookup: Lookup::Idle,
            status: Status::Waiting,
            preview: Preview::Hidden,
            page_count: None,
            input_bytes: 0,
            chapters: Vec::new(),
        }
    }

    pub fn file_name(&self) -> String {
        self.input
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| self.input.display().to_string())
    }

    pub fn automatic(&self) -> Metadata {
        let mut metadata = self.online.clone().unwrap_or_default();
        if let Some(detected) = &self.detected {
            metadata.merge_missing(detected);
        }
        metadata
    }

    pub fn overrides(&self) -> Metadata {
        let mut metadata = self.form.to_metadata();
        if let Some(online) = &self.online {
            metadata.merge_missing(online);
        }
        metadata
    }

    pub fn effective(&self) -> Metadata {
        let mut metadata = self.overrides();
        if let Some(detected) = &self.detected {
            metadata.merge_missing(detected);
        }
        metadata
    }

    pub fn title(&self) -> String {
        self.effective().display_title(&book_name(&self.input))
    }

    pub fn search_text(&self) -> String {
        self.effective()
            .series
            .unwrap_or_else(|| book_name(&self.input))
    }

    pub fn is_pending(&self) -> bool {
        matches!(self.status, Status::Waiting | Status::Failed(_))
    }
}

pub fn hints(metadata: &Metadata, fallback_title: &str) -> MetadataForm {
    let mut seen: Vec<&str> = Vec::new();
    for creator in &metadata.creators {
        if matches!(creator.role, Role::Author | Role::Artist)
            && !seen.contains(&creator.name.as_str())
        {
            seen.push(&creator.name);
        }
    }
    MetadataForm {
        title: metadata.display_title(fallback_title),
        series: metadata.series.clone().unwrap_or_default(),
        volume: metadata.volume.clone().unwrap_or_default(),
        authors: seen.join(", "),
        publisher: metadata.publisher.clone().unwrap_or_default(),
        date: metadata.date.clone().unwrap_or_default(),
        language: metadata.language.clone().unwrap_or_default(),
        summary: metadata.summary.clone().unwrap_or_default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saving_is_the_share_of_bytes_removed() {
        let stats = Stats {
            input_bytes: 200,
            output_bytes: 50,
            pages: 0,
            double_pages: 0,
            blank_pages: 0,
            chapters: 0,
            check: String::new(),
            kept_pages: 0,
            skipped_pages: 0,
        };
        assert!((stats.saving() - 0.75).abs() < 1e-9);
    }

    #[test]
    fn typed_fields_beat_online_and_detected_values() {
        let mut book = Book::new(1, PathBuf::from("/tmp/Made in Abyss v02.cbz"));
        book.detected = Some(Metadata {
            series: Some("Made in Abyss".into()),
            volume: Some("2".into()),
            ..Metadata::default()
        });
        book.online = Some(Metadata {
            series: Some("Made in Abyss (AniList)".into()),
            ..Metadata::default()
        });
        assert_eq!(book.title(), "Made in Abyss (AniList) Vol. 02");
        book.form.series = "My Series".into();
        assert_eq!(book.title(), "My Series Vol. 02");
        assert_eq!(book.overrides().volume, None);
    }

    #[test]
    fn authors_field_lists_story_and_art_once() {
        let form = MetadataForm {
            authors: "Akihito Tsukushi, ".into(),
            ..MetadataForm::default()
        };
        let metadata = form.to_metadata();
        assert_eq!(metadata.creators.len(), 2);
        assert_eq!(hints(&metadata, "x").authors, "Akihito Tsukushi");
    }
}
