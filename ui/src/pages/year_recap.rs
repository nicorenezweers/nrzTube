//! Jahresrückblick: ab dem 1. Dezember als Folge von Vollbild-Karten (nach unten scrollen).
//! Alles stammt aus dem eigenen Tagesprotokoll der Sehzeit – nichts verlässt den Server.

use crate::Route;
use crate::api;
use crate::components::*;
use crate::pages::recap::fmt_time;
use crate::util;
use dioxus::prelude::*;
use nrztube_types::*;

const MONTHS: [&str; 12] = ["Jan", "Feb", "Mär", "Apr", "Mai", "Jun", "Jul", "Aug", "Sep", "Okt", "Nov", "Dez"];
const WEEKDAYS: [&str; 7] = ["Mo", "Di", "Mi", "Do", "Fr", "Sa", "So"];

fn hours(sec: f64) -> String {
    let h = sec / 3600.0;
    if h >= 10.0 { util::number(h.round() as u64) } else { format!("{h:.1}").replace('.', ",") }
}

fn long_day(d: &str) -> String {
    let p: Vec<&str> = d.split('-').collect();
    let m: usize = p.get(1).and_then(|x| x.parse().ok()).unwrap_or(1);
    if p.len() == 3 { format!("{}. {} {}", p[2].trim_start_matches('0'), MONTHS[(m.clamp(1, 12)) - 1], p[0]) } else { d.to_string() }
}

/// Zeile aus Balken: Werte relativ zum grössten, der grösste in Akzentfarbe
#[component]
fn Bars(values: Vec<f64>, labels: Vec<String>, #[props(default = "h-40")] height: &'static str) -> Element {
    let max = values.iter().cloned().fold(0.0, f64::max).max(1.0);
    let top = values.iter().position(|v| *v >= max);
    rsx! {
        div { class: "flex w-full items-end gap-1.5 {height}",
            for (i, v) in values.iter().enumerate() {
                div { key: "{i}", class: "flex h-full min-w-0 flex-1 flex-col items-center justify-end gap-1.5", title: "{labels[i]}: {fmt_time(*v)}",
                    div { class: if Some(i) == top { "w-full rounded-t-md bg-white" } else { "w-full rounded-t-md bg-white/35" },
                        style: "height: {(v / max * 100.0).max(1.5)}%" }
                    span { class: "text-[10px] text-white/70", "{labels[i]}" }
                }
            }
        }
    }
}

#[component]
fn Card(grad: &'static str, children: Element) -> Element {
    rsx! {
        section { class: "flex min-h-[calc(100dvh-3.5rem)] snap-start items-center justify-center bg-gradient-to-br {grad} px-5 py-10 text-white md:px-12",
            div { class: "mx-auto w-full max-w-3xl", {children} }
        }
    }
}

#[component]
pub fn YearRecapPage(year: String) -> Element {
    let y: i32 = year.parse().unwrap_or(0);
    let data = use_resource(use_reactive!(|y| async move { api::get::<YearRecap>(&format!("/api/recap/year/{y}")).await }));
    match data() {
        None => rsx! { Loading {} },
        Some(Err(e)) => rsx! { ErrorBox { message: e.message } },
        Some(Ok(r)) if !r.available => rsx! {
            div { class: "flex min-h-[70vh] flex-col items-center justify-center gap-3 px-6 text-center",
                icons::Sparkles { class: "size-12 text-muted-foreground" }
                h1 { class: "text-2xl font-bold", "Dein {r.year} kommt bald" }
                p { class: "max-w-md text-muted-foreground", "Der Jahresrückblick ist ab dem 1. Dezember {r.year} verfügbar. Bis dahin zählt nrzTube weiter mit." }
            }
        },
        Some(Ok(r)) if r.total < 60.0 => rsx! {
            EmptyState { title: format!("Für {} gibt es keinen Rückblick", r.year), text: "In diesem Jahr wurde nichts geschaut – im privaten Stream-Modus und mit ausgeschaltetem Verlauf wird nichts gezählt.".to_string() }
        },
        Some(Ok(r)) => {
            util::set_recap_seen(r.year);
            rsx! { Story { r: r.clone() } }
        }
    }
}

