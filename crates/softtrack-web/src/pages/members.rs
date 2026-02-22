use std::rc::Rc;

use dominator::{clone, html, text, Dom, events};
use dwind::prelude::*;
use dwind_glass::prelude::*;
use futures_signals::signal::{Mutable, SignalExt};
use futures_signals::signal_vec::SignalVecExt;
use wasm_bindgen_futures::spawn_local;

use crate::api::ApiClient;
use crate::models::AddMemberRequest;
use crate::state::AppState;

pub fn render(state: Rc<AppState>, project_slug: &str) -> Dom {
    let project_slug = project_slug.to_string();
    let show_add_modal = Mutable::new(false);
    let new_member_email = Mutable::new(String::new());
    let new_member_role = Mutable::new("viewer".to_string());

    // Load members
    {
        let state = state.clone();
        let slug = project_slug.clone();
        spawn_local(async move {
            if let Ok(resp) = ApiClient::list_members(&state, &slug).await {
                state.members.lock_mut().replace_cloned(resp.members);
            }
        });
    }

    html!("div", {
        .dwclass!("flex flex-col gap-6")
        .child(html!("div", {
            .dwclass!("flex justify-between items-center")
            .child(html!("h1", {
                .dwclass!("text-2xl font-bold")
                .text("Members")
            }))
            .child({
                let show_modal = show_add_modal.clone();
                glass_button!({
                    .content(Some(text("Add Member")))
                    .variant(ButtonVariant::Filled)
                    .apply(Box::new(|b: dominator::DomBuilder<web_sys::HtmlElement>| b.attr("data-testid", "add-member-btn")))
                    .on_click(Box::new(move |_: events::Click| {
                        show_modal.set(true);
                    }))
                })
            })
        }))
        // Members table
        .child_signal(state.members.signal_vec_cloned().to_signal_cloned().map(
            clone!(state, project_slug => move |members| {
                if members.is_empty() {
                    Some(html!("p", {
                        .dwclass!("text-sm opacity-50 text-center py-8")
                        .text("No members yet")
                    }))
                } else {
                    let rows: Vec<Vec<Dom>> = members
                        .iter()
                        .map(|m| {
                            let user_id = m.user_id.clone();
                            let state_rm = state.clone();
                            let slug_rm = project_slug.clone();
                            vec![
                                text(&m.email),
                                text(&m.display_name),
                                text(&m.role),
                                text(&m.added_at),
                                glass_button!({
                                    .content(Some(text("Remove")))
                                    .variant(ButtonVariant::Ghost)
                                    .size(ButtonSize::Small)
                                    .on_click(Box::new(move |_: events::Click| {
                                        let state = state_rm.clone();
                                        let slug = slug_rm.clone();
                                        let uid = user_id.clone();
                                        spawn_local(async move {
                                            if ApiClient::remove_member(&state, &slug, &uid).await.is_ok() {
                                                if let Ok(resp) = ApiClient::list_members(&state, &slug).await {
                                                    state.members.lock_mut().replace_cloned(resp.members);
                                                }
                                            }
                                        });
                                    }))
                                }),
                            ]
                        })
                        .collect();
                    Some(glass_table!({
                        .columns(vec![
                            "Email".into(),
                            "Display Name".into(),
                            "Role".into(),
                            "Added".into(),
                            "Actions".into(),
                        ])
                        .rows(rows)
                        .striped(true)
                    }))
                }
            })
        ))
        // Add member modal
        .child({
            let state = state.clone();
            let project_slug = project_slug.clone();
            let adding = Mutable::new(false);
            let add_error = Mutable::new(None::<String>);
            glass_modal!({
                .open_signal(show_add_modal.signal())
                .on_close({
                    let show = show_add_modal.clone();
                    Box::new(move || show.set(false))
                })
                .title(Some("Add Member".to_string()))
                .size(ModalSize::Medium)
                .content(Some(html!("div", {
                    .dwclass!("flex flex-col gap-4 p-4")
                    .child(glass_text_input!({
                        .value(Box::new(new_member_email.clone()))
                        .label("Email".to_string())
                        .placeholder("user@example.com".to_string())
                        .apply(Box::new(|b: dominator::DomBuilder<web_sys::HtmlElement>| b.attr("data-testid", "input-member-email")))
                    }))
                    .child(html!("div", {
                        .dwclass!("flex flex-col gap-1")
                        .child(html!("label", {
                            .dwclass!("text-sm font-medium")
                            .text("Role")
                        }))
                        .child(html!("select", {
                            .dwclass!("p-2 rounded text-sm")
                            .style("background", "rgba(255,255,255,0.1)")
                            .style("border", "1px solid rgba(255,255,255,0.2)")
                            .style("color", "inherit")
                            .attr("data-testid", "select-member-role")
                            .children(vec![
                                html!("option", { .attr("value", "viewer").text("Viewer") }),
                                html!("option", { .attr("value", "member").text("Member") }),
                                html!("option", { .attr("value", "admin").text("Admin") }),
                            ])
                            .event(clone!(new_member_role => move |e: events::Change| {
                                use wasm_bindgen::JsCast;
                                if let Some(target) = e.target() {
                                    if let Ok(select) = target.dyn_into::<web_sys::HtmlSelectElement>() {
                                        new_member_role.set(select.value());
                                    }
                                }
                            }))
                        }))
                    }))
                    .child_signal(add_error.signal_cloned().map(|err| {
                        err.map(|e| html!("div", {
                            .dwclass!("text-sm")
                            .style("color", "var(--glass-error, #ef4444)")
                            .text(&e)
                        }))
                    }))
                    .child(html!("div", {
                        .dwclass!("flex justify-end gap-2")
                        .child({
                            let show = show_add_modal.clone();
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
                            let show_add = show_add_modal.clone();
                            let new_email = new_member_email.clone();
                            let new_role = new_member_role.clone();
                            let adding = adding.clone();
                            let add_error = add_error.clone();
                            glass_button!({
                                .content(Some(text("Add")))
                                .variant(ButtonVariant::Filled)
                                .loading_signal(adding.signal())
                                .apply(Box::new(|b: dominator::DomBuilder<web_sys::HtmlElement>| b.attr("data-testid", "add-member-submit")))
                                .on_click(Box::new(move |_: events::Click| {
                                    let state = state.clone();
                                    let show_add = show_add.clone();
                                    let email_val = new_email.get_cloned();
                                    let role_val = new_role.get_cloned();
                                    let project_slug = project_slug.clone();
                                    let adding = adding.clone();
                                    let add_error = add_error.clone();
                                    spawn_local(async move {
                                        adding.set(true);
                                        let req = AddMemberRequest {
                                            email: email_val,
                                            role: role_val,
                                        };
                                        match ApiClient::add_member(&state, &project_slug, &req).await {
                                            Ok(_) => {
                                                show_add.set(false);
                                                // Reload members
                                                if let Ok(resp) = ApiClient::list_members(&state, &project_slug).await {
                                                    state.members.lock_mut().replace_cloned(resp.members);
                                                }
                                            }
                                            Err(e) => {
                                                add_error.set(Some(e.to_string()));
                                            }
                                        }
                                        adding.set(false);
                                    });
                                }))
                            })
                        })
                    }))
                })))
            })
        })
    })
}
