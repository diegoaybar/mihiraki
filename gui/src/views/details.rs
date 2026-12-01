use dioxus::prelude::*;
use mihiraki_anilist::SearchResult;
use mihiraki_core::book_name;

use crate::books::{hints, Book, Lookup, MetadataForm};
use crate::components::{
    Button, ButtonSize, ButtonVariant, Glyph, Icon, Input, Spinner, Switch, Textarea,
};
use crate::i18n::text;
use crate::platform;
use crate::state::AppState;
use crate::views::inspector::{Field, Group};

type FieldAccess = fn(&mut MetadataForm) -> &mut String;

fn fields() -> [(&'static str, &'static str, FieldAccess); 7] {
    let t = text();
    [
        ("title", t.field_title, |form| &mut form.title),
        ("series", t.field_series, |form| &mut form.series),
        ("volume", t.field_volume, |form| &mut form.volume),
        ("authors", t.field_authors, |form| &mut form.authors),
        ("publisher", t.field_publisher, |form| &mut form.publisher),
        ("date", t.field_date, |form| &mut form.date),
        ("language", t.field_language, |form| &mut form.language),
    ]
}

fn result_label(result: &SearchResult, prefer_english: bool) -> String {
    let mut label = result.titles.preferred(prefer_english);
    if let Some(year) = result.year {
        label.push_str(&format!(" ({year})"));
    }
    if let Some(volumes) = result.volumes {
        label.push_str(&format!(" · {volumes} vol."));
    }
    label
}

#[component]
pub fn DetailsTab(book: Book) -> Element {
    let t = text();
    let mut state = use_context::<AppState>();
    let id = book.id;
    let enabled = state.running.read().is_none();
    let prefer_english = state.preferences.read().prefer_english;
    let hint = hints(&book.automatic(), &book_name(&book.input));
    let rows: Vec<_> = fields()
        .into_iter()
        .map(|(key, label, field)| {
            let value = field(&mut book.form.clone()).clone();
            let placeholder = field(&mut hint.clone()).clone();
            (key, label, field, value, placeholder)
        })
        .collect();
    let busy = matches!(book.lookup, Lookup::Searching | Lookup::Loading);

    rsx! {
        Group { title: "AniList",
            p { class: "text-[12px] leading-snug text-muted-foreground", "{t.anilist_description}" }
            match &book.lookup {
                Lookup::Idle => rsx! {},
                Lookup::Searching | Lookup::Loading => rsx! {
                    p { class: "flex items-center gap-2 text-[12px] text-muted-foreground", Spinner { class: "size-3.5" } "{t.asking_anilist}" }
                },
                Lookup::Results(results) => rsx! {
                    div { class: "space-y-1",
                        p { class: "text-[12px] text-muted-foreground", "{t.pick_series}" }
                        for result in results.iter() {
                            {
                                let anilist_id = result.id;
                                rsx! {
                                    button {
                                        key: "{anilist_id}",
                                        r#type: "button",
                                        class: "block w-full truncate rounded-md px-2 py-1.5 text-left text-[12.5px] hover:bg-hover-row disabled:opacity-50",
                                        disabled: !enabled,
                                        onclick: move |_| state.choose(id, anilist_id),
                                        "{result_label(result, prefer_english)}"
                                    }
                                }
                            }
                        }
                    }
                },
                Lookup::Chosen { label, url } => {
                    let url = url.clone();
                    rsx! {
                        div { class: "flex items-center gap-1.5 text-[12.5px] text-success",
                            Icon { glyph: Glyph::CheckCircle, class: "size-3.5" }
                            span { class: "min-w-0 flex-1 truncate", "{label}" }
                            if let Some(url) = url {
                                Button {
                                    variant: ButtonVariant::Link,
                                    size: ButtonSize::Sm,
                                    class: "h-auto px-0",
                                    onclick: move |_| platform::open_url(&url),
                                    "{t.open_page}"
                                }
                            }
                        }
                    }
                }
                Lookup::Failed(error) => rsx! {
                    p { class: "text-[12px] text-warning", "{error}" }
                },
            }
            div { class: "flex flex-wrap gap-2",
                Button {
                    variant: ButtonVariant::Outline,
                    size: ButtonSize::Sm,
                    disabled: !enabled || busy,
                    onclick: move |_| state.search(id),
                    Icon { glyph: Glyph::Search }
                    "{t.find_on_anilist}"
                }
                if book.online.is_some() {
                    Button {
                        variant: ButtonVariant::Ghost,
                        size: ButtonSize::Sm,
                        disabled: !enabled,
                        onclick: move |_| state.update_book(id, |book| {
                            book.online = None;
                            book.lookup = Lookup::Idle;
                        }),
                        "{t.dont_use_anilist}"
                    }
                }
            }
            Switch {
                label: t.auto_anilist,
                checked: state.preferences.read().auto_anilist,
                onchange: move |on: bool| state.update_preferences(|p| p.auto_anilist = on),
            }
            Switch {
                label: t.prefer_english,
                checked: prefer_english,
                onchange: move |on: bool| state.update_preferences(|p| p.prefer_english = on),
            }
        }
        Group { title: t.book_details,
            p { class: "text-[12px] text-muted-foreground", "{t.book_details_description}" }
            for (key, label, field, value, placeholder) in rows {
                Field { key: "{key}", id: key, label,
                    Input {
                        id: key,
                        value,
                        placeholder,
                        disabled: !enabled,
                        oninput: move |value: String| state.update_book(id, |book| *field(&mut book.form) = value),
                    }
                }
            }
            Field { id: "summary", label: t.field_summary,
                Textarea {
                    id: "summary",
                    value: book.form.summary.clone(),
                    placeholder: hint.summary.clone(),
                    disabled: !enabled,
                    rows: 5,
                    oninput: move |value: String| state.update_book(id, |book| book.form.summary = value),
                }
            }
            Button {
                variant: ButtonVariant::Ghost,
                size: ButtonSize::Sm,
                class: "text-muted-foreground",
                disabled: !enabled || book.form == MetadataForm::default(),
                onclick: move |_| state.update_book(id, |book| book.form = MetadataForm::default()),
                "{t.clear_edits}"
            }
        }
    }
}
