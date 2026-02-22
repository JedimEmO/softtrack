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

pub fn render(state: Rc<AppState>, project_slug: &str, pipeline_slug: &str) -> Dom {
    let project_slug = project_slug.to_string();
    let pipeline_slug = pipeline_slug.to_string();

    // Load pipeline and runs
    {
        let state = state.clone();
        let ps = project_slug.clone();
        let pps = pipeline_slug.clone();
        spawn_local(async move {
            state.loading.set(true);
            state.error.set(None);
            let pipeline_result = ApiClient::get_pipeline(&state, &ps, &pps).await;
            let runs_result = ApiClient::list_runs(&state, &ps, &pps).await;

            match pipeline_result {
                Ok(pipeline) => {
                    state.current_pipeline.set(Some(pipeline));
                }
                Err(e) => {
                    state.error.set(Some(e.to_string()));
                }
            }

            match runs_result {
                Ok(resp) => {
                    state.runs.lock_mut().replace_cloned(resp.runs);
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
        // Pipeline header
        .child_signal(state.current_pipeline.signal_cloned().map(|pipeline| {
            pipeline.map(|p| html!("div", {
                .dwclass!("flex flex-col gap-1")
                .child(html!("h1", {
                    .dwclass!("text-2xl font-bold")
                    .text(&p.name)
                }))
                .apply_if(p.description.is_some(), |b| {
                    let desc = p.description.unwrap_or_default();
                    b.child(html!("p", {
                        .dwclass!("text-sm opacity-60")
                        .text(&desc)
                    }))
                })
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
                    label: "Runs".into(),
                    content: render_runs_tab(state.clone(), &project_slug, &pipeline_slug),
                },
                TabItem {
                    label: "Metric Trends".into(),
                    content: render_metric_trends_tab(state.clone()),
                },
                TabItem {
                    label: "Analysis History".into(),
                    content: render_analysis_history_tab(state.clone()),
                },
            ])
            .active_index(active_tab)
        }))
    })
}

fn render_runs_tab(state: Rc<AppState>, project_slug: &str, pipeline_slug: &str) -> Dom {
    let project_slug = project_slug.to_string();
    let pipeline_slug = pipeline_slug.to_string();

    html!("div", {
        .dwclass!("flex flex-col gap-4 mt-4")
        // Filter bar
        .child(html!("div", {
            .dwclass!("flex gap-4 items-center")
            .child(glass_select!({
                .value(Box::new(state.run_branch_filter.clone()))
                .label("Branch".to_string())
                .placeholder("All branches".to_string())
                .options(vec![])
            }))
            .child(glass_select!({
                .value(Box::new(state.run_status_filter.clone()))
                .label("Status".to_string())
                .placeholder("All statuses".to_string())
                .options(vec![
                    GlassSelectOption { label: "In Progress".into(), value: "InProgress".into() },
                    GlassSelectOption { label: "Completed".into(), value: "Completed".into() },
                    GlassSelectOption { label: "Failed".into(), value: "Failed".into() },
                ])
            }))
            // Compare button (appears when 2 runs selected)
            .child_signal(state.selected_run_ids.signal_vec_cloned().to_signal_cloned().map(
                clone!(project_slug, pipeline_slug => move |selected| {
                    if selected.len() == 2 {
                        let a = selected[0].clone();
                        let b = selected[1].clone();
                        let ps = project_slug.clone();
                        let pps = pipeline_slug.clone();
                        Some(glass_button!({
                            .content(Some(text("Compare Selected")))
                            .variant(ButtonVariant::Filled)
                            .size(ButtonSize::Small)
                            .on_click(Box::new(move |_: events::Click| {
                                navigate(&Route::CompareView {
                                    project_slug: ps.clone(),
                                    pipeline_slug: pps.clone(),
                                    run_a: a.clone(),
                                    run_b: b.clone(),
                                });
                            }))
                        }))
                    } else {
                        None
                    }
                })
            ))
        }))
        // Runs table
        .child_signal(state.runs.signal_vec_cloned().to_signal_cloned().map(
            clone!(project_slug, pipeline_slug => move |runs| {
                let rows: Vec<Vec<Dom>> = runs
                    .iter()
                    .map(|r| {
                        vec![
                            text(&if r.commit_sha.len() > 8 {
                                r.commit_sha[..8].to_string()
                            } else {
                                r.commit_sha.clone()
                            }),
                            text(&r.branch),
                            text(&r.status),
                            text(&r.created_at),
                        ]
                    })
                    .collect();
                Some(glass_table!({
                    .columns(vec![
                        "Commit".into(),
                        "Branch".into(),
                        "Status".into(),
                        "Created".into(),
                    ])
                    .rows(rows)
                    .striped(true)
                }))
            })
        ))
    })
}

fn render_metric_trends_tab(_state: Rc<AppState>) -> Dom {
    let selected_metric = Mutable::new(None::<String>);

    html!("div", {
        .dwclass!("flex flex-col gap-4 mt-4")
        .child(html!("div", {
            .dwclass!("flex gap-4 items-center")
            .child(glass_select!({
                .value(Box::new(selected_metric.clone()))
                .label("Metric".to_string())
                .placeholder("Select a metric...".to_string())
                .options(vec![])
            }))
        }))
        .child(html!("p", {
            .dwclass!("text-sm opacity-50 text-center py-8")
            .text("Select a metric to view trends")
        }))
    })
}

fn render_analysis_history_tab(_state: Rc<AppState>) -> Dom {
    let selected_analysis = Mutable::new(None::<String>);

    html!("div", {
        .dwclass!("flex flex-col gap-4 mt-4")
        .child(glass_select!({
            .value(Box::new(selected_analysis.clone()))
            .label("Analysis".to_string())
            .placeholder("Select an analysis...".to_string())
            .options(vec![])
        }))
        .child(html!("p", {
            .dwclass!("text-sm opacity-50 text-center py-8")
            .text("Select an analysis to view history")
        }))
    })
}
