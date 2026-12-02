use mihiraki_core::check::check_input;
use mihiraki_core::image_info::probe;
use mihiraki_core::process::Page;
use mihiraki_core::source::{Input, Source};
use mihiraki_core::{
    process_page, BookBuilder, BookSpec, Compression, Direction, Error, ImageMode, Metadata,
    PageFormat, Result, Settings, SpreadMode, Writer,
};
use mihiraki_imaging::Optimizer;

#[cfg(target_family = "wasm")]
mod wasm;

pub struct Converted {
    pub epub: Vec<u8>,
    pub summary_json: String,
}

pub struct Processed {
    pub bytes: Vec<u8>,
    pub note: Option<String>,
}

fn pick<T: Copy>(all: &[T], name: &str, name_of: fn(T) -> &'static str) -> Option<T> {
    all.iter().copied().find(|item| name_of(*item) == name)
}

pub fn parse_options(text: &str) -> Settings {
    let mut settings = Settings::default();
    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let value = value.trim();
        match key.trim() {
            "size" => {
                if let Some(mode) = pick(&ImageMode::ALL, value, ImageMode::name) {
                    settings.image_mode = mode;
                }
            }
            "format" => {
                if let Some(format) = pick(&PageFormat::ALL, value, PageFormat::name) {
                    settings.page_format = format;
                }
            }
            "compression" => {
                if let Some(compression) = pick(&Compression::ALL, value, Compression::name) {
                    settings.compression = compression;
                }
            }
            "direction" => {
                if let Some(direction) = pick(&Direction::ALL, value, Direction::name) {
                    settings.direction = direction;
                }
            }
            "spreads" => {
                if let Some(spreads) = pick(&SpreadMode::ALL, value, SpreadMode::name) {
                    settings.spreads = spreads;
                }
            }
            "cover_page" => settings.cover_page = value == "true",
            _ => {}
        }
    }
    settings
}

fn json_string(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for character in text.chars() {
        match character {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            character if (character as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", character as u32))
            }
            character => out.push(character),
        }
    }
    out.push('"');
    out
}

fn json_strings(items: &[String]) -> String {
    let quoted: Vec<String> = items.iter().map(|item| json_string(item)).collect();
    format!("[{}]", quoted.join(","))
}

pub struct Book {
    source: Source,
    builder: BookBuilder<Vec<u8>>,
}

impl Book {
    pub fn open(name: &str, input: Box<dyn Input>, options: &str) -> Result<Book> {
        let settings = parse_options(options);
        let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
        let mut source = Source::from_input(name, input)?;
        let spec = BookSpec {
            name: stem,
            folder: None,
            settings: &settings,
            overrides: &Metadata::default(),
        };
        let builder = BookBuilder::start(&mut source, &spec, Writer::new(Vec::new())?)?;
        Ok(Book { source, builder })
    }

    pub fn page_count(&self) -> usize {
        self.builder.page_names().len()
    }

    pub fn read_page(&mut self, index: usize) -> Result<(String, Vec<u8>)> {
        let name = self
            .builder
            .page_names()
            .get(index)
            .ok_or_else(|| Error::new(format!("there is no page {index}")))?
            .clone();
        let bytes = self.source.read_raw(&name)?.decode()?;
        Ok((name, bytes))
    }

    pub fn add_page(
        &mut self,
        index: usize,
        input_bytes: u64,
        processed: Option<Processed>,
    ) -> Result<()> {
        let page = match processed {
            None => None,
            Some(processed) => {
                let info = probe(&processed.bytes)
                    .ok_or_else(|| Error::new(format!("page {index} is not an image")))?;
                let name = self
                    .builder
                    .page_names()
                    .get(index)
                    .ok_or_else(|| Error::new(format!("there is no page {index}")))?
                    .clone();
                Some(Page {
                    name,
                    bytes: processed.bytes,
                    info,
                    note: processed.note,
                })
            }
        };
        self.builder.add(index, input_bytes, page)
    }

    pub fn added(&self) -> usize {
        self.builder.added()
    }

    pub fn finish(self) -> Result<Converted> {
        let (summary, epub) = self.builder.finish()?;
        let report = check_input(Box::new(std::io::Cursor::new(epub.clone())))?;
        let summary_json = format!(
            concat!(
                "{{\"title\":{},\"pages\":{},\"double_pages\":{},\"blank_pages\":{},",
                "\"chapters\":{},\"input_bytes\":{},\"output_bytes\":{},\"views\":{},",
                "\"broken_spreads\":{},\"misplaced_pairs\":{},\"skipped\":{},\"notes\":{}}}"
            ),
            json_string(&summary.title),
            summary.pages,
            summary.double_pages,
            summary.blank_pages,
            summary.chapters,
            summary.input_bytes,
            epub.len(),
            report.views,
            report.broken().len(),
            report.misplaced_pairs.len(),
            json_strings(&summary.skipped),
            json_strings(&summary.notes),
        );
        Ok(Converted { epub, summary_json })
    }
}

