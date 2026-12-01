use dioxus::prelude::*;
use tw_merge::tw_merge;

const FIELD: &str = "text-foreground placeholder:text-muted-foreground/60 selection:bg-primary selection:text-primary-foreground border-field-border bg-field w-full min-w-0 rounded-md border px-2.5 text-[13px] transition-[color,box-shadow] outline-none focus-visible:ring-ring/50 focus-visible:ring-[3px] disabled:pointer-events-none disabled:opacity-50";

#[component]
pub fn Input(
    #[props(into)] value: String,
    #[props(into, optional)] placeholder: Option<String>,
    #[props(into, optional)] id: Option<String>,
    #[props(default)] disabled: bool,
    #[props(into, optional)] class: Option<String>,
    oninput: EventHandler<String>,
    #[props(optional)] onenter: Option<EventHandler<()>>,
) -> Element {
    let merged = tw_merge!("flex h-8 py-1", FIELD, class.as_deref().unwrap_or(""));
    rsx! {
        input {
            r#type: "text",
            class: "{merged}",
            id: id.as_deref(),
            value: "{value}",
            placeholder: placeholder.as_deref().unwrap_or(""),
            disabled,
            spellcheck: "false",
            oninput: move |event| oninput.call(event.value()),
            onkeydown: move |event| {
                if event.key() == Key::Enter {
                    if let Some(handler) = &onenter {
                        handler.call(());
                    }
                }
            },
        }
    }
}

#[component]
pub fn Textarea(
    #[props(into)] value: String,
    #[props(into, optional)] placeholder: Option<String>,
    #[props(into, optional)] id: Option<String>,
    #[props(default)] disabled: bool,
    #[props(default = 4)] rows: i64,
    oninput: EventHandler<String>,
) -> Element {
    let merged = tw_merge!("flex min-h-16 py-2 resize-y", FIELD);
    rsx! {
        textarea {
            class: "{merged}",
            id: id.as_deref(),
            value: "{value}",
            placeholder: placeholder.as_deref().unwrap_or(""),
            disabled,
            rows,
            oninput: move |event| oninput.call(event.value()),
        }
    }
}
