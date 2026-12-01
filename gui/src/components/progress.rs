use dioxus::prelude::*;
use tw_merge::tw_merge;

#[component]
pub fn Progress(
    #[props(default = 0.0)] value: f64,
    #[props(default = 100.0)] max: f64,
    #[props(into, optional)] class: Option<String>,
) -> Element {
    let percent = if max > 0.0 {
        (value / max * 100.0).clamp(0.0, 100.0)
    } else {
        0.0
    };
    let style = format!("transform: translateX(-{}%)", 100.0 - percent);
    let merged = tw_merge!(
        "relative h-2 w-full overflow-hidden rounded-full bg-secondary",
        class.as_deref().unwrap_or("")
    );
    rsx! {
        div {
            role: "progressbar",
            aria_valuemin: "0",
            aria_valuemax: "{max}",
            aria_valuenow: "{value}",
            class: "{merged}",
            div {
                class: "h-full w-full bg-primary transition-transform duration-300 ease-out",
                style: "{style}",
            }
        }
    }
}
