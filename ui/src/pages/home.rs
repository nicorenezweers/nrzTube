//! Startseite wie bei YouTube: Vorschläge aus dem eigenen Verlauf (Sehdauer, Kanäle, Likes,
//! Suchen) – berechnet auf dem eigenen Server, gespeichert nur in der lokalen Datenbank.
//! Keine Shorts. Im Stream-Modus erscheint stattdessen die Stream-Liste.

use crate::Route;
use crate::api;
use crate::components::*;
use crate::pages::feed::Feed;
use crate::pages::stream::StreamPage;
use crate::state::*;
use dioxus::prelude::*;
use nrztube_types::*;

/// Feste Chips; dahinter folgen die Themen aus dem eigenen Geschmack
const CHIPS: &[(&str, &str)] = &[("all", "Alle"), ("live", "Live"), ("subs", "Von deinen Abos"), ("new", "Neu für dich")];

#[component]
pub fn Home() -> Element {
    let s = SETTINGS();
    let nav = navigator();
    let start = s.start_page.clone();
    use_effect(use_reactive!(|start| {
        match start.as_str() {
            "feed" => { nav.replace(Route::Feed { profile: String::new() }); }
            "trending" => { nav.replace(Route::Trending { cat: String::new() }); }
            "subscriptions" => { nav.replace(Route::Subscriptions {}); }
            "history" => { nav.replace(Route::HistoryPage {}); }
            "playlists" => { nav.replace(Route::Playlists {}); }
            _ => {}
        }
    }));
    if s.stream_mode {
        return rsx! { StreamPage {} };
    }
    if !s.reco_enabled {
        return rsx! { Feed { profile: String::new() } };
    }
    rsx! { Recommendations {} }
}

/// Aktuelles Jahr und Monat (0 = Januar) aus dem Browser
pub fn today_ym() -> (i32, u32) {
    let d = js_sys::Date::new_0();
    (d.get_full_year() as i32, d.get_month())
}

#[component]
fn Recommendations() -> Element {
    let mut chip = use_signal(|| "all".to_string());
    let mut items = use_signal(Vec::<RecoItem>::new);
    let mut resume = use_signal(Vec::<HistoryEntry>::new);
    let mut topics = use_signal(Vec::<String>::new);
    let mut cold = use_signal(|| false);
    let mut page = use_signal(|| 0u32);
    let mut more = use_signal(|| true);
    let mut busy = use_signal(|| true);
    let mut err = use_signal(|| None::<String>);
    let mut ticket = use_signal(|| 0u32);

    // Lädt die erste Seite (reset) oder hängt die nächste an – endlos, solange es Neues gibt
    let mut load = move |reset: bool, refresh: bool| {
        let topic = chip.peek().strip_prefix("t:").map(|t| t.to_string()).unwrap_or_default();
        let p = if reset { 0 } else { *page.peek() + 1 };
        if reset {
            let n = *ticket.peek() + 1;
            ticket.set(n);
            items.set(vec![]);
            more.set(true);
        }
        let my = *ticket.peek();
        busy.set(true);
        err.set(None);
        spawn(async move {
            let r = api::get::<HomeFeed>(&format!("/api/home?refresh={refresh}&page={p}&topic={}", api::enc(&topic))).await;
            if *ticket.peek() != my {
                return;
            }
            busy.set(false);
            match r {
                Ok(f) => {
                    load_dearrow(f.items.iter().map(|i| i.video.id.clone()).chain(f.resume.iter().map(|h| h.video.id.clone())).collect());
                    if p == 0 {
                        resume.set(f.resume.clone());
                        cold.set(f.cold);
                        if topic.is_empty() {
                            topics.set(f.topics.clone());
                        }
                        more.set(f.more && !f.items.is_empty());
                        items.set(f.items);
                    } else {
                        let have: std::collections::HashSet<String> = items.peek().iter().map(|i| i.video.id.clone()).collect();
                        let fresh: Vec<RecoItem> = f.items.into_iter().filter(|i| !have.contains(&i.video.id)).collect();
                        more.set(f.more && !fresh.is_empty());
                        items.write().extend(fresh);
                    }
                    page.set(p);
                }
                Err(e) => err.set(Some(e.message)),
            }
        });
    };
    use_effect(move || load(true, false));

    // Nahe am Ende: nachladen (wie bei YouTube endlos)
    use_future(move || async move {
        loop {
            gloo_timers::future::TimeoutFuture::new(400).await;
            if *busy.peek() || !*more.peek() || items.peek().is_empty() || err.peek().is_some() {
                continue;
            }
            let near = web_sys::window()
                .and_then(|w| {
                    let el = w.document()?.get_element_by_id("home-end")?;
                    let h = w.inner_height().ok()?.as_f64()?;
                    Some(el.get_bounding_client_rect().top() < h + 900.0)
                })
                .unwrap_or(false);
            if near {
                load(false, false);
            }
        }
    });

    let disliked: Vec<String> = RATINGS().iter().filter(|(_, r)| **r < 0).map(|(k, _)| k.clone()).collect();
    let hide_q = hide_queued();
    let queued = STREAM_IDS();
    let hidden = SETTINGS().hidden_channels;
    let cur = chip();
    let fixed = !cur.starts_with("t:");
    let list: Vec<RecoItem> = items()
        .iter()
        .filter(|i| match cur.as_str() {
            "live" => i.video.live,
            "subs" | "new" => i.kind == cur,
            _ => true,
        })
        .filter(|i| !disliked.contains(&i.video.id) && !hidden.contains(&i.video.author_id))
        // Schon in der Stream-Liste: nicht mehr vorschlagen
        .filter(|i| !(hide_q && queued.contains(&i.video.id)))
        .cloned()
        .collect();
    let loading_first = busy() && items().is_empty();

    rsx! {
        div { class: "px-3 pb-6 md:px-6",
            // Chips wie bei YouTube, auf dem Handy waagrecht scrollbar
            div { class: "shelf sticky top-0 z-20 -mx-3 mb-2 flex items-center gap-3 overflow-x-auto bg-background px-3 py-3 md:-mx-6 md:px-6",
                for (k, l) in CHIPS.iter() {
                    button { key: "{k}", class: if cur == *k { "yt-chip on" } else { "yt-chip" },
                        onclick: move |_| {
                            let was_topic = !fixed;
                            chip.set(k.to_string());
                            if was_topic { load(true, false); }
                        },
                        "{l}"
                    }
                }
                for t in topics() {
                    button { key: "{t}", class: if cur == format!("t:{t}") { "yt-chip on" } else { "yt-chip" },
                        onclick: move |_| { chip.set(format!("t:{t}")); load(true, false); },
                        "{t}"
                    }
                }
                button { class: "yt-chip ml-auto flex items-center justify-center !px-2", title: "Neue Vorschläge", aria_label: "Neue Vorschläge",
                    onclick: move |_| load(true, true),
                    icons::RefreshCw { class: if busy() { "size-4 animate-spin" } else { "size-4" } }
                }
            }
            if let Some(m) = err() {
                ErrorBox { message: m, retry: move |_| load(items().is_empty(), false) }
            }
            if loading_first {
                SkeletonGrid {}
            } else {
                if cold() && fixed && cur == "all" {
                    div { class: "mb-5 flex items-start gap-3 rounded-xl bg-white/[0.06] p-4 text-sm",
                        icons::Sparkles { class: "mt-0.5 size-5 shrink-0" }
                        div {
                            div { class: "font-medium", "Deine Startseite lernt mit" }
                            div { class: "mt-0.5 text-muted-foreground", "Schau ein paar Videos, gib Daumen hoch oder runter – nrzTube merkt sich, welche Kanäle und Themen du magst und wie lange du schaust. Alles bleibt in deiner eigenen Datenbank." }
                        }
                    }
                }
                if cur == "all" { RecapBanner {} }
                if !resume().is_empty() && cur == "all" {
                    section { class: "mb-8",
                        h2 { class: "mb-3 text-xl font-bold", "Weiterschauen" }
                        div { class: "shelf -mx-3 flex snap-x gap-4 overflow-x-auto px-3 md:mx-0 md:px-0",
                            for h in resume().iter().cloned() {
                                div { key: "{h.video.id}", class: "w-64 shrink-0 snap-start sm:w-72",
                                    VideoCard { v: h.video.clone(), progress: Some(h.progress) }
                                }
                            }
                        }
                    }
                }
                if list.is_empty() && !busy() {
                    EmptyState { title: "Hier ist noch nichts", text: "In dieser Auswahl gibt es gerade keine Videos.".to_string() }
                } else {
                    div { class: "edge-grid yt-grid",
                        for i in list.into_iter() {
                            VideoCard { key: "{i.video.id}", v: i.video.clone() }
                        }
                    }
                    if busy() {
                        div { class: "mt-8", SkeletonGrid { count: 3 } }
                    }
                }
            }
            div { id: "home-end", class: "h-px" }
        }
    }
}

