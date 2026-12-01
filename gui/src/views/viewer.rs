use std::rc::Rc;
use std::thread;

use dioxus::html::ScrollBehavior;
use dioxus::prelude::*;
use mihiraki_core::plan::{page_size, plan_pages, LayoutOptions, PageKind, PlannedPage};
use mihiraki_core::{human_size, Settings};

use crate::books::{Book, BookId, Preview};
use crate::components::{Glyph, Icon, Segmented, Spinner};
use crate::i18n::text;
use crate::pages::{self, Comparison};
use crate::preview::{layout_views, PreviewData, View};
use crate::state::{AppState, ViewMode};

const STAGE_PIXELS: u32 = 1800;
const ZOOMED_PIXELS: u32 = 2400;
const FILM_HEIGHT: f64 = 58.0;
const ZOOM_STEPS: [f64; 6] = [0.5, 0.75, 1.0, 1.5, 2.0, 3.0];
const STAGE_SHADOW: &str = "shadow-[0_18px_50px_rgb(0_0_0/0.45),0_2px_6px_rgb(0_0_0/0.3)]";

#[derive(Clone, PartialEq)]
struct Step {
    pages: Vec<usize>,
    spread: bool,
}

fn steps(pages: &[PlannedPage], views: &[View], mode: ViewMode) -> Vec<Step> {
    match mode {
        ViewMode::Spread => views
            .iter()
            .map(|view| Step {
                pages: view.pages().collect(),
                spread: view.spread,
            })
            .collect(),
        ViewMode::Single | ViewMode::Compare => (0..pages.len())
            .map(|index| Step {
                pages: vec![index],
                spread: false,
            })
            .collect(),
    }
}

fn aspect(data: &PreviewData, page: &PlannedPage) -> (f64, f64) {
    let (width, height) = page_size(&data.images[page.image], page.kind);
    (width.max(1) as f64, height.max(1) as f64)
}

fn row_ratio(data: &PreviewData, pages: &[PlannedPage], indexes: &[usize]) -> f64 {
    indexes
        .iter()
        .map(|&index| {
            let (width, height) = aspect(data, &pages[index]);
            width / height
        })
        .sum::<f64>()
        .max(0.2)
}

#[component]
fn PageImage(data: Rc<PreviewData>, page: PlannedPage, pixels: u32) -> Element {
    let (width, height) = aspect(&data, &page);
    let frame = format!("aspect-ratio:{width}/{height};height:100%");
    match page.kind {
        PageKind::Blank { .. } => rsx! {
            div {
                class: "grid place-items-center bg-white text-[10px] text-neutral-400",
                style: "{frame}",
                "{text().blank}"
            }
        },
        kind => {
            let (image_width, offset) = match kind {
                PageKind::LeftHalf => ("200%", "0"),
                PageKind::RightHalf => ("200%", "-100%"),
                _ => ("100%", "0"),
            };
            let source = pages::url(data.book, page.image, pixels);
            rsx! {
                div { class: "relative overflow-hidden bg-white", style: "{frame}",
                    img {
                        class: "absolute top-0 h-full max-w-none select-none",
                        style: "width:{image_width};left:{offset}",
                        src: "{source}",
                        alt: "",
                        loading: "lazy",
                        draggable: "false",
                    }
                }
            }
        }
    }
}

