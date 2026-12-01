use crate::image_info::ImageInfo;
use crate::settings::SpreadMode;

pub fn starts_view(index: usize) -> bool {
    index % 2 == 1
}

pub fn view_number(index: usize) -> usize {
    index.div_ceil(2)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LayoutOptions {
    pub right_to_left: bool,
    pub spreads: SpreadMode,
    pub cover_page: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageKind {
    Full,
    LeftHalf,
    RightHalf,
    Blank { width: u32, height: u32 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlannedPage {
    pub image: usize,
    pub kind: PageKind,
}

impl PlannedPage {
    pub fn is_blank(&self) -> bool {
        matches!(self.kind, PageKind::Blank { .. })
    }
}

pub fn plan_pages(images: &[ImageInfo], options: &LayoutOptions) -> Vec<PlannedPage> {
    let mut pages: Vec<PlannedPage> = Vec::with_capacity(images.len() + 8);
    let cover_only = !options.cover_page && images.len() > 1 && !images[0].is_double_page();
    let mut stretch_start = 1;
    for (image, info) in images.iter().enumerate().skip(usize::from(cover_only)) {
        if !info.is_double_page() || options.spreads == SpreadMode::Whole {
            pages.push(PlannedPage {
                image,
                kind: PageKind::Full,
            });
            continue;
        }
        if !starts_view(pages.len()) {
            let position = stretch_start.min(pages.len());
            let (width, height) = match pages.get(position) {
                Some(next) => page_size(&images[next.image], next.kind),
                None => page_size(info, PageKind::LeftHalf),
            };
            pages.insert(
                position,
                PlannedPage {
                    image,
                    kind: PageKind::Blank { width, height },
                },
            );
        }
        let halves = if options.right_to_left {
            [PageKind::RightHalf, PageKind::LeftHalf]
        } else {
            [PageKind::LeftHalf, PageKind::RightHalf]
        };
        pages.extend(halves.map(|kind| PlannedPage { image, kind }));
        if options.spreads == SpreadMode::Both {
            pages.push(PlannedPage {
                image,
                kind: PageKind::Full,
            });
        }
        stretch_start = pages.len();
    }
    pages
}

pub fn page_size(info: &ImageInfo, kind: PageKind) -> (u32, u32) {
    let half = info.width / 2;
    match kind {
        PageKind::Full => (info.width, info.height),
        PageKind::LeftHalf => (half, info.height),
        PageKind::RightHalf => (info.width - half, info.height),
        PageKind::Blank { width, height } => (width, height),
    }
}

pub fn side_is_right(index: usize, right_to_left: bool) -> bool {
    starts_view(index) == right_to_left
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::image_info::ImageFormat;

    const PAGE: ImageInfo = ImageInfo {
        format: ImageFormat::Jpeg,
        width: 2176,
        height: 3056,
    };
    const SPREAD: ImageInfo = ImageInfo {
        format: ImageFormat::Jpeg,
        width: 4352,
        height: 3056,
    };

    fn options(right_to_left: bool, spreads: SpreadMode, cover_page: bool) -> LayoutOptions {
        LayoutOptions {
            right_to_left,
            spreads,
            cover_page,
        }
    }

    fn manga() -> LayoutOptions {
        options(true, SpreadMode::Split, false)
    }

    fn book(spreads_at: &[usize], count: usize) -> Vec<ImageInfo> {
        (0..count)
            .map(|i| {
                if spreads_at.contains(&i) {
                    SPREAD
                } else {
                    PAGE
                }
            })
            .collect()
    }

    fn halves_share_views(pages: &[PlannedPage], right_to_left: bool) -> bool {
        let (first, second) = if right_to_left {
            (PageKind::RightHalf, PageKind::LeftHalf)
        } else {
            (PageKind::LeftHalf, PageKind::RightHalf)
        };
        let mut index = 0;
        while index < pages.len() {
            if pages[index].kind == first {
                let paired = pages.get(index + 1).map(|p| p.kind) == Some(second);
                if !paired || view_number(index) != view_number(index + 1) {
                    return false;
                }
                index += 2;
            } else {
                index += 1;
            }
        }
        true
    }

    fn blanks(pages: &[PlannedPage]) -> Vec<usize> {
        (0..pages.len()).filter(|&i| pages[i].is_blank()).collect()
    }

    fn index_of_image(pages: &[PlannedPage], image: usize) -> usize {
        pages
            .iter()
            .position(|p| p.image == image && !p.is_blank())
            .unwrap()
    }

    #[test]
    fn apple_books_shows_first_page_alone_then_pairs() {
        let views: Vec<usize> = (0..7).map(view_number).collect();
        assert_eq!(views, vec![0, 1, 1, 2, 2, 3, 3]);
    }

    #[test]
    fn every_split_spread_shares_one_view_wherever_it_falls() {
        for mask in 0u32..(1 << 10) {
            let images: Vec<ImageInfo> = (0..10)
                .map(|bit| if mask & (1 << bit) != 0 { SPREAD } else { PAGE })
                .collect();
            for spreads in [SpreadMode::Split, SpreadMode::Both] {
                for right_to_left in [true, false] {
                    for cover_page in [true, false] {
                        let layout = options(right_to_left, spreads, cover_page);
                        let pages = plan_pages(&images, &layout);
                        assert!(
                            halves_share_views(&pages, right_to_left),
                            "{mask:b} {layout:?} -> {pages:?}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn made_in_abyss_volume_two_pairs_like_the_printed_book() {
        let images = book(&[20, 55, 70, 127, 156], 161);
        let pages = plan_pages(&images, &manga());
        assert!(halves_share_views(&pages, true));
        assert!(blanks(&pages).is_empty());
        assert_eq!(pages[0].image, 1);
        for print_page in (2..20).step_by(2) {
            assert!(starts_view(index_of_image(&pages, print_page)));
        }
        let with_cover = plan_pages(&images, &options(true, SpreadMode::Split, true));
        assert_eq!(blanks(&with_cover), vec![1]);
        for print_page in (2..20).step_by(2) {
            assert!(starts_view(index_of_image(&with_cover, print_page)));
        }
    }

    #[test]
    fn blank_takes_the_size_of_the_page_after_it() {
        let small = ImageInfo {
            width: 1000,
            height: 1500,
            ..PAGE
        };
        let pages = plan_pages(
            &[PAGE, small, SPREAD],
            &options(true, SpreadMode::Split, true),
        );
        assert_eq!(
            pages[1].kind,
            PageKind::Blank {
                width: 1000,
                height: 1500
            }
        );
        assert_eq!(pages[2].image, 1);
    }

    #[test]
    fn double_page_first_image_stays_in_the_book() {
        let pages = plan_pages(&[SPREAD, PAGE, PAGE], &manga());
        assert_eq!(pages[1].image, 0);
        assert_eq!(pages[1].kind, PageKind::RightHalf);
    }

    #[test]
    fn whole_mode_never_adds_blanks() {
        let pages = plan_pages(&book(&[2, 5], 8), &options(true, SpreadMode::Whole, false));
        assert!(blanks(&pages).is_empty());
        assert_eq!(pages.len(), 7);
    }

    #[test]
    fn sides_follow_apple_books_positions() {
        assert!(!side_is_right(0, true));
        assert!(side_is_right(1, true));
        assert!(!side_is_right(2, true));
        assert!(side_is_right(0, false));
        assert!(!side_is_right(1, false));
    }
}
