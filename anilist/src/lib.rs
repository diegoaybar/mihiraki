mod json;

use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::Duration;

use mihiraki_core::{Error, Metadata, Result, Role};

pub use json::{parse as parse_json, Json};

const ENDPOINT: &str = "https://graphql.anilist.co";
const SEARCH_CACHE_AGE: Duration = Duration::from_secs(7 * 24 * 3600);
const DETAILS_CACHE_AGE: Duration = Duration::from_secs(30 * 24 * 3600);

const SEARCH_QUERY: &str = "query ($search: String) { Page(perPage: 8) { media(search: $search, type: MANGA, sort: SEARCH_MATCH) { id title { romaji english native } startDate { year } volumes chapters format countryOfOrigin } } }";

const DETAILS_QUERY: &str = "query ($id: Int) { Media(id: $id, type: MANGA) { id siteUrl title { romaji english native } description(asHtml: false) genres tags { name rank isMediaSpoiler isGeneralSpoiler } startDate { year month day } volumes chapters countryOfOrigin staff(perPage: 25) { edges { role node { name { full } } } } } }";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Titles {
    pub romaji: Option<String>,
    pub english: Option<String>,
    pub native: Option<String>,
}

impl Titles {
    fn from_json(json: Option<&Json>) -> Self {
        let text = |key| {
            json.and_then(|t| t.get(key))
                .and_then(Json::as_str)
                .map(String::from)
        };
        Titles {
            romaji: text("romaji"),
            english: text("english"),
            native: text("native"),
        }
    }

    pub fn preferred(&self, prefer_english: bool) -> String {
        let ordered = if prefer_english {
            [&self.english, &self.romaji, &self.native]
        } else {
            [&self.romaji, &self.english, &self.native]
        };
        ordered
            .into_iter()
            .flatten()
            .next()
            .cloned()
            .unwrap_or_default()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchResult {
    pub id: u64,
    pub titles: Titles,
    pub year: Option<u64>,
    pub volumes: Option<u64>,
    pub chapters: Option<u64>,
    pub format: Option<String>,
    pub country: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Manga {
    pub id: u64,
    pub site_url: Option<String>,
    pub titles: Titles,
    pub description: Option<String>,
    pub genres: Vec<String>,
    pub tags: Vec<String>,
    pub start_date: Option<String>,
    pub volumes: Option<u64>,
    pub country: Option<String>,
    pub staff: Vec<(String, String)>,
}

pub trait Transport {
    fn post(&self, body: &str) -> Result<String>;
}

pub struct Curl;

impl Transport for Curl {
    fn post(&self, body: &str) -> Result<String> {
        let mut child = Command::new("curl")
            .args(["-sS", "--max-time", "20", "-X", "POST"])
            .args([
                "-H",
                "Content-Type: application/json",
                "-H",
                "Accept: application/json",
            ])
            .args(["-w", "\n%{http_code}", "--data-binary", "@-", ENDPOINT])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|error| Error::new(format!("could not run curl: {error}")))?;
        if let Some(mut stdin) = child.stdin.take() {
            stdin.write_all(body.as_bytes())?;
        }
        let output = child.wait_with_output()?;
        if !output.status.success() {
            let message = String::from_utf8_lossy(&output.stderr).trim().to_string();
            return Err(Error::new(format!("could not reach AniList: {message}")));
        }
        let text = String::from_utf8_lossy(&output.stdout).into_owned();
        let (response, status) = text.rsplit_once('\n').unwrap_or((&text, ""));
        match status.trim() {
            "200" => Ok(response.to_string()),
            "429" => Err(Error::new(
                "AniList is limiting requests right now; try again in a minute",
            )),
            other => Err(Error::new(format!(
                "AniList answered with HTTP {other}: {}",
                api_error(response)
            ))),
        }
    }
}

fn api_error(response: &str) -> String {
    json::parse(response)
        .ok()
        .and_then(|json| {
            json.get("errors")
                .and_then(|e| e.as_array().first().cloned())
        })
        .and_then(|first| {
            first
                .get("message")
                .and_then(Json::as_str)
                .map(String::from)
        })
        .unwrap_or_else(|| "unexpected response".to_string())
}

pub struct AniList<T: Transport = Curl> {
    transport: T,
    cache_dir: Option<PathBuf>,
}

impl AniList<Curl> {
    pub fn new() -> Self {
        AniList {
            transport: Curl,
            cache_dir: default_cache_dir(),
        }
    }
}

impl Default for AniList<Curl> {
    fn default() -> Self {
        Self::new()
    }
}

fn default_cache_dir() -> Option<PathBuf> {
    let home = PathBuf::from(std::env::var_os("HOME")?);
    let base = if cfg!(target_os = "macos") {
        home.join("Library/Caches")
    } else {
        home.join(".cache")
    };
    Some(base.join("mihiraki/anilist"))
}

fn cache_key(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { '-' })
        .collect::<String>()
        .split('-')
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}

impl<T: Transport> AniList<T> {
    pub fn with_transport(transport: T, cache_dir: Option<PathBuf>) -> Self {
        AniList {
            transport,
            cache_dir,
        }
    }

