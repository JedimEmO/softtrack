use std::rc::Rc;

use dominator::{html, text, Dom, events};
use dwind::prelude::*;
use dwind_glass::prelude::*;
use futures_signals::signal::SignalExt;
use futures_signals::signal_vec::SignalVecExt;
use wasm_bindgen_futures::spawn_local;

use crate::api::ApiClient;
use crate::router::{navigate, Route};
use crate::state::AppState;

pub fn render(state: Rc<AppState>, project_slug: &str) -> Dom {
    let project_slug = project_slug.to_string();

    // Load project + pipelines + recent runs
    {
        let state = state.clone();
        let slug = project_slug.clone();
        spawn_local(async move {
            state.loading.set(true);
            state.error.set(None);
            let project_result = ApiClient::get_project(&state, &slug).await;
            let pipelines_result = ApiClient::list_pipelines(&state, &slug).await;

            match project_result {
                Ok(project) => {
                    state.current_project.set(Some(project));
                }
                Err(e) => {
                    state.error.set(Some(e.to_string()));
                }
            }

            match pipelines_result {
                Ok(resp) => {
                    state.pipelines.lock_mut().replace_cloned(resp.pipelines);
                }
                Err(e) => {
                    state.error.set(Some(e.to_string()));
                }
            }

            // Load recent runs for each pipeline
            let pipelines = state.pipelines.lock_ref().to_vec();
            let mut all_runs = Vec::new();
            for pipeline in &pipelines {
                let slug2 = slug.clone();
                if let Ok(resp) = ApiClient::list_runs(&state, &slug2, &pipeline.slug).await {
                    for run in resp.runs.into_iter().take(5) {
                        all_runs.push(run);
                    }
                }
            }
            all_runs.sort_by(|a, b| b.created_at.cmp(&a.created_at));
            all_runs.truncate(10);
            state.runs.lock_mut().replace_cloned(all_runs);
            state.loading.set(false);
        });
    }

    html!("div", {
        .dwclass!("flex flex-col gap-6")
        // Project title
        .child_signal(state.current_project.signal_cloned().map(|project| {
            project.map(|p| html!("div", {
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
        // Stat cards
        .child(html!("div", {
            .dwclass!("grid grid-cols-2 @sm:grid-cols-4 gap-4")
            .child_signal(state.pipelines.signal_vec_cloned().to_signal_cloned().map(|pipelines| {
                Some(glass_stat_card!({
                    .label("Pipelines".to_string())
                    .value(pipelines.len().to_string())
                }))
            }))
            .child_signal(state.runs.signal_vec_cloned().to_signal_cloned().map(|runs| {
                Some(glass_stat_card!({
                    .label("Recent Runs".to_string())
                    .value(runs.len().to_string())
                }))
            }))
            .child_signal(state.runs.signal_vec_cloned().to_signal_cloned().map(|runs| {
                let completed = runs.iter().filter(|r| r.status == "Completed").count();
                let total = runs.len();
                let rate = if total > 0 {
                    format!("{}%", completed * 100 / total)
                } else {
                    "N/A".to_string()
                };
                Some(glass_stat_card!({
                    .label("Pass Rate".to_string())
                    .value(rate)
                }))
            }))
            .child_signal(state.runs.signal_vec_cloned().to_signal_cloned().map(|runs| {
                let active = runs.iter().filter(|r| r.status == "InProgress").count();
                Some(glass_stat_card!({
                    .label("Active Runs".to_string())
                    .value(active.to_string())
                }))
            }))
        }))
        // Recent runs table
        .child(html!("div", {
            .dwclass!("flex flex-col gap-2")
            .child(html!("div", {
                .dwclass!("flex justify-between items-center")
                .child(html!("h2", {
                    .dwclass!("text-lg font-semibold")
                    .text("Recent Runs")
                }))
                .child({
                    let slug = project_slug.clone();
                    glass_button!({
                        .content(Some(text("View all pipelines")))
                        .variant(ButtonVariant::Ghost)
                        .size(ButtonSize::Small)
                        .on_click(Box::new(move |_: events::Click| {
                            navigate(&Route::PipelineList {
                                project_slug: slug.clone(),
                            });
                        }))
                    })
                })
            }))
            .child_signal(state.runs.signal_vec_cloned().to_signal_cloned().map(|runs| {
                let rows: Vec<Vec<Dom>> = runs
                    .iter()
                    .map(|r| {
                        vec![
                            text(&r.branch),
                            text(&if r.commit_sha.len() > 8 {
                                r.commit_sha[..8].to_string()
                            } else {
                                r.commit_sha.clone()
                            }),
                            text(&r.status),
                            text(&r.created_at),
                        ]
                    })
                    .collect();
                Some(glass_table!({
                    .columns(vec![
                        "Branch".into(),
                        "Commit".into(),
                        "Status".into(),
                        "Created".into(),
                    ])
                    .rows(rows)
                    .striped(true)
                }))
            }))
        }))
    })
}
