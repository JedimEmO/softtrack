use std::rc::Rc;

use dominator::{clone, events, html, text, Dom};
use dwind::prelude::*;
use dwind_glass::prelude::*;
use futures_signals::signal::{Mutable, SignalExt};
use futures_signals::signal_vec::SignalVecExt;
use wasm_bindgen_futures::spawn_local;

use crate::api::ApiClient;
use crate::models::Screenshot;
use crate::state::AppState;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CompareMode {
    SideBySide,
    Slider,
    Diff,
}

pub fn render(
    state: Rc<AppState>,
    project_slug: &str,
    pipeline_slug: &str,
    run_a: &str,
    run_b: &str,
) -> Dom {
    let run_a = run_a.to_string();
    let run_b = run_b.to_string();

    // Load comparison data
    {
        let state = state.clone();
        let ra = run_a.clone();
        let rb = run_b.clone();
        spawn_local(async move {
            state.loading.set(true);
            state.error.set(None);

            // Load metric comparisons
            if let Ok(resp) = ApiClient::compare_metrics(&state, &ra, &rb).await {
                state
                    .metric_comparisons
                    .lock_mut()
                    .replace_cloned(resp.comparisons);
            }

            // Load analysis comparisons
            if let Ok(resp) = ApiClient::compare_analyses(&state, &ra, &rb).await {
                state
                    .analysis_comparisons
                    .lock_mut()
                    .replace_cloned(resp.comparisons);
            }

            // Load screenshots for both runs.
            // B must be set before A because the render signal only watches A;
            // if A fires first, B would still be empty and pairs would be [].
            if let Ok(resp) = ApiClient::list_screenshots(&state, &rb).await {
                state
                    .compare_screenshots_b
                    .lock_mut()
                    .replace_cloned(resp.screenshots);
            }
            if let Ok(resp) = ApiClient::list_screenshots(&state, &ra).await {
                state
                    .compare_screenshots_a
                    .lock_mut()
                    .replace_cloned(resp.screenshots);
            }

            state.loading.set(false);
        });
    }

    let active_tab = Mutable::new(0usize);

    html!("div", {
        .dwclass!("flex flex-col gap-6")
        .child(html!("div", {
            .dwclass!("flex items-center gap-3")
            .child(html!("h1", {
                .dwclass!("text-2xl font-bold")
                .text("Compare Runs")
            }))
            .child(html!("div", {
                .dwclass!("flex items-center gap-2 text-sm opacity-60")
                .child(html!("span", {
                    .style("font-family", "monospace")
                    .text(&if run_a.len() > 8 { run_a[..8].to_string() } else { run_a.clone() })
                }))
                .child(html!("span", { .text("vs") }))
                .child(html!("span", {
                    .style("font-family", "monospace")
                    .text(&if run_b.len() > 8 { run_b[..8].to_string() } else { run_b.clone() })
                }))
            }))
        }))
        // Loading
        .child_signal(state.loading.signal().map(|loading| {
            if loading {
                Some(glass_progress_bar!({ .value(0.5) }))
            } else {
                None
            }
        }))
        // Tabs
        .child(glass_tabs!({
            .tabs(vec![
                TabItem {
                    label: "Metrics".into(),
                    content: render_metrics_comparison(state.clone()),
                },
                TabItem {
                    label: "Screenshots".into(),
                    content: render_screenshots_comparison(state.clone()),
                },
                TabItem {
                    label: "Analyses".into(),
                    content: render_analyses_comparison(state.clone()),
                },
            ])
            .active_index(active_tab)
        }))
    })
}

