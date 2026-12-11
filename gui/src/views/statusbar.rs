use dioxus::prelude::*;

use crate::books::{Book, Status};
use crate::components::{Button, ButtonSize, ButtonVariant, Glyph, Icon, Progress, Spinner};
use crate::i18n::text;
use crate::platform;
use crate::state::{AppState, UpdateNotice};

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
    let update = state.update.read().clone();
    let updating = matches!(update, UpdateNotice::Installing(_));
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
                    match update {
                        UpdateNotice::Hidden => rsx! {},
                        UpdateNotice::Available(release) => rsx! {
                            div { class: "flex shrink-0 items-center gap-0.5",
                                span { class: "mr-1.5 text-[12px] text-muted-foreground",
                                    "{t.update_available(&release.version.to_string())}"
                                }
                                Button {
                                    variant: ButtonVariant::Ghost,
                                    size: ButtonSize::Sm,
                                    class: "text-primary",
                                    onclick: move |_| state.install_update(),
                                    "{t.update}"
                                }
                                Button {
                                    variant: ButtonVariant::Ghost,
                                    size: ButtonSize::Sm,
                                    class: "px-1.5 text-muted-foreground",
                                    title: t.dismiss,
                                    onclick: move |_| state.dismiss_update(),
                                    Icon { glyph: Glyph::Close, class: "size-3.5" }
                                }
                            }
                        },
                        UpdateNotice::Installing(release) => rsx! {
                            span { class: "flex shrink-0 items-center gap-2 text-[12px] text-muted-foreground",
                                Spinner { class: "size-3 border-[1.5px]" }
                                "{t.updating} {release.version}"
                            }
                        },
                        UpdateNotice::Failed(error) => rsx! {
                            div { class: "flex min-w-0 shrink items-center gap-0.5",
                                span { class: "mr-1 flex min-w-0 items-center gap-1.5 text-[12px] text-muted-foreground", title: "{error}",
                                    Icon { glyph: Glyph::Warning, class: "size-3.5 shrink-0" }
                                    span { class: "truncate", "{t.update_failed}" }
                                }
                                Button {
                                    variant: ButtonVariant::Ghost,
                                    size: ButtonSize::Sm,
                                    class: "px-1.5 text-muted-foreground",
                                    title: t.dismiss,
                                    onclick: move |_| state.dismiss_update(),
                                    Icon { glyph: Glyph::Close, class: "size-3.5" }
                                }
                            }
                        },
                    }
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
                        disabled: pending == 0 || updating,
                        class: "h-8 min-w-32 text-[13px]",
                        onclick: move |_| state.start(),
                        Icon { glyph: Glyph::Play, class: "size-3.5" }
                        "{t.convert}"
                    }
                },
            }
        }
    }
}
