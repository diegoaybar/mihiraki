use dioxus::prelude::*;

#[component]
pub fn Spinner(#[props(into, optional)] class: Option<String>) -> Element {
    let class = class.unwrap_or_default();
    rsx! {
        span {
            role: "status",
            aria_label: "Loading",
            class: "inline-block size-4 animate-spin rounded-full border-2 border-current border-r-transparent {class}",
        }
    }
}
