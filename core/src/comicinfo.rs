use crate::metadata::{Metadata, Role};

pub fn parse(xml: &str) -> Metadata {
    let mut meta = Metadata {
        series: field(xml, "Series"),
        volume: field(xml, "Volume"),
        number: field(xml, "Number"),
        publisher: field(xml, "Publisher"),
        summary: field(xml, "Summary"),
        language: field(xml, "LanguageISO"),
        ..Metadata::default()
    };
    let title = field(xml, "Title");
    meta.title = match (&meta.series, &title) {
        (None, Some(title)) => Some(title.clone()),
        (Some(series), Some(title)) if meta.volume.is_none() && meta.number.is_none() => {
            Some(format!("{series}: {title}"))
        }
        _ => None,
    };

    let roles = [
        ("Writer", Role::Author),
        ("Penciller", Role::Artist),
        ("Inker", Role::Artist),
        ("Colorist", Role::Colorist),
        ("CoverArtist", Role::CoverArtist),
        ("Translator", Role::Translator),
        ("Editor", Role::Editor),
    ];
    for (tag, role) in roles {
        for name in field(xml, tag).iter().flat_map(|names| names.split(',')) {
            meta.add_creator(name, role);
        }
    }

    meta.genres = field(xml, "Genre")
        .map(|genres| {
            genres
                .split(',')
                .map(str::trim)
                .filter(|g| !g.is_empty())
                .map(String::from)
                .collect()
        })
        .unwrap_or_default();

    let year = field(xml, "Year")
        .and_then(|y| y.parse::<u32>().ok())
        .filter(|y| *y > 0);
    let month = field(xml, "Month")
        .and_then(|m| m.parse::<u32>().ok())
        .filter(|m| (1..=12).contains(m));
    let day = field(xml, "Day")
        .and_then(|d| d.parse::<u32>().ok())
        .filter(|d| (1..=31).contains(d));
    meta.date = match (year, month, day) {
        (Some(y), Some(m), Some(d)) => Some(format!("{y:04}-{m:02}-{d:02}")),
        (Some(y), Some(m), None) => Some(format!("{y:04}-{m:02}")),
        (Some(y), None, _) => Some(format!("{y:04}")),
        _ => None,
    };

    meta.right_to_left = match field(xml, "Manga").as_deref() {
        Some("YesAndRightToLeft") => Some(true),
        Some("No") => Some(false),
        _ => None,
    };
    meta
}

fn attribute(tag: &str, name: &str) -> Option<String> {
    let key = format!("{name}=\"");
    let start = tag.find(&key)? + key.len();
    let length = tag[start..].find('"')?;
    Some(unescape(&tag[start..start + length]))
}

pub fn bookmarks(xml: &str) -> Vec<(usize, String)> {
    xml.split("<Page ")
        .skip(1)
        .filter_map(|tag| {
            let tag = &tag[..tag.find('>')?];
            let image = attribute(tag, "Image")?.parse().ok()?;
            let label = attribute(tag, "Bookmark")?.trim().to_string();
            (!label.is_empty()).then_some((image, label))
        })
        .collect()
}

fn field(xml: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let start = xml.find(&open)? + open.len();
    let length = xml[start..].find(&close)?;
    let value = unescape(xml[start..start + length].trim());
    (!value.is_empty()).then_some(value)
}

pub fn unescape(text: &str) -> String {
    let mut result = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(amp) = rest.find('&') {
        result.push_str(&rest[..amp]);
        rest = &rest[amp..];
        let Some(semicolon) = rest.find(';') else {
            break;
        };
        let entity = &rest[1..semicolon];
        let decoded = match entity {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ => entity
                .strip_prefix("#x")
                .or_else(|| entity.strip_prefix("#X"))
                .and_then(|hex| u32::from_str_radix(hex, 16).ok())
                .or_else(|| entity.strip_prefix('#').and_then(|dec| dec.parse().ok()))
                .and_then(char::from_u32),
        };
        match decoded {
            Some(character) => {
                result.push(character);
                rest = &rest[semicolon + 1..];
            }
            None => {
                result.push('&');
                rest = &rest[1..];
            }
        }
    }
    result.push_str(rest);
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bookmarks_mark_chapter_starts() {
        let xml = r#"<Pages><Page Image="0" Type="FrontCover"/><Page Image="3" Bookmark="Chapter 1 &amp; more"/><Page Image="20" Bookmark=" "/></Pages>"#;
        assert_eq!(bookmarks(xml), vec![(3, "Chapter 1 & more".to_string())]);
    }

    #[test]
    fn reads_series_creators_dates_and_direction() {
        let meta = parse(
            "<ComicInfo><Series>Made in Abyss</Series><Volume>2</Volume>\
             <Writer>Akihito Tsukushi</Writer><Penciller>Akihito Tsukushi</Penciller>\
             <Translator>Beni Axia Conrad, Someone &amp; Co</Translator><Publisher>Seven Seas</Publisher>\
             <Year>2018</Year><Month>4</Month><Genre>Adventure, Fantasy</Genre>\
             <Manga>YesAndRightToLeft</Manga><LanguageISO>en</LanguageISO></ComicInfo>",
        );
        assert_eq!(meta.display_title("x"), "Made in Abyss Vol. 02");
        assert_eq!(meta.creators.len(), 4);
        assert!(meta
            .creators
            .iter()
            .any(|c| c.name == "Someone & Co" && c.role == Role::Translator));
        assert_eq!(meta.date.as_deref(), Some("2018-04"));
        assert_eq!(meta.genres, vec!["Adventure", "Fantasy"]);
        assert_eq!(meta.right_to_left, Some(true));
        assert_eq!(meta.publisher.as_deref(), Some("Seven Seas"));
    }

    #[test]
    fn uses_title_when_there_is_no_series() {
        let meta = parse("<ComicInfo><Title>One &#x26; Two</Title></ComicInfo>");
        assert_eq!(meta.display_title("x"), "One & Two");
    }
}
