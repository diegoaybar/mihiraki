use std::path::PathBuf;

use dioxus::desktop::use_window;
use dioxus::prelude::*;

use crate::components::{Button, ButtonSize, ButtonVariant, Glyph, Icon};
use crate::i18n::text;
use crate::state::{AppState, APP_NAME};

const ARCHIVE_EXTENSIONS: [&str; 7] = ["cbz", "zip", "pdf", "cbr", "rar", "cb7", "7z"];

pub fn paths(files: Option<Vec<rfd::FileHandle>>) -> Vec<PathBuf> {
    files
        .unwrap_or_default()
        .into_iter()
        .map(|file| file.path().to_path_buf())
        .collect()
}

pub async fn pick_comics() -> Vec<PathBuf> {
    let t = text();
    paths(
        rfd::AsyncFileDialog::new()
            .set_title(t.add_comics_title)
            .add_filter(t.comics_filter, &ARCHIVE_EXTENSIONS)
            .pick_files()
            .await,
    )
}

#[component]
pub fn Toolbar(icon: String) -> Element {
    let t = text();
    let mut state = use_context::<AppState>();
    let window = use_window();
    let running = state.running.read().is_some();
    let has_items = !state.books.read().is_empty() || !state.notes.read().is_empty();
    let drag = move |event: MouseEvent| {
        if event.trigger_button() == Some(dioxus::html::input_data::MouseButton::Primary) {
            window.drag();
        }
    };

    rsx! {
        header {
            class: "flex h-[52px] shrink-0 items-center gap-2 border-b border-hairline bg-chrome pl-[86px] pr-3 backdrop-blur-xl",
            onmousedown: drag,
            div { class: "flex items-center gap-2",
                img { class: "size-[22px] rounded-[6px]", src: "{icon}", alt: "", draggable: "false" }
                span { class: "text-[13px] font-semibold tracking-[-0.01em]", "{APP_NAME}" }
            }
            div { class: "h-full flex-1" }
            div {
                class: "flex items-center gap-1.5",
                onmousedown: move |event| event.stop_propagation(),
                Button {
                    variant: ButtonVariant::Ghost,
                    size: ButtonSize::Sm,
                    disabled: running,
                    title: t.add_comics_title,
                    onclick: move |_| async move {
                        let picked = pick_comics().await;
                        state.add_paths(picked);
                    },
                    Icon { glyph: Glyph::Plus }
                    "{t.add_comics}"
                }
                Button {
                    variant: ButtonVariant::Ghost,
                    size: ButtonSize::Sm,
                    disabled: running,
                    title: t.add_folder_title,
                    onclick: move |_| async move {
                        let folder = rfd::AsyncFileDialog::new()
                            .set_title(text().add_folder_title)
                            .pick_folder()
                            .await;
                        state.add_paths(paths(folder.map(|folder| vec![folder])));
                    },
                    Icon { glyph: Glyph::Folder }
                    "{t.add_folder}"
                }
                Button {
                    variant: ButtonVariant::Ghost,
                    size: ButtonSize::Sm,
                    title: t.check_epub_title,
                    onclick: move |_| async move {
                        let files = rfd::AsyncFileDialog::new()
                            .set_title(text().check_epub_title)
                            .add_filter("EPUB", &["epub"])
                            .pick_files()
                            .await;
                        state.check_epubs(&paths(files));
                    },
                    Icon { glyph: Glyph::CheckCircle }
                    "{t.check_epub}"
                }
                div { class: "mx-1 h-5 w-px bg-hairline" }
                Button {
                    variant: ButtonVariant::Ghost,
                    size: ButtonSize::Sm,
                    disabled: running || !has_items,
                    onclick: move |_| state.clear(),
                    "{t.clear}"
                }
            }
        }
    }
}
