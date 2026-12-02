use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::error::{Error, Result};
use crate::image_info::ImageInfo;
use crate::metadata::{file_as, Metadata, Role};
use crate::plan::{page_size, side_is_right, PageKind, PlannedPage};
use crate::zip::ZipWriter;

const CONTAINER_XML: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container">
<rootfiles>
<rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/>
</rootfiles>
</container>
"#;

const DISPLAY_OPTIONS_XML: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<display_options>
<platform name="*">
<option name="fixed-layout">true</option>
<option name="open-to-spread">false</option>
<option name="orientation-lock">none</option>
</platform>
</display_options>
"#;

const STYLE_CSS: &str = "@page { margin: 0; }
html, body { margin: 0; padding: 0; background: #ffffff; }
.page { position: absolute; top: 0; left: 0; overflow: hidden; background: #ffffff; }
.page img { position: absolute; top: 0; display: block; }
";

const IBOOKS_PREFIX: &str =
    "ibooks: http://vocabulary.itunes.apple.com/rdf/ibooks/vocabulary-extensions-1.0/";

pub struct EpubImage {
    pub id: String,
    pub href: String,
    pub name: String,
    pub info: ImageInfo,
}

pub struct Chapter {
    pub label: String,
    pub page_index: usize,
}

pub struct EpubBook<'a> {
    pub title: &'a str,
    pub language: &'a str,
    pub identifier: &'a str,
    pub metadata: &'a Metadata,
    pub right_to_left: bool,
    pub show_spine: bool,
    pub images: &'a [EpubImage],
    pub pages: &'a [PlannedPage],
    pub chapters: &'a [Chapter],
}

pub struct Writer<W: Write> {
    zip: ZipWriter<W>,
    stamp: Timestamp,
}

impl Writer<BufWriter<File>> {
    pub fn create(path: &Path) -> Result<Self> {
        let file = File::create(path).map_err(|error| Error::from(error).at(path))?;
        Self::new(BufWriter::with_capacity(1 << 20, file))
    }
}

impl<W: Write> Writer<W> {
    pub fn new(output: W) -> Result<Self> {
        let stamp = timestamp_now();
        let mut zip = ZipWriter::new(output, stamp.dos_time, stamp.dos_date);
        zip.add_stored("mimetype", b"application/epub+zip")?;
        zip.add_stored("META-INF/container.xml", CONTAINER_XML.as_bytes())?;
        zip.add_stored(
            "META-INF/com.apple.ibooks.display-options.xml",
            DISPLAY_OPTIONS_XML.as_bytes(),
        )?;
        zip.add_stored("OEBPS/style.css", STYLE_CSS.as_bytes())?;
        Ok(Writer { zip, stamp })
    }

    pub fn add_image(&mut self, href: &str, bytes: &[u8]) -> Result<()> {
        self.zip.add_stored(&format!("OEBPS/{href}"), bytes)
    }

    pub fn finish(mut self, book: &EpubBook) -> Result<W> {
        for (index, page) in book.pages.iter().enumerate() {
            let xhtml = page_xhtml(&book.images[page.image], page.kind);
            self.zip.add_stored(
                &format!("OEBPS/pages/{}.xhtml", page_id(index)),
                xhtml.as_bytes(),
            )?;
        }
        self.zip
            .add_stored("OEBPS/nav.xhtml", nav_xhtml(book).as_bytes())?;
        self.zip.add_stored(
            "OEBPS/content.opf",
            content_opf(book, &self.stamp.iso).as_bytes(),
        )?;
        let mut output = self.zip.finish()?;
        output.flush()?;
        Ok(output)
    }
}

pub fn page_id(index: usize) -> String {
    format!("p{:04}", index + 1)
}

pub fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn page_xhtml(image: &EpubImage, kind: PageKind) -> String {
    let (viewport_width, viewport_height) = page_size(&image.info, kind);
    let (title, body) = match kind {
        PageKind::Blank { .. } => ("Blank".to_string(), String::new()),
        PageKind::Full | PageKind::LeftHalf | PageKind::RightHalf => {
            let offset = if kind == PageKind::RightHalf {
                image.info.width / 2
            } else {
                0
            };
            let left = if offset == 0 {
                "0".to_string()
            } else {
                format!("-{offset}px")
            };
            let body = format!(
                "\n<img src=\"../{}\" alt=\"\" width=\"{}\" height=\"{}\" style=\"left:{left};\"/>\n",
                image.href, image.info.width, image.info.height
            );
            (escape(&image.name), body)
        }
    };
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE html>
<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops">
<head>
<title>{title}</title>
<meta name="viewport" content="width={viewport_width}, height={viewport_height}"/>
<link rel="stylesheet" type="text/css" href="../style.css"/>
</head>
<body>
<div class="page" style="width:{viewport_width}px;height:{viewport_height}px;">{body}</div>
</body>
</html>
"#
    )
}

