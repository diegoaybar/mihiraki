<p align="center">
  <img src="site/assets/icon-256.png" width="120" height="120" alt="Mihiraki app icon">
</p>

<h1 align="center">Mihiraki</h1>

<p align="center">
  <b>Manga, the way it was printed.</b><br>
  A free CBZ to EPUB and PDF to EPUB converter for manga on Apple Books: double-page spreads open together, facing pages match the printed volume, and books take about 85% less space. A native Mac app, or right in your browser on any device. Open source.
</p>

<p align="center">
  <a href="https://github.com/diegoaybar/mihiraki/releases/latest"><img src="https://img.shields.io/github/v/release/diegoaybar/mihiraki?label=release&color=7c4dff" alt="Latest release"></a>
  <a href="https://github.com/diegoaybar/mihiraki/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/diegoaybar/mihiraki/ci.yml?branch=main&label=CI" alt="CI status"></a>
  <img src="https://img.shields.io/badge/platform-macOS-lightgrey" alt="macOS">
  <img src="https://img.shields.io/badge/built%20with-Rust%20%2B%20Dioxus-dea584?logo=rust" alt="Built with Rust and Dioxus">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-ISC-green" alt="ISC license"></a>
</p>

<p align="center">
  <a href="https://github.com/diegoaybar/mihiraki/releases/latest/download/Mihiraki-macos.dmg"><img src="docs/download-macos.svg" height="64" alt="Download for macOS"></a>
  &nbsp;
  <a href="https://diegoaybar.github.io/mihiraki/convert/"><img src="docs/convert-online.svg" height="64" alt="Convert in your browser"></a>
</p>

<p align="center">
  <a href="https://diegoaybar.github.io/mihiraki/"><b>Website</b></a> ·
  <a href="https://diegoaybar.github.io/mihiraki/convert/"><b>Convert online</b></a> ·
  <a href="#download"><b>Download</b></a> ·
  <a href="#features">Features</a> ·
  <a href="#how-it-works">How it works</a> ·
  <a href="#performance">Performance</a> ·
  <a href="CONTRIBUTING.md">Contributing</a>
</p>

<p align="center">
  <img src="site/assets/app-1x.webp" width="100%" alt="The Mihiraki window with thirteen volumes of Give My Regards to Black Jack in the queue. The first volume is open on a two-page spread, and the inspector shows it went from 404 MB to 54.9 MB, 86% less space.">
</p>

> [!NOTE]
> Mihiraki is young and changing quickly. If a book doesn't look right in Apple Books, or you have an idea, please [open an issue](https://github.com/diegoaybar/mihiraki/issues), or better, send a pull request.

## Why Mihiraki

**📖 Spreads that open whole.** Apple Books pairs pages by counting, so one missing or extra scan cuts every double-page spread after it in half. Mihiraki counts the same way, adds a blank page exactly where one is needed, and reads the finished book back to check every spread.

**🪶 A sixth of the space.** A 360 MB PDF becomes a 59 MB book, and the pages still look like the original. Choose JPEG to convert a volume in seconds, or AVIF for books a quarter to a third smaller again.

