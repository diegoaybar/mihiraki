#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod books;
mod components;
mod i18n;
mod pages;
mod platform;
mod preview;
mod state;
mod store;
mod tasks;
mod update;
mod views;

use std::path::PathBuf;

#[cfg(target_os = "macos")]
use dioxus::desktop::tao::platform::macos::WindowBuilderExtMacOS;
use dioxus::desktop::{Config, LogicalPosition, LogicalSize, WindowBuilder};

const STYLESHEET: &str = include_str!("../assets/app.css");

const APPEARANCE_SCRIPT: &str = r#"
const scheme = window.matchMedia('(prefers-color-scheme: dark)');
const apply = () => document.documentElement.classList.toggle('dark', scheme.matches);
apply();
scheme.addEventListener('change', apply);
"#;

fn main() {
    let initial: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    let _ = app::INITIAL_PATHS.set(initial);

    let window = WindowBuilder::new()
        .with_title(state::APP_NAME)
        .with_inner_size(LogicalSize::new(1360.0, 860.0))
        .with_min_inner_size(LogicalSize::new(1040.0, 640.0));
    #[cfg(target_os = "macos")]
    let window = window
        .with_titlebar_transparent(true)
        .with_title_hidden(true)
        .with_fullsize_content_view(true)
        .with_traffic_light_inset(LogicalPosition::new(18.0, 19.0));
    let config = Config::new()
        .with_window(window)
        .with_disable_context_menu(!cfg!(debug_assertions))
        .with_custom_head(format!(
            "<style>{STYLESHEET}</style><script>{APPEARANCE_SCRIPT}</script>"
        ));
    dioxus::LaunchBuilder::desktop()
        .with_cfg(config)
        .launch(app::App);
}
