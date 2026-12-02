use std::collections::HashMap;
use std::path::Path;

use crate::error::{Error, Result};
use crate::plan::view_number;
use crate::source::Input;
use crate::zip::ZipReader;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpreadPlacement {
    pub first_page: usize,
    pub second_page: usize,
    pub first_view: usize,
    pub second_view: usize,
}

impl SpreadPlacement {
    pub fn is_together(&self) -> bool {
        self.first_view == self.second_view
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MisplacedPair {
    pub first_page: usize,
    pub second_page: usize,
    pub first_print_page: u32,
}

#[derive(Clone, Debug, Default)]
pub struct Report {
    pub pages: usize,
    pub views: usize,
    pub spreads: Vec<SpreadPlacement>,
    pub print_pairs_checked: usize,
    pub misplaced_pairs: Vec<MisplacedPair>,
}

impl Report {
    pub fn broken(&self) -> Vec<&SpreadPlacement> {
        self.spreads.iter().filter(|s| !s.is_together()).collect()
    }

    pub fn is_ok(&self) -> bool {
        self.broken().is_empty() && self.misplaced_pairs.is_empty()
    }

    pub fn summary(&self) -> String {
        let broken = self.broken();
        let mut parts = vec![format!("{} pages", self.pages)];
        if self.spreads.is_empty() {
            parts.push("no split double pages".to_string());
        } else if broken.is_empty() {
            parts.push(format!(
                "double pages: {}, each opens in a single view",
                self.spreads.len()
            ));
        } else {
            let pages: Vec<String> = broken
                .iter()
                .map(|s| format!("{}–{}", s.first_page, s.second_page))
                .collect();
            parts.push(format!(
                "{} of {} double pages are split across two views (pages {})",
                broken.len(),
                self.spreads.len(),
                pages.join(", ")
            ));
        }
        if self.print_pairs_checked > 0 {
            if self.misplaced_pairs.is_empty() {
                parts.push("facing pages match the printed book".to_string());
            } else {
                let first = &self.misplaced_pairs[0];
                parts.push(format!(
                    "{} of {} facing pairs differ from the printed book (first: print pages {}–{} are not together)",
                    self.misplaced_pairs.len(),
                    self.print_pairs_checked,
                    first.first_print_page,
                    first.first_print_page + 1
                ));
            }
        }
        parts.join(", ")
    }
}

struct PageInfo {
    image: Option<String>,
    viewport_width: Option<u32>,
    image_width: Option<u32>,
    print_number: Option<(u32, Option<u32>)>,
}

impl PageInfo {
    fn is_half_of_image(&self) -> bool {
        matches!((self.viewport_width, self.image_width), (Some(v), Some(i)) if v < i)
    }
}

fn attribute(tag: &str, name: &str) -> Option<String> {
    let mut search = 0;
    while let Some(found) = tag[search..].find(name) {
        let start = search + found;
        search = start + name.len();
        let preceded_by_space = tag[..start].ends_with(|c: char| c.is_whitespace());
        let rest = tag[search..].trim_start();
        let Some(rest) = rest.strip_prefix('=') else {
            continue;
        };
        let rest = rest.trim_start();
        let quote = rest.chars().next()?;
        if !preceded_by_space || (quote != '"' && quote != '\'') {
            continue;
        }
        let value = &rest[1..];
        return value.find(quote).map(|end| value[..end].to_string());
    }
    None
}

fn tags<'a>(document: &'a str, name: &str) -> Vec<&'a str> {
    let open = format!("<{name}");
    let mut result = Vec::new();
    let mut rest = document;
    while let Some(start) = rest.find(&open) {
        let after = &rest[start + open.len()..];
        if after.starts_with(|c: char| c.is_whitespace() || c == '/' || c == '>') {
            if let Some(end) = after.find('>') {
                result.push(&after[..end]);
            }
        }
        rest = after;
    }
    result
}

fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' && index + 2 < bytes.len() {
            let high = (bytes[index + 1] as char).to_digit(16);
            let low = (bytes[index + 2] as char).to_digit(16);
            if let (Some(high), Some(low)) = (high, low) {
                decoded.push((high * 16 + low) as u8);
                index += 3;
                continue;
            }
        }
        decoded.push(bytes[index]);
        index += 1;
    }
    String::from_utf8_lossy(&decoded).into_owned()
}

fn resolve(base_file: &str, href: &str) -> String {
    let href = percent_decode(href.split('#').next().unwrap_or(href));
    let mut parts: Vec<&str> = base_file.split('/').collect();
    parts.pop();
    for part in href.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }
    parts.join("/")
}

struct Epub {
    reader: ZipReader,
}

impl Epub {
    fn text(&mut self, name: &str) -> Result<String> {
        let entry = self
            .reader
            .entries()
            .iter()
            .find(|e| e.name == name)
            .cloned()
            .ok_or_else(|| Error::new(format!("{name} is missing from the EPUB")))?;
        let bytes = self.reader.read(&entry)?;
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    }
}

fn print_number(title: &str) -> Option<(u32, Option<u32>)> {
    title
        .split(|c: char| c.is_whitespace() || c == '_')
        .find_map(|token| {
            let digits = token
                .strip_prefix('p')
                .or_else(|| token.strip_prefix('P'))?;
            let (first, second) = match digits.split_once('-') {
                Some((first, second)) => (first, Some(second)),
                None => (digits, None),
            };
            let is_number =
                |text: &str| !text.is_empty() && text.chars().all(|c| c.is_ascii_digit());
            if !is_number(first) || second.is_some_and(|second| !is_number(second)) {
                return None;
            }
            Some((
                first.parse().ok()?,
                second.and_then(|second| second.parse().ok()),
            ))
        })
}

fn title_of(document: &str) -> Option<&str> {
    let start = document.find("<title>")? + "<title>".len();
    let length = document[start..].find("</title>")?;
    Some(&document[start..start + length])
}

fn page_info(document: &str, page_path: &str) -> PageInfo {
    let viewport_width = tags(document, "meta")
        .into_iter()
        .filter(|tag| attribute(tag, "name").as_deref() == Some("viewport"))
        .find_map(|tag| attribute(tag, "content"))
        .and_then(|content| {
            content.split(',').find_map(|part| {
                let (key, value) = part.split_once('=')?;
                (key.trim() == "width")
                    .then(|| value.trim().parse().ok())
                    .flatten()
            })
        });
    let image_tag = tags(document, "img").into_iter().next();
    PageInfo {
        image: image_tag
            .and_then(|tag| attribute(tag, "src"))
            .map(|src| resolve(page_path, &src)),
        viewport_width,
        image_width: image_tag
            .and_then(|tag| attribute(tag, "width"))
            .and_then(|w| w.parse().ok()),
        print_number: image_tag.and(title_of(document)).and_then(print_number),
    }
}

fn is_spread_pair(first: &PageInfo, second: &PageInfo) -> bool {
    match (&first.image, &second.image) {
        (Some(a), Some(b)) if a == b => first.is_half_of_image() && second.is_half_of_image(),
        (Some(a), Some(b)) => a.contains("-kcc-b") && b.contains("-kcc-c"),
        _ => false,
    }
}

pub fn check_epub(path: &Path) -> Result<Report> {
    check_reader(ZipReader::open(path)?)
}

pub fn check_input(input: Box<dyn Input>) -> Result<Report> {
    check_reader(ZipReader::from_input(input)?)
}

