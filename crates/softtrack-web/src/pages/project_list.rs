use std::rc::Rc;

use dominator::{html, text, Dom, events};
use dwind::prelude::*;
use dwind_glass::prelude::*;
use futures_signals::signal::{Mutable, SignalExt};
use futures_signals::signal_vec::SignalVecExt;
use wasm_bindgen_futures::spawn_local;

use crate::api::ApiClient;
use crate::models::{CreateProjectRequest, Project};
use crate::router::{navigate, Route};
use crate::state::AppState;

pub fn render(state: Rc<AppState>) -> Dom {
    // Load projects on mount
    {
        let state = state.clone();
        spawn_local(async move {
            state.loading.set(true);
            state.error.set(None);
            match ApiClient::list_projects(&state).await {
                Ok(resp) => {
                    state.projects.lock_mut().replace_cloned(resp.projects);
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
        // Header
        .child(html!("div", {
            .dwclass!("flex justify-between items-center")
            .child(html!("h1", {
                .dwclass!("text-2xl font-bold")
                .text("Projects")
            }))
            .child({
                let show_modal = show_create_modal.clone();
                glass_button!({
                    .content(Some(text("New Project")))
                    .variant(ButtonVariant::Filled)
                    .apply(Box::new(|b: dominator::DomBuilder<web_sys::HtmlElement>| b.attr("data-testid", "new-project-btn")))
                    .on_click(Box::new(move |_: events::Click| {
                        show_modal.set(true);
                    }))
                })
            })
        }))
        // Loading indicator
        .child_signal(state.loading.signal().map(|loading| {
            if loading {
                Some(glass_progress_bar!({ .value(0.5) }))
            } else {
                None
            }
        }))
        // Error display
        .child_signal(state.error.signal_cloned().map(|err| {
            err.map(|e| html!("div", {
                .dwclass!("p-4 rounded")
                .style("color", "var(--glass-error, #ef4444)")
                .text(&e)
            }))
        }))
        // Project grid
        .child(html!("div", {
            .dwclass!("grid grid-cols-1 @sm:grid-cols-2 @md:grid-cols-3 gap-4")
            .children_signal_vec(
                state.projects.signal_vec_cloned().map(|project| {
                    render_project_card(&project)
                })
            )
        }))
        // Empty state (only when not loading and no error)
        .child_signal({
            let loading = state.loading.clone();
            let error = state.error.clone();
            state.projects.signal_vec_cloned().to_signal_cloned().map(move |projects| {
                let is_loading = loading.get();
                let has_error = error.get_cloned().is_some();
                if projects.is_empty() && !is_loading && !has_error {
                    Some(html!("div", {
                        .dwclass!("text-center py-12 opacity-50")
                        .child(html!("p", {
                            .dwclass!("text-lg")
                            .text("No projects yet")
                        }))
                        .child(html!("p", {
                            .dwclass!("text-sm")
                            .text("Create your first project to get started")
                        }))
                    }))
                } else {
                    None
                }
            })
        })
        // Create project modal
        .child(render_create_modal(
            state.clone(),
            show_create_modal,
            new_slug,
            new_name,
            new_description,
        ))
    })
}

fn render_project_card(project: &Project) -> Dom {
    let slug = project.slug.clone();

    glass_card!({
        .variant(CardVariant::Default)
        .apply(Box::new(|b: dominator::DomBuilder<web_sys::HtmlElement>| b.attr("data-testid", "project-card")))
        .content(Some(html!("div", {
            .dwclass!("p-4 flex flex-col gap-2 cursor-pointer")
            .style("min-height", "120px")
            .event(move |_: events::Click| {
                navigate(&Route::ProjectOverview {
                    project_slug: slug.clone(),
                });
            })
            .child(html!("h3", {
                .dwclass!("text-lg font-semibold")
                .text(&project.name)
            }))
            .child(html!("p", {
                .dwclass!("text-sm opacity-50")
                .style("font-family", "monospace")
                .text(&project.slug)
            }))
            .apply_if(project.description.is_some(), |b| {
                let desc = project.description.clone().unwrap_or_default();
                b.child(html!("p", {
                    .dwclass!("text-sm opacity-70")
                    .text(&desc)
                }))
            })
        })))
    })
}

fn render_create_modal(
    state: Rc<AppState>,
    open: Mutable<bool>,
    slug: Mutable<String>,
    name: Mutable<String>,
    description: Mutable<String>,
) -> Dom {
    let creating = Mutable::new(false);
    let create_error = Mutable::new(None::<String>);

    glass_modal!({
        .open_signal(open.signal())
        .on_close({
            let open = open.clone();
            Box::new(move || open.set(false))
        })
        .title(Some("New Project".to_string()))
        .size(ModalSize::Medium)
        .content(Some(html!("div", {
            .dwclass!("flex flex-col gap-4 p-4")
            .child(glass_text_input!({
                .value(Box::new(name.clone()))
                .label("Project Name".to_string())
                .placeholder("My Project".to_string())
                .apply(Box::new(|b: dominator::DomBuilder<web_sys::HtmlElement>| b.attr("data-testid", "input-project-name")))
            }))
            .child(glass_text_input!({
                .value(Box::new(slug.clone()))
                .label("Slug".to_string())
                .placeholder("my-project".to_string())
                .apply(Box::new(|b: dominator::DomBuilder<web_sys::HtmlElement>| b.attr("data-testid", "input-project-slug")))
            }))
            .child(glass_text_input!({
                .value(Box::new(description.clone()))
                .label("Description".to_string())
                .placeholder("Optional description".to_string())
                .apply(Box::new(|b: dominator::DomBuilder<web_sys::HtmlElement>| b.attr("data-testid", "input-project-description")))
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
                        .apply(Box::new(|b: dominator::DomBuilder<web_sys::HtmlElement>| b.attr("data-testid", "create-project-btn")))
                        .on_click(Box::new(move |_: events::Click| {
                            let state = state.clone();
                            let open = open.clone();
                            let slug_val = slug.get_cloned();
                            let name_val = name.get_cloned();
                            let desc_val = description.get_cloned();
                            let creating = creating.clone();
                            let create_error = create_error.clone();
                            spawn_local(async move {
                                creating.set(true);
                                let req = CreateProjectRequest {
                                    slug: slug_val,
                                    name: name_val,
                                    description: if desc_val.is_empty() {
                                        None
                                    } else {
                                        Some(desc_val)
                                    },
                                };
                                match ApiClient::create_project(&state, &req).await {
                                    Ok(project) => {
                                        state.projects.lock_mut().push_cloned(project);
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
