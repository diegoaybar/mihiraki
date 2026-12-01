<p align="center">
  <img src="site/assets/icon-256.png" width="112" height="112" alt="Mihiraki app icon">
</p>

<h1 align="center">Mihiraki</h1>

<p align="center"><strong>Manga, the way it was printed.</strong></p>

<p align="center">
  Mihiraki (見開き, "two-page spread") turns CBZ, PDF and other manga files into Apple Books EPUBs.<br>
  Double-page spreads open together, facing pages match the printed volume, and the books take about 85% less space.
</p>

<p align="center">
  <a href="../../releases/latest"><strong>Download for macOS</strong></a>
  &nbsp;·&nbsp;
  <a href="https://diegoaybar.github.io/mihiraki/">Website</a>
  &nbsp;·&nbsp;
  <a href="#command-line">Command line</a>
  &nbsp;·&nbsp;
  <a href="#build-from-source">Build from source</a>
</p>

<p align="center">
  <a href="../../actions/workflows/ci.yml"><img src="../../actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="../../releases/latest"><img src="https://img.shields.io/github/v/release/diegoaybar/mihiraki?label=release" alt="Latest release"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-ISC-7c4dff" alt="ISC license"></a>
</p>

<p align="center">Free and open source. Native for Apple Silicon.</p>

![The Mihiraki window with thirteen volumes of Give My Regards to Black Jack in the queue. The first volume is open on a two-page spread, and the inspector shows it went from 404 MB to 54.9 MB, 86% less space.](site/assets/app-1x.webp)

<p align="center"><sub>Thirteen volumes of <cite>Give My Regards to Black Jack</cite>, queued and converting.</sub></p>

## Spreads that open whole

Apple Books doesn't read which pages belong together. It shows the first page on its own, then pairs the rest in order: 2 with 3, 4 with 5, and so on.

So a single missing or extra scan shifts every page after it, and a two-page spread ends up cut across two views. Mihiraki counts the pages the same way and adds a blank page exactly where one is needed, as early as possible.

![As scanned, the double page is cut across views 3 and 4. With Mihiraki, one blank page after the opening page, and the double page opens whole.](docs/pairing.svg)

## A sixth of the space. The same pages.

Pages are scaled to 70% of their original size with a Lanczos filter and re-encoded with mozjpeg at settings measured on real manga, or as AVIF for even smaller books. Gray pages are stored as single-channel images. Turn on extra compression for books about 8% smaller, at three times the conversion time.

![Size of the same 198 pages: the original PDF is 360 MB; at 80% size 74 MB; at 70% size, the default, 59 MB; with extra compression 54 MB; at 60% size 41 MB.](docs/size.svg)

## Two engines. Your call.

Every page can be written as **JPEG** (the default) or as **AVIF**. JPEG converts a volume in seconds and opens in every reader. AVIF makes the same books a quarter to a third smaller, with pages that score at least as high against the original, but converting takes about 13 times longer. AVIF books need macOS 13 or iOS 16 and later.

| Volume | Original | Compression | JPEG | AVIF |
|---|---|---|---|---|
| *Give My Regards to Black Jack* Vol. 6, 220-page PDF | 393 MB | **Compact** | 62.4 MB · 8 s · SSIM 0.972 | **46.8 MB** · 113 s · SSIM 0.981 |
| | | Balanced | 70.3 MB · 8 s · SSIM 0.978 | 53.3 MB · 124 s · SSIM 0.984 |
| | | Quality | 82.6 MB · 8 s · SSIM 0.984 | 59.2 MB · 129 s · SSIM 0.986 |
| *Rosario+Vampire* Vol. 1, 191-page CBZ | 180 MB | **Compact** | 61.0 MB · 9 s · SSIM 0.987 | **42.1 MB** · 117 s · SSIM 0.989 |
| | | Balanced | 68.1 MB · 9 s · SSIM 0.989 | 48.0 MB · 125 s · SSIM 0.991 |
| | | Quality | 79.0 MB · 8 s · SSIM 0.992 | 53.3 MB · 137 s · SSIM 0.992 |

<sub>70% page size, two CPU cores. SSIM is measured against the original page on every fourth page, with `cargo run --release -p mihiraki-imaging --example measure -- book.cbz 4`.</sub>

## Look closer. Then decide.

The app puts any page next to its optimized version with your current settings and measures the difference: file size, resolution, structural similarity and the time it took.

![A detail of page 49 of the official PDF (2.2 MB, 1414 × 2000) next to the Mihiraki page (363 KB, 990 × 1400).](docs/comparison.jpg)

| Original | Optimized | Size reduction | SSIM |
|---|---|---|---|
| 2.2 MB · 1414 × 2000 | 363 KB · 990 × 1400 | **−84%** · 0.1 s for this page | 0.973 · PSNR 26.7 dB |

## Everything a volume needs

