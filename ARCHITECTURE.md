# Architecture

## Crates

```
cli ──┐
      ├──> imaging ──> core
gui ──┤                 ^
      └──> anilist ─────┘
web ─────> imaging ──> core
```

| Crate | Depends on | Job |
|---|---|---|
| `core` (`mihiraki-core`) | Rust standard library only | Reading archives, metadata, page planning, writing and checking EPUBs |
| `imaging` | `core`, `mozjpeg`, `rav1e`, `avif-serialize`, `image-webp` | Decoding (JPEG, PNG, WebP), resizing, cleanup and re-encoding of pages as JPEG or AVIF |
| `anilist` | `core`, the system `curl` | AniList search and series details, cached on disk |
| `cli` | all three | The `mihiraki` command |
| `gui` | all three, `dioxus` (desktop), `rfd`, `tw_merge` | The window app |
| `web` | `core`, `imaging` without AVIF | The converter compiled to WebAssembly for `site/convert/` |

The core has no outside libraries, so it builds anywhere in seconds. It's also where all the rules about EPUBs and Apple Books live. Libraries are added only at the edges, where they're needed: mozjpeg and rav1e for images, Dioxus for the window, rfd for file pickers. `anilist` calls the `curl` that ships with macOS instead of pulling in an HTTP and TLS stack.

## The conversion pipeline

`core::convert` runs these steps in order (`core/src/book.rs`):

1. **Open the source** (`source.rs`): a CBZ through the built-in zip reader, a PDF through the built-in PDF reader (`pdf.rs`), a CBR or CB7 extracted with `tar`, or a folder. Pages are sorted in natural order (`p2` before `p10`).
2. **Detect metadata** (`names.rs`, `comicinfo.rs`): from the file names, `ComicInfo.xml` and the PDF's document information. Chapters come from ComicInfo bookmarks first, then the PDF outline, then page names, then folders. The caller's overrides (typed fields, AniList) are merged on top with `Metadata::merge_missing`, where the first source that has a value wins.
3. **Read and process pages in a pipeline** (`for_each_processed` in `book.rs`): one thread reads compressed entries in order, a pool of workers (one per core) inflates and processes them, and the writer puts them in the EPUB strictly in book order. At most three pages per worker are in flight, so memory stays flat on any book, and one slow page never stalls the other workers. Each page goes through a `PageProcessor` (`process.rs`). The core only defines the trait, and `Passthrough` copies bytes. The `imaging::Optimizer` implementation resizes and re-encodes. That's how size optimization plugs in without the core knowing about images.
4. **Plan the pages** (`plan.rs`): a pure function from image sizes and layout options to the ordered list of pages, including split halves and any blank pages. This is where Apple Books' pairing rule lives, and both the preview and the checker use the same functions.
5. **Write the EPUB** (`epub.rs`): images, one XHTML file per page, the table of contents, and the package file with the metadata. Files are stored uncompressed, because the images already are compressed.
6. **Finish:** the book is written to `name.epub.part` and renamed only when complete, so a failed or stopped conversion never leaves a broken EPUB. Stopping is checked before every page.

The callers then run `check::check_epub` on the result. It reads the EPUB back and applies the pairing rule independently of the planner.

## Decisions

**Pages are positioned by counting, not tagging.** Apple Books ignores `page-spread-left` and `page-spread-right` and pairs pages in order after a lone first page. The planner therefore controls position, inserting a blank page where needed, and the tags are written only to match.

**The cover is not a page by default.** In print, page 1 sits alone facing the inside cover, then 2–3, 4–5 and so on. Treating the cover as the shelf image only reproduces that pairing with no blank pages for typical scans.

**Re-encoding is a careful choice per page** (`imaging/src/lib.rs`):
- Pages already at or below the target height and quality are copied, never re-encoded.
- The source's quality is read from its JPEG quantization tables (`image_info::jpeg_details`), without decoding the image.
- Truncated JPEGs are detected by their missing end marker and kept as they are, because libjpeg would otherwise decode them with gray blocks.
- If a re-encode doesn't come out smaller, the original is kept.