    fn cached(&self, name: &str, max_age: Duration) -> Option<String> {
        let path = self.cache_dir.as_ref()?.join(name);
        let age = fs::metadata(&path).ok()?.modified().ok()?.elapsed().ok()?;
        (age < max_age)
            .then(|| fs::read_to_string(path).ok())
            .flatten()
    }

    fn store(&self, name: &str, response: &str) {
        let Some(directory) = &self.cache_dir else {
            return;
        };
        if fs::create_dir_all(directory).is_ok() {
            let path = directory.join(name);
            if fs::write(&path, response).is_err() {
                let _ = fs::remove_file(path);
            }
        }
    }

    fn request(&self, cache_name: &str, max_age: Duration, body: String) -> Result<Json> {
        if let Some(cached) = self.cached(cache_name, max_age) {
            if let Ok(json) = json::parse(&cached) {
                return Ok(json);
            }
        }
        let response = self.transport.post(&body)?;
        let parsed =
            json::parse(&response).map_err(|error| Error::new(format!("AniList sent {error}")))?;
        if parsed
            .get("errors")
            .is_some_and(|errors| !errors.as_array().is_empty())
        {
            return Err(Error::new(format!("AniList: {}", api_error(&response))));
        }
        self.store(cache_name, &response);
        Ok(parsed)
    }

    pub fn search(&self, text: &str) -> Result<Vec<SearchResult>> {
        let body = format!(
            "{{\"query\":{},\"variables\":{{\"search\":{}}}}}",
            json::quote(SEARCH_QUERY),
            json::quote(text)
        );
        let response = self.request(
            &format!("search-{}.json", cache_key(text)),
            SEARCH_CACHE_AGE,
            body,
        )?;
        Ok(parse_search(&response))
    }

    pub fn lookup(&self, series: &str) -> Result<Manga> {
        let results = self.search(series)?;
        let chosen = best_match(&results, series)
            .ok_or_else(|| Error::new(format!("AniList found nothing for \"{series}\"")))?;
        self.manga(chosen.id)
    }

