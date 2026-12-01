use std::path::PathBuf;

use dioxus::prelude::*;
use mihiraki_core::human_size;

use crate::books::Stats;
use crate::components::{Button, ButtonSize, ButtonVariant, Glyph, Icon};
use crate::i18n::text;
use crate::platform;

#[component]
pub fn StatsCard(output: PathBuf, ok: bool, stats: Stats) -> Element {
    let t = text();
    let saving = (stats.saving() * 100.0).round() as u32;
    let share = if stats.input_bytes == 0 {
        100.0
    } else {
        (stats.output_bytes as f64 / stats.input_bytes as f64 * 100.0).clamp(1.0, 100.0)
    };
    let (icon, tone, verdict) = if ok {
        (Glyph::CheckCircle, "text-success", t.check_passed)
    } else {
        (Glyph::Warning, "text-warning", t.check_warning)
    };

    rsx! {
        section { class: "mt-1 rounded-xl bg-group p-3.5 ring-1 ring-hairline",
            div { class: "flex items-start justify-between gap-3",
                div {
                    p { class: "text-[28px] font-semibold leading-none tracking-[-0.02em] text-success tabular-nums", "−{saving}%" }
                    p { class: "mt-1 text-[12px] text-muted-foreground", "{t.space_saved}" }
                }
                Button {
                    variant: ButtonVariant::Outline,
                    size: ButtonSize::Sm,
                    onclick: move |_| platform::reveal(&output),
                    Icon { glyph: Glyph::Reveal }
                    "{t.show_in_finder}"
                }
            }
            div { class: "mt-4 space-y-2.5 text-[12px]",
                div {
                    div { class: "mb-1 flex justify-between text-muted-foreground",
                        span { "{t.original}" }
                        span { class: "tabular-nums", "{human_size(stats.input_bytes)}" }
                    }
                    div { class: "h-2 rounded-full bg-muted-foreground/35" }
                }
                div {
                    div { class: "mb-1 flex justify-between",
                        span { "EPUB" }
                        span { class: "font-medium tabular-nums", "{human_size(stats.output_bytes)}" }
                    }
                    div { class: "h-2 rounded-full bg-field",
                        div { class: "h-full rounded-full bg-primary", style: "width:{share:.1}%" }
                    }
                }
            }
            dl { class: "mt-4 grid grid-cols-4 gap-2 text-center",
                for (value, label) in [
                    (stats.pages, t.stat_pages),
                    (stats.double_pages, t.stat_double),
                    (stats.blank_pages, t.stat_blank),
                    (stats.chapters, if stats.chapters == 1 { t.stat_chapter } else { t.stat_chapters }),
                ] {
                    div { class: "flex flex-col-reverse rounded-lg bg-field px-1 py-2",
                        dt { class: "text-[10.5px] text-muted-foreground", "{label}" }
                        dd { class: "text-[15px] font-semibold tabular-nums", "{value}" }
                    }
                }
            }
            p { class: "mt-3 flex items-start gap-1.5 text-[12px] leading-snug {tone}",
                Icon { glyph: icon, class: "mt-px size-3.5" }
                span { "{verdict}" }
            }
            p { class: "mt-1 text-[11.5px] leading-snug text-muted-foreground", "{stats.check}" }
            if stats.kept_pages > 0 {
                p { class: "mt-1 text-[11.5px] text-muted-foreground", "{t.kept_pages(stats.kept_pages)}" }
            }
            if stats.skipped_pages > 0 {
                p { class: "mt-1 text-[11.5px] text-warning", "{t.skipped_pages(stats.skipped_pages)}" }
            }
        }
    }
}