fn render_metrics_comparison(state: Rc<AppState>) -> Dom {
    html!("div", {
        .dwclass!("flex flex-col gap-4 mt-4")
        .child_signal(state.metric_comparisons.signal_vec_cloned().to_signal_cloned().map(|comparisons| {
            if comparisons.is_empty() {
                Some(html!("p", {
                    .dwclass!("text-sm opacity-50 text-center py-8")
                    .text("No metrics to compare")
                }))
            } else {
                let rows: Vec<Vec<Dom>> = comparisons
                    .iter()
                    .map(|c| {
                        vec![
                            text(&c.metric_name),
                            text(&format!("{:.2}", c.value_a)),
                            text(&format!("{:.2}", c.value_b)),
                            text(&format!("{:+.2}", c.delta)),
                            text(&format!("{:+.1}%", c.delta_percentage)),
                        ]
                    })
                    .collect();
                Some(glass_table!({
                    .columns(vec![
                        "Metric".into(),
                        "Run A".into(),
                        "Run B".into(),
                        "Delta".into(),
                        "Delta %".into(),
                    ])
                    .rows(rows)
                    .striped(true)
                }))
            }
        }))
    })
}

fn render_mode_toggle(mode: Rc<Mutable<CompareMode>>) -> Dom {
    html!("div", {
        .dwclass!("flex gap-1 p-1 rounded-lg")
        .style("background", "rgba(255,255,255,0.06)")
        .style("display", "inline-flex")
        .children(&mut [
            render_mode_button(mode.clone(), CompareMode::SideBySide, "Side by Side"),
            render_mode_button(mode.clone(), CompareMode::Slider, "Slider"),
            render_mode_button(mode.clone(), CompareMode::Diff, "Pixel Diff"),
        ])
    })
}

fn render_mode_button(mode: Rc<Mutable<CompareMode>>, target: CompareMode, label: &str) -> Dom {
    let label = label.to_string();
    html!("button", {
        .text(&label)
        .dwclass!("px-3 py-1 text-sm rounded-md font-medium")
        .style("transition", "background 150ms, color 150ms")
        .style("border", "none")
        .style("cursor", "pointer")
        .style("outline", "none")
        .style_signal("background", mode.signal().map(move |m| {
            if m == target { "var(--glass-accent)" } else { "transparent" }
        }))
        .style_signal("color", mode.signal().map(move |m| {
            if m == target { "#fff" } else { "rgba(255,255,255,0.6)" }
        }))
        .event(clone!(mode => move |_: events::Click| {
            mode.set(target);
        }))
    })
}

fn render_screenshots_comparison(state: Rc<AppState>) -> Dom {
    let mode = Rc::new(Mutable::new(CompareMode::SideBySide));

    html!("div", {
        .dwclass!("flex flex-col gap-6 mt-4")
        .child(render_mode_toggle(mode.clone()))
        .child_signal(state.compare_screenshots_a.signal_vec_cloned().to_signal_cloned().map(
            clone!(state, mode => move |screenshots_a| {
                let screenshots_b = state.compare_screenshots_b.lock_ref().to_vec();

                if screenshots_a.is_empty() && screenshots_b.is_empty() {
                    return Some(html!("p", {
                        .dwclass!("text-sm opacity-50 text-center py-8")
                        .text("No screenshots to compare")
                    }));
                }

                // Match screenshots by name + workflow
                let pairs: Vec<_> = screenshots_a
                    .iter()
                    .filter_map(|sa| {
                        let matching = screenshots_b.iter().find(|sb| {
                            sb.name == sa.name && sb.workflow == sa.workflow
                        });
                        matching.map(|sb| (sa.clone(), sb.clone()))
                    })
                    .collect();

                Some(html!("div", {
                    .dwclass!("flex flex-col gap-6")
                    .children(pairs.iter().map(|(sa, sb)| {
                        render_screenshot_pair(&state, &mode, sa, sb)
                    }).collect::<Vec<_>>())
                }))
            })
        ))
    })
}