**🔒 Yours, on your device.** No account and no cloud. Use the Mac app, or [convert right in your browser](https://diegoaybar.github.io/mihiraki/convert/) on any computer, iPhone or iPad: the engine runs on your device and your files are never uploaded. Your files never go over the network. What does: an AniList lookup, if you ask for one, and once a day the Mac app asks GitHub whether there is a newer version (turn that off in the Output tab).

## Features

### Spreads that open whole

<p align="center">
  <img src="docs/pairing.svg" width="100%" alt="As scanned, the double page is cut across views 3 and 4. With Mihiraki, one blank page after the opening page, and the double page opens whole.">
</p>

Apple Books shows the first page on its own, then pairs 2 with 3, 4 with 5, and so on. Mihiraki plans the book around that rule: it keeps the cover off the page count like a printed volume, finds double-page spreads, and adds a blank page as early as possible when the pairing would break. The preview shows every view before you convert.

### Smaller books, same pages

<p align="center">
  <img src="docs/size.svg" width="100%" alt="Size of the same 198 pages: the original PDF is 360 MB; at 80% size 74 MB; at 70% size, the default, 59 MB; with extra compression 54 MB; at 60% size 41 MB.">
</p>

Pages are scaled to 70% with a Lanczos filter and re-encoded at settings measured on real manga. Gray pages are stored as gray, yellowed paper is whitened, and a page that wouldn't get smaller is kept as it was.

### Two engines: JPEG or AVIF

| | JPEG | AVIF |
|---|---|---|
| Encoder | mozjpeg | rav1e (AV1) |
| *Black Jack* Vol. 6 (393 MB PDF) | 62.4 MB in 8 s | **46.8 MB** in 113 s |
| *Rosario+Vampire* Vol. 1 (180 MB CBZ) | 61.0 MB in 9 s | **42.1 MB** in 117 s |
| Opens in | every EPUB reader | Apple Books on macOS 13 or iOS 16 and later |

JPEG is the default. Each AVIF level scores at least as high as its JPEG level when compared with the original page.

### Look closer, then decide

<p align="center">
  <img src="docs/comparison.jpg" width="100%" alt="A detail of page 49 of the official PDF (2.2 MB, 1414 × 2000) next to the Mihiraki page (363 KB, 990 × 1400).">
</p>

Put any page next to its optimized version with your current settings, drag the divider, and read the numbers: file size, resolution, structural similarity (SSIM) and the time it took.

### And more

- **Book details filled in**: series, volume, authors and chapters from `ComicInfo.xml`, PDF outlines, file names or an [AniList](https://anilist.co) match, so volumes line up on your shelf.
- **Reads what you have**: CBZ and ZIP, PDFs made of page images, CBR and CB7, or plain folders. Drop a whole series at once.
- **Straight to Books**: each finished book can be added to Apple Books for you.
- **Your language**: English and Spanish, following the system language.
- **Stays up to date**: when a new version is out, the status bar says so, and Update installs it and reopens the app.
- **Command line**: the `mihiraki` command converts whole folders from scripts or Shortcuts.

## How it works

<p align="center">
  <img src="docs/pipeline.svg" width="100%" alt="How a volume becomes a book: 1 Read, 2 Clean up, 3 Resize and 4 Encode run on every page at once; 5 Pair, 6 Write and 7 Check build the book. On average, a 1.86 MB page of Black Jack Vol. 6 becomes 291 KB as JPEG or 216 KB as AVIF.">
</p>

Pages stream through a pipeline: one thread reads the archive, one worker per CPU core cleans up, resizes and encodes pages, and the writer puts them into the EPUB in reading order. At most three pages per worker are in flight, so memory stays flat on any book. The EPUB is written to a temporary file, renamed only once it is complete, then read back and checked.

| Part | Built with |
|---|---|
| Language | [Rust](https://www.rust-lang.org) 2021, 1.85 or later |
| EPUB, zip, PDF and PNG reading | Mihiraki's own code, on the Rust standard library alone |
| JPEG pages | [mozjpeg](https://github.com/mozilla/mozjpeg) |
| AVIF pages | [rav1e](https://github.com/xiph/rav1e) and [avif-serialize](https://crates.io/crates/avif-serialize), 10-bit 4:2:0 |
| WebP pages | [image-webp](https://crates.io/crates/image-webp) |
| Window app | [Dioxus](https://dioxuslabs.com) on the system WebView, [Rust/UI](https://rust-ui.com) components, Tailwind CSS |
| Book details | [AniList](https://anilist.co) GraphQL API, through the `curl` built into macOS |
| Updates | GitHub's releases API and the release's disk image, through the same `curl` |
| Releases and website | GitHub Actions and GitHub Pages |

Every default was measured on real volumes, not guessed. [ARCHITECTURE.md](ARCHITECTURE.md) explains each decision with its numbers.

## Download

### In your browser

Open **[diegoaybar.github.io/mihiraki/convert](https://diegoaybar.github.io/mihiraki/convert/)**, drop CBZ or PDF files, and download the books. It works in recent Safari, Chrome, Edge and Firefox, on Mac, Windows, Linux, iPhone, iPad and Android. The engine is the same Rust code compiled to WebAssembly: same page pairing, same JPEG settings, and every book is checked before you download it. A 388 MB PDF of *Black Jack* Vol. 6 became a 62.4 MB book in 20 seconds on an iPhone 15 Pro using one core, and pages now convert on several cores at once. AVIF, CBR, CB7 and AniList details are only in the Mac app for now.

### The Mac app

<p align="center">
  <a href="https://github.com/diegoaybar/mihiraki/releases/latest/download/Mihiraki-macos.dmg"><img src="docs/download-macos.svg" height="64" alt="Download for macOS"></a>
</p>

| Package | What it is | Requirements |
|---|---|---|
| [Mihiraki-macos.dmg](https://github.com/diegoaybar/mihiraki/releases/latest/download/Mihiraki-macos.dmg) | The app, to drag into Applications | macOS 11 or later, Apple Silicon or Intel |
| [Mihiraki-macos.zip](https://github.com/diegoaybar/mihiraki/releases/latest/download/Mihiraki-macos.zip) | The same app, zipped | macOS 11 or later, Apple Silicon or Intel |
| [mihiraki-cli-macos.tar.gz](https://github.com/diegoaybar/mihiraki/releases/latest/download/mihiraki-cli-macos.tar.gz) | The `mihiraki` command | macOS 11 or later, Apple Silicon or Intel |

Open the disk image and drag **Mihiraki** onto **Applications**. The app isn't notarized by Apple yet, so macOS blocks it the first time: try to open it once, then go to **System Settings › Privacy & Security** and click **Open Anyway**. Or run `xattr -dr com.apple.quarantine /Applications/Mihiraki.app` once.

Every release, with its notes and SHA-256 checksums, is on [GitHub Releases](https://github.com/diegoaybar/mihiraki/releases).

### Command line

```sh
tar -xzf mihiraki-cli-macos.tar.gz && sudo mv mihiraki /usr/local/bin/
# or, with Rust installed:
cargo install --git https://github.com/diegoaybar/mihiraki mihiraki
```

```sh
mihiraki "Made in Abyss v02.cbz"                   # 70% size, EPUB next to the CBZ
mihiraki --format avif *.cbz                       # AVIF pages, the smallest books
mihiraki ~/Manga/Made\ in\ Abyss --anilist --open  # whole folder, AniList details, add to Books
mihiraki --check book.epub                         # check an existing EPUB
```

Run `mihiraki --help` for every option.

### Build from source

Install Rust from [rustup.rs](https://rustup.rs), then in this folder:

```sh
gui/make-app.sh                 # builds gui/Mihiraki.app for this Mac
gui/make-app.sh --universal     # Apple Silicon and Intel in one app
cargo install --path cli        # installs the `mihiraki` command
```

The universal build needs both Rust targets (`rustup target add aarch64-apple-darwin x86_64-apple-darwin`) and `nasm` (`brew install nasm`). On Linux, `cargo build` builds the libraries and the command; the window app also needs the WebKitGTK development packages.

## Performance

Whole volumes at 70% size, on two CPU cores. SSIM compares each optimized page with the original (1.0 is identical) on every fourth page.

| Volume | Original | Compression | JPEG | AVIF |
|---|---:|---|---|---|
| *Give My Regards to Black Jack* Vol. 6, 220-page PDF | 393 MB | **Compact** | 62.4 MB · 8 s · 0.972 | **46.8 MB** · 113 s · 0.981 |
| | | Balanced | 70.3 MB · 8 s · 0.978 | 53.3 MB · 124 s · 0.984 |
| | | Quality | 82.6 MB · 8 s · 0.984 | 59.2 MB · 129 s · 0.986 |
| *Rosario+Vampire* Vol. 1, 191-page CBZ | 180 MB | **Compact** | 61.0 MB · 9 s · 0.987 | **42.1 MB** · 117 s · 0.989 |
| | | Balanced | 68.1 MB · 9 s · 0.989 | 48.0 MB · 125 s · 0.991 |
| | | Quality | 79.0 MB · 8 s · 0.992 | 53.3 MB · 137 s · 0.992 |

<sub>Reproduce with `cargo run --release -p mihiraki-imaging --example measure -- book.cbz 4`.</sub>

## Roadmap

- [x] Spreads that open whole in Apple Books, checked after every conversion
- [x] CBZ, ZIP, PDF, CBR, CB7 and folders
- [x] Book details from ComicInfo, PDF outlines, file names and AniList
- [x] Compare view with SSIM and PSNR
- [x] AVIF pages
- [x] Universal app for Apple Silicon and Intel, as a disk image
- [x] Convert in the browser, with nothing to install
- [ ] Signed and notarized by Apple
- [ ] Homebrew cask
- [ ] More languages

## Settings

<details>
<summary><strong>Page size, format and compression</strong></summary>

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

In every mode except Original:
- With JPEG, a JPEG page that's already at or below the target size and quality is copied untouched, so pages never lose quality twice.
- Gray pages stored as color become gray.
- PNG, WebP and PDF pages become JPEG or AVIF.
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
- GIF, AVIF and animated WebP pages are copied as they are.
- AniList needs internet. Its answers are cached in `~/Library/Caches/mihiraki` for 7 days (searches) or 30 days (series details).
- Update installs itself only when the app can replace its own bundle: an admin account with the app in Applications, or any folder you can write to. Otherwise the release page opens and you drag in the new version yourself.

</details>

## Recent updates

- **0.4.0**: AVIF as a second page format, for books a quarter to a third smaller; a universal app for Apple Silicon and Intel, downloaded as a disk image.
- **0.3.0**: first public release as Mihiraki: a three-column window with a page viewer, PDF input, the Compare view, 70% page size by default, about three times faster conversion, and English and Spanish.

Full notes for each version are in [CHANGELOG.md](CHANGELOG.md) and on [Releases](https://github.com/diegoaybar/mihiraki/releases).

## Credits

Manga pages: *Give My Regards to Black Jack* by SHUHO SATO (佐藤秀峰), used under the author's [free use terms](https://densho810.com/free/). Interface components from [Rust/UI](https://rust-ui.com); page layout rules first explored in [Kindle Comic Converter](https://github.com/ciromattia/kcc).

Not affiliated with Apple. Apple Books is a trademark of Apple Inc.

## License

ISC, see [LICENSE](LICENSE). Third-party code and assets are listed in [LICENSE-THIRD-PARTY.md](LICENSE-THIRD-PARTY.md).
