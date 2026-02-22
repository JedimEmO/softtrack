use std::rc::Rc;

use dominator::{clone, html, text, Dom, events};
use dwind::prelude::*;
use dwind_glass::prelude::*;
use futures_signals::signal::{Mutable, SignalExt};
use wasm_bindgen_futures::spawn_local;

use crate::api::ApiClient;
use crate::router::{navigate, Route};
use crate::state::AppState;

pub fn render(state: Rc<AppState>, project_slug: &str, pipeline_slug: &str) -> Dom {
    let project_slug = project_slug.to_string();
    let pipeline_slug = pipeline_slug.to_string();

    let run_a = Mutable::new(None::<String>);
    let run_b = Mutable::new(None::<String>);
    let run_options = Mutable::new(Vec::<GlassSelectOption>::new());

    // Load runs for this pipeline
    {
        let state = state.clone();
        let ps = project_slug.clone();
        let pps = pipeline_slug.clone();
        let run_options = run_options.clone();
        spawn_local(async move {
            if let Ok(resp) = ApiClient::list_runs(&state, &ps, &pps).await {
                let options: Vec<GlassSelectOption> = resp
                    .runs
                    .iter()
                    .map(|r| {
                        let label = format!(
                            "{} - {} ({})",
                            if r.commit_sha.len() > 8 {
                                &r.commit_sha[..8]
                            } else {
                                &r.commit_sha
                            },
                            r.branch,
                            r.status,
                        );
                        GlassSelectOption {
                            label,
                            value: r.id.clone(),
                        }
                    })
                    .collect();
                run_options.set(options);
                state.runs.lock_mut().replace_cloned(resp.runs);
            }
        });
    }

    html!("div", {
        .dwclass!("flex flex-col gap-6")
        .child(html!("h1", {
            .dwclass!("text-2xl font-bold")
            .text("Compare Runs")
        }))
        .child(glass_card!({
            .variant(CardVariant::Elevated)
            .content(Some(html!("div", {
                .dwclass!("p-6 flex flex-col gap-6")
                .child(html!("div", {
                    .dwclass!("grid grid-cols-1 @sm:grid-cols-2 gap-6")
                    .child_signal(run_options.signal_cloned().map(clone!(run_a => move |options| {
                        Some(glass_combobox!({
                            .value(Box::new(run_a.clone()))
                            .label("Run A".to_string())
                            .placeholder("Select first run...".to_string())
                            .options(options)
                        }))
                    })))
                    .child_signal(run_options.signal_cloned().map(clone!(run_b => move |options| {
                        Some(glass_combobox!({
                            .value(Box::new(run_b.clone()))
                            .label("Run B".to_string())
                            .placeholder("Select second run...".to_string())
                            .options(options)
                        }))
                    })))
                }))
                .child(html!("div", {
                    .dwclass!("flex justify-end gap-3")
                    .child({
                        let ps = project_slug.clone();
                        let pps = pipeline_slug.clone();
                        let run_a = run_a.clone();
                        let run_b = run_b.clone();
                        glass_button!({
                            .content(Some(text("Compare")))
                            .variant(ButtonVariant::Filled)
                            .size(ButtonSize::Large)
                            .on_click(Box::new(move |_: events::Click| {
                                if let (Some(a), Some(b)) = (run_a.get_cloned(), run_b.get_cloned()) {
                                    navigate(&Route::CompareView {
                                        project_slug: ps.clone(),
                                        pipeline_slug: pps.clone(),
                                        run_a: a,
                                        run_b: b,
                                    });
                                }
                            }))
                        })
                    })
                }))
            })))
        }))
    })
}