| | |
|---|---|
| **Checked after every conversion**<br>The finished EPUB is read back to confirm every spread opens in one view and numbered pages face their printed partners. | **A preview of every view**<br>Flip through the book as Apple Books will pair it, in two-page or single-page mode, or compare any page with its optimized version. |
| **Book details filled in**<br>Series, volume, authors and chapters come from `ComicInfo.xml`, PDF outlines, file names or an automatic [AniList](https://anilist.co) match, so volumes line up on your shelf. | **Small, sharp and quick**<br>Full-resolution Lanczos resizing and mozjpeg at measured settings: a 200-page volume in about 9 seconds on two cores. Or AVIF, for books up to a third smaller. |
| **Reads what you have**<br>CBZ and ZIP files, PDFs made of page images, CBR and CB7 archives or plain folders. Drop a whole series at once. | **App or command line**<br>A native Mac app in English and Spanish, and a `mihiraki` command for scripts and whole folders. |

## How it works

1. **Drop your comics.** Drag CBZ or PDF files, or a folder of volumes, onto the window.
2. **Preview and compare.** See how every pair of pages will face, and any page next to its optimized version.
3. **Convert.** Each book is checked and, if you like, sent straight to Apple Books.

## Get Mihiraki

Download `Mihiraki-…-macos-arm64.zip` from the [latest release](../../releases/latest), unzip it and drag **Mihiraki** into Applications. It needs a Mac with Apple Silicon.

The app isn't notarized by Apple yet, so the first time, right-click it and choose **Open**, then **Open** again (or run `xattr -dr com.apple.quarantine /Applications/Mihiraki.app`).

### Command line

The `mihiraki` command is in the same release (`mihiraki-…-macos-arm64.tar.gz`), or install it with Rust:

```sh
cargo install --git https://github.com/diegoaybar/mihiraki mihiraki
```

```sh
mihiraki "Made in Abyss v02.cbz"                   # 70% size, EPUB next to the CBZ
mihiraki --size 60 *.cbz *.pdf                     # smaller pages
mihiraki --format avif *.cbz                       # AVIF pages, the smallest books
mihiraki ~/Manga/Made\ in\ Abyss --anilist --open  # whole folder, AniList details, add to Books
mihiraki --check book.epub                         # check an existing EPUB
```

Run `mihiraki --help` for every option.

### Build from source

Install Rust from [rustup.rs](https://rustup.rs), then in this folder:

```sh
gui/make-app.sh                 # builds gui/Mihiraki.app
cargo install --path cli        # installs the `mihiraki` command
```

The first build downloads the libraries and takes a few minutes. On Linux, `cargo build` builds the libraries and the command; the window app also needs the WebKitGTK development packages.

## Settings

<details>
<summary><strong>Page size and compression</strong></summary>

| Page size | Pages |
|---|---|
| **70%** (default) | Every page scaled to 70% of its width and height. |
| **80%** | 80% of the width and height. |
| **60%** | 60% of the width and height, for the smallest books. |
| **Original** | Copied byte for byte. |

The scaled sizes never make a page shorter than 1200 px, so small scans stay readable. Pages are decoded at full resolution and resized with a Lanczos filter, and pages scaled below 80% are lightly sharpened.

**Format** is **JPEG** (the default) or **AVIF** (`--format avif`). JPEG pages are encoded with mozjpeg; AVIF pages with the rav1e AV1 encoder, in 10-bit 4:2:0 for the widest support.

**Compression** is mozjpeg quality 80 (**Compact**, the default), 85 (**Balanced**) or 90 (**Quality**), always progressive. For AVIF the same three levels are set so each one scores at least as high SSIM as its JPEG level. **Extra compression** (`--extra-compression`, JPEG only) turns on trellis quantization: books about 8% smaller at the same visual quality, three times slower.

**Smooth scan noise** (off by default, `--denoise`) runs an edge-preserving filter over gray pages before they are resized. It helps noisy scans, but on clean digital volumes it saves little and flattens paper textures that artists draw on purpose.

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
- PNG, WebP and PDF pages become JPEG or AVIF. Ten real pages saved as PNG (39 MB) or WebP (21 MB) came out at 8.8 MB as JPEG either way.
- Yellowed or faded scans get their paper whitened and their ink darkened. Clean scans are left alone.
- A damaged page is kept as it is, with a note, rather than turned into a gray block.

</details>

<details>
<summary><strong>Book details</strong></summary>

The details come from four places, and the first one that has a value wins:

1. What you type in the window, or pass on the command line.
2. AniList, if you looked the series up.
3. `ComicInfo.xml` inside the archive: series, volume, writer, artist, translator, publisher, date, genres, language, chapter bookmarks, and the reading direction from its `Manga` field. For a PDF, its title, author and outline.
4. The file names. `Made in Abyss v02 (2018) (Digital) (LuCaZ).cbz` gives series *Made in Abyss*, volume 2, year 2018. A file named with a code, like `enbj013.pdf` inside a folder called `Give My Regards to Black Jack`, takes its series from the folder and its volume from the code.

The EPUB gets a title like "Made in Abyss Vol. 02" grouped in a series, authors with their roles and sort names, publisher, date, summary, genres, a table of contents with one entry per chapter, and the same book ID every time you convert a volume, so Apple Books recognizes a re-converted volume as the same book.

</details>

<details>
<summary><strong>Limits</strong></summary>

- The EPUB can't be larger than 4 GB.
- Only stored and deflate compression inside zip files is supported; ordinary CBZ files use those two. CBR and CB7 files are unpacked with the `tar` built into macOS.
- PDFs are read when each page is a scanned image (JPEG, 8-bit gray or RGB, or 1-bit), which is how digital manga PDFs are made. Vector drawings and text are not rendered. Encrypted PDFs are not supported.
- GIF and animated WebP pages are copied as they are.
- AniList needs internet. Its answers are cached in `~/Library/Caches/mihiraki` for 7 days (searches) or 30 days (series details).

</details>

See [ARCHITECTURE.md](ARCHITECTURE.md) for how the code is organized and how every default was measured.

## Credits

Manga pages: *Give My Regards to Black Jack* by SHUHO SATO (佐藤秀峰), used under the author's [free use terms](https://densho810.com/free/). Interface components from [Rust/UI](https://rust-ui.com); page layout rules first explored in [Kindle Comic Converter](https://github.com/ciromattia/kcc).

Not affiliated with Apple. Apple Books is a trademark of Apple Inc.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). Licensed under the [ISC License](LICENSE); third-party notices are in [LICENSE-THIRD-PARTY.md](LICENSE-THIRD-PARTY.md).