    pub fn manga(&self, id: u64) -> Result<Manga> {
        let body = format!(
            "{{\"query\":{},\"variables\":{{\"id\":{id}}}}}",
            json::quote(DETAILS_QUERY)
        );
        let response = self.request(&format!("manga-{id}.json"), DETAILS_CACHE_AGE, body)?;
        parse_manga(&response)
            .ok_or_else(|| Error::new(format!("AniList has no manga with id {id}")))
    }
}

fn number(json: &Json, key: &str) -> Option<u64> {
    json.get(key).and_then(Json::as_u64)
}

fn text(json: &Json, key: &str) -> Option<String> {
    json.get(key)
        .and_then(Json::as_str)
        .map(String::from)
        .filter(|s| !s.trim().is_empty())
}

pub fn parse_search(response: &Json) -> Vec<SearchResult> {
    response
        .path(&["data", "Page", "media"])
        .map(Json::as_array)
        .unwrap_or_default()
        .iter()
        .filter_map(|media| {
            Some(SearchResult {
                id: number(media, "id")?,
                titles: Titles::from_json(media.get("title")),
                year: media.get("startDate").and_then(|d| number(d, "year")),
                volumes: number(media, "volumes"),
                chapters: number(media, "chapters"),
                format: text(media, "format"),
                country: text(media, "countryOfOrigin"),
            })
        })
        .collect()
}

fn clean_description(raw: &str) -> String {
    let mut text = raw
        .replace("<br>", "\n")
        .replace("<br/>", "\n")
        .replace("<br />", "\n");
    while let (Some(start), Some(end)) = (text.find("~!"), text.find("!~")) {
        if end < start {
            break;
        }
        text.replace_range(start..end + 2, "");
    }
    let mut plain = String::with_capacity(text.len());
    let mut inside_tag = false;
    for character in text.chars() {
        match character {
            '<' => inside_tag = true,
            '>' if inside_tag => inside_tag = false,
            c if !inside_tag => plain.push(c),
            _ => {}
        }
    }
    let lines: Vec<&str> = plain.lines().map(str::trim).collect();
    let mut cleaned = lines.join("\n");
    while cleaned.contains("\n\n\n") {
        cleaned = cleaned.replace("\n\n\n", "\n\n");
    }
    mihiraki_core::comicinfo::unescape(cleaned.trim())
}

pub fn parse_manga(response: &Json) -> Option<Manga> {
    let media = response.path(&["data", "Media"])?;
    let date = media.get("startDate").and_then(|d| {
        let year = number(d, "year")?;
        Some(match (number(d, "month"), number(d, "day")) {
            (Some(m), Some(day)) => format!("{year:04}-{m:02}-{day:02}"),
            (Some(m), None) => format!("{year:04}-{m:02}"),
            _ => format!("{year:04}"),
        })
    });
    let tags = media
        .get("tags")
        .map(Json::as_array)
        .unwrap_or_default()
        .iter()
        .filter(|tag| {
            let spoiler = tag
                .get("isMediaSpoiler")
                .and_then(Json::as_bool)
                .unwrap_or(false)
                || tag
                    .get("isGeneralSpoiler")
                    .and_then(Json::as_bool)
                    .unwrap_or(false);
            !spoiler && number(tag, "rank").unwrap_or(0) >= 70
        })
        .filter_map(|tag| text(tag, "name"))
        .take(6)
        .collect();
    let staff = media
        .path(&["staff", "edges"])
        .map(Json::as_array)
        .unwrap_or_default()
        .iter()
        .filter_map(|edge| {
            let name = edge
                .path(&["node", "name", "full"])
                .and_then(Json::as_str)?;
            let role = edge.get("role").and_then(Json::as_str).unwrap_or("");
            Some((name.to_string(), role.to_string()))
        })
        .collect();
    Some(Manga {
        id: number(media, "id")?,
        site_url: text(media, "siteUrl"),
        titles: Titles::from_json(media.get("title")),
        description: text(media, "description")
            .map(|d| clean_description(&d))
            .filter(|d| !d.is_empty()),
        genres: media
            .get("genres")
            .map(Json::as_array)
            .unwrap_or_default()
            .iter()
            .filter_map(|g| g.as_str().map(String::from))
            .collect(),
        tags,
        start_date: date,
        volumes: number(media, "volumes"),
        country: text(media, "countryOfOrigin"),
        staff,
    })
}

fn roles_for(role: &str) -> Vec<Role> {
    let lower = role.to_lowercase();
    if lower.contains("assistant") {
        return Vec::new();
    }
    let mut roles = Vec::new();
    if lower.contains("story")
        || lower.contains("original creator")
        || lower.contains("original story")
    {
        roles.push(Role::Author);
    }
    if lower.contains("art") {
        roles.push(Role::Artist);
    }
    if lower.contains("translator") && lower.contains("english") {
        roles.push(Role::Translator);
    }
    roles
}

pub fn to_metadata(manga: &Manga, prefer_english: bool) -> Metadata {
    let mut metadata = Metadata {
        series: Some(manga.titles.preferred(prefer_english)).filter(|t| !t.is_empty()),
        summary: manga.description.clone(),
        genres: manga.genres.iter().chain(&manga.tags).cloned().collect(),
        right_to_left: match manga.country.as_deref() {
            Some("JP") => Some(true),
            Some("KR" | "CN" | "TW") => Some(false),
            _ => None,
        },
        ..Metadata::default()
    };
    for (name, role) in &manga.staff {
        for role in roles_for(role) {
            metadata.add_creator(name, role);
        }
    }
    metadata
}

pub fn exact_match<'a>(results: &'a [SearchResult], wanted: &str) -> Option<&'a SearchResult> {
    let wanted = cache_key(wanted);
    results.iter().find(|r| {
        [&r.titles.english, &r.titles.romaji]
            .into_iter()
            .flatten()
            .any(|t| cache_key(t) == wanted)
    })
}

