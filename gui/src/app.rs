use std::path::PathBuf;
use std::sync::OnceLock;

use dioxus::desktop::{use_asset_handler, use_window};
use dioxus::html::HasFileData;
use dioxus::prelude::*;
use futures_util::StreamExt;

use crate::pages;
use crate::preview::data_url;
use crate::state::AppState;
use crate::tasks::{Event, Tasks};
use crate::views::{Inspector, Queue, StatusBar, Toolbar, Viewer};

const ICON_PNG: &[u8] = include_bytes!("../assets/icon-128.png");

pub static INITIAL_PATHS: OnceLock<Vec<PathBuf>> = OnceLock::new();

#[component]
pub fn App() -> Element {
    let desktop = use_window();
    let state = use_context_provider(|| {
        let (sender, mut receiver) = futures_channel::mpsc::unbounded::<Event>();
        let mut state = AppState::new(Tasks::new(sender));
        spawn(async move {
            while let Some(event) = receiver.next().await {
                state.apply(event, desktop.window.is_focused());
            }
        });
        spawn(async move {
            state.add_paths(INITIAL_PATHS.get().cloned().unwrap_or_default());
            state.check_for_update();
        });
        state
    });
    use_asset_handler(pages::PROTOCOL, pages::serve);
    let icon = use_hook(|| data_url("image/png", ICON_PNG));
    let mut hovering = use_signal(|| false);
    let mut state = state;

    rsx! {
        div {
            class: "flex h-screen flex-col overflow-hidden bg-background text-foreground antialiased",
            ondragover: move |event| {
                event.prevent_default();
                if !hovering() {
                    hovering.set(true);
                }
            },
            ondragleave: move |_| hovering.set(false),
            ondrop: move |event| {
                event.prevent_default();
                hovering.set(false);
                let paths = event.files().into_iter().map(|file| file.path()).collect();
                state.add_paths(paths);
            },
            Toolbar { icon }
            main { class: "grid min-h-0 flex-1 grid-cols-[17rem_minmax(0,1fr)_20.5rem]",
                Queue { hovering: hovering() }
                Viewer {}
                Inspector {}
            }
            StatusBar {}
        }
    }
}
