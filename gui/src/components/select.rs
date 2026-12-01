use dioxus::prelude::*;

#[component]
pub fn NativeSelect(
    #[props(into)] id: String,
    options: Vec<(&'static str, &'static str)>,
    selected: &'static str,
    #[props(default)] disabled: bool,
    onchange: EventHandler<String>,
) -> Element {
    rsx! {
        div { class: "relative w-full",
            select {
                id: "{id}",
                class: "h-8 w-full appearance-none truncate rounded-md border border-field-border bg-field pl-2.5 pr-8 text-[13px] text-foreground shadow-[0_1px_1px_rgb(0_0_0/0.08)] outline-none focus-visible:ring-[3px] focus-visible:ring-ring/50 disabled:opacity-50",
                disabled,
                onchange: move |event| onchange.call(event.value()),
                for (value, text) in options {
                    option { key: "{value}", value: "{value}", selected: value == selected, "{text}" }
                }
            }
            svg {
                class: "pointer-events-none absolute right-2 top-1/2 size-3.5 -translate-y-1/2 text-muted-foreground",
                view_box: "0 0 24 24",
                fill: "none",
                stroke: "currentColor",
                stroke_width: "2",
                stroke_linecap: "round",
                stroke_linejoin: "round",
                path { d: "m6 9 6 6 6-6" }
            }
        }
    }
}