#[component]
fn Ready(book: Book, data: Rc<PreviewData>, layout: LayoutOptions, settings: Settings) -> Element {
    let t = text();
    let mut state = use_context::<AppState>();
    let pages = Rc::new(plan_pages(&data.images, &layout));
    let views = layout_views(&pages, layout.right_to_left);
    let mode = *state.view_mode.read();
    let zoom = *state.zoom.read();
    let all_steps = steps(&pages, &views, mode);
    let count = all_steps.len();
    let position = (*state.position.read()).min(pages.len().saturating_sub(1));
    let current = all_steps
        .iter()
        .position(|step| step.pages.contains(&position))
        .unwrap_or(0);
    let step = all_steps[current].clone();
    let first_page = |index: usize| all_steps[index].pages[0];
    let previous = current.checked_sub(1).map(first_page);
    let next = (current + 1 < count).then(|| first_page(current + 1));
    let (on_left, on_right) = if layout.right_to_left {
        (next, previous)
    } else {
        (previous, next)
    };
    let ratio = row_ratio(&data, &pages, &step.pages);
    let pixels = if zoom > 1.0 {
        ZOOMED_PIXELS
    } else {
        STAGE_PIXELS
    };
    let spreads = views.iter().filter(|view| view.spread).count();
    let blanks = pages.iter().filter(|page| page.is_blank()).count();
    let summary = t.preview_summary(pages.len(), views.len(), spreads, blanks);
    let zoom_index = ZOOM_STEPS
        .iter()
        .position(|&value| (value - zoom).abs() < 1e-6)
        .unwrap_or(2);
    let zoom_out = zoom_index.checked_sub(1).map(|index| ZOOM_STEPS[index]);
    let zoom_in = ZOOM_STEPS.get(zoom_index + 1).copied();
    let position_label = if mode == ViewMode::Spread {
        t.view_of(current + 1, count)
    } else {
        t.page_of(current + 1, count)
    };
    let mode_name = match mode {
        ViewMode::Spread => "spread",
        ViewMode::Single => "single",
        ViewMode::Compare => "compare",
    };
    let compared = pages[step.pages[0]];
    let compare_key = format!("{}-{}", compared.image, pages::settings_key(&settings));
    let compare_ratio = {
        let info = &data.images[compared.image];
        info.width.max(1) as f64 / info.height.max(1) as f64
    };
    let film_direction = if layout.right_to_left { "rtl" } else { "ltr" };
    let mut go = move |target: Option<usize>| {
        if let Some(page) = target {
            state.position.set(page);
        }
    };

    rsx! {
        div { class: "flex min-h-0 flex-1 flex-col",
            div { class: "flex items-center gap-3 px-5 pb-3 pt-4",
                div { class: "min-w-0 flex-1",
                    h1 { class: "truncate text-[17px] font-semibold tracking-[-0.01em]", "{book.title()}" }
                    p { class: "truncate text-[12px] text-muted-foreground", "{summary}" }
                }
                Segmented {
                    label: t.view_mode,
                    icons_only: true,
                    options: vec![
                        ("spread", t.two_pages.to_string(), Some(Glyph::Spread)),
                        ("single", t.one_page.to_string(), Some(Glyph::SinglePage)),
                        ("compare", t.compare.to_string(), Some(Glyph::Compare)),
                    ],
                    selected: mode_name,
                    onchange: move |value: &'static str| {
                        state.view_mode.set(match value {
                            "single" => ViewMode::Single,
                            "compare" => ViewMode::Compare,
                            _ => ViewMode::Spread,
                        });
                    },
                }
                div { class: "flex items-center rounded-lg bg-segment p-0.5",
                    button {
                        r#type: "button",
                        class: "grid size-7 place-items-center rounded-md text-muted-foreground hover:text-foreground disabled:opacity-40",
                        title: t.zoom_out,
                        aria_label: t.zoom_out,
                        disabled: zoom_out.is_none(),
                        onclick: move |_| if let Some(value) = zoom_out { state.zoom.set(value) },
                        Icon { glyph: Glyph::ZoomOut, class: "size-[15px]" }
                    }
                    button {
                        r#type: "button",
                        class: "h-7 min-w-12 rounded-md px-1 text-[12px] tabular-nums text-muted-foreground hover:text-foreground",
                        title: t.fit,
                        onclick: move |_| state.zoom.set(1.0),
                        "{(zoom * 100.0).round()}%"
                    }
                    button {
                        r#type: "button",
                        class: "grid size-7 place-items-center rounded-md text-muted-foreground hover:text-foreground disabled:opacity-40",
                        title: t.zoom_in,
                        aria_label: t.zoom_in,
                        disabled: zoom_in.is_none(),
                        onclick: move |_| if let Some(value) = zoom_in { state.zoom.set(value) },
                        Icon { glyph: Glyph::ZoomIn, class: "size-[15px]" }
                    }
                }
            }
            div {
                class: "relative min-h-0 flex-1 outline-none",
                tabindex: "0",
                aria_label: t.page_viewer,
                onkeydown: move |event| match event.key() {
                    Key::ArrowLeft => go(on_left),
                    Key::ArrowRight => go(on_right),
                    Key::Home => state.position.set(0),
                    _ => {}
                },
                if mode == ViewMode::Compare {
                    if compared.is_blank() {
                        p { class: "absolute inset-0 grid place-items-center text-[13px] text-muted-foreground", "{t.compare_blank}" }
                    } else {
                        CompareStage {
                            key: "{compare_key}",
                            book: book.id,
                            image: compared.image,
                            settings: settings.clone(),
                            ratio: compare_ratio,
                            zoom,
                        }
                    }
                } else {
                    div {
                        class: "absolute inset-0 overflow-auto px-16 py-4 [container-type:size]",
                        div { class: "flex min-h-full min-w-full items-center justify-center",
                            div {
                                class: "flex shrink-0 {STAGE_SHADOW}",
                                style: "aspect-ratio:{ratio};width:calc(min(100cqw, 100cqh * {ratio}) * {zoom})",
                                for index in step.pages.iter().copied() {
                                    PageImage { key: "{index}", data: data.clone(), page: pages[index], pixels }
                                }
                            }
                        }
                    }
                }
                NavArrow { glyph: Glyph::ChevronLeft, side: "left-3", target: on_left, label: t.previous, onnavigate: move |page: usize| go(Some(page)) }
                NavArrow { glyph: Glyph::ChevronRight, side: "right-3", target: on_right, label: t.next, onnavigate: move |page: usize| go(Some(page)) }
                if step.spread && mode != ViewMode::Compare {
                    span { class: "pointer-events-none absolute bottom-3 left-1/2 -translate-x-1/2 rounded-full bg-primary px-2.5 py-1 text-[11px] font-medium text-primary-foreground shadow",
                        "{t.double_page}"
                    }
                }
            }
            div { class: "flex shrink-0 items-center gap-3 border-t border-hairline px-4 py-2.5",
                span { class: "w-24 shrink-0 text-[11.5px] tabular-nums text-muted-foreground", "{position_label}" }
                div { class: "flex min-w-0 flex-1 gap-2 overflow-x-auto pb-1", dir: film_direction,
                    for (index, film) in all_steps.iter().enumerate() {
                        {
                            let film_ratio = row_ratio(&data, &pages, &film.pages);
                            let active = index == current;
                            let target = film.pages[0];
                            let ring = if active { "ring-2 ring-primary" } else if film.spread { "ring-1 ring-primary/50" } else { "ring-1 ring-black/20 opacity-80 hover:opacity-100" };
                            let key = if active { format!("{index}-active") } else { index.to_string() };
                            rsx! {
                                button {
                                    key: "{key}",
                                    r#type: "button",
                                    class: "flex shrink-0 rounded-[3px] outline-none {ring}",
                                    dir: "ltr",
                                    style: "height:{FILM_HEIGHT}px;aspect-ratio:{film_ratio}",
                                    title: "{index + 1}",
                                    onmounted: move |element| async move {
                                        if active {
                                            let _ = element.scroll_to(ScrollBehavior::Smooth).await;
                                        }
                                    },
                                    onclick: move |_| state.position.set(target),
                                    for page_index in film.pages.iter().copied() {
                                        PageImage { key: "{page_index}", data: data.clone(), page: pages[page_index], pixels: 140 }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn CompareStage(book: BookId, image: usize, settings: Settings, ratio: f64, zoom: f64) -> Element {
    let t = text();
    let mut split = use_signal(|| 50.0);
    let result = use_resource(move || {
        let settings = settings.clone();
        async move {
            let (sender, receiver) = futures_channel::oneshot::channel();
            thread::spawn(move || {
                let _ = sender.send(pages::compare(book, image, &settings));
            });
            receiver.await.unwrap_or_else(|_| Err(String::new()))
        }
    });
    let comparison = result.read().clone();
    let original = pages::original_url(book, image);
    let divider = *split.read();
    let badge = "pointer-events-none absolute top-3 rounded-full bg-black/60 px-2.5 py-1 text-[11px] font-medium text-white backdrop-blur";

    rsx! {
        div { class: "absolute inset-0 flex flex-col",
            div { class: "relative min-h-0 flex-1",
                div { class: "absolute inset-0 overflow-auto px-16 py-4 [container-type:size]",
                    div { class: "flex min-h-full min-w-full items-center justify-center",
                        div {
                            class: "relative shrink-0 select-none overflow-hidden bg-white {STAGE_SHADOW}",
                            style: "aspect-ratio:{ratio};width:calc(min(100cqw, 100cqh * {ratio}) * {zoom})",
                            img { class: "absolute inset-0 size-full", src: "{original}", alt: "", draggable: "false" }
                            if let Some(Ok(comparison)) = &comparison {
                                img {
                                    class: "absolute inset-0 size-full",
                                    style: "clip-path:inset(0 0 0 {divider}%)",
                                    src: "{pages::optimized_url(book, image, &comparison.key)}",
                                    alt: "",
                                    draggable: "false",
                                }
                                div {
                                    class: "pointer-events-none absolute inset-y-0 w-0.5 -translate-x-1/2 bg-white shadow-[0_0_6px_rgb(0_0_0/0.5)]",
                                    style: "left:{divider}%",
                                    div { class: "absolute left-1/2 top-1/2 flex size-8 -translate-x-1/2 -translate-y-1/2 items-center justify-center rounded-full bg-white text-neutral-900 shadow-lg",
                                        Icon { glyph: Glyph::ChevronLeft, class: "-mr-1 size-3.5" }
                                        Icon { glyph: Glyph::ChevronRight, class: "-ml-1 size-3.5" }
                                    }
                                }
                                input {
                                    r#type: "range",
                                    min: "0",
                                    max: "100",
                                    step: "0.1",
                                    value: "{divider}",
                                    aria_label: t.compare_slider,
                                    class: "absolute inset-0 size-full cursor-ew-resize opacity-0",
                                    onkeydown: move |event| event.stop_propagation(),
                                    oninput: move |event| {
                                        if let Ok(value) = event.value().parse::<f64>() {
                                            split.set(value);
                                        }
                                    },
                                }
                            }
                            span { class: "{badge} left-3", "{t.original}" }
                            span { class: "{badge} right-3", "{t.optimized}" }
                        }
                    }
                }
            }
            match &comparison {
                None => rsx! {
                    p { class: "flex shrink-0 items-center justify-center gap-2 py-3 text-[12px] text-muted-foreground",
                        Spinner { class: "size-3.5" }
                        "{t.optimizing_page}"
                    }
                },
                Some(Err(error)) => rsx! {
                    p { class: "shrink-0 py-3 text-center text-[12px] text-warning", "{error}" }
                },
                Some(Ok(comparison)) => rsx! { CompareFigures { comparison: comparison.clone() } },
            }
        }
    }
}

#[component]
fn CompareFigures(comparison: Comparison) -> Element {
    let t = text();
    let reduction = if comparison.original_bytes == 0 {
        0.0
    } else {
        (1.0 - comparison.optimized_bytes as f64 / comparison.original_bytes as f64) * 100.0
    };
    let (ow, oh) = comparison.original_size;
    let (nw, nh) = comparison.optimized_size;
    let unchanged = comparison.psnr.is_infinite();
    let psnr = if unchanged {
        t.identical.to_string()
    } else {
        format!("{:.1} dB", comparison.psnr)
    };
    let plain = "text-[17px] font-semibold tabular-nums";
    let figures = [
        (
            t.original,
            human_size(comparison.original_bytes),
            format!("{ow} × {oh}"),
            plain,
        ),
        (
            t.optimized,
            human_size(comparison.optimized_bytes),
            format!("{nw} × {nh}"),
            plain,
        ),
        (
            t.size_reduction,
            format!("{reduction:.0}%"),
            format!("{} ms", comparison.millis),
            "text-[17px] font-semibold tabular-nums text-success",
        ),
        (
            "SSIM",
            format!("{:.3}", comparison.ssim),
            format!("PSNR {psnr}"),
            plain,
        ),
    ];

    rsx! {
        dl { class: "grid shrink-0 grid-cols-4 gap-2 px-5 pb-3",
            for (label, value, detail, tone) in figures {
                div { class: "rounded-lg bg-group px-3 py-2 ring-1 ring-hairline",
                    dt { class: "text-[11px] text-muted-foreground", "{label}" }
                    dd { class: "{tone}", "{value}" }
                    dd { class: "text-[11px] tabular-nums text-muted-foreground", "{detail}" }
                }
            }
        }
        if unchanged {
            p { class: "shrink-0 px-5 pb-3 text-[11.5px] text-muted-foreground", "{t.compare_unchanged}" }
        }
    }
}

#[component]
fn NavArrow(
    glyph: Glyph,
    side: &'static str,
    target: Option<usize>,
    label: &'static str,
    onnavigate: EventHandler<usize>,
) -> Element {
    rsx! {
        button {
            r#type: "button",
            class: "absolute top-1/2 grid size-10 -translate-y-1/2 place-items-center rounded-full bg-chrome/80 text-foreground shadow-lg ring-1 ring-hairline backdrop-blur transition-opacity hover:bg-chrome disabled:pointer-events-none disabled:opacity-0 {side}",
            title: label,
            aria_label: label,
            disabled: target.is_none(),
            onclick: move |_| {
                if let Some(page) = target {
                    onnavigate.call(page);
                }
            },
            Icon { glyph, class: "size-5" }
        }
    }
}

#[component]
pub fn Viewer() -> Element {
    let t = text();
    let state = use_context::<AppState>();
    let selected = *state.selected.read();
    let book = selected.and_then(|id| {
        state
            .books
            .read()
            .iter()
            .find(|book| book.id == id)
            .cloned()
    });
    let settings = state.preferences.read().settings.clone();

    let Some(book) = book else {
        return rsx! {
            section { class: "flex min-h-0 flex-col items-center justify-center gap-3 bg-canvas p-10 text-center",
                Icon { glyph: Glyph::Spread, class: "size-14 text-primary/80" }
                h1 { class: "text-[19px] font-semibold tracking-[-0.01em]", "{t.empty_title}" }
                p { class: "max-w-sm text-[13px] text-muted-foreground", "{t.drop_explanation}" }
            }
        };
    };
    let layout = LayoutOptions {
        right_to_left: settings.direction.resolve(book.effective().right_to_left),
        spreads: settings.spreads,
        cover_page: settings.cover_page,
    };

    rsx! {
        section { class: "flex min-h-0 flex-col bg-canvas",
            match &book.preview {
                Preview::Ready(data) => rsx! { Ready { book: book.clone(), data: data.clone(), layout, settings: settings.clone() } },
                Preview::Failed(error) => rsx! {
                    div { class: "flex flex-1 flex-col items-center justify-center gap-2 p-10 text-center",
                        Icon { glyph: Glyph::Warning, class: "size-8 text-warning" }
                        p { class: "text-[13px] text-muted-foreground", "{error}" }
                    }
                },
                Preview::Hidden | Preview::Loading => rsx! {
                    div { class: "flex flex-1 items-center justify-center gap-2 text-[13px] text-muted-foreground",
                        if book.detect_error.is_some() {
                            Icon { glyph: Glyph::Warning, class: "size-4 text-warning" }
                            "{book.detect_error.clone().unwrap_or_default()}"
                        } else {
                            Spinner {}
                            "{t.reading_pages}"
                        }
                    }
                },
            }
        }
    }
}
