use std::rc::Rc;

use dominator::{clone, html, text, Dom, events};
use dwind::prelude::*;
use dwind_glass::prelude::*;
use futures_signals::signal::{Mutable, SignalExt};
use futures_signals::signal_vec::SignalVecExt;
use wasm_bindgen_futures::spawn_local;

use crate::api::ApiClient;
use crate::router::{navigate, Route};
use crate::state::AppState;

pub fn render(
    state: Rc<AppState>,
    project_slug: &str,
    pipeline_slug: &str,
    run_id: &str,
) -> Dom {
    let project_slug = project_slug.to_string();
    let pipeline_slug = pipeline_slug.to_string();
    let run_id = run_id.to_string();

    // Load run + metrics + screenshots + analyses
    {
        let state = state.clone();
        let ps = project_slug.clone();
        let pps = pipeline_slug.clone();
        let rid = run_id.clone();
        spawn_local(async move {
            state.loading.set(true);
            state.error.set(None);

            let run_result = ApiClient::get_run(&state, &ps, &pps, &rid).await;
            match run_result {
                Ok(run) => {
                    let run_id = run.id.clone();
                    state.current_run.set(Some(run));

                    // Load metrics, screenshots, analyses in parallel-ish
                    if let Ok(resp) = ApiClient::list_run_metrics(&state, &run_id).await {
                        state
                            .current_run_metrics
                            .lock_mut()
                            .replace_cloned(resp.metrics);
                    }
                    if let Ok(resp) = ApiClient::list_screenshots(&state, &run_id).await {
                        state
                            .current_run_screenshots
                            .lock_mut()
                            .replace_cloned(resp.screenshots);
                    }
                    if let Ok(resp) = ApiClient::list_run_analyses(&state, &run_id).await {
                        state
                            .current_run_analyses
                            .lock_mut()
                            .replace_cloned(resp.analyses);
                    }
                }
                Err(e) => {
                    state.error.set(Some(e.to_string()));
                }
            }

            state.loading.set(false);
        });
    }

    let active_tab = Mutable::new(0usize);

    html!("div", {
        .dwclass!("flex flex-col gap-6")
        // Run header
        .child_signal(state.current_run.signal_cloned().map(
            clone!(project_slug, pipeline_slug => move |run| {
                run.map(|r| {
                    let ps = project_slug.clone();
                    let pps = pipeline_slug.clone();
                    html!("div", {
                        .dwclass!("flex flex-col gap-3")
                        .child(html!("div", {
                            .dwclass!("flex justify-between items-center")
                            .child(html!("div", {
                                .dwclass!("flex flex-col gap-1")
                                .child(html!("div", {
                                    .dwclass!("flex items-center gap-3")
                                    .child(html!("span", {
                                        .dwclass!("text-lg font-semibold")
                                        .style("font-family", "monospace")
                                        .text(&if r.commit_sha.len() > 8 {
                                            r.commit_sha[..8].to_string()
                                        } else {
                                            r.commit_sha.clone()
                                        })
                                    }))
                                    .child(render_status_badge(&r.status))
                                }))
                                .child(html!("div", {
                                    .dwclass!("flex items-center gap-2 text-sm opacity-60")
                                    .child(html!("span", { .text(&r.branch) }))
                                    .child(html!("span", { .text(" \u{00B7} ") }))
                                    .child(html!("span", { .text(&r.created_at) }))
                                }))
                            }))
                            .child(html!("div", {
                                .dwclass!("flex gap-2")
                                .child(glass_button!({
                                    .content(Some(text("Compare vs Baseline")))
                                    .variant(ButtonVariant::Filled)
                                    .size(ButtonSize::Small)
                                    .on_click(Box::new(move |_: events::Click| {
                                        navigate(&Route::CompareSetup {
                                            project_slug: ps.clone(),
                                            pipeline_slug: pps.clone(),
                                        });
                                    }))
                                }))
                            }))
                        }))
                    })
                })
            })
        ))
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
                    content: render_metrics_tab(state.clone()),
                },
                TabItem {
                    label: "Screenshots".into(),
                    content: render_screenshots_tab(state.clone()),
                },
                TabItem {
                    label: "Analyses".into(),
                    content: render_analyses_tab(state.clone()),
                },
            ])
            .active_index(active_tab)
        }))
    })
}

fn render_status_badge(status: &str) -> Dom {
    let variant = match status {
        "Completed" => BadgeVariant::Success,
        "Failed" => BadgeVariant::Error,
        "InProgress" => BadgeVariant::Info,
        _ => BadgeVariant::Default,
    };
    glass_badge!({
        .content(Some(text(status)))
        .variant(variant)
    })
}

fn render_metrics_tab(state: Rc<AppState>) -> Dom {
    html!("div", {
        .dwclass!("flex flex-col gap-4 mt-4")
        .child_signal(state.current_run_metrics.signal_vec_cloned().to_signal_cloned().map(|metrics| {
            if metrics.is_empty() {
                Some(html!("p", {
                    .dwclass!("text-sm opacity-50 text-center py-8")
                    .text("No metrics recorded for this run")
                }))
            } else {
                let rows: Vec<Vec<Dom>> = metrics
                    .iter()
                    .map(|m| {
                        vec![
                            text(&m.name),
                            text(&m.metric_type),
                            text(&format!("{:.2}", m.value)),
                            text(&m.unit),
                            text(&m.context.clone().unwrap_or_default()),
                        ]
                    })
                    .collect();
                Some(glass_table!({
                    .columns(vec![
                        "Name".into(),
                        "Type".into(),
                        "Value".into(),
                        "Unit".into(),
                        "Context".into(),
                    ])
                    .rows(rows)
                    .striped(true)
                }))
            }
        }))
    })
}