pub fn process(name: String, bytes: Vec<u8>, options: &str) -> Result<Option<Processed>> {
    let optimizer = Optimizer::new(&parse_options(options));
    Ok(
        process_page(&optimizer, name, bytes)?.map(|page| Processed {
            bytes: page.bytes,
            note: page.note,
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(width: u32, height: u32) -> Vec<u8> {
        let mut bytes = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
        bytes.extend_from_slice(&width.to_be_bytes());
        bytes.extend_from_slice(&height.to_be_bytes());
        bytes.extend_from_slice(&[8, 0, 0, 0, 0, 0, 0, 0, 0]);
        bytes
    }

    fn crc32(data: &[u8]) -> u32 {
        let mut crc = !0u32;
        for byte in data {
            crc ^= u32::from(*byte);
            for _ in 0..8 {
                crc = if crc & 1 == 1 {
                    0xedb8_8320 ^ (crc >> 1)
                } else {
                    crc >> 1
                };
            }
        }
        !crc
    }

    fn stored_zip(files: &[(&str, Vec<u8>)]) -> Vec<u8> {
        let mut zip = Vec::new();
        let mut directory = Vec::new();
        for (name, data) in files {
            let offset = zip.len() as u32;
            let fields = |signature: &[u8], central: bool| {
                let mut header = signature.to_vec();
                if central {
                    header.extend_from_slice(&20u16.to_le_bytes());
                }
                header.extend_from_slice(&[20, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
                header.extend_from_slice(&crc32(data).to_le_bytes());
                header.extend_from_slice(&(data.len() as u32).to_le_bytes());
                header.extend_from_slice(&(data.len() as u32).to_le_bytes());
                header.extend_from_slice(&(name.len() as u16).to_le_bytes());
                header.extend_from_slice(&0u16.to_le_bytes());
                if central {
                    header.extend_from_slice(&[0; 10]);
                    header.extend_from_slice(&offset.to_le_bytes());
                }
                header.extend_from_slice(name.as_bytes());
                header
            };
            zip.extend(fields(b"PK\x03\x04", false));
            zip.extend_from_slice(data);
            directory.extend(fields(b"PK\x01\x02", true));
        }
        let start = zip.len() as u32;
        zip.extend_from_slice(&directory);
        zip.extend_from_slice(b"PK\x05\x06\0\0\0\0");
        zip.extend_from_slice(&(files.len() as u16).to_le_bytes());
        zip.extend_from_slice(&(files.len() as u16).to_le_bytes());
        zip.extend_from_slice(&(directory.len() as u32).to_le_bytes());
        zip.extend_from_slice(&start.to_le_bytes());
        zip.extend_from_slice(&0u16.to_le_bytes());
        zip
    }

    #[test]
    fn options_fall_back_to_the_defaults() {
        let settings = parse_options("size=60\ncompression=quality\nformat=avif\nbogus\nsize=huge");
        assert_eq!(settings.image_mode, ImageMode::Scale60);
        assert_eq!(settings.compression, Compression::Quality);
        assert_eq!(settings.page_format, PageFormat::Avif);
        assert_eq!(settings.direction, Settings::default().direction);
    }

    #[test]
    fn json_strings_are_escaped() {
        assert_eq!(
            json_string("a \"b\"\\\n\u{1}"),
            "\"a \\\"b\\\"\\\\\\n\\u0001\""
        );
    }

    #[test]
    fn a_book_is_built_from_pages_processed_in_any_order() {
        let comic = stored_zip(&[
            ("p1.png", png(800, 1200)),
            ("p2.png", png(1600, 1200)),
            ("p3.png", png(800, 1200)),
        ]);
        let mut book = Book::open(
            "Dorohedoro v01.cbz",
            Box::new(std::io::Cursor::new(comic)),
            "size=original",
        )
        .unwrap();
        assert_eq!(book.page_count(), 3);
        assert!(book.read_page(3).is_err());
        let mut processed = Vec::new();
        for index in 0..book.page_count() {
            let (name, bytes) = book.read_page(index).unwrap();
            let input_bytes = bytes.len() as u64;
            let page = process(name, bytes, "size=original").unwrap();
            processed.push((index, input_bytes, page));
        }
        processed.reverse();
        for (index, input_bytes, page) in processed {
            book.add_page(index, input_bytes, page).unwrap();
        }
        assert_eq!(book.added(), 3);
        let converted = book.finish().unwrap();
        assert!(converted
            .summary_json
            .contains("\"title\":\"Dorohedoro Vol. 01\""));
        assert!(converted.summary_json.contains("\"double_pages\":1"));
        assert!(converted.summary_json.contains("\"broken_spreads\":0"));
    }
}
