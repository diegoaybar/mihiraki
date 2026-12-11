use dioxus::prelude::*;

#[derive(Clone, Copy, PartialEq)]
pub enum Glyph {
    Plus,
    Folder,
    CheckCircle,
    Book,
    Play,
    Stop,
    ChevronLeft,
    ChevronRight,
    ZoomIn,
    ZoomOut,
    SinglePage,
    Spread,
    Sliders,
    Info,
    List,
    Close,
    Search,
    Warning,
    Reveal,
    Compare,
}

impl Glyph {
    fn paths(self) -> &'static [&'static str] {
        match self {
            Glyph::Plus => &["M12 5v14", "M5 12h14"],
            Glyph::Folder => &["M3 7.5A1.5 1.5 0 0 1 4.5 6h4.2l2 2.2h8.8A1.5 1.5 0 0 1 21 9.7v8.8a1.5 1.5 0 0 1-1.5 1.5h-15A1.5 1.5 0 0 1 3 18.5z"],
            Glyph::CheckCircle => &["M12 3a9 9 0 1 0 0 18a9 9 0 0 0 0-18z", "M8 12.4l2.8 2.8L16.2 9.6"],
            Glyph::Book => &["M12 6.5C10 5 7 4.6 3.5 5v13c3.5-.4 6.5 0 8.5 1.5c2-1.5 5-1.9 8.5-1.5V5C17 4.6 14 5 12 6.5z", "M12 6.5v13"],
            Glyph::Play => &["M8 5.5v13l10.5-6.5z"],
            Glyph::Stop => &["M7 7h10v10H7z"],
            Glyph::ChevronLeft => &["M14.5 5.5L8 12l6.5 6.5"],
            Glyph::ChevronRight => &["M9.5 5.5L16 12l-6.5 6.5"],
            Glyph::ZoomIn => &["M10.5 4a6.5 6.5 0 1 0 0 13a6.5 6.5 0 0 0 0-13z", "M15.3 15.3L20 20", "M10.5 7.8v5.4", "M7.8 10.5h5.4"],
            Glyph::ZoomOut => &["M10.5 4a6.5 6.5 0 1 0 0 13a6.5 6.5 0 0 0 0-13z", "M15.3 15.3L20 20", "M7.8 10.5h5.4"],
            Glyph::SinglePage => &["M7 3.5h10a1 1 0 0 1 1 1v15a1 1 0 0 1-1 1H7a1 1 0 0 1-1-1v-15a1 1 0 0 1 1-1z"],
            Glyph::Compare => &["M4.5 5h15a1 1 0 0 1 1 1v12a1 1 0 0 1-1 1h-15a1 1 0 0 1-1-1V6a1 1 0 0 1 1-1z", "M12 2.5v19", "M15 9.5l2.5 2.5L15 14.5"],
            Glyph::Spread => &["M3 5.5a1 1 0 0 1 1-1h7.5v15H4a1 1 0 0 1-1-1z", "M12.5 4.5H20a1 1 0 0 1 1 1v13a1 1 0 0 1-1 1h-7.5z"],
            Glyph::Sliders => &["M4 7h9", "M17 7h3", "M15 5v4", "M4 17h3", "M11 17h9", "M9 15v4"],
            Glyph::Info => &["M12 3a9 9 0 1 0 0 18a9 9 0 0 0 0-18z", "M12 11v5.5", "M12 7.6v.4"],
            Glyph::List => &["M9 6.5h11", "M9 12h11", "M9 17.5h11", "M4.5 6.5h.5", "M4.5 12h.5", "M4.5 17.5h.5"],
            Glyph::Close => &["M6.5 6.5l11 11", "M17.5 6.5l-11 11"],
            Glyph::Search => &["M10.5 4a6.5 6.5 0 1 0 0 13a6.5 6.5 0 0 0 0-13z", "M15.3 15.3L20 20"],
            Glyph::Warning => &["M12 4l9 16H3z", "M12 10v4.5", "M12 17.2v.3"],
            Glyph::Reveal => &["M14 4h6v6", "M20 4l-8.5 8.5", "M18 14v4.5a1.5 1.5 0 0 1-1.5 1.5h-11A1.5 1.5 0 0 1 4 18.5v-11A1.5 1.5 0 0 1 5.5 6H10"],
        }
    }
}

#[component]
pub fn Icon(glyph: Glyph, #[props(into, optional)] class: Option<String>) -> Element {
    let class = class.unwrap_or_else(|| "size-4".to_string());
    rsx! {
        svg {
            class: "shrink-0 {class}",
            view_box: "0 0 24 24",
            fill: "none",
            stroke: "currentColor",
            stroke_width: "1.5",
            stroke_linecap: "round",
            stroke_linejoin: "round",
            "aria-hidden": "true",
            for outline in glyph.paths().iter() {
                path { d: "{outline}" }
            }
        }
    }
}