**The defaults are measured, not guessed.** Page size is a percentage of the original (80, 70 or 60%, never below 1200 px tall) because scans arrive at every resolution and a fixed device height either wastes space on big scans or upscales small ones. The default is 70% with Compact compression (q80). On *Give My Regards to Black Jack* Vol. 13 (198 pages, a 360 MB PDF of 1414 × 2000 JPEGs):

| Setting | Book | Time (2 cores) |
|---|---|---|
| 80%, Compact | 74 MB | 9 s |
| 70%, Compact (default) | 59 MB | 9 s |
| 70%, Compact, extra compression | 54 MB | 28 s |
| 70%, Balanced | 67 MB | 9 s |
| 70%, Quality | 78 MB | 10 s |
| 60%, Compact | 41 MB | 8 s |

At 70%, a 1414 × 2000 page becomes 990 × 1400. On the first 60 pages of Made in Abyss Vol. 2 (165 MB of 2176 × 3056 scans) the default gives 34.6 MB in 9.6 s, or 30.5 MB in 16 s with extra compression.

**Trellis quantization is opt-in.** mozjpeg's default profile spends most of its time in trellis quantization: on Black Jack pages it was 230 ms of a 285 ms page. The fast path (`codec::encode` with `thorough` off) uses libjpeg's standard encoder with mozjpeg's own quantization tables (`NRobidoux`), Huffman optimization and the same progressive script, and encodes in 30 ms. Measured on 16 pages against the resized original:

| Encoder, quality 80 | Encode | Size | SSIM |
|---|---|---|---|
| Trellis | 230 ms | 4816 KB | 0.9757 |
| Fast | 28 ms | 5271 KB | 0.9774 |
| Fast, quality 78 | 31 ms | 5043 KB | 0.9758 |

At equal SSIM the trellis encoder is 5–9% smaller (Black Jack and Made in Abyss). That is the whole difference between the two settings, so the default takes the speed and **Extra compression** takes the bytes. The same quality numbers are used in both modes; the fast mode is slightly sharper rather than slightly worse.

**Two page formats: JPEG by default, AVIF on request** (`imaging/src/avif.rs`, `PageFormat` in `settings.rs`). AVIF gives the smallest books, but AV1 encoding is far slower than JPEG, so it is a choice rather than the default. Measured on two volumes at 70%, Compact, two cores (SSIM on every fourth page, `imaging/examples/measure.rs`):

| Volume | JPEG | AVIF |
|---|---|---|
| *Give My Regards to Black Jack* Vol. 6 (393 MB PDF, 220 pages) | 62.4 MB, 8 s, SSIM 0.972 | 46.8 MB, 113 s, SSIM 0.981 |
| *Rosario+Vampire* Vol. 1 (180 MB CBZ, 191 pages) | 61.0 MB, 9 s, SSIM 0.987 | 42.1 MB, 117 s, SSIM 0.989 |

- **Each AVIF level is set one step above SSIM parity.** At equal SSIM, AVIF pages were about 40% smaller than JPEG, but side by side they smoothed paper grain and fine screentone more than JPEG did. The quantizers (134, 121, 108 for Compact, Balanced, Quality) are the ones where every level scores at least as high as its JPEG level on both volumes, which leaves books a quarter to a third smaller.
- **rav1e directly, not ravif.** ravif encodes 4:4:4 (AV1 High profile). Mihiraki encodes 10-bit 4:2:0 (Main profile), the profile hardware and system decoders support most widely; gray pages get flat chroma planes, which cost almost nothing. On twelve Rosario+Vampire pages this was as small as ravif at the same SSIM and 25% faster. The speed settings are rav1e preset 6 with the still-image adjustments ravif uses (8–16 px partitions, simple prediction modes, no CDEF or loop restoration at these qualities).
- **10-bit internally.** It gave a higher SSIM than 8-bit at the same size for about 60% more encoding time, which is cheaper than raising the quality.
- **One thread per page.** The conversion pipeline already runs one page per core, so rav1e gets one thread and no tiles.
- **Compare needs no AV1 decoder.** rav1e returns its reconstructed picture, which is exactly what a decoder shows, so the comparison takes the luma from it instead of decoding the file.
- **JPEG sources are always re-encoded for AVIF.** With JPEG output, pages already at or below the target size and quality are copied. With AVIF output, re-encoding them still saves a third, so they are converted, and kept only if the result is not smaller.
- **jpegli was considered for the JPEG engine.** The pure-Rust port is AGPL-3.0, which would change the license of the app; the original is C++ and would need CMake in every build. Its own benchmarks show 5–8% smaller files than mozjpeg, so mozjpeg stays.