fn nav_xhtml(book: &EpubBook) -> String {
    let items: String = book
        .chapters
        .iter()
        .map(|c| {
            format!(
                "<li><a href=\"pages/{}.xhtml\">{}</a></li>\n",
                page_id(c.page_index),
                escape(&c.label)
            )
        })
        .collect();
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE html>
<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops" xml:lang="{language}" lang="{language}">
<head>
<title>{title}</title>
</head>
<body>
<nav epub:type="toc" id="toc">
<h1>{title}</h1>
<ol>
{items}</ol>
</nav>
</body>
</html>
"#,
        title = escape(book.title),
        language = escape(book.language),
    )
}

fn creators_xml(metadata: &Metadata) -> String {
    let mut people: Vec<(&str, Vec<Role>)> = Vec::new();
    for creator in &metadata.creators {
        match people
            .iter_mut()
            .find(|(name, _)| name.eq_ignore_ascii_case(&creator.name))
        {
            Some((_, roles)) => roles.push(creator.role),
            None => people.push((&creator.name, vec![creator.role])),
        }
    }
    let mut xml = String::new();
    for (index, (name, roles)) in people.iter().enumerate() {
        let id = format!("creator{}", index + 1);
        let is_contributor = roles
            .iter()
            .all(|r| matches!(r, Role::Translator | Role::Editor));
        let element = if is_contributor {
            "dc:contributor"
        } else {
            "dc:creator"
        };
        xml.push_str(&format!(
            "<{element} id=\"{id}\">{}</{element}>\n",
            escape(name)
        ));
        xml.push_str(&format!(
            "<meta refines=\"#{id}\" property=\"file-as\">{}</meta>\n",
            escape(&file_as(name))
        ));
        for role in roles {
            xml.push_str(&format!(
                "<meta refines=\"#{id}\" property=\"role\" scheme=\"marc:relators\">{}</meta>\n",
                role.marc_code()
            ));
        }
    }
    xml
}