fn render_screenshots_tab(state: Rc<AppState>) -> Dom {
    let modal_open = Mutable::new(false);
    let modal_image_url = Mutable::new(String::new());
    let modal_image_name = Mutable::new(String::new());

    html!("div", {
        .dwclass!("flex flex-col gap-4 mt-4")
        .child_signal(state.current_run_screenshots.signal_vec_cloned().to_signal_cloned().map(
            clone!(state, modal_open, modal_image_url, modal_image_name => move |screenshots| {
                if screenshots.is_empty() {
                    Some(html!("p", {
                        .dwclass!("text-sm opacity-50 text-center py-8")
                        .text("No screenshots for this run")
                    }))
                } else {
                    Some(html!("div", {
                        .dwclass!("grid grid-cols-1 @sm:grid-cols-2 @md:grid-cols-3 gap-4")
                        .children(screenshots.iter().map(|s| {
                            let url = ApiClient::screenshot_image_url(&state, &s.id);
                            let name = s.name.clone();
                            let width = s.width;
                            let height = s.height;
                            let workflow = s.workflow.clone().unwrap_or_default();
                            let modal_open = modal_open.clone();
                            let modal_image_url = modal_image_url.clone();
                            let modal_image_name = modal_image_name.clone();
                            let url_for_click = url.clone();
                            let name_for_click = name.clone();

                            glass_card!({
                                .variant(CardVariant::Default)
                                .content(Some(html!("div", {
                                    .dwclass!("flex flex-col gap-2 cursor-pointer")
                                    .event(move |_: events::Click| {
                                        modal_image_url.set(url_for_click.clone());
                                        modal_image_name.set(name_for_click.clone());
                                        modal_open.set(true);
                                    })
                                    .child(html!("img", {
                                        .dwclass!("w-full rounded")
                                        .style("max-height", "200px")
                                        .style("object-fit", "cover")
                                        .attr("src", &url)
                                        .attr("alt", &name)
                                    }))
                                    .child(html!("div", {
                                        .dwclass!("p-2")
                                        .child(html!("p", {
                                            .dwclass!("text-sm font-semibold truncate")
                                            .text(&name)
                                        }))
                                        .child(html!("div", {
                                            .dwclass!("flex items-center gap-2 text-xs opacity-50")
                                            .child(html!("span", {
                                                .text(&format!("{width}x{height}"))
                                            }))
                                            .apply_if(!workflow.is_empty(), |b| {
                                                b.child(glass_badge!({
                                                    .content(Some(text(&workflow)))
                                                    .variant(BadgeVariant::Info)
                                                }))
                                            })
                                        }))
                                    }))
                                })))
                            })
                        }).collect::<Vec<_>>())
                    }))
                }
            })
        ))
        // Full-size modal
        .child(glass_modal!({
            .open_signal(modal_open.signal())
            .on_close({
                let modal_open = modal_open.clone();
                Box::new(move || modal_open.set(false))
            })
            .title_signal(modal_image_name.signal_cloned().map(|n| {
                if n.is_empty() { None } else { Some(n) }
            }))
            .size(ModalSize::Full)
            .content(Some(html!("div", {
                .dwclass!("flex justify-center items-center p-4")
                .child_signal(modal_image_url.signal_cloned().map(|url| {
                    if url.is_empty() {
                        None
                    } else {
                        Some(html!("img", {
                            .style("max-width", "100%")
                            .style("max-height", "80vh")
                            .style("object-fit", "contain")
                            .attr("src", &url)
                        }))
                    }
                }))
            })))
        }))
    })
}

fn render_analyses_tab(state: Rc<AppState>) -> Dom {
    html!("div", {
        .dwclass!("flex flex-col gap-4 mt-4")
        .children_signal_vec(state.current_run_analyses.signal_vec_cloned().map(|analysis| {
            glass_card!({
                .variant(CardVariant::Inset)
                .content(Some(html!("div", {
                    .dwclass!("p-4 flex flex-col gap-2")
                    .child(html!("div", {
                        .dwclass!("flex items-center gap-2")
                        .child(html!("h3", {
                            .dwclass!("text-base font-semibold")
                            .text(&analysis.name)
                        }))
                        .apply_if(analysis.source_model.is_some(), |b| {
                            let model = analysis.source_model.clone().unwrap_or_default();
                            b.child(glass_badge!({
                                .content(Some(text(&model)))
                                .variant(BadgeVariant::Accent)
                            }))
                        })
                    }))
                    .child(html!("div", {
                        .dwclass!("text-sm opacity-80")
                        .style("white-space", "pre-wrap")
                        .text(&analysis.body)
                    }))
                })))
            })
        }))
    })
}
