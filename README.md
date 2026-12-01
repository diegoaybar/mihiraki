# Mihiraki

**Mihiraki** (見開き, "two-page spread") turns CBZ, PDF and other manga and comic files into fixed-layout EPUB books for Apple Books. Pages pair up exactly like the printed book, double-page spreads open whole, and the books take about 85% less space with no visible quality loss.

[![CI](../../actions/workflows/ci.yml/badge.svg)](../../actions/workflows/ci.yml)

![The same pages as Apple Books pairs them: straight from the archive, and laid out by Mihiraki](docs/pairing.svg)

![A detail of the same page from the official PDF and from the Mihiraki book](docs/comparison.jpg)

*Give My Regards to Black Jack* Vol. 13, page 49 (detail): the 360 MB PDF becomes a 59 MB book in 9 seconds, and this page goes from 2.2 MB to 363 KB with a structural similarity (SSIM) of 0.973 to the original.

The project website lives in [`site/`](site) and is published to GitHub Pages by `.github/workflows/pages.yml`.

- A Mac app (Dioxus + [Rust/UI](https://rust-ui.com)) in English and Spanish, and a `mihiraki` command.
- CBZ, ZIP, PDF, CBR and CB7 files or plain folders, with JPEG, PNG or WebP pages.
- Pages resized at full resolution with a Lanczos filter and re-encoded with mozjpeg at measured settings; gray pages stored as single-channel JPEGs.
- A side-by-side comparison of any page with its optimized version: sizes, resolution, SSIM, PSNR and time.
- Series, authors, summaries and chapters from `ComicInfo.xml`, PDF outlines, file names or an automatic [AniList](https://anilist.co) match.
- A built-in checker that reads the EPUB back and proves every spread opens in one view.

## Install

Download `Mihiraki-…-macos-arm64.zip` from the [latest release](../../releases/latest), unzip it and drag **Mihiraki** into Applications. It needs a Mac with Apple Silicon.

The app isn't notarized by Apple yet, so the first time, right-click it and choose **Open**, then **Open** again. (Or run `xattr -dr com.apple.quarantine /Applications/Mihiraki.app`.)

The command-line tool is in the same release as `mihiraki-…-macos-arm64.tar.gz`.

## Build from source

Install Rust once (from [rustup.rs](https://rustup.rs)):

```sh
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

Then, in this folder:

```sh
gui/make-app.sh                 # builds gui/Mihiraki.app
cargo install --path cli        # installs the `mihiraki` command
```

The first build downloads the libraries and takes a few minutes. On Linux, `cargo build` builds the libraries and the command; the window app also needs the WebKitGTK development packages.

## The window app

The window has three columns: the **queue** of books on the left, a large **viewer** in the middle and an **inspector** on the right.

1. Drop CBZ or PDF files or folders onto the window, or use **Add** / **Folder** in the toolbar. A folder full of archives adds each one in volume order, with its cover.
2. Select a book to read it in the viewer exactly as Apple Books will pair its pages. Switch between two-page and one-page views, zoom, and turn pages with the arrow keys or the film strip, which runs right to left for manga.
3. Switch the viewer to **Compare** to see any page next to its optimized version with the current settings. Drag the line across the page; below it are the original and optimized sizes and resolutions, the size reduction, the time it took, and SSIM and PSNR against the original.
4. The inspector has three tabs:
   - **Output:** page size, compression, extra compression and reading order for every book, with double-page handling, the spine shadow and the cover page under **Page layout**. Choose where EPUBs are saved and whether they go straight to Apple Books.
   - **Details:** the series, volume, authors and summary that will be used, shown in gray. Type to override any of them, or fill them in from **AniList**. A book with no authors is looked up on AniList as soon as it is added; when exactly one series has the same title it is used, otherwise you pick from the results.
   - **Chapters:** the chapters found in `ComicInfo.xml` bookmarks, the PDF outline, the file names or the folders. Click one to turn the viewer to it.
5. Press **Convert**. Each book is checked after converting, and the inspector shows the original and EPUB sizes, the space saved, and the double and blank pages. A notification appears when a long batch finishes.

The window follows the system's light or dark appearance and language (English or Spanish).

## Page size and compression

| Page size | Pages |
|---|---|
| **70%** (default) | Every page scaled to 70% of its width and height. |
| **80%** | 80% of the width and height. |
| **60%** | 60% of the width and height, for the smallest books. |
| **Original** | Copied byte for byte. |

The scaled sizes never make a page shorter than 1200 px, so small scans stay readable. Pages are decoded at full resolution and resized with a Lanczos filter, and pages scaled below 80% are lightly sharpened.

**Smooth scan noise** (off by default, `--denoise` on the command line) runs an edge-preserving filter over gray pages before they are resized. It helps noisy scans, but on clean digital volumes it saves little and flattens paper textures that artists draw on purpose.

**Compression** is mozjpeg quality 80 (**Compact**, the default), 85 (**Balanced**) or 90 (**Quality**), always progressive.

**Extra compression** (off by default, `--extra-compression`) turns on mozjpeg's trellis quantization: books about 8% smaller at the same visual quality, but converting takes about three times longer.

*Give My Regards to Black Jack* Vol. 13, the official 198-page PDF (360 MB):

| Setting | Book | Time (2 cores) |
|---|---|---|
| 80%, Compact | 74 MB | 9 s |
| **70%, Compact (default)** | **59 MB** | **9 s** |
| 70%, Compact, extra compression | 54 MB | 28 s |
| 70%, Balanced | 67 MB | 9 s |
| 70%, Quality | 78 MB | 10 s |
| 60%, Compact | 41 MB | 8 s |

In every mode except Original:
- A page that's already at or below the target size and quality is copied untouched, so pages never lose quality twice.
- Gray pages stored as color become single-channel.
- PNG, WebP and PDF pages become JPEG. Ten real pages saved as PNG (39 MB) or WebP (21 MB) came out at 8.8 MB either way.
- Yellowed or faded scans get their paper whitened and their ink darkened. Clean scans like Made in Abyss are left alone, because the check looks at where the darkest and lightest pixels actually are.
- A damaged page is kept as it is, with a note, rather than turned into a gray block.

## Metadata

The book's details come from four places, in this order (the first one that has a value wins):

1. What you type in the window, or pass on the command line.
2. AniList, if you looked the series up.
3. `ComicInfo.xml` inside the archive: series, volume, writer, artist, translator, publisher, date, genres, language, chapter bookmarks, and the reading direction from its `Manga` field. For a PDF, its title, author and outline.
4. The file names. For example, `Made in Abyss v02 (2018) (Digital) (LuCaZ).cbz` gives series *Made in Abyss*, volume 2, year 2018. Page names like `Made in Abyss - c009 (v02) - p000 [dig] [The Edge of the Abyss] [Seven Seas] …` give chapter 9, its title and the publisher. A file named with a code, like `enbj013.pdf` inside a folder called `Give My Regards to Black Jack`, takes its series from the folder and its volume from the code.

The EPUB gets:
- The title "Made in Abyss Vol. 02", grouped in a series with its volume number, so Apple Books lists the volumes together in order.
- Authors with their roles (story, art, translation) and sort names, so "Akihito Tsukushi" sorts under T.
- Publisher, date, summary and genres.
- A table of contents with one entry per chapter, like "Chapter 9: The Depths' First Layer - The Edge of the Abyss".
- The same book ID every time you convert a volume, so Apple Books can recognize a re-converted volume as the same book.

## Command line

```sh
mihiraki "Made in Abyss v02.cbz"                   # 70% size, EPUB next to the CBZ
mihiraki --size 60 *.cbz *.pdf                     # smallest files
mihiraki ~/Manga/Made\ in\ Abyss --anilist --open  # whole folder, AniList details, add to Books
mihiraki --check book.epub                         # check an existing EPUB
```

Run `mihiraki --help` for every option.

## Pages that face each other

Apple Books shows the first page of a book on its own, then pairs pages in order: 2 with 3, 4 with 5, and so on. It ignores the "left page / right page" tags in the EPUB. Mihiraki places every page by that rule:

- By default the cover is only the book's cover on the shelf, and the book opens on the first page inside, like a printed volume.
- When the page count before a spread is odd (a missing or extra scan page), a blank page goes in as early as possible, so both halves of every spread land in one view.
- After converting, the EPUB is read back and checked: every spread must open in one view, and when the page files are numbered (`p020-021`), every pair must match the printed book.

## Limits

- The EPUB can't be larger than 4 GB.
- Only stored and deflate compression inside zip files is supported. Ordinary CBZ files use those two. CBR and CB7 files are unpacked with the `tar` built into macOS.
- PDFs are read when each page is a scanned image (JPEG, or 8-bit gray or RGB, or 1-bit), which is how digital manga PDFs are made. The largest image on each page becomes the page; vector drawings and text are not rendered. Encrypted PDFs are not supported.
- GIF and animated WebP pages are copied as they are. PNG and still WebP pages are converted to JPEG (transparent areas become white paper) when that makes them smaller or they need resizing.
- AniList needs internet. Its answers are saved in `~/Library/Caches/mihiraki` for 7 days (searches) or 30 days (series details).

See [ARCHITECTURE.md](ARCHITECTURE.md) for how the code is organized and why.

## Credits

The sample pages are from *Give My Regards to Black Jack* by SHUHO SATO (佐藤秀峰), used under the author's [free use terms](https://densho810.com/free/).

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). Licensed under the [ISC License](LICENSE); third-party notices are in [LICENSE-THIRD-PARTY.md](LICENSE-THIRD-PARTY.md).