fn render_screenshot_pair(
    state: &AppState,
    mode: &Rc<Mutable<CompareMode>>,
    sa: &Screenshot,
    sb: &Screenshot,
) -> Dom {
    let url_a = ApiClient::screenshot_image_url(state, &sa.id);
    let url_b = ApiClient::screenshot_image_url(state, &sb.id);
    let diff_url = ApiClient::diff_image_url(state, &sa.id, &sb.id);
    let name = sa.name.clone();
    let mode = mode.clone();

    html!("div", {
        .dwclass!("flex flex-col gap-2")
        .child(html!("h3", {
            .dwclass!("text-sm font-semibold")
            .text(&name)
        }))
        .child_signal(mode.signal().map(clone!(url_a, url_b, diff_url => move |m| {
            Some(match m {
                CompareMode::SideBySide => render_pair_side_by_side(&url_a, &url_b),
                CompareMode::Slider => render_pair_slider(&url_a, &url_b),
                CompareMode::Diff => render_pair_diff(&diff_url),
            })
        })))
    })
}

fn render_pair_side_by_side(url_a: &str, url_b: &str) -> Dom {
    let url_a = url_a.to_string();
    let url_b = url_b.to_string();
    html!("div", {
        .dwclass!("grid grid-cols-2 gap-4")
        .child(glass_card!({
            .variant(CardVariant::Default)
            .content(Some(html!("div", {
                .child(html!("p", {
                    .dwclass!("text-xs opacity-50 p-2")
                    .text("Run A")
                }))
                .child(html!("img", {
                    .dwclass!("w-full rounded")
                    .attr("src", &url_a)
                    .attr("alt", "Run A")
                }))
            })))
        }))
        .child(glass_card!({
            .variant(CardVariant::Default)
            .content(Some(html!("div", {
                .child(html!("p", {
                    .dwclass!("text-xs opacity-50 p-2")
                    .text("Run B")
                }))
                .child(html!("img", {
                    .dwclass!("w-full rounded")
                    .attr("src", &url_b)
                    .attr("alt", "Run B")
                }))
            })))
        }))
    })
}

fn render_pair_slider(url_a: &str, url_b: &str) -> Dom {
    let url_a = url_a.to_string();
    let url_b = url_b.to_string();
    let slider_x = Rc::new(Mutable::new(0i32));

    html!("div", {
        .style("position", "relative")
        .style("overflow", "hidden")
        .style("cursor", "col-resize")
        .style("user-select", "none")
        .style("-webkit-user-select", "none")
        .style("border-radius", "8px")
        .event(clone!(slider_x => move |e: events::MouseMove| {
            slider_x.set(e.offset_x());
        }))
        // Image B: full-width background
        .child(html!("img", {
            .dwclass!("w-full rounded")
            .attr("src", &url_b)
            .attr("alt", "Run B")
            .style("display", "block")
            .style("pointer-events", "none")
        }))
        // Image A: clipped overlay
        .child(html!("img", {
            .dwclass!("w-full rounded")
            .attr("src", &url_a)
            .attr("alt", "Run A")
            .style("position", "absolute")
            .style("top", "0")
            .style("left", "0")
            .style("pointer-events", "none")
            .style_signal("clip-path", slider_x.signal().map(|x| {
                Some(format!("polygon(0 0, {x}px 0, {x}px 100%, 0 100%)"))
            }))
        }))
        // Vertical divider line
        .child(html!("div", {
            .style("position", "absolute")
            .style("top", "0")
            .style("bottom", "0")
            .style("width", "2px")
            .style("background", "rgba(255,255,255,0.8)")
            .style("pointer-events", "none")
            .style_signal("left", slider_x.signal().map(|x| {
                Some(format!("{x}px"))
            }))
            // Circular grab handle
            .child(html!("div", {
                .style("position", "absolute")
                .style("top", "50%")
                .style("left", "50%")
                .style("transform", "translate(-50%, -50%)")
                .style("width", "28px")
                .style("height", "28px")
                .style("border-radius", "50%")
                .style("background", "var(--glass-accent)")
                .style("border", "2px solid rgba(255,255,255,0.9)")
                .style("pointer-events", "none")
                .style("display", "flex")
                .style("align-items", "center")
                .style("justify-content", "center")
                .child(html!("span", {
                    .style("color", "#fff")
                    .style("font-size", "12px")
                    .style("pointer-events", "none")
                    .text("\u{2194}")
                }))
            }))
        }))
        // "A" badge top-left
        .child(html!("div", {
            .style("position", "absolute")
            .style("top", "8px")
            .style("left", "8px")
            .style("pointer-events", "none")
            .child(glass_badge!({
                .content(Some(text("A")))
                .variant(BadgeVariant::Info)
            }))
        }))
        // "B" badge top-right
        .child(html!("div", {
            .style("position", "absolute")
            .style("top", "8px")
            .style("right", "8px")
            .style("pointer-events", "none")
            .child(glass_badge!({
                .content(Some(text("B")))
                .variant(BadgeVariant::Info)
            }))
        }))
    })
}

