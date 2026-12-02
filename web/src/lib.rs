use std::sync::atomic::AtomicBool;

use mihiraki_core::check::check_input;
use mihiraki_core::source::{Input, Source};
use mihiraki_core::{
    write_epub, BookRequest, Compression, Direction, ImageMode, Metadata, PageFormat, Result,
    Settings, SpreadMode, Writer,
};
use mihiraki_imaging::Optimizer;

#[cfg(target_family = "wasm")]
mod wasm;

pub struct Converted {
    pub epub: Vec<u8>,
    pub summary_json: String,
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

pub fn convert(
    name: &str,
    input: Box<dyn Input>,
    options: &str,
    progress: &mut dyn FnMut(usize, usize),
) -> Result<Converted> {
    let settings = parse_options(options);
    let stem = name
        .rsplit_once('.')
        .map_or(name, |(stem, _)| stem)
        .to_string();
    let source = Source::from_input(name, input)?;
    let cancel = AtomicBool::new(false);
    let optimizer = Optimizer::new(&settings);
    let request = BookRequest {
        name: &stem,
        folder: None,
        settings: &settings,
        overrides: &Metadata::default(),
        processor: &optimizer,
        cancel: &cancel,
    };
    let (summary, epub) = write_epub(source, &request, Writer::new(Vec::new())?, progress)?;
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

#[cfg(test)]
mod tests {
    use super::*;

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
}
