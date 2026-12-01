use crate::sha1::uuid_v5;

const BOOK_NAMESPACE: [u8; 16] = [
    0x8f, 0x2c, 0x51, 0x6e, 0x3b, 0x7a, 0x4c, 0x1d, 0x9e, 0x05, 0x61, 0xb2, 0x47, 0xd3, 0x0a, 0x9c,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Role {
    Author,
    Artist,
    Illustrator,
    Colorist,
    CoverArtist,
    Translator,
    Editor,
}

impl Role {
    pub const ALL: [Role; 7] = [
        Role::Author,
        Role::Artist,
        Role::Illustrator,
        Role::Colorist,
        Role::CoverArtist,
        Role::Translator,
        Role::Editor,
    ];

    pub fn marc_code(self) -> &'static str {
        match self {
            Role::Author => "aut",
            Role::Artist => "art",
            Role::Illustrator => "ill",
            Role::Colorist => "clr",
            Role::CoverArtist => "cov",
            Role::Translator => "trl",
            Role::Editor => "edt",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Role::Author => "Story",
            Role::Artist => "Art",
            Role::Illustrator => "Illustration",
            Role::Colorist => "Color",
            Role::CoverArtist => "Cover",
            Role::Translator => "Translation",
            Role::Editor => "Editing",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Creator {
    pub name: String,
    pub role: Role,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Metadata {
    pub title: Option<String>,
    pub series: Option<String>,
    pub volume: Option<String>,
    pub number: Option<String>,
    pub date: Option<String>,
    pub creators: Vec<Creator>,
    pub publisher: Option<String>,
    pub summary: Option<String>,
    pub genres: Vec<String>,
    pub language: Option<String>,
    pub right_to_left: Option<bool>,
}

fn fill<T: Clone>(target: &mut Option<T>, source: &Option<T>) {
    if target.is_none() {
        target.clone_from(source);
    }
}

impl Metadata {
    pub fn merge_missing(&mut self, other: &Metadata) {
        fill(&mut self.title, &other.title);
        fill(&mut self.series, &other.series);
        fill(&mut self.volume, &other.volume);
        fill(&mut self.number, &other.number);
        fill(&mut self.date, &other.date);
        fill(&mut self.publisher, &other.publisher);
        fill(&mut self.summary, &other.summary);
        fill(&mut self.language, &other.language);
        fill(&mut self.right_to_left, &other.right_to_left);
        if self.creators.is_empty() {
            self.creators.clone_from(&other.creators);
        }
        if self.genres.is_empty() {
            self.genres.clone_from(&other.genres);
        }
    }

    pub fn add_creator(&mut self, name: &str, role: Role) {
        let name = name.trim();
        if name.is_empty()
            || self
                .creators
                .iter()
                .any(|c| c.role == role && c.name.eq_ignore_ascii_case(name))
        {
            return;
        }
        self.creators.push(Creator {
            name: name.to_string(),
            role,
        });
    }

    pub fn display_title(&self, fallback: &str) -> String {
        if let Some(title) = &self.title {
            return title.clone();
        }
        let Some(series) = &self.series else {
            return fallback.to_string();
        };
        let mut title = series.clone();
        if let Some(volume) = &self.volume {
            match volume.parse::<u32>() {
                Ok(number) => title.push_str(&format!(" Vol. {number:02}")),
                Err(_) => title.push_str(&format!(" Vol. {volume}")),
            }
        }
        if let Some(number) = &self.number {
            title.push_str(&format!(" #{number}"));
        }
        title
    }

    pub fn series_position(&self) -> Option<String> {
        match (&self.volume, &self.number) {
            (Some(volume), Some(number)) => Some(format!("{volume}.{number}")),
            (Some(volume), None) => Some(volume.clone()),
            (None, Some(number)) => Some(number.clone()),
            (None, None) => None,
        }
    }

    pub fn identifier(&self, fallback_seed: &str) -> String {
        let seed = match &self.series {
            Some(series) => format!(
                "series:{}|volume:{}|number:{}",
                series.to_lowercase(),
                self.volume.as_deref().unwrap_or(""),
                self.number.as_deref().unwrap_or("")
            ),
            None => format!("book:{fallback_seed}"),
        };
        uuid_v5(&BOOK_NAMESPACE, &seed)
    }
}

pub fn file_as(name: &str) -> String {
    let parts: Vec<&str> = name.split_whitespace().collect();
    match parts.as_slice() {
        [] | [_] => name.trim().to_string(),
        [rest @ .., last] => format!("{last}, {}", rest.join(" ")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_display_titles() {
        let meta = Metadata {
            series: Some("Made in Abyss".into()),
            volume: Some("2".into()),
            ..Metadata::default()
        };
        assert_eq!(meta.display_title("file"), "Made in Abyss Vol. 02");
        assert_eq!(Metadata::default().display_title("file"), "file");
        let titled = Metadata {
            title: Some("Custom".into()),
            ..meta
        };
        assert_eq!(titled.display_title("file"), "Custom");
    }

    #[test]
    fn earlier_sources_win_when_merging() {
        let mut meta = Metadata {
            series: Some("From user".into()),
            ..Metadata::default()
        };
        let other = Metadata {
            series: Some("From file".into()),
            volume: Some("3".into()),
            genres: vec!["Adventure".into()],
            ..Metadata::default()
        };
        meta.merge_missing(&other);
        assert_eq!(meta.series.as_deref(), Some("From user"));
        assert_eq!(meta.volume.as_deref(), Some("3"));
        assert_eq!(meta.genres, vec!["Adventure"]);
    }

    #[test]
    fn identifier_is_stable_per_volume() {
        let volume = |v: &str| Metadata {
            series: Some("Made in Abyss".into()),
            volume: Some(v.into()),
            ..Metadata::default()
        };
        assert_eq!(volume("2").identifier("a"), volume("2").identifier("b"));
        assert_ne!(volume("2").identifier("a"), volume("3").identifier("a"));
        assert_eq!(&volume("2").identifier("a")[14..15], "5");
    }

    #[test]
    fn sorts_names_by_family_name() {
        assert_eq!(file_as("Akihito Tsukushi"), "Tsukushi, Akihito");
        assert_eq!(file_as("ONE"), "ONE");
    }

    #[test]
    fn creators_are_not_duplicated() {
        let mut meta = Metadata::default();
        meta.add_creator("Akihito Tsukushi", Role::Author);
        meta.add_creator("akihito tsukushi", Role::Author);
        meta.add_creator("Akihito Tsukushi", Role::Artist);
        assert_eq!(meta.creators.len(), 2);
    }
}
