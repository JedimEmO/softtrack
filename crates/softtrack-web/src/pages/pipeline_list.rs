use std::rc::Rc;

use dominator::{clone, html, text, Dom, events};
use dwind::prelude::*;
use dwind_glass::prelude::*;
use futures_signals::signal::{Mutable, SignalExt};
use futures_signals::signal_vec::SignalVecExt;
use wasm_bindgen_futures::spawn_local;

use crate::api::ApiClient;
use crate::models::CreatePipelineRequest;
use crate::router::{navigate, Route};
use crate::state::AppState;

pub fn render(state: Rc<AppState>, project_slug: &str) -> Dom {
    let project_slug = project_slug.to_string();

    // Load pipelines
    {
        let state = state.clone();
        let slug = project_slug.clone();
        spawn_local(async move {
            state.loading.set(true);
            state.error.set(None);
            match ApiClient::list_pipelines(&state, &slug).await {
                Ok(resp) => {
                    state.pipelines.lock_mut().replace_cloned(resp.pipelines);
                    state.loading.set(false);
                }
                Err(e) => {
                    state.error.set(Some(e.to_string()));
                    state.loading.set(false);
                }
            }
        });
    }

    let show_create_modal = Mutable::new(false);
    let new_slug = Mutable::new(String::new());
    let new_name = Mutable::new(String::new());
    let new_description = Mutable::new(String::new());

    html!("div", {
        .dwclass!("flex flex-col gap-6")
        .child(html!("div", {
            .dwclass!("flex justify-between items-center")
            .child(html!("h1", {
                .dwclass!("text-2xl font-bold")
                .text("Pipelines")
            }))
            .child({
                let show_modal = show_create_modal.clone();
                glass_button!({
                    .content(Some(text("New Pipeline")))
                    .variant(ButtonVariant::Filled)
                    .apply(Box::new(|b: dominator::DomBuilder<web_sys::HtmlElement>| b.attr("data-testid", "new-pipeline-btn")))
                    .on_click(Box::new(move |_: events::Click| {
                        show_modal.set(true);
                    }))
                })
            })
        }))
        // Loading
        .child_signal(state.loading.signal().map(|loading| {
            if loading {
                Some(glass_progress_bar!({ .value(0.5) }))
            } else {
                None
            }
        }))
        // Pipeline cards
        .child(html!("div", {
            .dwclass!("flex flex-col gap-4")
            .children_signal_vec(
                state.pipelines.signal_vec_cloned().map(clone!(project_slug => move |pipeline| {
                    let slug = project_slug.clone();
                    let pipe_slug = pipeline.slug.clone();
                    let pipe_slug_compare = pipeline.slug.clone();
                    let slug_compare = project_slug.clone();

                    glass_card!({
                        .variant(CardVariant::Default)
                        .content(Some(html!("div", {
                            .dwclass!("p-4 flex flex-col gap-3")
                            .child(html!("div", {
                                .dwclass!("flex justify-between items-center")
                                .child(html!("div", {
                                    .child(html!("h3", {
                                        .dwclass!("text-lg font-semibold")
                                        .text(&pipeline.name)
                                    }))
                                    .child(html!("p", {
                                        .dwclass!("text-sm opacity-50")
                                        .style("font-family", "monospace")
                                        .text(&pipeline.slug)
                                    }))
                                }))
                                .child(html!("div", {
                                    .dwclass!("flex gap-2")
                                    .child(glass_button!({
                                        .content(Some(text("View Runs")))
                                        .variant(ButtonVariant::Glass)
                                        .size(ButtonSize::Small)
                                        .apply(Box::new(|b: dominator::DomBuilder<web_sys::HtmlElement>| b.attr("data-testid", "view-runs-btn")))
                                        .on_click(Box::new(move |_: events::Click| {
                                            navigate(&Route::PipelineDetail {
                                                project_slug: slug.clone(),
                                                pipeline_slug: pipe_slug.clone(),
                                            });
                                        }))
                                    }))
                                    .child(glass_button!({
                                        .content(Some(text("Compare")))
                                        .variant(ButtonVariant::Ghost)
                                        .size(ButtonSize::Small)
                                        .on_click(Box::new(move |_: events::Click| {
                                            navigate(&Route::CompareSetup {
                                                project_slug: slug_compare.clone(),
                                                pipeline_slug: pipe_slug_compare.clone(),
                                            });
                                        }))
                                    }))
                                }))
                            }))
                            .apply_if(pipeline.description.is_some(), |b| {
                                let desc = pipeline.description.clone().unwrap_or_default();
                                b.child(html!("p", {
                                    .dwclass!("text-sm opacity-70")
                                    .text(&desc)
                                }))
                            })
                        })))
                    })
                }))
            )
        }))
        // Create modal
        .child(render_create_pipeline_modal(
            state.clone(),
            &project_slug,
            show_create_modal,
            new_slug,
            new_name,
            new_description,
        ))
    })
}