#[component]
fn Story(r: YearRecap) -> Element {
    let films = (r.total / 7200.0).round() as u64;
    let days_total = r.total / 86400.0;
    let top = r.top_channels.first().cloned();
    let share = top.as_ref().map(|c| (c.seconds / r.total * 100.0).round() as u32).unwrap_or(0);
    let (type_name, type_text) = match r.chronotype.as_str() {
        "night" => ("Nachteule", "Die meiste Zeit hast du nachts geschaut – zwischen 22 und 5 Uhr."),
        "early" => ("Frühaufsteher", "Dein Programm lief am liebsten morgens, zwischen 5 und 10 Uhr."),
        "noon" => ("Tagschauer", "Tagsüber, zwischen 10 und 17 Uhr, hast du am meisten geschaut."),
        _ => ("Feierabend-Gucker", "Am liebsten am Abend, zwischen 17 und 22 Uhr."),
    };
    let top_month = r.months.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)).map(|(i, _)| MONTHS[i]).unwrap_or("");
    let twitch_pct = (r.twitch_seconds / r.total * 100.0).round() as u32;
    let busiest = r.busiest_day.clone();
    let hour_labels: Vec<String> = (0..24).map(|h| if h % 6 == 0 { h.to_string() } else { String::new() }).collect();
    let hour_titles: Vec<String> = (0..24).map(|h| format!("{h}:00")).collect();
    let _ = hour_labels;
    rsx! {
        div { class: "h-[calc(100dvh-3.5rem)] snap-y snap-mandatory overflow-y-auto md:h-[calc(100dvh-52px)]",
            Card { grad: "from-[#ff0033] via-[#b3123b] to-[#240046]",
                div { class: "text-sm font-semibold uppercase tracking-widest text-white/80", "nrzTube Recap" }
                h1 { class: "mt-3 text-6xl font-extrabold leading-none tracking-tight md:text-8xl", "{r.year}" }
                p { class: "mt-5 max-w-lg text-xl text-white/90", "Dein Jahr in Videos und Streams. Nach unten scrollen." }
                icons::ChevronDown { class: "mt-10 size-8 animate-bounce text-white/80" }
            }
            Card { grad: "from-[#0f2027] via-[#203a43] to-[#2c5364]",
                p { class: "text-lg text-white/80", "Du hast {r.year} geschaut:" }
                div { class: "mt-2 text-7xl font-extrabold tracking-tight md:text-9xl", "{hours(r.total)}" }
                div { class: "text-2xl font-semibold", "Stunden" }
                p { class: "mt-6 max-w-xl text-lg text-white/85",
                    if films >= 2 { "Das sind rund {films} Kinofilme am Stück" } else { "Das ist fast ein ganzer Kinofilm" }
                    if days_total >= 1.0 { " – oder {days_total:.1} volle Tage ohne Pause." } else { "." }
                }
                div { class: "mt-8 grid grid-cols-3 gap-3 text-center",
                    div { class: "rounded-2xl bg-white/10 p-4", div { class: "text-3xl font-bold", "{util::number(r.videos as u64)}" } div { class: "text-sm text-white/75", "Videos" } }
                    div { class: "rounded-2xl bg-white/10 p-4", div { class: "text-3xl font-bold", "{util::number(r.channels as u64)}" } div { class: "text-sm text-white/75", "Kanäle" } }
                    div { class: "rounded-2xl bg-white/10 p-4", div { class: "text-3xl font-bold", "{r.active_days}" } div { class: "text-sm text-white/75", "aktive Tage" } }
                }
            }
            if let Some(c) = top {
                Card { grad: "from-[#42275a] to-[#734b6d]",
                    p { class: "text-lg text-white/80", "Dein Kanal des Jahres" }
                    div { class: "mt-6 flex items-center gap-5",
                        if c.thumb.is_empty() {
                            span { class: "flex size-24 shrink-0 items-center justify-center rounded-full bg-white/20 text-4xl font-bold md:size-32", {c.name.chars().next().map(|x| x.to_string()).unwrap_or_default()} }
                        } else {
                            img { class: "size-24 shrink-0 rounded-full object-cover md:size-32", src: "{c.thumb}", alt: "" }
                        }
                        div { class: "min-w-0",
                            Link { to: channel_route(&c.id), class: "block break-words text-4xl font-extrabold leading-tight hover:underline md:text-6xl", "{c.name}" }
                            div { class: "mt-2 text-xl text-white/90", "{fmt_time(c.seconds)} · {c.videos} Videos · {share} % deiner Sehzeit" }
                        }
                    }
                }
            }
            Card { grad: "from-[#134e5e] to-[#71b280]",
                h2 { class: "text-3xl font-bold", "Deine Top-Kanäle" }
                ol { class: "mt-6 space-y-3",
                    for (i, c) in r.top_channels.iter().take(5).enumerate() {
                        li { key: "{c.id}",
                            Link { to: channel_route(&c.id), class: "flex items-center gap-4 rounded-2xl bg-white/10 p-3 hover:bg-white/20",
                                span { class: "w-8 text-center text-3xl font-extrabold", "{i + 1}" }
                                if c.thumb.is_empty() {
                                    span { class: "flex size-12 shrink-0 items-center justify-center rounded-full bg-white/20 font-bold", {c.name.chars().next().map(|x| x.to_string()).unwrap_or_default()} }
                                } else {
                                    img { class: "size-12 shrink-0 rounded-full object-cover", src: "{c.thumb}", alt: "" }
                                }
                                span { class: "min-w-0 flex-1 truncate text-lg font-semibold", "{c.name}" }
                                span { class: "shrink-0 text-sm text-white/85", "{fmt_time(c.seconds)}" }
                            }
                        }
                    }
                }
            }
            Card { grad: "from-[#1d2671] to-[#c33764]",
                h2 { class: "text-3xl font-bold", "Deine Top-Videos" }
                ol { class: "mt-6 space-y-3",
                    for (i, v) in r.top_videos.iter().take(5).enumerate() {
                        li { key: "{v.video.id}",
                            Link { to: watch_route(&v.video.id, None, None), class: "flex items-center gap-3 rounded-2xl bg-white/10 p-2.5 hover:bg-white/20",
                                span { class: "w-7 shrink-0 text-center text-2xl font-extrabold", "{i + 1}" }
                                if !v.video.thumb.is_empty() {
                                    img { class: "aspect-video w-28 shrink-0 rounded-lg object-cover sm:w-36", src: "{v.video.thumb}", alt: "", loading: "lazy" }
                                }
                                span { class: "min-w-0 flex-1",
                                    span { class: "line-clamp-2 font-semibold leading-snug", "{v.video.title}" }
                                    span { class: "block truncate text-sm text-white/75", "{v.video.author} · {fmt_time(v.seconds)}" }
                                }
                            }
                        }
                    }
                }
            }
            Card { grad: "from-[#0b132b] to-[#3a506b]",
                p { class: "text-lg text-white/80", "Wann du schaust" }
                h2 { class: "mt-1 text-5xl font-extrabold md:text-6xl", "{type_name}" }
                p { class: "mt-3 text-lg text-white/85", "{type_text}" }
                div { class: "mt-8", Bars { values: r.hours.clone(), labels: hour_titles.iter().enumerate().map(|(i, t)| if i % 6 == 0 { t.trim_end_matches(":00").to_string() } else { String::new() }).collect(), height: "h-44" } }
            }
            Card { grad: "from-[#232526] to-[#414345]",
                h2 { class: "text-3xl font-bold", "Dein Rhythmus" }
                p { class: "mt-2 text-white/80", "Am meisten hast du im {top_month} geschaut." }
                div { class: "mt-6", Bars { values: r.months.clone(), labels: MONTHS.iter().map(|m| m.to_string()).collect() } }
                div { class: "mt-6", Bars { values: r.weekdays.clone(), labels: WEEKDAYS.iter().map(|m| m.to_string()).collect(), height: "h-28" } }
                div { class: "mt-8 grid grid-cols-2 gap-3 text-center",
                    div { class: "rounded-2xl bg-white/10 p-4", div { class: "text-3xl font-bold", "{r.streak} Tage" } div { class: "text-sm text-white/75", "längste Serie am Stück" } }
                    if let Some(d) = busiest {
                        div { class: "rounded-2xl bg-white/10 p-4", div { class: "text-3xl font-bold", "{fmt_time(d.seconds)}" } div { class: "text-sm text-white/75", "am {long_day(&d.day)}" } }
                    }
                }
            }
            Card { grad: "from-[#7f00ff] to-[#e100ff]",
                h2 { class: "text-3xl font-bold", "Entdeckungen" }
                div { class: "mt-6 grid grid-cols-1 gap-3 sm:grid-cols-3 text-center",
                    div { class: "rounded-2xl bg-white/15 p-5", div { class: "text-4xl font-extrabold", "{r.new_channels}" } div { class: "mt-1 text-sm text-white/85", "neue Kanäle entdeckt" } }
                    div { class: "rounded-2xl bg-white/15 p-5", div { class: "text-4xl font-extrabold", "{r.likes}" } div { class: "mt-1 text-sm text-white/85", "Videos mit Daumen hoch" } }
                    div { class: "rounded-2xl bg-white/15 p-5", div { class: "text-4xl font-extrabold", "{twitch_pct} %" } div { class: "mt-1 text-sm text-white/85", "deiner Zeit auf Twitch" } }
                }
                div { class: "mt-10 text-center",
                    p { class: "text-xl font-semibold", "Auf ein neues Jahr voller guter Videos." }
                    Link { to: Route::Home {}, class: "mt-5 inline-block rounded-full bg-white px-6 py-2.5 font-semibold text-black hover:bg-white/90", "Zur Startseite" }
                }
            }
        }
    }
}
