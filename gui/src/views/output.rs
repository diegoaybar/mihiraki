use dioxus::prelude::*;
use mihiraki_core::{Compression, Direction, ImageMode, PageFormat, SpreadMode};

use crate::components::{Button, ButtonSize, ButtonVariant, Glyph, Icon, NativeSelect, Switch};
use crate::i18n::text;
use crate::state::AppState;
use crate::views::inspector::{Field, Group};

fn choices<T: Copy>(
    all: &[T],
    name: fn(T) -> &'static str,
    description: impl Fn(T) -> &'static str,
) -> Vec<(&'static str, &'static str)> {
    all.iter()
        .map(|&item| (name(item), description(item)))
        .collect()
}

fn parse<T: Copy>(all: &[T], name: fn(T) -> &'static str, value: &str) -> Option<T> {
    all.iter().copied().find(|&item| name(item) == value)
}

#[component]
pub fn OutputTab() -> Element {
    let t = text();
    let mut state = use_context::<AppState>();
    let preferences = state.preferences.read().clone();
    let settings = preferences.settings.clone();
    let disabled = state.running.read().is_some();
    let folder = preferences
        .output
        .as_ref()
        .and_then(|path| {
            path.file_name()
                .map(|name| name.to_string_lossy().into_owned())
        })
        .unwrap_or_else(|| t.next_to_each_comic.to_string());
    let folder_path = preferences
        .output
        .as_ref()
        .map(|path| path.display().to_string())
        .unwrap_or_default();

    rsx! {
        Group { title: t.images,
            Field { id: "size", label: t.page_size,
                NativeSelect {
                    id: "size",
                    disabled,
                    options: choices(&ImageMode::ALL, ImageMode::name, |mode| t.image_mode(mode)),
                    selected: settings.image_mode.name(),
                    onchange: move |value: String| {
                        if let Some(mode) = parse(&ImageMode::ALL, ImageMode::name, &value) {
                            state.update_preferences(|p| p.settings.image_mode = mode);
                        }
                    },
                }
            }
            div { class: "space-y-1",
                Field { id: "format", label: t.page_format,
                    NativeSelect {
                        id: "format",
                        disabled: disabled || settings.image_mode == ImageMode::Original,
                        options: choices(&PageFormat::ALL, PageFormat::name, |f| t.page_format(f)),
                        selected: settings.page_format.name(),
                        onchange: move |value: String| {
                            if let Some(format) = parse(&PageFormat::ALL, PageFormat::name, &value) {
                                state.update_preferences(|p| p.settings.page_format = format);
                            }
                        },
                    }
                }
                p { class: "text-[12px] leading-snug text-muted-foreground", "{t.page_format_hint}" }
            }
            Field { id: "compression", label: t.compression,
                NativeSelect {
                    id: "compression",
                    disabled: disabled || settings.image_mode == ImageMode::Original,
                    options: choices(&Compression::ALL, Compression::name, |c| t.compression(c)),
                    selected: settings.compression.name(),
                    onchange: move |value: String| {
                        if let Some(compression) = parse(&Compression::ALL, Compression::name, &value) {
                            state.update_preferences(|p| p.settings.compression = compression);
                        }
                    },
                }
            }
            div { class: "space-y-1",
                Switch {
                    label: t.extra_compression,
                    checked: settings.extra_compression,
                    disabled: disabled
                        || settings.image_mode == ImageMode::Original
                        || settings.page_format == PageFormat::Avif,
                    onchange: move |on: bool| state.update_preferences(|p| p.settings.extra_compression = on),
                }
                p { class: "text-[12px] leading-snug text-muted-foreground", "{t.extra_compression_hint}" }
            }
            div { class: "space-y-1",
                Switch {
                    label: t.denoise,
                    checked: settings.denoise,
                    disabled: disabled || settings.image_mode == ImageMode::Original,
                    onchange: move |on: bool| state.update_preferences(|p| p.settings.denoise = on),
                }
                p { class: "text-[12px] leading-snug text-muted-foreground", "{t.denoise_hint}" }
            }
        }
        Group { title: t.reading,
            Field { id: "direction", label: t.reading_order,
                NativeSelect {
                    id: "direction",
                    disabled,
                    options: choices(&Direction::ALL, Direction::name, |d| t.direction(d)),
                    selected: settings.direction.name(),
                    onchange: move |value: String| {
                        if let Some(direction) = parse(&Direction::ALL, Direction::name, &value) {
                            state.update_preferences(|p| p.settings.direction = direction);
                        }
                    },
                }
                p { class: "text-[12px] leading-snug text-muted-foreground", "{t.reading_order_hint}" }
            }
            details { class: "group/more",
                summary { class: "flex cursor-default list-none items-center gap-1.5 text-[12px] text-muted-foreground hover:text-foreground [&::-webkit-details-marker]:hidden",
                    Icon { glyph: Glyph::ChevronRight, class: "size-3.5 transition-transform group-open/more:rotate-90" }
                    "{t.page_layout}"
                }
                div { class: "mt-3 space-y-3",
                    Field { id: "spreads", label: t.double_pages,
                        NativeSelect {
                            id: "spreads",
                            disabled,
                            options: choices(&SpreadMode::ALL, SpreadMode::name, |s| t.spreads(s)),
                            selected: settings.spreads.name(),
                            onchange: move |value: String| {
                                if let Some(spreads) = parse(&SpreadMode::ALL, SpreadMode::name, &value) {
                                    state.update_preferences(|p| p.settings.spreads = spreads);
                                }
                            },
                        }
                    }
                    Switch {
                        label: t.hide_spine,
                        checked: !settings.show_spine,
                        disabled,
                        onchange: move |hide: bool| state.update_preferences(|p| p.settings.show_spine = !hide),
                    }
                    Switch {
                        label: t.cover_page,
                        checked: settings.cover_page,
                        disabled,
                        onchange: move |on: bool| state.update_preferences(|p| p.settings.cover_page = on),
                    }
                }
            }
        }
        Group { title: t.saving,
            div { class: "flex items-center gap-2",
                Icon { glyph: Glyph::Folder, class: "size-4 text-muted-foreground" }
                span { class: "min-w-0 flex-1 truncate text-[13px]", title: "{folder_path}", "{folder}" }
                if preferences.output.is_some() {
                    Button {
                        variant: ButtonVariant::Ghost,
                        size: ButtonSize::Sm,
                        disabled,
                        onclick: move |_| state.update_preferences(|p| p.output = None),
                        "{t.reset}"
                    }
                }
                Button {
                    variant: ButtonVariant::Outline,
                    size: ButtonSize::Sm,
                    disabled,
                    onclick: move |_| async move {
                        if let Some(folder) = rfd::AsyncFileDialog::new()
                            .set_title(text().save_to_title)
                            .pick_folder()
                            .await
                        {
                            let folder = folder.path().to_path_buf();
                            state.update_preferences(|p| p.output = Some(folder));
                        }
                    },
                    "{t.choose}"
                }
            }
            Switch {
                label: t.add_to_books,
                checked: preferences.add_to_books,
                onchange: move |on: bool| state.update_preferences(|p| p.add_to_books = on),
            }
        }
        Group { title: t.updates,
            div { class: "space-y-1",
                Switch {
                    label: t.check_updates,
                    checked: preferences.check_updates,
                    onchange: move |on: bool| state.set_check_updates(on),
                }
                p { class: "text-[12px] leading-snug text-muted-foreground", "{t.check_updates_hint}" }
            }
        }
    }
}