**Pages are decoded at full resolution.** libjpeg can decode straight to 5/8, 6/8 or 7/8 size, which saves part of the inverse DCT, and earlier versions did that before resizing. Measured against a Lanczos resize of the full image, that shortcut aliased screentones badly: SSIM 0.91 and PSNR 21 dB at 70%, against 0.97 and 26–28 dB for a full decode, for the same file size and about 2% more time on the whole book. The shortcut is now used only for preview thumbnails.

**Quality is reported against the original** (`imaging/src/compare.rs`). The comparison resizes the original to the optimized size, applies the same levels correction the optimizer would, and computes SSIM (8 × 8 windows on luma) and PSNR. The window shows these next to the sizes and the time for any page.

- **Compression** is a separate setting (`Compression` in `settings.rs`): Quality q90, Balanced q85, Compact q80.
- **Progressive JPEG with a fixed scan script.** It is 3.5% smaller than baseline for 7% more time. mozjpeg's scan search (`optimize_scans`) saved only 0.3% more and cost 30% more time, so it's off.
- Sharpening is applied only below 80% scale. Above that it added 5% to the file size with no visible gain.
- Whitening near-white paper was rejected: it made files larger and erased the paper texture.

**Where the time goes**, per Black Jack page on one core (1414 × 2000 to 990 × 1400): decode 22 ms, gray check and conversion 11 ms, levels 4 ms, resize 21 ms, sharpen 8 ms, encode 30 ms (230 ms with extra compression). The resampler and sharpener filter rows into a small sliding window, so every inner loop walks memory in order and the whole intermediate image is never allocated. libjpeg's fast integer DCT was tried for decoding and was no faster than mozjpeg's SIMD default.

**The window sleeps when nothing happens.** Background work reports through an async channel that the UI awaits, so there is no polling and no redraw timer; progress is sent at most ten times a second; the only animation is a spinner that exists while AniList or a preview is loading. The old egui window redrew continuously while a spinner was visible, which is what macOS flagged as "Using Significant Energy".

**PDFs are read without a PDF library** (`core/src/pdf.rs`). Digital manga PDFs are a page tree where every page draws one image. The reader follows `startxref` to the cross-reference tables or streams (with PNG predictors and `/Prev` chains), unpacks object streams, walks the page tree with inherited resources, and keeps the largest image on each page. JPEG images (`DCTDecode`) are read straight from the file by offset, so a 400 MB PDF costs no extra memory; Flate images (8-bit gray or RGB, or 1-bit) are inflated and wrapped as PNG for the imaging crate. The outline becomes chapters only when it has fewer entries than half the pages, because many publishers add one bookmark per page.

**PNG and WebP pages become JPEG.** PNG is decoded by `imaging/src/png.rs` on top of the core's DEFLATE decoder (every color type, bit depth and Adam7 interlacing, tested against Pillow in `imaging/tests/fixtures`), so no extra library is needed. WebP uses the pure-Rust `image-webp` crate. Transparency is flattened onto white paper. On ten real pages, PNG (39 MB) and WebP (21 MB) both came out at 8.8 MB at 2752 px tall. GIFs and animated WebPs are copied.

**Noise smoothing is opt-in.** `enhance::denoise` is a self-guided filter (radius 2, ε = 16), the O(1)-per-pixel equivalent of an edge-preserving surface blur, streamed through rings of rows like the sharpener. It was measured against a scanlation-style recipe (surface blur, denoise, strong levels): on two digital volumes the levels steps made files larger (+4% and +11%, because harder contrast costs bits) and the smoothing saved 0.2% on clean pages and 7.5% on a volume whose paper texture is part of the artwork, which it visibly flattened. So it stays off by default and the levels step stays automatic.