/// Hinweis auf den Jahresrückblick: im Dezember und im Januar
#[component]
fn RecapBanner() -> Element {
    let (y, m) = today_ym();
    let years = RECAP_YEARS();
    let want = if m == 11 { y } else if m == 0 { y - 1 } else { return rsx! {} };
    if !years.contains(&want) {
        return rsx! {};
    }
    rsx! {
        Link { to: Route::YearRecapPage { year: want.to_string() },
            class: "mb-8 flex items-center gap-4 overflow-hidden rounded-2xl bg-gradient-to-r from-[#ff0033] via-[#c2185b] to-[#4a148c] p-5 text-white shadow-lg transition hover:brightness-110",
            icons::Sparkles { class: "size-8 shrink-0" }
            div { class: "min-w-0 flex-1",
                div { class: "text-xl font-bold", "Dein {want} auf nrzTube" }
                div { class: "text-sm text-white/85", "Dein Jahresrückblick ist da – Lieblingskanäle, Sehzeit und mehr." }
            }
            span { class: "shrink-0 rounded-full bg-white px-4 py-2 text-sm font-semibold text-black", "Ansehen" }
        }
    }
}

/// Platzhalter beim Laden – fühlt sich schneller an als ein Drehkreis
#[component]
pub fn SkeletonGrid(#[props(default = 12)] count: usize) -> Element {
    rsx! {
        div { class: "yt-grid",
            for i in 0..count {
                div { key: "{i}", class: "flex flex-col gap-2",
                    div { class: "aspect-video w-full animate-pulse rounded-xl bg-muted" }
                    div { class: "flex gap-2.5",
                        div { class: "size-8 shrink-0 animate-pulse rounded-full bg-muted" }
                        div { class: "flex-1 space-y-2",
                            div { class: "h-3.5 w-11/12 animate-pulse rounded bg-muted" }
                            div { class: "h-3 w-2/3 animate-pulse rounded bg-muted" }
                        }
                    }
                }
            }
        }
    }
}
