#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpreadMode {
    Split,
    Whole,
    Both,
}

impl SpreadMode {
    pub const ALL: [SpreadMode; 3] = [SpreadMode::Split, SpreadMode::Whole, SpreadMode::Both];

    pub fn name(self) -> &'static str {
        match self {
            SpreadMode::Split => "split",
            SpreadMode::Whole => "whole",
            SpreadMode::Both => "both",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            SpreadMode::Split => "Split into two facing pages",
            SpreadMode::Whole => "Keep as one wide page",
            SpreadMode::Both => "Two facing pages, then the wide page",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Auto,
    RightToLeft,
    LeftToRight,
}

impl Direction {
    pub const ALL: [Direction; 3] = [
        Direction::Auto,
        Direction::RightToLeft,
        Direction::LeftToRight,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Direction::Auto => "auto",
            Direction::RightToLeft => "rtl",
            Direction::LeftToRight => "ltr",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Direction::Auto => "Automatic",
            Direction::RightToLeft => "Right to left (manga)",
            Direction::LeftToRight => "Left to right (comics)",
        }
    }

    pub fn resolve(self, book_hint: Option<bool>) -> bool {
        match self {
            Direction::Auto => book_hint.unwrap_or(true),
            Direction::RightToLeft => true,
            Direction::LeftToRight => false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImageMode {
    Original,
    Scale80,
    Scale70,
    Scale60,
}

const SCALE_FLOOR: u32 = 1200;

impl ImageMode {
    pub const ALL: [ImageMode; 4] = [
        ImageMode::Scale70,
        ImageMode::Scale80,
        ImageMode::Scale60,
        ImageMode::Original,
    ];

    pub fn name(self) -> &'static str {
        match self {
            ImageMode::Original => "original",
            ImageMode::Scale80 => "80",
            ImageMode::Scale70 => "70",
            ImageMode::Scale60 => "60",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            ImageMode::Original => "Original (untouched)",
            ImageMode::Scale80 => "80%",
            ImageMode::Scale70 => "70% (recommended)",
            ImageMode::Scale60 => "60% (smallest)",
        }
    }

    pub fn percent(self) -> Option<u32> {
        match self {
            ImageMode::Original => None,
            ImageMode::Scale80 => Some(80),
            ImageMode::Scale70 => Some(70),
            ImageMode::Scale60 => Some(60),
        }
    }

    pub fn target_height(self, height: u32) -> Option<u32> {
        let scaled = (height as u64 * self.percent()? as u64).div_ceil(100) as u32;
        Some(scaled.max(height.min(SCALE_FLOOR)))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageFormat {
    Jpeg,
    Avif,
}

impl PageFormat {
    pub const ALL: [PageFormat; 2] = [PageFormat::Jpeg, PageFormat::Avif];

    pub fn name(self) -> &'static str {
        match self {
            PageFormat::Jpeg => "jpeg",
            PageFormat::Avif => "avif",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            PageFormat::Jpeg => "JPEG (fast)",
            PageFormat::Avif => "AVIF (smallest)",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Compression {
    Quality,
    Balanced,
    Compact,
}

impl Compression {
    pub const ALL: [Compression; 3] = [
        Compression::Compact,
        Compression::Balanced,
        Compression::Quality,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Compression::Quality => "quality",
            Compression::Balanced => "balanced",
            Compression::Compact => "compact",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Compression::Quality => "Best quality",
            Compression::Balanced => "Balanced",
            Compression::Compact => "Compact (recommended)",
        }
    }

    pub fn jpeg_quality(self) -> u8 {
        match self {
            Compression::Quality => 90,
            Compression::Balanced => 85,
            Compression::Compact => 80,
        }
    }

    pub fn avif_quantizer(self) -> u8 {
        match self {
            Compression::Quality => 108,
            Compression::Balanced => 121,
            Compression::Compact => 134,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    pub direction: Direction,
    pub spreads: SpreadMode,
    pub show_spine: bool,
    pub cover_page: bool,
    pub language: String,
    pub image_mode: ImageMode,
    pub page_format: PageFormat,
    pub compression: Compression,
    pub denoise: bool,
    pub extra_compression: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            direction: Direction::Auto,
            spreads: SpreadMode::Split,
            show_spine: false,
            cover_page: false,
            language: "en".to_string(),
            image_mode: ImageMode::Scale70,
            page_format: PageFormat::Jpeg,
            compression: Compression::Compact,
            denoise: false,
            extra_compression: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn automatic_direction_follows_the_book() {
        assert!(Direction::Auto.resolve(None));
        assert!(!Direction::Auto.resolve(Some(false)));
        assert!(Direction::RightToLeft.resolve(Some(false)));
        assert!(!Direction::LeftToRight.resolve(Some(true)));
    }

    #[test]
    fn scales_by_percent_with_a_floor() {
        assert_eq!(ImageMode::Scale70.target_height(2000), Some(1400));
        assert_eq!(ImageMode::Scale60.target_height(2000), Some(1200));
        assert_eq!(ImageMode::Scale60.target_height(1800), Some(1200));
        assert_eq!(ImageMode::Scale80.target_height(1000), Some(1000));
        assert_eq!(ImageMode::Original.target_height(3000), None);
    }
}