**Levels only fix faded scans.** A page gets its black and white points stretched only if its brightest 0.5% is darker than 235 or its darkest 0.5% is lighter than 20. Clean digital releases are untouched.

**Errors are typed** (`core/src/error.rs`): I/O errors carry the file path, image errors carry the page name, and `Cancelled` is separate so the window can tell "stopped" from "failed". mozjpeg reports errors by unwinding, so every call is wrapped in `catch_unwind` (`imaging/src/codec.rs`).

**Book IDs are stable.** The EPUB identifier is a version 5 UUID built from the series and volume (`metadata.rs`, SHA-1 in `sha1.rs`). Apple Books can therefore recognize a re-converted volume as the same book.

## The browser converter

`site/convert/` runs the same engine with nothing to install and nothing uploaded. `web/build.sh` compiles the `web` crate to `wasm32-wasip1` with [wasi-sdk](https://github.com/WebAssembly/wasi-sdk) (mozjpeg is C, and wasi-sdk supplies the C library it needs); the Website workflow builds it and publishes it with the site.

- **One book worker, many page workers.** WebAssembly threads need cross-origin isolation headers that GitHub Pages can't send, so the page uses separate Web Workers, each with its own instance, and moves page bytes between them without copying (transferable buffers). The book worker opens the source and reads pages; up to six page workers (one fewer than the device's cores) resize and encode them; the book worker writes them in order. `app.js` keeps two pages per page worker in flight.
- **`BookBuilder`** (`core/src/book.rs`) is the incremental half of `write_epub`: `start` detects the book, `add` takes processed pages in any order and writes them in book order, and `finish` plans the pages and writes the package. The desktop's threaded pipeline uses it too.
- **Reading:** the browser's `File` is read in slices with `FileReaderSync` inside the book worker, through `source::Input` (any `Read + Seek`). A 400 MB PDF is never copied into memory as a whole.
- **Writing:** `epub::Writer` takes any `Write`, so the book is built in memory, read back by `check::check_input`, and handed to the page with a summary.
- **No wasm-bindgen:** the boundary is a handful of imported functions (`read_input`, `page_read`, `page_processed`, `finished`, `failed`) and exports for the book (`open`, `read`, `add`, `finish`) and for pages (`process`). `site/convert/engine.js` provides them and the few WASI calls the standard library makes (clock, random numbers, standard error), and is shared with the Node test in CI.
- **JPEG only:** AVIF is an optional `imaging` feature that the web build leaves out. rav1e without its assembly would take several seconds a page, and AVIF only opens in Apple Books. CBR and CB7 need `tar`, and AniList needs `curl`, so both stay in the apps.
- **Panics abort:** WebAssembly is built with `panic = "abort"` (the `web` profile), so a page that would be kept with a note in the app stops the conversion in the browser, and the page shows the error. The page worker starts a fresh instance afterwards.
- **Search and sharing:** both pages have Open Graph and Twitter cards with 1200 × 630 images (`site/assets/og*.jpg`), structured data (`SoftwareApplication`, `WebApplication`, `FAQPage`), canonical links and `sitemap.xml`. `docs/social-preview.png` is the repository's preview image.

## The window

