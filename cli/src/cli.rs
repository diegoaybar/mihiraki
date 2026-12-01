use std::path::PathBuf;

use mihiraki_core::{
    Compression, Direction, ImageMode, Metadata, PageFormat, Role, Settings, SpreadMode,
};

pub const USAGE: &str = "\
Usage: mihiraki [OPTIONS] <INPUT>...
       mihiraki --check <EPUB>...

Convert comics into fixed-layout EPUB books for Apple Books.

Inputs:
  CBZ or ZIP files, PDF files made of page images, CBR or CB7 files
  (opened with the system tar), folders of images, or folders full of these.

Pages:
      --size <SIZE>       70, 80, 60 or original [default: 70]
                          percent of the original width and height, never
                          below 1200 px tall; original copies images as they are
      --format <F>        jpeg or avif [default: jpeg]
                          avif books are a quarter to a third smaller at the
                          same or better quality, but take about 13 times
                          longer to convert
      --compression <C>   compact, balanced or quality [default: compact]
      --extra-compression JPEG pages about 8% smaller, about 3 times slower
      --denoise           Smooth paper grain and scan noise on gray pages (off by
                          default: it also softens deliberate paper textures)
      --spreads <MODE>    Double-page images: split, whole or both [default: split]
      --rtl / --ltr       Force reading order [default: automatic, manga unless
                          the book or AniList says otherwise]
      --cover-page        Also show the cover as the first page
      --show-spine        Keep the Apple Books spine shadow between facing pages

Metadata:
      --anilist           Look the series up on AniList and use its details
      --anilist-id <ID>   Use this AniList manga id
      --romaji            Prefer romaji titles from AniList [default: English]
      --title <TEXT>      Book title
      --series <TEXT>     Series name
      --volume <N>        Volume number
      --author <NAME>     Author (story and art); repeat for more
      --language <CODE>   Language when the book has none [default: en]

Output:
  -o, --output <DIR>      Save the EPUBs in DIR [default: next to each input]
      --open              Add each finished book to Apple Books (macOS)
      --check             Check EPUBs instead of converting
  -h, --help              Show this help
  -V, --version           Show the version";

#[derive(Debug)]
pub struct Options {
    pub check: bool,
    pub open: bool,
    pub inputs: Vec<PathBuf>,
    pub output: Option<PathBuf>,
    pub settings: Settings,
    pub overrides: Metadata,
    pub anilist: bool,
    pub anilist_id: Option<u64>,
    pub prefer_english: bool,
}

#[derive(Debug)]
pub enum Command {
    Run(Box<Options>),
    Help,
    Version,
}

fn pick<T: Copy>(
    all: &[T],
    name: &str,
    of: impl Fn(T) -> &'static str,
    flag: &str,
) -> Result<T, String> {
    all.iter()
        .copied()
        .find(|item| of(*item) == name)
        .ok_or_else(|| {
            let names: Vec<&str> = all.iter().map(|item| of(*item)).collect();
            format!("{flag} must be one of {}, not {name}", names.join(", "))
        })
}