pub fn best_match(results: &[SearchResult], wanted: &str) -> Option<SearchResult> {
    exact_match(results, wanted)
        .or_else(|| results.first())
        .cloned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    const MADE_IN_ABYSS: &str = r#"{"data":{"Media":{"id":85406,"siteUrl":"https://anilist.co/manga/85406","title":{"romaji":"Made in Abyss","english":"Made in Abyss","native":"メイドインアビス"},"description":"The enormous pit known as the Abyss...<br><br>\n(Source: Seven Seas)<br>~!secret ending!~","genres":["Adventure","Drama","Fantasy","Mystery","Sci-Fi"],"tags":[{"name":"Survival","rank":89,"isMediaSpoiler":false,"isGeneralSpoiler":false},{"name":"Twist","rank":95,"isMediaSpoiler":true,"isGeneralSpoiler":false},{"name":"Rare","rank":20,"isMediaSpoiler":false,"isGeneralSpoiler":false}],"startDate":{"year":2012,"month":10,"day":20},"volumes":null,"chapters":null,"countryOfOrigin":"JP","staff":{"edges":[{"role":"Story & Art","node":{"name":{"full":"Akihito Tsukushi"}}},{"role":"Translator (English)","node":{"name":{"full":"Beni Axia Conrad"}}},{"role":"Assistant","node":{"name":{"full":"Someone Helper"}}}]}}}}"#;

    const SEARCH: &str = r#"{"data":{"Page":{"media":[{"id":101,"title":{"romaji":"Made in Abyss: Anthology","english":null,"native":null},"startDate":{"year":2019},"volumes":2,"chapters":null,"format":"MANGA","countryOfOrigin":"JP"},{"id":85406,"title":{"romaji":"Made in Abyss","english":"Made in Abyss","native":"メイドインアビス"},"startDate":{"year":2012},"volumes":null,"chapters":null,"format":"MANGA","countryOfOrigin":"JP"}]}}}"#;

    struct Canned {
        response: String,
        calls: RefCell<usize>,
    }

    impl Transport for Canned {
        fn post(&self, _body: &str) -> Result<String> {
            *self.calls.borrow_mut() += 1;
            Ok(self.response.clone())
        }
    }

    fn client(response: &str, cache_dir: Option<PathBuf>) -> AniList<Canned> {
        AniList::with_transport(
            Canned {
                response: response.to_string(),
                calls: RefCell::new(0),
            },
            cache_dir,
        )
    }

    #[test]
    fn reads_manga_details_into_metadata() {
        let manga = client(MADE_IN_ABYSS, None).manga(85406).unwrap();
        assert_eq!(manga.start_date.as_deref(), Some("2012-10-20"));
        assert_eq!(manga.tags, vec!["Survival"]);
        let description = manga.description.clone().unwrap();
        assert!(description.starts_with("The enormous pit"));
        assert!(!description.contains("secret") && !description.contains("<br>"));

        let metadata = to_metadata(&manga, true);
        assert_eq!(metadata.series.as_deref(), Some("Made in Abyss"));
        assert_eq!(metadata.right_to_left, Some(true));
        let roles: Vec<(&str, Role)> = metadata
            .creators
            .iter()
            .map(|c| (c.name.as_str(), c.role))
            .collect();
        assert_eq!(
            roles,
            vec![
                ("Akihito Tsukushi", Role::Author),
                ("Akihito Tsukushi", Role::Artist),
                ("Beni Axia Conrad", Role::Translator)
            ]
        );
        assert!(metadata.genres.contains(&"Survival".to_string()));
    }

    #[test]
    fn search_prefers_an_exact_title_match() {
        let results = client(SEARCH, None).search("Made in Abyss").unwrap();
        assert_eq!(results.len(), 2);
        assert_eq!(best_match(&results, "made in abyss").unwrap().id, 85406);
        assert_eq!(best_match(&results, "something else").unwrap().id, 101);
    }

    #[test]
    fn answers_are_cached_on_disk() {
        let directory =
            std::env::temp_dir().join(format!("anilist-cache-test-{}", std::process::id()));
        let anilist = client(SEARCH, Some(directory.clone()));
        anilist.search("Made in Abyss").unwrap();
        anilist.search("made in abyss").unwrap();
        assert_eq!(*anilist.transport.calls.borrow(), 1);
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn api_errors_are_reported() {
        let error = client(
            r#"{"errors":[{"message":"Not Found.","status":404}],"data":{"Media":null}}"#,
            None,
        )
        .manga(1)
        .unwrap_err();
        assert!(error.to_string().contains("Not Found."));
    }

    #[test]
    fn titles_fall_back_in_order() {
        let titles = Titles {
            romaji: Some("Sousou no Frieren".into()),
            english: None,
            native: None,
        };
        assert_eq!(titles.preferred(true), "Sousou no Frieren");
    }
}
