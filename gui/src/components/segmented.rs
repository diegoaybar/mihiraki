use dioxus::prelude::*;

use super::icon::{Glyph, Icon};

#[component]
pub fn Segmented(
    #[props(into)] label: String,
    options: Vec<(&'static str, String, Option<Glyph>)>,
    selected: &'static str,
    #[props(default)] icons_only: bool,
    #[props(default)] stretch: bool,
    onchange: EventHandler<&'static str>,
) -> Element {
    let container = if stretch {
        "flex w-full"
    } else {
        "inline-flex"
    };
    rsx! {
        div {
            role: "radiogroup",
            aria_label: "{label}",
            class: "{container} shrink-0 gap-0.5 rounded-lg bg-segment p-0.5",
            for (value, text, glyph) in options {
                {
                    let active = value == selected;
                    let tone = if active {
                        "bg-segment-active text-foreground shadow-[0_1px_2px_rgb(0_0_0/0.25)]"
                    } else {
                        "text-muted-foreground hover:text-foreground"
                    };
                    let size = if icons_only { "size-7 justify-center" } else { "h-7 flex-1 justify-center gap-1.5 px-2.5" };
                    rsx! {
                        button {
                            key: "{value}",
                            r#type: "button",
                            role: "radio",
                            aria_checked: "{active}",
                            title: if icons_only { text.clone() } else { String::new() },
                            aria_label: "{text}",
                            class: "flex items-center rounded-md text-[13px] font-medium transition-colors outline-none focus-visible:ring-2 focus-visible:ring-ring {size} {tone}",
                            onclick: move |_| onchange.call(value),
                            if let Some(glyph) = glyph {
                                Icon { glyph, class: "size-[15px]" }
                            }
                            if !icons_only {
                                span { "{text}" }
                            }
                        }
                    }
                }
            }
        }
    }
}
