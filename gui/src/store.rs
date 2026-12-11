use std::fs;
use std::path::{Path, PathBuf};

use mihiraki_core::{Compression, Direction, ImageMode, PageFormat, Settings, SpreadMode};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Preferences {
    pub settings: Settings,
    pub output: Option<PathBuf>,
    pub add_to_books: bool,
    pub prefer_english: bool,
    pub auto_anilist: bool,
    pub check_updates: bool,
}

impl Default for Preferences {
    fn default() -> Self {
        Preferences {
            settings: Settings::default(),
            output: None,
            add_to_books: false,
            prefer_english: true,
            auto_anilist: true,
            check_updates: true,
        }
    }
}

fn settings_folder(name: &str) -> Option<PathBuf> {
    let home = PathBuf::from(std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"))?);
    Some(if cfg!(target_os = "macos") {
        home.join("Library/Application Support").join(name)
    } else {
        home.join(".config").join(name)
    })
}

fn settings_file() -> Option<PathBuf> {
    Some(settings_folder("mihiraki")?.join("settings.txt"))
}

fn previous_settings_file() -> Option<PathBuf> {
    Some(settings_folder("comic2books")?.join("settings.txt"))
}

fn find<T: Copy>(all: &[T], name: &str, of: impl Fn(T) -> &'static str) -> Option<T> {
    all.iter().copied().find(|item| of(*item) == name)
}

pub fn parse(text: &str) -> Preferences {
    let mut preferences = Preferences::default();
    let settings = &mut preferences.settings;
    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        match key {
            "direction" => {
                settings.direction =
                    find(&Direction::ALL, value, Direction::name).unwrap_or(settings.direction)
            }
            "spreads" => {
                settings.spreads =
                    find(&SpreadMode::ALL, value, SpreadMode::name).unwrap_or(settings.spreads)
            }
            "size" => {
                settings.image_mode =
                    find(&ImageMode::ALL, value, ImageMode::name).unwrap_or(settings.image_mode)
            }
            "format" => {
                settings.page_format =
                    find(&PageFormat::ALL, value, PageFormat::name).unwrap_or(settings.page_format)
            }
            "compression" => {
                settings.compression = find(&Compression::ALL, value, Compression::name)
                    .unwrap_or(settings.compression)
            }
            "denoise" => settings.denoise = value == "true",
            "extra_compression" => settings.extra_compression = value == "true",
            "show_spine" => settings.show_spine = value == "true",
            "cover_page" => settings.cover_page = value == "true",
            "language" if !value.is_empty() => settings.language = value.to_string(),
            "output" if !value.is_empty() && Path::new(value).is_dir() => {
                preferences.output = Some(PathBuf::from(value))
            }
            "add_to_books" => preferences.add_to_books = value == "true",
            "prefer_english" => preferences.prefer_english = value != "false",
            "auto_anilist" => preferences.auto_anilist = value != "false",
            "check_updates" => preferences.check_updates = value != "false",
            _ => {}
        }
    }
    preferences
}

pub fn format(preferences: &Preferences) -> String {
    let settings = &preferences.settings;
    let output = preferences
        .output
        .as_ref()
        .map(|p| p.display().to_string())
        .unwrap_or_default();
    format!(
        "direction={}\nspreads={}\nsize={}\nformat={}\ncompression={}\nextra_compression={}\ndenoise={}\nshow_spine={}\ncover_page={}\nlanguage={}\noutput={output}\nadd_to_books={}\nprefer_english={}\nauto_anilist={}\ncheck_updates={}\n",
        settings.direction.name(),
        settings.spreads.name(),
        settings.image_mode.name(),
        settings.page_format.name(),
        settings.compression.name(),
        settings.extra_compression,
        settings.denoise,
        settings.show_spine,
        settings.cover_page,
        settings.language,
        preferences.add_to_books,
        preferences.prefer_english,
        preferences.auto_anilist,
        preferences.check_updates
    )
}

pub fn load() -> Preferences {
    settings_file()
        .and_then(|path| fs::read_to_string(path).ok())
        .or_else(|| previous_settings_file().and_then(|path| fs::read_to_string(path).ok()))
        .map(|text| parse(&text))
        .unwrap_or_default()
}

pub fn save(preferences: &Preferences) -> std::io::Result<()> {
    let Some(path) = settings_file() else {
        return Ok(());
    };
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    fs::write(path, format(preferences))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preferences_round_trip() {
        let mut preferences = Preferences::default();
        preferences.settings.image_mode = ImageMode::Scale60;
        preferences.settings.compression = Compression::Compact;
        preferences.settings.page_format = PageFormat::Avif;
        preferences.settings.direction = Direction::LeftToRight;
        preferences.settings.cover_page = true;
        preferences.add_to_books = true;
        preferences.prefer_english = false;
        preferences.auto_anilist = false;
        preferences.check_updates = false;
        preferences.settings.extra_compression = true;
        assert_eq!(parse(&format(&preferences)), preferences);
    }

    #[test]
    fn unknown_values_keep_defaults() {
        let preferences = parse("size=gigantic\nspreads=sideways\nnonsense\n");
        assert_eq!(preferences, Preferences::default());
    }
}
