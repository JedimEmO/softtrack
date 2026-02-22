use std::rc::Rc;

use dominator::{html, text, Dom, events};
use dwind::prelude::*;
use dwind_glass::prelude::*;
use futures_signals::signal::{Mutable, SignalExt};
use wasm_bindgen_futures::spawn_local;

use crate::api::ApiClient;
use crate::models::{LoginRequest, RegisterRequest};
use crate::router::{navigate, Route};
use crate::state::AppState;

pub fn render(state: Rc<AppState>) -> Dom {
    let is_register = Mutable::new(false);
    let email = Mutable::new(String::new());
    let password = Mutable::new(String::new());
    let display_name = Mutable::new(String::new());
    let loading = Mutable::new(false);
    let error = Mutable::new(None::<String>);

    html!("div", {
        .dwclass!("flex justify-center items-center")
        .style("min-height", "80vh")
        .child(html!("div", {
            .style("width", "100%")
            .style("max-width", "400px")
            .child(glass_card!({
                .variant(CardVariant::Elevated)
                .content(Some(html!("div", {
                    .dwclass!("p-8 flex flex-col gap-6")
                    // Title
                    .child(html!("div", {
                        .dwclass!("flex flex-col gap-2 text-center")
                        .child(html!("h1", {
                            .dwclass!("text-2xl font-bold")
                            .text("SoftTrack")
                        }))
                        .child_signal(is_register.signal().map(|reg| {
                            Some(html!("p", {
                                .dwclass!("text-sm opacity-60")
                                .text(if reg { "Create your account" } else { "Sign in to continue" })
                            }))
                        }))
                    }))
                    // Form fields
                    .child_signal(is_register.signal().map({
                        let display_name = display_name.clone();
                        move |reg| {
                            if reg {
                                Some(glass_text_input!({
                                    .value(Box::new(display_name.clone()))
                                    .label("Display Name".to_string())
                                    .placeholder("Jane Doe".to_string())
                                    .apply(Box::new(|b: dominator::DomBuilder<web_sys::HtmlElement>| b.attr("data-testid", "input-display-name")))
                                }))
                            } else {
                                None
                            }
                        }
                    }))
                    .child(glass_text_input!({
                        .value(Box::new(email.clone()))
                        .label("Email".to_string())
                        .placeholder("you@example.com".to_string())
                        .apply(Box::new(|b: dominator::DomBuilder<web_sys::HtmlElement>| b.attr("data-testid", "input-email")))
                    }))
                    .child(glass_text_input!({
                        .value(Box::new(password.clone()))
                        .label("Password".to_string())
                        .placeholder("Enter password".to_string())
                        .apply(Box::new(|b: dominator::DomBuilder<web_sys::HtmlElement>| b.attr("data-testid", "input-password")))
                    }))
                    // Error display
                    .child_signal(error.signal_cloned().map(|err| {
                        err.map(|e| html!("div", {
                            .dwclass!("text-sm text-center")
                            .style("color", "var(--glass-error, #ef4444)")
                            .text(&e)
                        }))
                    }))
                    // Submit button
                    .child({
                        let state = state.clone();
                        let is_register = is_register.clone();
                        let email = email.clone();
                        let password = password.clone();
                        let display_name = display_name.clone();
                        let loading = loading.clone();
                        let error = error.clone();
                        glass_button!({
                            .content_signal(is_register.signal().map(|reg| {
                                Some(text(if reg { "Create Account" } else { "Sign In" }))
                            }))
                            .variant(ButtonVariant::Filled)
                            .size(ButtonSize::Large)
                            .loading_signal(loading.signal())
                            .apply(Box::new(|b: dominator::DomBuilder<web_sys::HtmlElement>| b.attr("data-testid", "auth-submit")))
                            .on_click(Box::new(move |_: events::Click| {
                                let state = state.clone();
                                let reg = is_register.get();
                                let email_val = email.get_cloned();
                                let password_val = password.get_cloned();
                                let display_name_val = display_name.get_cloned();
                                let loading = loading.clone();
                                let error = error.clone();

                                if email_val.is_empty() || password_val.is_empty() {
                                    error.set(Some("Email and password are required".into()));
                                    return;
                                }

                                spawn_local(async move {
                                    loading.set(true);
                                    error.set(None);

                                    let result = if reg {
                                        ApiClient::register(&RegisterRequest {
                                            email: email_val,
                                            password: password_val,
                                            display_name: if display_name_val.is_empty() {
                                                "User".into()
                                            } else {
                                                display_name_val
                                            },
                                        }).await
                                    } else {
                                        ApiClient::login(&LoginRequest {
                                            email: email_val,
                                            password: password_val,
                                        }).await
                                    };

                                    match result {
                                        Ok(resp) => {
                                            state.save_token(&resp.token);
                                            state.current_user.set(Some(resp.user));
                                            navigate(&Route::ProjectList);
                                        }
                                        Err(e) => {
                                            error.set(Some(e.to_string()));
                                        }
                                    }
                                    loading.set(false);
                                });
                            }))
                        })
                    })
                    // Toggle register/login
                    .child({
                        let is_register = is_register.clone();
                        html!("div", {
                            .dwclass!("text-center")
                            .child_signal(is_register.signal().map({
                                let is_register = is_register.clone();
                                move |reg| {
                                    let is_register = is_register.clone();
                                    Some(html!("span", {
                                        .dwclass!("text-sm opacity-60 cursor-pointer")
                                        .style("text-decoration", "underline")
                                        .attr("data-testid", "auth-toggle")
                                        .text(if reg {
                                            "Already have an account? Sign in"
                                        } else {
                                            "Don't have an account? Register"
                                        })
                                        .event(move |_: events::Click| {
                                            is_register.set(!is_register.get());
                                        })
                                    }))
                                }
                            }))
                        })
                    })
                    // Divider + OAuth
                    .child(html!("div", {
                        .dwclass!("flex items-center gap-3")
                        .child(html!("hr", {
                            .dwclass!("flex-1")
                            .style("border", "none")
                            .style("border-top", "1px solid rgba(255,255,255,0.08)")
                        }))
                        .child(html!("span", {
                            .dwclass!("text-xs opacity-30")
                            .text("or")
                        }))
                        .child(html!("hr", {
                            .dwclass!("flex-1")
                            .style("border", "none")
                            .style("border-top", "1px solid rgba(255,255,255,0.08)")
                        }))
                    }))
                    .child({
                        let loading = loading.clone();
                        let error = error.clone();
                        glass_button!({
                            .content(Some(text("Sign in with GitHub")))
                            .variant(ButtonVariant::Glass)
                            .on_click(Box::new(move |_: events::Click| {
                                let loading = loading.clone();
                                let error = error.clone();
                                spawn_local(async move {
                                    loading.set(true);
                                    match ApiClient::oauth_begin("github").await {
                                        Ok(resp) => {
                                            if let Some(window) = web_sys::window() {
                                                let _ = window.location().set_href(&resp.authorization_url);
                                            }
                                        }
                                        Err(e) => {
                                            error.set(Some(e.to_string()));
                                            loading.set(false);
                                        }
                                    }
                                });
                            }))
                        })
                    })
                })))
            }))
        }))
    })
}
