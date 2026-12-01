# Third-party notices

## Rust/UI components

`gui/src/components/` and the theme tokens in `gui/assets/input.css` are adapted
from [Rust/UI](https://rust-ui.com) ([rust-ui/dioxus-ui](https://github.com/rust-ui/dioxus-ui)),
distributed under the MIT License:

```
MIT License

Copyright (c) 2026 Max Wells

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## Libraries

Rust crates are listed in `Cargo.lock` with their own licenses. Notable ones:
[Dioxus](https://dioxuslabs.com) (MIT/Apache-2.0), [mozjpeg](https://github.com/mozilla/mozjpeg)
via the `mozjpeg` crate (IJG/BSD-style), the [rav1e](https://github.com/xiph/rav1e) AV1 encoder
(BSD-2-Clause), [avif-serialize](https://crates.io/crates/avif-serialize) (BSD-3-Clause), [tw_merge](https://crates.io/crates/tw_merge) (MIT),
[rfd](https://crates.io/crates/rfd) (MIT).

## Prior art

The page layout rules started from [Kindle Comic Converter](https://github.com/ciromattia/kcc)
(ISC). No KCC code is used; the Apple Books behaviour was re-derived and tested here.

## Website font

`site/assets/mincho-Light.woff` is a subset (the characters 見開き漫画頁右左 only) of
[Noto Serif CJK JP](https://github.com/notofonts/noto-cjk), licensed under the
SIL Open Font License 1.1.

## App icon

`gui/assets/AppIcon.icns`, `icon.png`, `icon-128.png` and the icon images in `site/assets/` are project artwork and are
not covered by the ISC license above. Replace them if you fork the project.

## Sample manga pages

The pages in `site/assets/blackjack/`, `site/assets/app-*.webp` and `docs/comparison.jpg` are from
*Give My Regards to Black Jack* (ブラックジャックによろしく) by SHUHO SATO, used under the author's
[free use terms](https://densho810.com/free/). They are not covered by the ISC license above.

## Website icons

The website loads [Uicons by Flaticon](https://www.flaticon.com/uicons) from Flaticon's CDN, under Flaticon's
license, which requires the attribution shown in the site's footer.
