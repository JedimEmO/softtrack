use std::rc::Rc;

use dominator::{html, text, Dom, events};
use dwind::prelude::*;
use dwind_glass::prelude::*;
use futures_signals::signal::{Mutable, SignalExt};
use wasm_bindgen_futures::spawn_local;

use crate::api::ApiClient;
use crate::models::UpdateProjectRequest;
use crate::router::{navigate, Route};
use crate::state::AppState;

pub fn render(state: Rc<AppState>, project_slug: &str) -> Dom {
    let project_slug = project_slug.to_string();

    let edit_name = Mutable::new(String::new());
    let edit_description = Mutable::new(String::new());
    let saving = Mutable::new(false);
    let save_error = Mutable::new(None::<String>);
    let show_delete_modal = Mutable::new(false);

    // Load project
    {
        let state = state.clone();
        let slug = project_slug.clone();
        let edit_name = edit_name.clone();
        let edit_description = edit_description.clone();
        spawn_local(async move {
            if let Ok(project) = ApiClient::get_project(&state, &slug).await {
                edit_name.set(project.name.clone());
                edit_description.set(project.description.clone().unwrap_or_default());
                state.current_project.set(Some(project));
            }
        });
    }

    html!("div", {
        .dwclass!("flex flex-col gap-6")
        .child(html!("h1", {
            .dwclass!("text-2xl font-bold")
            .text("Project Settings")
        }))
        // Edit form
        .child(glass_card!({
            .variant(CardVariant::Elevated)
            .content(Some(html!("div", {
                .dwclass!("p-6 flex flex-col gap-4")
                .child(glass_text_input!({
                    .value(Box::new(edit_name.clone()))
                    .label("Project Name".to_string())
                    .placeholder("Project name".to_string())
                }))
                .child(glass_text_input!({
                    .value(Box::new(edit_description.clone()))
                    .label("Description".to_string())
                    .placeholder("Project description".to_string())
                }))
                .child_signal(save_error.signal_cloned().map(|err| {
                    err.map(|e| html!("div", {
                        .dwclass!("text-sm")
                        .style("color", "var(--glass-error, #ef4444)")
                        .text(&e)
                    }))
                }))
                .child(html!("div", {
                    .dwclass!("flex justify-end")
                    .child({
                        let state = state.clone();
                        let slug = project_slug.clone();
                        let edit_name = edit_name.clone();
                        let edit_description = edit_description.clone();
                        let saving = saving.clone();
                        let save_error = save_error.clone();
                        glass_button!({
                            .content(Some(text("Save Changes")))
                            .variant(ButtonVariant::Filled)
                            .loading_signal(saving.signal())
                            .on_click(Box::new(move |_: events::Click| {
                                let state = state.clone();
                                let slug = slug.clone();
                                let name_val = edit_name.get_cloned();
                                let desc_val = edit_description.get_cloned();
                                let saving = saving.clone();
                                let save_error = save_error.clone();
                                spawn_local(async move {
                                    saving.set(true);
                                    let req = UpdateProjectRequest {
                                        name: Some(name_val),
                                        description: Some(if desc_val.is_empty() {
                                            String::new()
                                        } else {
                                            desc_val
                                        }),
                                    };
                                    match ApiClient::update_project(&state, &slug, &req).await {
                                        Ok(project) => {
                                            state.current_project.set(Some(project));
                                            saving.set(false);
                                        }
                                        Err(e) => {
                                            save_error.set(Some(e.to_string()));
                                            saving.set(false);
                                        }
                                    }
                                });
                            }))
                        })
                    })
                }))
            })))
        }))
        // Danger zone
        .child(glass_card!({
            .variant(CardVariant::Default)
            .content(Some(html!("div", {
                .dwclass!("p-6 flex flex-col gap-4")
                .child(html!("h2", {
                    .dwclass!("text-lg font-semibold")
                    .style("color", "var(--glass-error, #ef4444)")
                    .text("Danger Zone")
                }))
                .child(html!("p", {
                    .dwclass!("text-sm opacity-70")
                    .text("Deleting this project will permanently remove all pipelines, runs, metrics, screenshots, and analyses.")
                }))
                .child({
                    let show_delete = show_delete_modal.clone();
                    glass_button!({
                        .content(Some(text("Delete Project")))
                        .variant(ButtonVariant::Danger)
                        .on_click(Box::new(move |_: events::Click| {
                            show_delete.set(true);
                        }))
                    })
                })
            })))
        }))
        // Delete confirmation modal
        .child(glass_modal!({
            .open_signal(show_delete_modal.signal())
            .on_close({
                let show = show_delete_modal.clone();
                Box::new(move || show.set(false))
            })
            .title(Some("Delete Project?".to_string()))
            .size(ModalSize::Small)
            .content(Some(html!("div", {
                .dwclass!("p-4 flex flex-col gap-4")
                .child(html!("p", {
                    .dwclass!("text-sm")
                    .text("This action cannot be undone. All data will be permanently deleted.")
                }))
                .child(html!("div", {
                    .dwclass!("flex justify-end gap-2")
                    .child({
                        let show = show_delete_modal.clone();
                        glass_button!({
                            .content(Some(text("Cancel")))
                            .variant(ButtonVariant::Ghost)
                            .on_click(Box::new(move |_: events::Click| {
                                show.set(false);
                            }))
                        })
                    })
                    .child({
                        let state = state.clone();
                        let slug = project_slug.clone();
                        glass_button!({
                            .content(Some(text("Delete")))
                            .variant(ButtonVariant::Danger)
                            .on_click(Box::new(move |_: events::Click| {
                                let state = state.clone();
                                let slug = slug.clone();
                                spawn_local(async move {
                                    if ApiClient::delete_project(&state, &slug).await.is_ok() {
                                        navigate(&Route::ProjectList);
                                    }
                                });
                            }))
                        })
                    })
                }))
            })))
        }))
    })
}
