use dioxus::prelude::*;

use crate::books::Status;
use crate::components::{Glyph, Segmented};
use crate::i18n::text;
use crate::state::{AppState, InspectorTab};
use crate::views::chapters::ChaptersTab;
use crate::views::details::DetailsTab;
use crate::views::output::OutputTab;
use crate::views::stats::StatsCard;

#[component]
pub fn Inspector() -> Element {
    let t = text();
    let mut state = use_context::<AppState>();
    let tab = *state.tab.read();
    let selected = *state.selected.read();
    let book = selected.and_then(|id| {
        state
            .books
            .read()
            .iter()
            .find(|book| book.id == id)
            .cloned()
    });
    let finished = book.as_ref().and_then(|book| match &book.status {
        Status::Done { output, ok, stats } => Some((output.clone(), *ok, stats.clone())),
        _ => None,
    });
    let tab_name = match tab {
        InspectorTab::Output => "output",
        InspectorTab::Details => "details",
        InspectorTab::Chapters => "chapters",
    };

    rsx! {
        aside { class: "flex min-h-0 flex-col border-l border-hairline bg-sidebar",
            div { class: "shrink-0 px-3 pb-2 pt-3",
                Segmented {
                    label: t.inspector,
                    stretch: true,
                    options: vec![
                        ("output", t.output.to_string(), Some(Glyph::Sliders)),
                        ("details", t.details.to_string(), Some(Glyph::Info)),
                        ("chapters", t.chapters.to_string(), Some(Glyph::List)),
                    ],
                    selected: tab_name,
                    onchange: move |value: &'static str| {
                        state.tab.set(match value {
                            "details" => InspectorTab::Details,
                            "chapters" => InspectorTab::Chapters,
                            _ => InspectorTab::Output,
                        });
                    },
                }
            }
            div { class: "min-h-0 flex-1 overflow-y-auto px-3 pb-4",
                if let Some((output, ok, stats)) = finished {
                    StatsCard { output, ok, stats }
                }
                match tab {
                    InspectorTab::Output => rsx! { OutputTab {} },
                    InspectorTab::Details => match book {
                        Some(book) => rsx! { DetailsTab { book } },
                        None => rsx! { NoBook {} },
                    },
                    InspectorTab::Chapters => match book {
                        Some(book) => rsx! { ChaptersTab { book } },
                        None => rsx! { NoBook {} },
                    },
                }
            }
        }
    }
}

#[component]
fn NoBook() -> Element {
    rsx! {
        p { class: "px-2 py-8 text-center text-[12.5px] text-muted-foreground", "{text().select_a_book}" }
    }
}

#[component]
pub fn Group(#[props(into)] title: String, children: Element) -> Element {
    rsx! {
        section { class: "mt-3",
            h3 { class: "mb-1.5 px-1 text-[11px] font-semibold text-muted-foreground", "{title}" }
            div { class: "space-y-3 rounded-xl bg-group p-3 ring-1 ring-hairline", {children} }
        }
    }
}

#[component]
pub fn Field(
    #[props(into)] id: String,
    #[props(into)] label: String,
    children: Element,
) -> Element {
    rsx! {
        div { class: "space-y-1.5",
            label { r#for: "{id}", class: "block text-[12px] text-muted-foreground", "{label}" }
            {children}
        }
    }
}
