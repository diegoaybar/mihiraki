mod cli;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::atomic::AtomicBool;
use std::time::Instant;

use cli::{Command, Options};
use mihiraki_anilist::AniList;
use mihiraki_core::check::check_epub;
use mihiraki_core::source::expand_inputs;
use mihiraki_core::{
    book_name, convert, detect, human_size, open_in_apple_books, unique_output_path,
    ConvertRequest, Metadata,
};
use mihiraki_imaging::Optimizer;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match cli::parse(&args) {
        Ok(Command::Run(options)) if options.check => check_books(&options.inputs),
        Ok(Command::Run(options)) => convert_books(&options),
        Ok(Command::Help) => {
            println!("{}", cli::USAGE);
            ExitCode::SUCCESS
        }
        Ok(Command::Version) => {
            println!("mihiraki {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("error: {message}\n\n{}", cli::USAGE);
            ExitCode::from(2)
        }
    }
}

fn check_books(inputs: &[PathBuf]) -> ExitCode {
    let mut problems = 0;
    for input in inputs {
        match check_epub(input) {
            Ok(report) => {
                let mark = if report.is_ok() { "ok" } else { "PROBLEM" };
                println!("{mark}: {}: {}", input.display(), report.summary());
                for spread in &report.spreads {
                    let state = if spread.is_together() {
                        "together"
                    } else {
                        "SPLIT"
                    };
                    println!(
                        "    pages {:>4}–{:<4} views {:>3} and {:<3} {state}",
                        spread.first_page,
                        spread.second_page,
                        spread.first_view,
                        spread.second_view
                    );
                }
                for pair in &report.misplaced_pairs {
                    println!(
                        "    print pages {}–{} are on EPUB pages {}–{}, which open in different views",
                        pair.first_print_page,
                        pair.first_print_page + 1,
                        pair.first_page,
                        pair.second_page
                    );
                }
                problems += usize::from(!report.is_ok());
            }
            Err(error) => {
                eprintln!("error: {}: {error}", input.display());
                problems += 1;
            }
        }
    }
    if problems == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn anilist_metadata(options: &Options, input: &Path, counter: &str) -> Option<Metadata> {
    if !options.anilist {
        return None;
    }
    let anilist = AniList::new();
    let result = match options.anilist_id {
        Some(id) => anilist.manga(id),
        None => {
            let series = options
                .overrides
                .series
                .clone()
                .or_else(|| detect(input).ok().and_then(|d| d.metadata.series))
                .unwrap_or_else(|| book_name(input));
            anilist.lookup(&series)
        }
    };
    match result {
        Ok(manga) => {
            let url = manga.site_url.clone().unwrap_or_default();
            println!(
                "{counter}   AniList: {} {url}",
                manga.titles.preferred(options.prefer_english)
            );
            Some(mihiraki_anilist::to_metadata(
                &manga,
                options.prefer_english,
            ))
        }
        Err(error) => {
            eprintln!("{counter}   AniList lookup skipped: {error}");
            None
        }
    }
}

fn convert_books(options: &Options) -> ExitCode {
    if let Some(output) = &options.output {
        if let Err(error) = fs::create_dir_all(output) {
            eprintln!("error: cannot create {}: {error}", output.display());
            return ExitCode::FAILURE;
        }
    }

    let (jobs, problems) = expand_inputs(&options.inputs);
    for problem in &problems {
        eprintln!("skipped {problem}");
    }

    let optimizer = Optimizer::new(&options.settings);
    let cancel = AtomicBool::new(false);
    let mut failures = problems.len();
    for (index, input) in jobs.iter().enumerate() {
        let counter = format!("[{}/{}]", index + 1, jobs.len());
        let directory = match &options.output {
            Some(output) => output.clone(),
            None => input.parent().map(Path::to_path_buf).unwrap_or_default(),
        };
        let output = unique_output_path(&directory, &book_name(input));
        let mut overrides = options.overrides.clone();
        if let Some(online) = anilist_metadata(options, input, &counter) {
            overrides.merge_missing(&online);
        }
        let started = Instant::now();
        let request = ConvertRequest {
            input,
            output: &output,
            settings: &options.settings,
            overrides: &overrides,
            processor: &optimizer,
            cancel: &cancel,
        };
        match convert(&request, &mut |_, _| {}) {
            Ok(summary) => {
                println!(
                    "{counter} {} -> {}\n{counter}   \"{}\", {} pages, {} chapters, {} -> {} in {:.1}s",
                    input.display(),
                    summary.output.display(),
                    summary.title,
                    summary.pages,
                    summary.chapters,
                    human_size(summary.input_bytes),
                    human_size(summary.output_bytes),
                    started.elapsed().as_secs_f32()
                );
                for name in &summary.skipped {
                    eprintln!("{counter}   skipped {name}: not a JPEG, PNG, GIF or WebP image");
                }
                for note in &summary.notes {
                    eprintln!("{counter}   {note}");
                }
                match check_epub(&summary.output) {
                    Ok(report) if report.is_ok() => {
                        println!("{counter}   check: {}", report.summary())
                    }
                    Ok(report) => {
                        failures += 1;
                        eprintln!("{counter}   check FAILED: {}", report.summary());
                    }
                    Err(error) => {
                        failures += 1;
                        eprintln!("{counter}   check could not read the EPUB: {error}");
                    }
                }
                if options.open {
                    if let Err(error) = open_in_apple_books(&summary.output) {
                        eprintln!("{counter}   {error}");
                    }
                }
            }
            Err(error) => {
                failures += 1;
                eprintln!("{counter} {}: {error}", input.display());
            }
        }
    }

    if failures > 0 || jobs.is_empty() {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}