fn render_pair_diff(diff_url: &str) -> Dom {
    let diff_url = diff_url.to_string();
    glass_card!({
        .variant(CardVariant::Default)
        .content(Some(html!("div", {
            .child(html!("div", {
                .dwclass!("flex items-center gap-2 p-2")
                .child(html!("p", {
                    .dwclass!("text-xs opacity-50")
                    .text("Pixel Diff")
                }))
                .child(glass_badge!({
                    .content(Some(text("magenta = changed")))
                    .variant(BadgeVariant::Accent)
                }))
            }))
            .child(html!("img", {
                .dwclass!("w-full rounded")
                .attr("src", &diff_url)
                .attr("alt", "Pixel Diff")
            }))
        })))
    })
}

fn render_analyses_comparison(state: Rc<AppState>) -> Dom {
    html!("div", {
        .dwclass!("flex flex-col gap-6 mt-4")
        .children_signal_vec(state.analysis_comparisons.signal_vec_cloned().map(|comparison| {
            html!("div", {
                .dwclass!("flex flex-col gap-2")
                .child(html!("h3", {
                    .dwclass!("text-base font-semibold")
                    .text(&comparison.analysis_name)
                }))
                .child(html!("div", {
                    .dwclass!("grid grid-cols-1 @sm:grid-cols-2 gap-4")
                    .child(glass_card!({
                        .variant(CardVariant::Inset)
                        .content(Some(html!("div", {
                            .dwclass!("p-4 flex flex-col gap-2")
                            .child(html!("div", {
                                .dwclass!("flex items-center gap-2")
                                .child(html!("span", {
                                    .dwclass!("text-xs opacity-50")
                                    .text("Run A")
                                }))
                                .apply_if(comparison.source_model_a.is_some(), |b| {
                                    let model = comparison.source_model_a.clone().unwrap_or_default();
                                    b.child(glass_badge!({
                                        .content(Some(text(&model)))
                                        .variant(BadgeVariant::Accent)
                                    }))
                                })
                            }))
                            .child(html!("div", {
                                .dwclass!("text-sm")
                                .style("white-space", "pre-wrap")
                                .text(&comparison.body_a)
                            }))
                        })))
                    }))
                    .child(glass_card!({
                        .variant(CardVariant::Inset)
                        .content(Some(html!("div", {
                            .dwclass!("p-4 flex flex-col gap-2")
                            .child(html!("div", {
                                .dwclass!("flex items-center gap-2")
                                .child(html!("span", {
                                    .dwclass!("text-xs opacity-50")
                                    .text("Run B")
                                }))
                                .apply_if(comparison.source_model_b.is_some(), |b| {
                                    let model = comparison.source_model_b.clone().unwrap_or_default();
                                    b.child(glass_badge!({
                                        .content(Some(text(&model)))
                                        .variant(BadgeVariant::Accent)
                                    }))
                                })
                            }))
                            .child(html!("div", {
                                .dwclass!("text-sm")
                                .style("white-space", "pre-wrap")
                                .text(&comparison.body_b)
                            }))
                        })))
                    }))
                }))
            })
        }))
    })
}
