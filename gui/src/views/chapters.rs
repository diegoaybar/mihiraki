use dioxus::prelude::*;
use mihiraki_core::plan::{plan_pages, LayoutOptions};

use crate::books::{Book, Preview};
use crate::i18n::text;
use crate::state::AppState;
use crate::views::inspector::Group;

#[component]
pub fn ChaptersTab(book: Book) -> Element {
    let t = text();
    let mut state = use_context::<AppState>();
    let settings = state.preferences.read().settings.clone();
    let position = *state.position.read();
    let planned = match &book.preview {
        Preview::Ready(data) => Some(plan_pages(
            &data.images,
            &LayoutOptions {
                right_to_left: settings.direction.resolve(book.effective().right_to_left),
                spreads: settings.spreads,
                cover_page: settings.cover_page,
            },
        )),
        _ => None,
    };
    let page_of = |image: usize| -> Option<usize> {
        planned
            .as_ref()?
            .iter()
            .position(|page| !page.is_blank() && page.image == image)
    };
    let entries: Vec<(String, usize, Option<usize>)> = book
        .chapters
        .iter()
        .map(|chapter| (chapter.label.clone(), chapter.image, page_of(chapter.image)))
        .collect();
    let current = entries
        .iter()
        .rposition(|(_, _, page)| page.is_some_and(|page| page <= position));

    rsx! {
        Group { title: t.chapters,
            if entries.is_empty() {
                p { class: "text-[12.5px] leading-snug text-muted-foreground", "{t.no_chapters}" }
            } else {
                ol { class: "-mx-1 space-y-0.5",
                    for (index, (label, image, page)) in entries.into_iter().enumerate() {
                        li { key: "{index}",
                            button {
                                r#type: "button",
                                class: if current == Some(index) { "flex w-full items-baseline gap-2 rounded-md bg-selection-row px-2 py-1.5 text-left" } else { "flex w-full items-baseline gap-2 rounded-md px-2 py-1.5 text-left hover:bg-hover-row disabled:opacity-60" },
                                disabled: page.is_none(),
                                onclick: move |_| {
                                    if let Some(page) = page {
                                        state.position.set(page);
                                    }
                                },
                                span { class: "min-w-0 flex-1 truncate text-[12.5px]", "{label}" }
                                span { class: "shrink-0 text-[11px] tabular-nums text-muted-foreground", "{t.page_number(image + 1)}" }
                            }
                        }
                    }
                }
            }
        }
    }
}