pub fn parse(args: &[String]) -> Result<Command, String> {
    let mut options = Options {
        check: false,
        open: false,
        inputs: Vec::new(),
        output: None,
        settings: Settings::default(),
        overrides: Metadata::default(),
        anilist: false,
        anilist_id: None,
        prefer_english: true,
    };
    let mut remaining = args.iter();
    let mut only_inputs = false;

    while let Some(argument) = remaining.next() {
        if only_inputs || !argument.starts_with('-') || argument == "-" {
            options.inputs.push(PathBuf::from(argument));
            continue;
        }
        let (flag, inline) = match argument.split_once('=') {
            Some((flag, value)) if argument.starts_with("--") => (flag, Some(value.to_string())),
            _ => (argument.as_str(), None),
        };
        let mut value = || -> Result<String, String> {
            inline
                .clone()
                .or_else(|| remaining.next().cloned())
                .ok_or_else(|| format!("{flag} needs a value"))
        };
        match flag {
            "-h" | "--help" => return Ok(Command::Help),
            "-V" | "--version" => return Ok(Command::Version),
            "-o" | "--output" => options.output = Some(PathBuf::from(value()?)),
            "--size" => {
                options.settings.image_mode =
                    pick(&ImageMode::ALL, &value()?, ImageMode::name, flag)?
            }
            "--format" => {
                options.settings.page_format =
                    pick(&PageFormat::ALL, &value()?, PageFormat::name, flag)?
            }
            "--compression" => {
                options.settings.compression =
                    pick(&Compression::ALL, &value()?, Compression::name, flag)?
            }
            "--spreads" => {
                options.settings.spreads =
                    pick(&SpreadMode::ALL, &value()?, SpreadMode::name, flag)?
            }
            "--rtl" => options.settings.direction = Direction::RightToLeft,
            "--ltr" => options.settings.direction = Direction::LeftToRight,
            "--denoise" => options.settings.denoise = true,
            "--extra-compression" => options.settings.extra_compression = true,
            "--cover-page" => options.settings.cover_page = true,
            "--show-spine" => options.settings.show_spine = true,
            "--language" => options.settings.language = value()?,
            "--anilist" => options.anilist = true,
            "--anilist-id" => {
                let text = value()?;
                options.anilist_id = Some(
                    text.parse()
                        .map_err(|_| format!("--anilist-id must be a number, not {text}"))?,
                );
                options.anilist = true;
            }
            "--romaji" => options.prefer_english = false,
            "--title" => options.overrides.title = Some(value()?),
            "--series" => options.overrides.series = Some(value()?),
            "--volume" => options.overrides.volume = Some(value()?),
            "--author" => {
                let name = value()?;
                options.overrides.add_creator(&name, Role::Author);
                options.overrides.add_creator(&name, Role::Artist);
            }
            "--open" => options.open = true,
            "--check" => options.check = true,
            "--" => only_inputs = true,
            _ => return Err(format!("unknown option {flag}")),
        }
    }

    if options.inputs.is_empty() {
        return Err("no input given".to_string());
    }
    Ok(Command::Run(Box::new(options)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(args: &[&str]) -> Options {
        let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
        match parse(&args).unwrap() {
            Command::Run(options) => *options,
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn defaults_to_70_percent_and_automatic_direction() {
        let options = run(&["book.cbz"]);
        assert_eq!(options.settings, Settings::default());
        assert_eq!(options.settings.image_mode, ImageMode::Scale70);
        assert!(!options.anilist && options.prefer_english);
    }

    #[test]
    fn reads_pages_and_metadata_flags() {
        let options = run(&[
            "--size=60",
            "--format",
            "avif",
            "--spreads",
            "both",
            "--ltr",
            "--cover-page",
            "--anilist-id",
            "85406",
            "--series",
            "Made in Abyss",
            "--volume",
            "2",
            "--author",
            "Akihito Tsukushi",
            "--open",
            "-o",
            "out",
            "a.cbz",
        ]);
        assert_eq!(options.settings.image_mode, ImageMode::Scale60);
        assert_eq!(options.settings.page_format, PageFormat::Avif);
        assert_eq!(options.settings.spreads, SpreadMode::Both);
        assert_eq!(options.settings.direction, Direction::LeftToRight);
        assert!(options.settings.cover_page && options.open && options.anilist);
        assert_eq!(options.anilist_id, Some(85406));
        assert_eq!(
            options.overrides.display_title("x"),
            "Made in Abyss Vol. 02"
        );
        assert_eq!(options.overrides.creators.len(), 2);
    }

    #[test]
    fn rejects_bad_values() {
        let error = |args: &[&str]| {
            parse(&args.iter().map(|a| a.to_string()).collect::<Vec<_>>()).unwrap_err()
        };
        assert!(error(&["--size", "huge", "a.cbz"]).contains("70, 80, 60, original"));
        assert!(error(&["--anilist-id", "abc", "a.cbz"]).contains("number"));
        assert!(error(&["--wat", "a.cbz"]).contains("unknown option"));
        assert!(error(&[]).contains("no input"));
    }
}
