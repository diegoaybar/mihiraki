# Changelog

## Unreleased

### Added
- **Updates in the Mac app**: once a day the app asks GitHub for the latest release. When there is a newer one, the status bar says so, and **Update** downloads the disk image, checks its SHA-256 and signature, replaces the app and opens it again. If the app can't replace itself (a read-only folder, a translocated copy, a failed check), the release page opens instead. **Check for updates automatically** in the Output tab turns it off. This is the only network request besides AniList; the README and the website say so.
- **Convert in the browser** at `diegoaybar.github.io/mihiraki/convert/`: Mihiraki's engine compiled to WebAssembly converts CBZ, ZIP and PDF files on your own device, on Mac, Windows, Linux, iPhone, iPad and Android. Nothing is uploaded. Same page pairing, same JPEG settings, and every book is checked before you download it.

- **All cores in the browser**: pages convert in several Web Workers at once, and the book is assembled in order as they finish.
- Link previews: the website and the converter have their own preview images and descriptions for social networks and messaging apps, structured data for search engines, and a sitemap.

### Changed
- `BookBuilder` writes a book from processed pages added in any order; `write_epub` is built on it.
- The core reads archives and PDFs from any seekable input and writes EPUBs to any writer, and converts pages in order without threads when only one core is available.
- AVIF is an optional `imaging` feature (on by default).

## 0.4.0

### Added
- **Intel Macs**: the app and the `mihiraki` command are now universal, for Apple Silicon and Intel.
- **A disk image to download**: each release has `Mihiraki-macos.dmg` (drag the app onto Applications), the same app as a `.zip`, the command as `mihiraki-cli-macos.tar.gz`, and SHA-256 checksums. The links under `releases/latest/download/` always point at the newest version.
- **AVIF** as a second page format (`--format avif`, **Format** in the Output tab): books a quarter to a third smaller than JPEG at the same or better SSIM, about 13 times slower to convert. *Give My Regards to Black Jack* Vol. 6: 62.4 MB → 46.8 MB; *Rosario+Vampire* Vol. 1: 61.0 MB → 42.1 MB. JPEG stays the default.
- `imaging/examples/measure.rs` measures size, SSIM, PSNR and time for every format and compression level on a real book.

### Changed
- README laid out like the website, with a new file-size chart (`docs/size.svg`).
- File dialogs use rfd 0.17, which drops about 40 Linux-only dependencies from the lockfile.
- GitHub Actions updated to the Node 24 releases (checkout 7, configure-pages 6, upload-pages-artifact 5, deploy-pages 5).

### Fixed
- The macOS CI job failed on an unused method in the window app.

## 0.3.0

First public release, as **Mihiraki** (previously "Comic to Apple Books" / comic2books). Settings from the old name are picked up automatically.

### Highlights
- A three-column window: a queue with covers, a large page viewer with two-page and one-page modes, zoom, a film strip and keyboard navigation, and an inspector with Output, Details and Chapters tabs. Conversion results show the space saved.
- **PDF input**: official manga PDFs (one image per page) convert directly, with their title, author and outline. *Give My Regards to Black Jack* Vol. 13 goes from a 360 MB PDF to a 59 MB book in 9 seconds on two cores.
- **Compare** view: any page next to its optimized version with a draggable divider, the original and optimized sizes and resolutions, the size reduction, SSIM, PSNR and the time it took.
- New page sizes: **70%** (default), **80%**, **60%** or **Original**, never below 1200 px tall, with **Compact** compression by default. The iPad and iPhone sizes are gone.
- About three times faster conversion: pages are encoded without trellis quantization by default (Black Jack Vol. 13: 28 s → 9 s). **Extra compression** brings it back for books about 8% smaller.
- Volumes named with a code (`enbj013.pdf`) take their series from the folder, so they show as "Give My Regards to Black Jack Vol. 13" and match on AniList.
- Pages are decoded at full resolution before resizing: SSIM against the original rises from 0.91 to 0.97 at 70% for the same file size.

### Changed
- New window built with Dioxus and Rust/UI components. It follows the system light or dark appearance and uses no energy while idle (the previous window kept redrawing while a spinner was visible).
- mozjpeg with a fixed progressive scan script: 3.5% smaller than baseline for 7% more time.
- Conversion uses about 45% less CPU time per page: pages flow through a worker pipeline instead of batches, and the resampler and sharpener work row by row in a small window.
- The film strip runs right to left for manga.

### Added
- Books with no authors are matched on AniList automatically when added (a preference in the Details tab), so authors, summary and genres fill in.
- Chapters from `ComicInfo.xml` page bookmarks, PDF outlines and folders, besides page names.
- **Smooth scan noise** option (`--denoise`): an edge-preserving filter for noisy scans, off by default.
- PNG and WebP pages are re-encoded to JPEG (transparency onto white). Ten real pages: PNG 39 MB or WebP 21 MB → 8.8 MB.
- The window is available in English and Spanish, following the system language.
- Page preview loads images on demand, has three thumbnail sizes, and opens any view full-window with keyboard navigation in reading order.
- **Compression** setting (Balanced, Compact, Quality) in the window and `--compression` on the command line.
- App icon.
- GitHub Actions for checks and macOS release builds; issue templates, security policy, Dependabot, contributor guide, license files.

## 0.2.0

- Rust rewrite: zip and EPUB handling with no outside libraries, Apple Books page pairing with blank-page placement and a built-in checker, AniList metadata, iPad and iPhone size modes.
