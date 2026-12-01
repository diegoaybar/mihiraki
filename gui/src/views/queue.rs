use dioxus::prelude::*;
use mihiraki_core::human_size;

use crate::books::{Book, Status};
use crate::components::{Button, ButtonSize, ButtonVariant, Glyph, Icon, Progress};
use crate::i18n::text;
use crate::pages;
use crate::state::AppState;
use crate::views::toolbar::pick_comics;

const COVER_HEIGHT: u32 = 132;

#[component]
fn QueueRow(book: Book, selected: bool, running: bool, progress: (usize, usize)) -> Element {
    let t = text();
    let mut state = use_context::<AppState>();
    let id = book.id;
    let cover = book.page_count.map(|_| pages::url(id, 0, COVER_HEIGHT));
    let row = if selected {
        "bg-selection-row"
    } else {
        "hover:bg-hover-row"
    };
    let pages_label = book
        .page_count
        .map(|count| t.page_count(count))
        .unwrap_or_default();
    let size_label = if book.input_bytes > 0 {
        human_size(book.input_bytes)
    } else {
        String::new()
    };

    rsx! {
        div {
            class: "group relative flex cursor-default items-center gap-3 rounded-lg px-2.5 py-2 {row}",
            onclick: move |_| state.select(id),
            div { class: "relative h-[66px] w-[46px] shrink-0 overflow-hidden rounded-[4px] bg-muted shadow-[0_1px_3px_rgb(0_0_0/0.35)] ring-1 ring-black/10",
                if let Some(cover) = cover {
                    img { class: "size-full object-cover", src: "{cover}", alt: "", draggable: "false" }
                }
            }
            div { class: "min-w-0 flex-1",
                p { class: "truncate text-[13px] font-medium leading-tight", "{book.title()}" }
                match &book.status {
                    Status::Waiting => rsx! {
                        p { class: "mt-1 truncate text-[11.5px] text-muted-foreground",
                            if let Some(error) = &book.detect_error {
                                span { class: "text-destructive", "{error}" }
                            } else {
                                "{pages_label}"
                                if !size_label.is_empty() { " · {size_label}" }
                            }
                        }
                    },
                    Status::Converting => {
                        let (done, total) = progress;
                        rsx! {
                            div { class: "mt-1.5 flex items-center gap-2",
                                Progress { value: done as f64, max: total.max(1) as f64, class: "h-1.5" }
                                span { class: "shrink-0 text-[11px] tabular-nums text-muted-foreground", "{done}/{total}" }
                            }
                        }
                    }
                    Status::Done { stats, ok, .. } => {
                        let saving = (stats.saving() * 100.0).round() as u32;
                        rsx! {
                            p { class: "mt-1 flex items-center gap-1.5 text-[11.5px] text-muted-foreground",
                                if *ok {
                                    Icon { glyph: Glyph::CheckCircle, class: "size-3.5 text-success" }
                                } else {
                                    Icon { glyph: Glyph::Warning, class: "size-3.5 text-warning" }
                                }
                                span { class: "truncate tabular-nums",
                                    "{human_size(stats.input_bytes)} → {human_size(stats.output_bytes)}"
                                }
                                span { class: "font-medium text-success", "−{saving}%" }
                            }
                        }
                    }
                    Status::Failed(reason) => rsx! {
                        p { class: "mt-1 truncate text-[11.5px] text-destructive", title: "{reason}", "{reason}" }
                    },
                }
            }
            if !running {
                button {
                    r#type: "button",
                    title: t.remove,
                    aria_label: t.remove,
                    class: "absolute right-1.5 top-1.5 grid size-5 place-items-center rounded-full bg-chrome text-muted-foreground opacity-0 shadow-sm transition-opacity hover:text-foreground focus-visible:opacity-100 group-hover:opacity-100",
                    onclick: move |event: MouseEvent| {
                        event.stop_propagation();
                        state.remove(id);
                    },
                    Icon { glyph: Glyph::Close, class: "size-3" }
                }
            }
        }
    }
}

#[component]
pub fn Queue(hovering: bool) -> Element {
    let t = text();
    let mut state = use_context::<AppState>();
    let books = state.books.read().clone();
    let notes = state.notes.read().clone();
    let selected = *state.selected.read();
    let running = state.running.read().clone();
    let progress = *state.progress.read();
    let current = running.as_ref().and_then(|running| running.current);

    rsx! {
        aside { class: "relative flex min-h-0 flex-col border-r border-hairline bg-sidebar",
            div { class: "flex items-center justify-between px-4 pb-2 pt-3.5",
                h2 { class: "text-[11px] font-semibold text-muted-foreground", "{t.queue}" }
                if !books.is_empty() {
                    span { class: "text-[11px] tabular-nums text-muted-foreground", "{books.len()}" }
                }
            }
            if books.is_empty() {
                div { class: "flex flex-1 flex-col p-3",
                    button {
                        r#type: "button",
                        class: if hovering { "flex flex-1 flex-col items-center justify-center gap-3 rounded-xl border-2 border-dashed border-primary bg-primary/10 p-6 text-center transition-colors" } else { "flex flex-1 flex-col items-center justify-center gap-3 rounded-xl border-2 border-dashed border-hairline p-6 text-center transition-colors hover:border-primary/60" },
                        onclick: move |_| async move {
                            let picked = pick_comics().await;
                            state.add_paths(picked);
                        },
                        Icon { glyph: Glyph::Book, class: "size-9 text-primary" }
                        span { class: "text-[13px] font-medium",
                            if hovering { "{t.drop_to_add}" } else { "{t.drop_here}" }
                        }
                        span { class: "text-[12px] leading-snug text-muted-foreground", "{t.drop_explanation}" }
                    }
                }
            } else {
                div { class: "min-h-0 flex-1 overflow-y-auto px-2 pb-2",
                    for book in books.into_iter() {
                        QueueRow {
                            key: "{book.id}",
                            selected: selected == Some(book.id),
                            running: running.is_some(),
                            progress: if current == Some(book.id) { progress } else { (0, 0) },
                            book,
                        }
                    }
                }
            }
            if !notes.is_empty() {
                div { class: "max-h-40 shrink-0 space-y-1 overflow-y-auto border-t border-hairline px-4 py-3",
                    for (index, note) in notes.iter().enumerate() {
                        p {
                            key: "{index}",
                            class: if note.good { "text-[11.5px] leading-snug text-success" } else { "text-[11.5px] leading-snug text-warning" },
                            "{note.text}"
                        }
                    }
                }
            }
            if hovering && !state.books.peek().is_empty() {
                div { class: "pointer-events-none absolute inset-0 border-2 border-primary/70 bg-primary/5" }
            }
            div { class: "shrink-0 border-t border-hairline p-2",
                Button {
                    variant: ButtonVariant::Ghost,
                    size: ButtonSize::Sm,
                    class: "w-full justify-start text-muted-foreground",
                    disabled: running.is_some(),
                    onclick: move |_| async move {
                        let picked = pick_comics().await;
                        state.add_paths(picked);
                    },
                    Icon { glyph: Glyph::Plus }
                    "{t.add_comics}"
                }
            }
        }
    }
}