`gui` is a [Dioxus](https://dioxuslabs.com) desktop app (system WebView) styled with [Rust/UI](https://rust-ui.com) components and Tailwind CSS. It is the only crate without `unsafe_code = "forbid"`, because Dioxus macros expand into its code; it has no unsafe code of its own.

- Layout: a unified toolbar (the window's title bar is transparent, so the traffic lights sit in it), then the queue, the viewer and the inspector side by side, and a status bar with the Convert button.
- `state.rs`: all window state as signals on one `AppState`, shared through context, including the viewer's position, mode and zoom so the Chapters tab can turn pages. Background events are applied in one place, `AppState::apply`.
- `tasks.rs`: detection, AniList, previews, conversion and the update check each run on their own thread and send `Event`s back.
- `update.rs`: updates, kept out of the views so it can be tested. See [Updates](#updates).
- `views/`: `toolbar`, `queue`, `viewer`, `inspector` (with the `output`, `details`, `chapters` and `stats` sections) and `statusbar`. The viewer sizes spreads with CSS container units and aspect ratios, so they always fit the window without measuring it.
- `pages.rs`: serves page images to the WebView on demand through a custom `pages` protocol, rendered on a small worker pool. The preview only reads page sizes up front, so it opens instantly, and the WebView caches every thumbnail.
- `i18n.rs`: English and Spanish text, picked from the system's preferred languages.
- `components/`: Rust/UI components adapted to controlled inputs (MIT, see LICENSE-THIRD-PARTY.md).
- `assets/app.css` is generated from `assets/input.css` by `gui/build-css.sh` and committed, so building needs no Node or Tailwind. Re-run the script after changing classes.

### Updates

The window checks for a newer version on launch, unless **Check for updates automatically** is off in the Output tab (`check_updates` in `settings.txt`, on by default).

- **The check** is one `GET https://api.github.com/repos/diegoaybar/mihiraki/releases/latest` with the system `curl`, like AniList, so it adds no dependency. The answer is cached in `~/Library/Caches/mihiraki/latest-release.json` and reused for 24 hours, so the app asks GitHub at most once a day however often it opens, and still shows the notice on the next launch. A failed request is not cached. GitHub sees the IP address and a `Mihiraki/<version>` user agent; nothing about books or files is sent.
- **The comparison** reads the tag (`v0.5.0`) and `CARGO_PKG_VERSION` as `major.minor.patch` with an optional pre-release, ordered like SemVer. Drafts and pre-releases are ignored, and download links are only accepted under `https://github.com/diegoaybar/mihiraki/releases/`.
- **The notice** is a line in the status bar with the version, **Update** and a dismiss button. Nothing pops up. Debug builds can pretend to be older with `MIHIRAKI_PRETEND_VERSION=0.1.0`.
- **Installing** runs on a thread: find the running bundle from `current_exe()` (`X.app/Contents/MacOS/mihiraki-app`), make sure its folder is writable and it isn't translocated, download `SHA256SUMS.txt` and `Mihiraki-macos.dmg` to a temporary folder, compare the SHA-256, `hdiutil attach` the image read-only, `ditto` the app next to the old one as `.Mihiraki-update.app`, detach, then check the copy with `codesign --verify --deep --strict` and its `Info.plist` (bundle identifier `io.github.mihiraki`, version equal to the release). Only then the old bundle is renamed aside, the new one renamed into its place (both renames on the same volume; the old one is put back if the second fails) and the old one deleted. A small `sh` waits for the window's process to exit and `open`s the app again. Conversions can't start while an update installs.
- **When it can't install** (not a bundle, a read-only folder such as Applications for a standard user or the disk image itself, a translocated copy, a failed download or check), the release page opens in the browser and the status bar says so, with the reason in its tooltip.
- **Gatekeeper:** the app is ad-hoc signed and not notarized. `curl` doesn't add the `com.apple.quarantine` attribute (only `com.apple.provenance`), so the new bundle opens without a Gatekeeper prompt and without App Translocation, like a build made on the same Mac. The app doesn't add or remove quarantine attributes itself. Trust rests on HTTPS to GitHub, the release's checksum list and the bundle's signature check, so an update is as trustworthy as the release it comes from, no more. The first install still goes through Open Anyway; a quarantined copy run from Downloads is translocated to a read-only folder, and updating then falls back to the release page until the app is moved to Applications.

## Tests

`cargo test --workspace` runs the unit tests in every crate. The ones that matter most:
- `core/src/plan.rs`: every arrangement of single and double pages across 10 images, in both directions, with and without the cover page. Every spread must land in one view.
- `core/src/plan.rs`: the exact layout of Made in Abyss volume 2.
- `core/src/names.rs`: real scan names, including chapter titles and the publisher.
- `imaging/src/lib.rs`: resizing, single-channel output, untouched low-quality pages, and damaged JPEGs.
- `anilist/src/lib.rs`: parsing real-shaped AniList responses, spoiler tags filtered out, and the disk cache.
- `core/src/book.rs`: a whole book converted from memory to memory and checked, and pages processed in order without threads.

CI also builds the WebAssembly converter, converts a generated book with it in Node and on the website in headless Chrome, and checks the result with the native command.