fn check_reader(reader: ZipReader) -> Result<Report> {
    let mut epub = Epub { reader };
    let container = epub.text("META-INF/container.xml")?;
    let package_path = tags(&container, "rootfile")
        .into_iter()
        .find_map(|tag| attribute(tag, "full-path"))
        .ok_or_else(|| Error::new("container.xml does not name a package file"))?;
    let package = epub.text(&package_path)?;

    let manifest: HashMap<String, String> = tags(&package, "item")
        .into_iter()
        .filter_map(|tag| Some((attribute(tag, "id")?, attribute(tag, "href")?)))
        .collect();
    let spine: Vec<String> = tags(&package, "itemref")
        .into_iter()
        .filter(|tag| attribute(tag, "linear").as_deref() != Some("no"))
        .filter_map(|tag| attribute(tag, "idref"))
        .collect();

    let mut pages = Vec::with_capacity(spine.len());
    for idref in &spine {
        let href = manifest
            .get(idref)
            .ok_or_else(|| Error::new(format!("spine item {idref} is not in the manifest")))?;
        let page_path = resolve(&package_path, href);
        let document = epub.text(&page_path)?;
        pages.push(page_info(&document, &page_path));
    }

    let mut spreads = Vec::new();
    let mut numbers: Vec<Option<u32>> = pages
        .iter()
        .map(|p| p.print_number.map(|(first, _)| first))
        .collect();
    let mut pair_parity = None;
    let mut index = 0;
    while index + 1 < pages.len() {
        if is_spread_pair(&pages[index], &pages[index + 1]) {
            if let Some((first, second)) = pages[index].print_number {
                numbers[index + 1] = Some(second.unwrap_or(first + 1));
                pair_parity.get_or_insert(first % 2);
            }
            spreads.push(SpreadPlacement {
                first_page: index + 1,
                second_page: index + 2,
                first_view: view_number(index) + 1,
                second_view: view_number(index + 1) + 1,
            });
            index += 2;
        } else {
            index += 1;
        }
    }

    let mut print_pairs_checked = 0;
    let mut misplaced_pairs = Vec::new();
    if let Some(parity) = pair_parity {
        for index in 0..numbers.len().saturating_sub(1) {
            let (Some(first), Some(second)) = (numbers[index], numbers[index + 1]) else {
                continue;
            };
            if first == 0 || second != first + 1 || first % 2 != parity {
                continue;
            }
            print_pairs_checked += 1;
            if view_number(index) != view_number(index + 1) {
                misplaced_pairs.push(MisplacedPair {
                    first_page: index + 1,
                    second_page: index + 2,
                    first_print_page: first,
                });
            }
        }
    }

    Ok(Report {
        pages: pages.len(),
        views: pages
            .len()
            .checked_sub(1)
            .map_or(0, |last| view_number(last) + 1),
        spreads,
        print_pairs_checked,
        misplaced_pairs,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_attributes_in_either_quote_style() {
        let tag = r#" id='p1' href="pages/p 1.xhtml" data-id="x""#;
        assert_eq!(attribute(tag, "id").as_deref(), Some("p1"));
        assert_eq!(attribute(tag, "href").as_deref(), Some("pages/p 1.xhtml"));
        assert_eq!(attribute(tag, "missing"), None);
    }

    #[test]
    fn resolves_relative_paths() {
        assert_eq!(
            resolve("OEBPS/content.opf", "pages/p0001.xhtml"),
            "OEBPS/pages/p0001.xhtml"
        );
        assert_eq!(
            resolve("OEBPS/pages/p0001.xhtml", "../images/a%20b.jpg"),
            "OEBPS/images/a b.jpg"
        );
    }

    #[test]
    fn reads_print_page_numbers_from_scan_names() {
        let name = "Made in Abyss - c009 (v02) - p020-021 [dig] [The Edge] [Seven Seas] {HQ}";
        assert_eq!(print_number(name), Some((20, Some(21))));
        assert_eq!(
            print_number("Made in Abyss - c016 (v02) - p165 [Cover] [dig]"),
            Some((165, None))
        );
        assert_eq!(print_number("page 12"), None);
        assert_eq!(print_number("pXL scan"), None);
    }

    #[test]
    fn detects_halves_of_one_image() {
        let page = |viewport: u32| PageInfo {
            image: Some("OEBPS/images/img0005.jpg".into()),
            viewport_width: Some(viewport),
            image_width: Some(3200),
            print_number: None,
        };
        assert!(is_spread_pair(&page(1600), &page(1600)));
        assert!(!is_spread_pair(&page(3200), &page(3200)));
    }
}
