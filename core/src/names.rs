use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

const KNOWN_TAGS: [&str; 24] = [
    "dig",
    "digital",
    "cover",
    "characters",
    "character",
    "toc",
    "contents",
    "credits",
    "extra",
    "extras",
    "omake",
    "afterword",
    "bonus",
    "color",
    "colour",
    "hq",
    "lq",
    "official",
    "preview",
    "back",
    "front",
    "inside",
    "insert",
    "ad",
];

const PUBLISHERS: [&str; 26] = [
    "Seven Seas",
    "Viz",
    "VIZ Media",
    "Kodansha",
    "Kodansha USA",
    "Yen Press",
    "Vertical",
    "Dark Horse",
    "Square Enix",
    "Square Enix Manga",
    "Tokyopop",
    "J-Novel Club",
    "Ghost Ship",
    "Denpa",
    "One Peace",
    "Udon",
    "Titan",
    "Shueisha",
    "Shogakukan",
    "Kadokawa",
    "Hakusensha",
    "Akita Shoten",
    "Futabasha",
    "Ize Press",
    "Airship",
    "Fakku",
];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ArchiveName {
    pub series: Option<String>,
    pub volume: Option<u32>,
    pub year: Option<u32>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PageName {
    pub chapter: Option<String>,
    pub groups: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BookNames {
    pub chapter_labels: Vec<Option<String>>,
    pub publisher: Option<String>,
}

fn split_groups(text: &str) -> (String, Vec<String>) {
    let mut core = String::new();
    let mut groups = Vec::new();
    let mut current: Option<(char, String)> = None;
    for character in text.chars() {
        match (&mut current, character) {
            (None, '(') => current = Some((')', String::new())),
            (None, '[') => current = Some((']', String::new())),
            (None, '{') => current = Some(('}', String::new())),
            (None, other) => core.push(other),
            (Some((close, _)), c) if c == *close => {
                if let Some((_, group)) = current.take() {
                    let group = group.trim().to_string();
                    if !group.is_empty() {
                        groups.push(group);
                    }
                }
                core.push(' ');
            }
            (Some((_, group)), other) => group.push(other),
        }
    }
    if let Some((_, unfinished)) = current {
        core.push_str(&unfinished);
    }
    (core, groups)
}

fn volume_token(token: &str) -> Option<u32> {
    let lower = token.to_ascii_lowercase();
    let digits = lower
        .strip_prefix("vol.")
        .or_else(|| lower.strip_prefix("vol"))
        .or_else(|| lower.strip_prefix('v'))?;
    (!digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()))
        .then(|| digits.parse().ok())?
}

fn chapter_token(token: &str) -> Option<String> {
    let lower = token.to_ascii_lowercase();
    let number = lower
        .strip_prefix("ch.")
        .or_else(|| lower.strip_prefix("ch"))
        .or_else(|| lower.strip_prefix('c'))?;
    let valid = !number.is_empty()
        && number.chars().all(|c| c.is_ascii_digit() || c == '.')
        && number.starts_with(|c: char| c.is_ascii_digit());
    valid.then(|| normalize_number(number))
}

fn normalize_number(number: &str) -> String {
    let (whole, fraction) = match number.split_once('.') {
        Some((whole, fraction)) => (whole, Some(fraction)),
        None => (number, None),
    };
    let whole = whole.trim_start_matches('0');
    let whole = if whole.is_empty() { "0" } else { whole };
    match fraction.filter(|f| !f.is_empty()) {
        Some(fraction) => format!("{whole}.{fraction}"),
        None => whole.to_string(),
    }
}

fn clean_series(text: &str) -> Option<String> {
    let collapsed = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let trimmed = collapsed
        .trim_matches(|c: char| c == '-' || c == '_' || c == '.' || c == ',' || c.is_whitespace());
    (!trimmed.is_empty()).then(|| trimmed.to_string())
}

pub fn parse_archive_name(stem: &str) -> ArchiveName {
    let (core, groups) = split_groups(stem);
    let year = groups.iter().find_map(|group| {
        let year: u32 = group.parse().ok()?;
        (1900..=2100).contains(&year).then_some(year)
    });
    let tokens: Vec<&str> = core.split_whitespace().collect();
    let mut volume = None;
    let mut series_end = tokens.len();
    for (index, token) in tokens.iter().enumerate() {
        let lower = token.to_ascii_lowercase();
        if let Some(number) = volume_token(token) {
            volume = Some(number);
            series_end = index;
            break;
        }
        if matches!(lower.as_str(), "vol" | "vol." | "volume") {
            if let Some(number) = tokens.get(index + 1).and_then(|next| next.parse().ok()) {
                volume = Some(number);
                series_end = index;
                break;
            }
        }
    }
    if volume.is_none() {
        volume = groups.iter().find_map(|group| volume_token(group));
    }
    let series = clean_series(&tokens[..series_end].join(" "));
    ArchiveName {
        series,
        volume,
        year,
    }
}

fn is_code(name: &str) -> bool {
    name.len() <= 16
        && !name.contains(' ')
        && name.chars().any(|c| c.is_ascii_digit())
        && name.chars().any(|c| c.is_alphabetic())
}

fn trailing_number(text: &str) -> Option<u32> {
    let digits = text.len() - text.trim_end_matches(|c: char| c.is_ascii_digit()).len();
    text[text.len() - digits..].parse().ok()
}

pub fn parse_book_name(stem: &str, folder: Option<&Path>) -> ArchiveName {
    let mut name = parse_archive_name(stem);
    if !name.series.as_deref().is_none_or(is_code) {
        return name;
    }
    let folder_series = folder
        .and_then(Path::file_name)
        .and_then(|folder| parse_archive_name(&folder.to_string_lossy()).series)
        .filter(|series| series.contains(' '));
    if let Some(series) = folder_series {
        name.volume = name
            .volume
            .or_else(|| name.series.as_deref().and_then(trailing_number));
        name.series = Some(series);
    }
    name
}

pub fn parse_page_name(stem: &str) -> PageName {
    let (core, groups) = split_groups(stem);
    let mut chapter = core.split_whitespace().find_map(chapter_token);
    if chapter.is_none() {
        let tokens: Vec<&str> = core.split_whitespace().collect();
        chapter = tokens.windows(2).find_map(|pair| {
            let lower = pair[0].to_ascii_lowercase();
            matches!(lower.as_str(), "chapter" | "ch." | "ch")
                .then(|| {
                    pair[1]
                        .chars()
                        .all(|c| c.is_ascii_digit() || c == '.')
                        .then(|| normalize_number(pair[1]))
                })
                .flatten()
        });
    }
    let groups = groups
        .into_iter()
        .filter(|group| volume_token(group).is_none())
        .collect();
    PageName { chapter, groups }
}

fn is_tag(group: &str) -> bool {
    let lower = group.to_ascii_lowercase();
    KNOWN_TAGS.contains(&lower.as_str()) || lower.chars().all(|c| c.is_ascii_digit())
}

pub fn analyze_pages(stems: &[String]) -> BookNames {
    let pages: Vec<PageName> = stems.iter().map(|stem| parse_page_name(stem)).collect();
    if pages.iter().all(|page| page.chapter.is_none()) {
        return BookNames {
            chapter_labels: vec![None; stems.len()],
            publisher: publisher_of(&pages, &[]),
        };
    }

    let mut chapter_groups: BTreeMap<String, Vec<&PageName>> = BTreeMap::new();
    for page in &pages {
        if let Some(chapter) = &page.chapter {
            chapter_groups
                .entry(chapter.clone())
                .or_default()
                .push(page);
        }
    }
    let common_to_chapter = |members: &[&PageName]| -> BTreeSet<String> {
        let mut common: BTreeSet<String> = members[0].groups.iter().cloned().collect();
        for member in &members[1..] {
            let groups: BTreeSet<String> = member.groups.iter().cloned().collect();
            common = common.intersection(&groups).cloned().collect();
        }
        common
    };
    let per_chapter: BTreeMap<String, BTreeSet<String>> = chapter_groups
        .iter()
        .map(|(chapter, members)| (chapter.clone(), common_to_chapter(members)))
        .collect();
    let book_wide: BTreeSet<String> = if per_chapter.len() > 1 {
        let mut sets = per_chapter.values();
        let first = sets.next().cloned().unwrap_or_default();
        sets.fold(first, |acc, set| acc.intersection(set).cloned().collect())
    } else {
        BTreeSet::new()
    };

    let titles: BTreeMap<String, String> = per_chapter
        .iter()
        .filter_map(|(chapter, groups)| {
            let candidates: Vec<&String> = groups
                .iter()
                .filter(|g| !book_wide.contains(*g) && !is_tag(g))
                .collect();
            (candidates.len() == 1).then(|| (chapter.clone(), candidates[0].clone()))
        })
        .collect();

    let chapter_labels = pages
        .iter()
        .map(|page| {
            page.chapter
                .as_ref()
                .map(|chapter| match titles.get(chapter) {
                    Some(title) => format!("Chapter {chapter}: {title}"),
                    None => format!("Chapter {chapter}"),
                })
        })
        .collect();
    let book_wide: Vec<String> = book_wide.into_iter().collect();
    BookNames {
        chapter_labels,
        publisher: publisher_of(&pages, &book_wide),
    }
}

fn publisher_of(pages: &[PageName], book_wide: &[String]) -> Option<String> {
    let candidates: Vec<&String> = if book_wide.is_empty() {
        pages
            .first()
            .map(|page| page.groups.iter().collect())
            .unwrap_or_default()
    } else {
        book_wide.iter().collect()
    };
    candidates.into_iter().find_map(|group| {
        PUBLISHERS
            .iter()
            .any(|publisher| publisher.eq_ignore_ascii_case(group))
            .then(|| group.clone())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coded_file_names_take_the_series_from_their_folder() {
        let folder = Path::new("Downloads/Give My Regards to Black Jack");
        let name = parse_book_name("enbj013", Some(folder));
        assert_eq!(
            name.series.as_deref(),
            Some("Give My Regards to Black Jack")
        );
        assert_eq!(name.volume, Some(13));
        let name = parse_book_name("v02", Some(Path::new("Manga/Made in Abyss")));
        assert_eq!(name.series.as_deref(), Some("Made in Abyss"));
        assert_eq!(name.volume, Some(2));
        let name = parse_book_name("Dorohedoro v01", Some(folder));
        assert_eq!(name.series.as_deref(), Some("Dorohedoro"));
        assert_eq!(
            parse_book_name("enbj013", Some(Path::new("Downloads")))
                .series
                .as_deref(),
            Some("enbj013")
        );
    }

    #[test]
    fn reads_series_volume_and_year_from_archive_names() {
        let name = parse_archive_name("Made in Abyss v02 (2018) (Digital) (LuCaZ)");
        assert_eq!(name.series.as_deref(), Some("Made in Abyss"));
        assert_eq!(name.volume, Some(2));
        assert_eq!(name.year, Some(2018));

        let name = parse_archive_name("Chainsaw Man - Vol. 11 [Viz]");
        assert_eq!(
            (name.series.as_deref(), name.volume),
            (Some("Chainsaw Man"), Some(11))
        );

        let name = parse_archive_name("Frieren Volume 3");
        assert_eq!(
            (name.series.as_deref(), name.volume),
            (Some("Frieren"), Some(3))
        );

        let name = parse_archive_name("Some Oneshot");
        assert_eq!(
            (name.series.as_deref(), name.volume),
            (Some("Some Oneshot"), None)
        );
    }

    #[test]
    fn reads_chapter_numbers_from_page_names() {
        let page = parse_page_name(
            "Made in Abyss - c009 (v02) - p000 [Cover] [dig] [The Depths' First Layer - The Edge of the Abyss] [Seven Seas] [LuCaZ] {HQ}",
        );
        assert_eq!(page.chapter.as_deref(), Some("9"));
        assert!(page.groups.contains(&"Seven Seas".to_string()));
        assert!(!page.groups.contains(&"v02".to_string()));
        assert_eq!(
            parse_page_name("Series Chapter 10.5 page 3")
                .chapter
                .as_deref(),
            Some("10.5")
        );
        assert_eq!(parse_page_name("p001").chapter, None);
    }

    #[test]
    fn finds_chapter_titles_and_publisher() {
        let stems: Vec<String> = [
            "MiA - c009 (v02) - p000 [Cover] [dig] [The Edge of the Abyss] [Seven Seas] [LuCaZ] {HQ}",
            "MiA - c009 (v02) - p001 [dig] [The Edge of the Abyss] [Seven Seas] [LuCaZ] {HQ}",
            "MiA - c010 (v02) - p030 [dig] [Incinerator] [Seven Seas] [LuCaZ] {HQ}",
            "MiA - c010 (v02) - p031 [dig] [Incinerator] [Seven Seas] [LuCaZ] {HQ}",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        let names = analyze_pages(&stems);
        assert_eq!(
            names.chapter_labels[0].as_deref(),
            Some("Chapter 9: The Edge of the Abyss")
        );
        assert_eq!(
            names.chapter_labels[3].as_deref(),
            Some("Chapter 10: Incinerator")
        );
        assert_eq!(names.publisher.as_deref(), Some("Seven Seas"));
    }

    #[test]
    fn plain_numbered_pages_have_no_chapters() {
        let stems: Vec<String> = ["001", "002"].iter().map(|s| s.to_string()).collect();
        assert_eq!(analyze_pages(&stems).chapter_labels, vec![None, None]);
    }
}
