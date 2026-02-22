use std::rc::Rc;

use dominator::{clone, html, text, Dom, events};
use dwind::prelude::*;
use dwind_glass::prelude::*;
use futures_signals::signal::{Mutable, SignalExt};
use futures_signals::signal_vec::SignalVecExt;
use wasm_bindgen_futures::spawn_local;

use crate::api::ApiClient;
use crate::models::CreateApiKeyRequest;
use crate::state::AppState;

pub fn render(state: Rc<AppState>, project_slug: &str) -> Dom {
    let project_slug = project_slug.to_string();
    let show_create_modal = Mutable::new(false);
    let new_key_name = Mutable::new(String::new());
    let created_key = Mutable::new(None::<String>);
    let show_key_modal = Mutable::new(false);

    // Load API keys
    {
        let state = state.clone();
        let slug = project_slug.clone();
        spawn_local(async move {
            // We need the project ID, first get the project
            if let Ok(project) = ApiClient::get_project(&state, &slug).await {
                let project_id = project.id.clone();
                state.current_project.set(Some(project));
                if let Ok(resp) = ApiClient::list_api_keys(&state, &project_id).await {
                    state.api_keys.lock_mut().replace_cloned(resp.api_keys);
                }
            }
        });
    }

    html!("div", {
        .dwclass!("flex flex-col gap-6")
        .child(html!("div", {
            .dwclass!("flex justify-between items-center")
            .child(html!("h1", {
                .dwclass!("text-2xl font-bold")
                .text("API Keys")
            }))
            .child({
                let show_modal = show_create_modal.clone();
                glass_button!({
                    .content(Some(text("Create Key")))
                    .variant(ButtonVariant::Filled)
                    .apply(Box::new(|b: dominator::DomBuilder<web_sys::HtmlElement>| b.attr("data-testid", "create-key-btn")))
                    .on_click(Box::new(move |_: events::Click| {
                        show_modal.set(true);
                    }))
                })
            })
        }))
        // Keys table
        .child_signal(state.api_keys.signal_vec_cloned().to_signal_cloned().map(
            clone!(state => move |keys| {
                if keys.is_empty() {
                    Some(html!("p", {
                        .dwclass!("text-sm opacity-50 text-center py-8")
                        .text("No API keys created yet")
                    }))
                } else {
                    let rows: Vec<Vec<Dom>> = keys
                        .iter()
                        .map(|k| {
                            vec![
                                text(&k.name),
                                text(&k.key_prefix),
                                text(&k.created_at),
                                text(&k.last_used_at.clone().unwrap_or_else(|| "Never".to_string())),
                                text(if k.revoked { "Revoked" } else { "Active" }),
                            ]
                        })
                        .collect();
                    Some(glass_table!({
                        .columns(vec![
                            "Name".into(),
                            "Prefix".into(),
                            "Created".into(),
                            "Last Used".into(),
                            "Status".into(),
                        ])
                        .rows(rows)
                        .striped(true)
                    }))
                }
            })
        ))
        // Create key modal
        .child({
            let state = state.clone();
            let project_slug = project_slug.clone();
            let creating = Mutable::new(false);
            let create_error = Mutable::new(None::<String>);
            glass_modal!({
                .open_signal(show_create_modal.signal())
                .on_close({
                    let show = show_create_modal.clone();
                    Box::new(move || show.set(false))
                })
                .title(Some("Create API Key".to_string()))
                .size(ModalSize::Medium)
                .content(Some(html!("div", {
                    .dwclass!("flex flex-col gap-4 p-4")
                    .child(glass_text_input!({
                        .value(Box::new(new_key_name.clone()))
                        .label("Key Name".to_string())
                        .placeholder("CI/CD Pipeline".to_string())
                        .apply(Box::new(|b: dominator::DomBuilder<web_sys::HtmlElement>| b.attr("data-testid", "input-key-name")))
                    }))
                    .child_signal(create_error.signal_cloned().map(|err| {
                        err.map(|e| html!("div", {
                            .dwclass!("text-sm")
                            .style("color", "var(--glass-error, #ef4444)")
                            .text(&e)
                        }))
                    }))
                    .child(html!("div", {
                        .dwclass!("flex justify-end gap-2")
                        .child({
                            let show = show_create_modal.clone();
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
                            let show_create = show_create_modal.clone();
                            let new_key_name = new_key_name.clone();
                            let creating = creating.clone();
                            let create_error = create_error.clone();
                            let created_key = created_key.clone();
                            let show_key = show_key_modal.clone();
                            glass_button!({
                                .content(Some(text("Create")))
                                .variant(ButtonVariant::Filled)
                                .loading_signal(creating.signal())
                                .apply(Box::new(|b: dominator::DomBuilder<web_sys::HtmlElement>| b.attr("data-testid", "create-key-submit")))
                                .on_click(Box::new(move |_: events::Click| {
                                    let state = state.clone();
                                    let show_create = show_create.clone();
                                    let name_val = new_key_name.get_cloned();
                                    let project_slug = project_slug.clone();
                                    let creating = creating.clone();
                                    let create_error = create_error.clone();
                                    let created_key = created_key.clone();
                                    let show_key = show_key.clone();
                                    spawn_local(async move {
                                        creating.set(true);
                                        if let Some(project) = state.current_project.get_cloned() {
                                            let req = CreateApiKeyRequest {
                                                name: name_val,
                                                expires_in_days: None,
                                            };
                                            match ApiClient::create_api_key(&state, &project.id, &req).await {
                                                Ok(resp) => {
                                                    created_key.set(Some(resp.raw_key));
                                                    show_create.set(false);
                                                    show_key.set(true);
                                                    // Reload keys
                                                    if let Ok(keys) = ApiClient::list_api_keys(&state, &project.id).await {
                                                        state.api_keys.lock_mut().replace_cloned(keys.api_keys);
                                                    }
                                                }
                                                Err(e) => {
                                                    create_error.set(Some(e.to_string()));
                                                }
                                            }
                                        }
                                        creating.set(false);
                                    });
                                }))
                            })
                        })
                    }))
                })))
            })
        })
        // Show raw key modal
        .child(glass_modal!({
            .open_signal(show_key_modal.signal())
            .on_close({
                let show = show_key_modal.clone();
                Box::new(move || show.set(false))
            })
            .title(Some("API Key Created".to_string()))
            .size(ModalSize::Medium)
            .content(Some(html!("div", {
                .dwclass!("flex flex-col gap-4 p-4")
                .child(html!("p", {
                    .dwclass!("text-sm")
                    .style("color", "var(--glass-warning, #f59e0b)")
                    .text("Copy this key now. You won't be able to see it again!")
                }))
                .child_signal(created_key.signal_cloned().map(|key| {
                    key.map(|k| html!("div", {
                        .dwclass!("p-3 rounded text-sm")
                        .style("background", "rgba(0,0,0,0.3)")
                        .style("font-family", "monospace")
                        .style("word-break", "break-all")
                        .text(&k)
                    }))
                }))
                .child(html!("div", {
                    .dwclass!("flex justify-end")
                    .child({
                        let show = show_key_modal.clone();
                        glass_button!({
                            .content(Some(text("Done")))
                            .variant(ButtonVariant::Filled)
                            .apply(Box::new(|b: dominator::DomBuilder<web_sys::HtmlElement>| b.attr("data-testid", "key-done-btn")))
                            .on_click(Box::new(move |_: events::Click| {
                                show.set(false);
                            }))
                        })
                    })
                }))
            })))
        }))
    })
}