fn render_create_pipeline_modal(
    state: Rc<AppState>,
    project_slug: &str,
    open: Mutable<bool>,
    slug: Mutable<String>,
    name: Mutable<String>,
    description: Mutable<String>,
) -> Dom {
    let creating = Mutable::new(false);
    let create_error = Mutable::new(None::<String>);
    let project_slug = project_slug.to_string();

    glass_modal!({
        .open_signal(open.signal())
        .on_close({
            let open = open.clone();
            Box::new(move || open.set(false))
        })
        .title(Some("New Pipeline".to_string()))
        .size(ModalSize::Medium)
        .content(Some(html!("div", {
            .dwclass!("flex flex-col gap-4 p-4")
            .child(glass_text_input!({
                .value(Box::new(name.clone()))
                .label("Pipeline Name".to_string())
                .placeholder("E2E Tests".to_string())
                .apply(Box::new(|b: dominator::DomBuilder<web_sys::HtmlElement>| b.attr("data-testid", "input-pipeline-name")))
            }))
            .child(glass_text_input!({
                .value(Box::new(slug.clone()))
                .label("Slug".to_string())
                .placeholder("e2e-tests".to_string())
                .apply(Box::new(|b: dominator::DomBuilder<web_sys::HtmlElement>| b.attr("data-testid", "input-pipeline-slug")))
            }))
            .child(glass_text_input!({
                .value(Box::new(description.clone()))
                .label("Description".to_string())
                .placeholder("Optional description".to_string())
                .apply(Box::new(|b: dominator::DomBuilder<web_sys::HtmlElement>| b.attr("data-testid", "input-pipeline-description")))
            }))
            .child_signal(create_error.signal_cloned().map(|err| {
                err.map(|e| html!("div", {
                    .dwclass!("text-sm")
                    .style("color", "var(--glass-error, #ef4444)")
                    .text(&e)
                }))
            }))
            .child(html!("div", {
                .dwclass!("flex justify-end gap-2 mt-2")
                .child({
                    let open = open.clone();
                    glass_button!({
                        .content(Some(text("Cancel")))
                        .variant(ButtonVariant::Ghost)
                        .on_click(Box::new(move |_: events::Click| {
                            open.set(false);
                        }))
                    })
                })
                .child({
                    let state = state.clone();
                    let open = open.clone();
                    let slug = slug.clone();
                    let name = name.clone();
                    let description = description.clone();
                    let creating = creating.clone();
                    let create_error = create_error.clone();
                    glass_button!({
                        .content(Some(text("Create")))
                        .variant(ButtonVariant::Filled)
                        .loading_signal(creating.signal())
                        .apply(Box::new(|b: dominator::DomBuilder<web_sys::HtmlElement>| b.attr("data-testid", "create-pipeline-btn")))
                        .on_click(Box::new(move |_: events::Click| {
                            let state = state.clone();
                            let open = open.clone();
                            let project_slug = project_slug.clone();
                            let slug_val = slug.get_cloned();
                            let name_val = name.get_cloned();
                            let desc_val = description.get_cloned();
                            let creating = creating.clone();
                            let create_error = create_error.clone();
                            spawn_local(async move {
                                creating.set(true);
                                let req = CreatePipelineRequest {
                                    slug: slug_val,
                                    name: name_val,
                                    description: if desc_val.is_empty() {
                                        None
                                    } else {
                                        Some(desc_val)
                                    },
                                };
                                match ApiClient::create_pipeline(
                                    &state,
                                    &project_slug,
                                    &req,
                                )
                                .await
                                {
                                    Ok(pipeline) => {
                                        state.pipelines.lock_mut().push_cloned(pipeline);
                                        open.set(false);
                                        creating.set(false);
                                    }
                                    Err(e) => {
                                        create_error.set(Some(e.to_string()));
                                        creating.set(false);
                                    }
                                }
                            });
                        }))
                    })
                })
            }))
        })))
    })
}