fn content_opf(book: &EpubBook, modified: &str) -> String {
    let meta = book.metadata;
    let prefix = if book.show_spine {
        String::new()
    } else {
        format!(" prefix=\"{IBOOKS_PREFIX}\"")
    };
    let mut opf = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<package xmlns=\"http://www.idpf.org/2007/opf\" version=\"3.0\" unique-identifier=\"book-id\" xml:lang=\"{lang}\"{prefix}>\n<metadata xmlns:dc=\"http://purl.org/dc/elements/1.1/\">\n<dc:identifier id=\"book-id\">urn:uuid:{id}</dc:identifier>\n<dc:title id=\"title\">{title}</dc:title>\n<dc:language>{lang}</dc:language>\n",
        lang = escape(book.language),
        id = book.identifier,
        title = escape(book.title),
    );
    opf.push_str(&creators_xml(meta));
    if let Some(publisher) = &meta.publisher {
        opf.push_str(&format!(
            "<dc:publisher>{}</dc:publisher>\n",
            escape(publisher)
        ));
    }
    if let Some(date) = &meta.date {
        opf.push_str(&format!("<dc:date>{}</dc:date>\n", escape(date)));
    }
    if let Some(summary) = &meta.summary {
        opf.push_str(&format!(
            "<dc:description>{}</dc:description>\n",
            escape(summary)
        ));
    }
    for genre in &meta.genres {
        opf.push_str(&format!("<dc:subject>{}</dc:subject>\n", escape(genre)));
    }
    if let Some(series) = &meta.series {
        opf.push_str(&format!(
            "<meta property=\"belongs-to-collection\" id=\"series\">{}</meta>\n",
            escape(series)
        ));
        opf.push_str("<meta refines=\"#series\" property=\"collection-type\">series</meta>\n");
        if let Some(position) = meta.series_position() {
            opf.push_str(&format!(
                "<meta refines=\"#series\" property=\"group-position\">{}</meta>\n",
                escape(&position)
            ));
        }
    }
    opf.push_str(&format!(
        "<meta property=\"dcterms:modified\">{modified}</meta>\n"
    ));
    opf.push_str("<meta property=\"rendition:layout\">pre-paginated</meta>\n");
    opf.push_str("<meta property=\"rendition:spread\">landscape</meta>\n");
    if !book.show_spine {
        opf.push_str("<meta property=\"ibooks:binding\">false</meta>\n");
    }
    opf.push_str(&format!(
        "<meta name=\"cover\" content=\"{}\"/>\n",
        book.images[0].id
    ));
    opf.push_str("</metadata>\n<manifest>\n");
    opf.push_str("<item id=\"nav\" href=\"nav.xhtml\" media-type=\"application/xhtml+xml\" properties=\"nav\"/>\n");
    opf.push_str("<item id=\"style\" href=\"style.css\" media-type=\"text/css\"/>\n");
    for (index, image) in book.images.iter().enumerate() {
        let cover = if index == 0 {
            " properties=\"cover-image\""
        } else {
            ""
        };
        opf.push_str(&format!(
            "<item id=\"{}\" href=\"{}\" media-type=\"{}\"{cover}/>\n",
            image.id,
            image.href,
            image.info.format.media_type()
        ));
    }
    for index in 0..book.pages.len() {
        let id = page_id(index);
        opf.push_str(&format!(
            "<item id=\"{id}\" href=\"pages/{id}.xhtml\" media-type=\"application/xhtml+xml\"/>\n"
        ));
    }
    let direction = if book.right_to_left { "rtl" } else { "ltr" };
    opf.push_str(&format!(
        "</manifest>\n<spine page-progression-direction=\"{direction}\">\n"
    ));
    for index in 0..book.pages.len() {
        let side = if side_is_right(index, book.right_to_left) {
            "right"
        } else {
            "left"
        };
        opf.push_str(&format!(
            "<itemref idref=\"{}\" properties=\"rendition:page-spread-{side}\"/>\n",
            page_id(index)
        ));
    }
    opf.push_str("</spine>\n</package>\n");
    opf
}

fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = (day_of_year - (153 * month_index + 2) / 5 + 1) as u32;
    let month = if month_index < 10 {
        month_index + 3
    } else {
        month_index - 9
    } as u32;
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

struct Timestamp {
    iso: String,
    dos_time: u16,
    dos_date: u16,
}

fn timestamp_now() -> Timestamp {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let (year, month, day) = civil_from_days(seconds.div_euclid(86_400));
    let of_day = seconds.rem_euclid(86_400);
    let (hour, minute, second) = (of_day / 3600, of_day % 3600 / 60, of_day % 60);
    Timestamp {
        iso: format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z"),
        dos_time: ((hour << 11) | (minute << 5) | (second / 2)) as u16,
        dos_date: (((year - 1980).clamp(0, 127) << 9) as u32 | (month << 5) | day) as u16,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::metadata::Creator;

    #[test]
    fn computes_calendar_dates() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(20_787), (2026, 11, 30));
        assert_eq!(civil_from_days(11_016), (2000, 2, 29));
    }

    #[test]
    fn one_person_with_two_roles_is_one_creator() {
        let meta = Metadata {
            creators: vec![
                Creator {
                    name: "Akihito Tsukushi".into(),
                    role: Role::Author,
                },
                Creator {
                    name: "Akihito Tsukushi".into(),
                    role: Role::Artist,
                },
                Creator {
                    name: "Beni Axia Conrad".into(),
                    role: Role::Translator,
                },
            ],
            ..Metadata::default()
        };
        let xml = creators_xml(&meta);
        assert_eq!(xml.matches("<dc:creator ").count(), 1);
        assert_eq!(xml.matches("<dc:contributor ").count(), 1);
        assert!(
            xml.contains(">aut</meta>")
                && xml.contains(">art</meta>")
                && xml.contains(">trl</meta>")
        );
        assert!(xml.contains("Tsukushi, Akihito"));
    }
}
