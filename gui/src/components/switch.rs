use dioxus::prelude::*;
use tw_merge::tw_merge;

#[component]
pub fn Switch(
    checked: bool,
    onchange: EventHandler<bool>,
    #[props(default)] disabled: bool,
    #[props(into)] label: String,
    #[props(into, optional)] class: Option<String>,
) -> Element {
    let state = if checked { "checked" } else { "unchecked" };
    let track = tw_merge!(
        "peer inline-flex h-5 w-9 shrink-0 items-center rounded-full border-2 border-transparent transition-colors outline-none focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-offset-2 focus-visible:ring-offset-background disabled:opacity-50 data-[state=checked]:bg-primary data-[state=unchecked]:bg-input",
        class.as_deref().unwrap_or("")
    );
    rsx! {
        label { class: "flex items-center justify-between gap-3 text-[13px] select-none has-[:disabled]:opacity-60",
            span { "{label}" }
            button {
                r#type: "button",
                role: "switch",
                aria_checked: "{checked}",
                "data-state": state,
                class: "{track}",
                disabled,
                onclick: move |_| onchange.call(!checked),
                span {
                    "data-state": state,
                    class: "pointer-events-none block size-4 rounded-full bg-white shadow-[0_1px_2px_rgb(0_0_0/0.3)] ring-0 transition-transform data-[state=checked]:translate-x-4 data-[state=unchecked]:translate-x-0",
                }
            }
        }
    }
}
