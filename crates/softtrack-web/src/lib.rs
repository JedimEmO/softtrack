#![allow(dead_code, unused_variables)]

#[macro_use]
extern crate dwind_macros;
#[macro_use]
extern crate dwind_glass;

mod api;
mod layout;
mod models;
mod pages;
mod router;
mod state;

use std::rc::Rc;

use dominator::append_dom;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::spawn_local;

use crate::api::ApiClient;
use crate::layout::render_app;
use crate::router::start_router;
use crate::state::AppState;

#[wasm_bindgen(start)]
pub async fn main() {
    wasm_logger::init(wasm_logger::Config::default());
    dwind::stylesheet();
    dwind_glass::prelude::apply_glass_theme(Some({
        let mut theme = dwind_glass::prelude::GlassTheme::dark();
        // Hot pink / fuchsia accent
        theme.accent = "rgba(236, 72, 153, 1)".into();
        theme.accent_hover = "rgba(244, 114, 182, 1)".into();
        theme.accent_muted = "rgba(236, 72, 153, 0.3)".into();
        // Warm pink tint on glass surfaces
        theme.bg = "rgba(255, 220, 240, 0.07)".into();
        theme.bg_elevated = "rgba(255, 200, 230, 0.11)".into();
        theme.tint = "rgba(255, 180, 220, 0.04)".into();
        theme.border_color = "rgba(255, 200, 230, 0.08)".into();
        theme.border_color_hover = "rgba(255, 200, 230, 0.14)".into();
        // Pink info badges
        theme.info = "rgba(244, 114, 182, 1)".into();
        theme.info_muted = "rgba(244, 114, 182, 0.15)".into();
        theme
    }));

    let state = Rc::new(AppState::new());

    // Restore current_user from stored token
    if state.auth_token.get_cloned().is_some() {
        let s = state.clone();
        spawn_local(async move {
            match ApiClient::get_me(&s).await {
                Ok(resp) => {
                    s.current_user.set(Some(resp.user));
                }
                Err(_) => {
                    s.clear_auth();
                }
            }
        });
    }

    start_router(state.clone());

    append_dom(&dominator::body(), render_app(state));
}
