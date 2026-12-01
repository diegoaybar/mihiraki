use dioxus::prelude::*;

use crate::books::{Book, Status};
use crate::components::{Button, ButtonSize, ButtonVariant, Glyph, Icon, Progress};
use crate::i18n::text;
use crate::platform;
use crate::state::AppState;

#[component]
pub fn StatusBar() -> Element {
    let t = text();
    let mut state = use_context::<AppState>();
    let running = state.running.read().clone();
    let (done, total) = *state.progress.read();
    let books = state.books.read();
    let pending = books.iter().filter(|book| book.is_pending()).count();
    let finished: Vec<(u64, u64)> = books
        .iter()
        .filter_map(|book| match &book.status {
            Status::Done { stats, .. } => Some((stats.input_bytes, stats.output_bytes)),
            _ => None,
        })
        .collect();
    let current_title = running
        .as_ref()
        .and_then(|running| running.current)
        .and_then(|id| books.iter().find(|book| book.id == id).map(Book::title))
        .unwrap_or_default();
    let last_output = state.last_output.read().clone();
    let summary = t.queue_summary(books.len(), pending, &finished);
    drop(books);

    rsx! {
        footer { class: "flex h-14 shrink-0 items-center gap-4 border-t border-hairline bg-chrome px-4 backdrop-blur-xl",
            match &running {
                Some(running) => {
                    let stopping = running.is_stopping();
                    rsx! {
                        div { class: "min-w-0 flex-1",
                            div { class: "mb-1.5 flex justify-between gap-4 text-[12px]",
                                span { class: "truncate font-medium", "{current_title}" }
                                span { class: "tabular-nums text-muted-foreground", "{done} / {total} {t.pages_word}" }
                            }
                            Progress { value: done as f64, max: total.max(1) as f64, class: "h-1.5" }
                        }
                        Button {
                            variant: ButtonVariant::Outline,
                            disabled: stopping,
                            class: "h-8 text-[13px]",
                            onclick: move |_| state.stop(),
                            Icon { glyph: Glyph::Stop }
                            if stopping { "{t.stopping}" } else { "{t.stop}" }
                        }
                    }
                }
                None => rsx! {
                    p { class: "min-w-0 flex-1 truncate text-[12px] text-muted-foreground", "{summary}" }
                    if let Some(path) = last_output {
                        Button {
                            variant: ButtonVariant::Ghost,
                            size: ButtonSize::Sm,
                            onclick: move |_| platform::reveal(&path),
                            Icon { glyph: Glyph::Reveal }
                            "{t.show_in_finder}"
                        }
                    }
                    Button {
                        disabled: pending == 0,
                        class: "h-8 min-w-32 rounded-lg text-[13px] shadow-[0_1px_2px_rgb(0_0_0/0.3),inset_0_1px_0_rgb(255_255_255/0.18)]",
                        onclick: move |_| state.start(),
                        Icon { glyph: Glyph::Play, class: "size-3.5" }
                        "{t.convert}"
                    }
                },
            }
        }
    }
}
