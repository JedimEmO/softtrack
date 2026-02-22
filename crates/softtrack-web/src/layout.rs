use std::rc::Rc;

use dominator::{clone, html, text, Dom, events};
use dwind::prelude::*;
use dwind_glass::prelude::*;
use futures_signals::signal::SignalExt;

use crate::pages;
use crate::router::{navigate, Route};
use crate::state::AppState;

pub fn render_app(state: Rc<AppState>) -> Dom {
    html!("div", {
        .dwclass!("min-h-screen flex flex-col")
        .child(render_navbar(state.clone()))
        .child_signal(state.route.signal_cloned().map(clone!(state => move |route| {
            let has_sidebar = route.project_slug().is_some();
            if has_sidebar {
                Some(html!("div", {
                    .dwclass!("flex flex-1")
                    .child(render_sidebar(state.clone(), &route))
                    .child(html!("main", {
                        .dwclass!("flex-1 flex flex-col min-w-0")
                        .child(render_breadcrumbs(state.clone(), &route))
                        .child(html!("div", {
                            .dwclass!("flex-1 p-6")
                            .child(render_page(state.clone(), &route))
                        }))
                    }))
                }))
            } else {
                Some(html!("main", {
                    .dwclass!("flex-1 flex flex-col")
                    .child(render_breadcrumbs(state.clone(), &route))
                    .child(html!("div", {
                        .dwclass!("flex-1 p-6")
                        .child(render_page(state.clone(), &route))
                    }))
                }))
            }
        })))
    })
}

fn render_navbar(state: Rc<AppState>) -> Dom {
    glass_navbar!({
        .brand(Some(html!("a", {
            .dwclass!("text-xl font-bold cursor-pointer")
            .style("text-decoration", "none")
            .style("color", "inherit")
            .attr("href", "#/")
            .text("SoftTrack")
        })))
        .items(vec![
            html!("a", {
                .dwclass!("cursor-pointer opacity-80 hover:opacity-100")
                .style("text-decoration", "none")
                .style("color", "inherit")
                .attr("href", "#/")
                .text("Projects")
            }),
        ])
        .trailing(Some(render_user_menu(state)))
        .sticky(true)
    })
}

fn render_user_menu(state: Rc<AppState>) -> Dom {
    html!("div", {
        .dwclass!("flex items-center gap-2")
        .child_signal(state.current_user.signal_cloned().map(clone!(state => move |user| {
            match user {
                Some(user) => {
                    let display_name = user.display_name.clone();
                    Some(glass_menu!({
                        .trigger(Some(html!("div", {
                            .dwclass!("flex items-center gap-2 cursor-pointer")
                            .child(html!("span", {
                                .dwclass!("text-sm opacity-80")
                                .text(&display_name)
                            }))
                        })))
                        .items(vec![
                            GlassMenuEntry::Item(GlassMenuItem {
                                label: "Settings".into(),
                                icon: None,
                                on_click: Box::new(|| {}),
                                disabled: false,
                                variant: MenuItemVariant::Default,
                            }),
                            GlassMenuEntry::Divider,
                            GlassMenuEntry::Item(GlassMenuItem {
                                label: "Sign Out".into(),
                                icon: None,
                                on_click: {
                                    let state = state.clone();
                                    Box::new(move || {
                                        state.clear_auth();
                                        navigate(&Route::Login);
                                    })
                                },
                                disabled: false,
                                variant: MenuItemVariant::Danger,
                            }),
                        ])
                    }))
                }
                None => {
                    Some(glass_button!({
                        .content(Some(text("Sign In")))
                        .variant(ButtonVariant::Glass)
                        .size(ButtonSize::Small)
                        .on_click(Box::new(|_: events::Click| {
                            navigate(&Route::Login);
                        }))
                    }))
                }
            }
        })))
    })
}

fn render_sidebar(state: Rc<AppState>, route: &Route) -> Dom {
    let project_slug = route.project_slug().unwrap_or_default().to_string();
    let collapsed_signal = state.sidebar_collapsed.clone();

    let is_overview = matches!(route, Route::ProjectOverview { .. });
    let is_pipelines = matches!(
        route,
        Route::PipelineList { .. } | Route::PipelineDetail { .. } | Route::RunDetail { .. }
            | Route::CompareSetup { .. } | Route::CompareView { .. }
    );
    let is_settings = matches!(
        route,
        Route::ProjectSettings { .. } | Route::ApiKeyManagement { .. } | Route::MemberManagement { .. }
    );
    let is_api_keys = matches!(route, Route::ApiKeyManagement { .. });
    let is_members = matches!(route, Route::MemberManagement { .. });

    let slug_overview = project_slug.clone();
    let slug_pipelines = project_slug.clone();
    let slug_settings = project_slug.clone();
    let slug_api_keys = project_slug.clone();
    let slug_members = project_slug.clone();
    let slug_header = project_slug.clone();

    glass_sidebar!({
        .collapsed_signal(collapsed_signal.signal())
        .header(Some(html!("div", {
            .dwclass!("p-2 font-semibold text-sm truncate")
            .text(&slug_header)
        })))
        .items(vec![
            glass_nav_item!({
                .label("Overview".to_string())
                .icon(Some(html!("span", { .text("\u{25A3}") })))
                .active(is_overview)
                .collapsed_signal(collapsed_signal.signal())
                .apply(Box::new(|b: dominator::DomBuilder<web_sys::HtmlElement>| b.attr("data-testid", "nav-overview")))
                .on_click(Box::new(move || {
                    navigate(&Route::ProjectOverview {
                        project_slug: slug_overview.clone(),
                    });
                }))
            }),
            glass_nav_item!({
                .label("Pipelines".to_string())
                .icon(Some(html!("span", { .text("\u{25B6}") })))
                .active(is_pipelines)
                .collapsed_signal(collapsed_signal.signal())
                .apply(Box::new(|b: dominator::DomBuilder<web_sys::HtmlElement>| b.attr("data-testid", "nav-pipelines")))
                .on_click(Box::new(move || {
                    navigate(&Route::PipelineList {
                        project_slug: slug_pipelines.clone(),
                    });
                }))
            }),
            glass_nav_item!({
                .label("Settings".to_string())
                .icon(Some(html!("span", { .text("\u{2699}") })))
                .active(is_settings)
                .collapsed_signal(collapsed_signal.signal())
                .apply(Box::new(|b: dominator::DomBuilder<web_sys::HtmlElement>| b.attr("data-testid", "nav-settings")))
                .on_click(Box::new(move || {
                    navigate(&Route::ProjectSettings {
                        project_slug: slug_settings.clone(),
                    });
                }))
            }),
            glass_nav_item!({
                .label("API Keys".to_string())
                .icon(Some(html!("span", { .text("\u{1F511}") })))
                .active(is_api_keys)
                .collapsed_signal(collapsed_signal.signal())
                .apply(Box::new(|b: dominator::DomBuilder<web_sys::HtmlElement>| b.attr("data-testid", "nav-api-keys")))
                .on_click(Box::new(move || {
                    navigate(&Route::ApiKeyManagement {
                        project_slug: slug_api_keys.clone(),
                    });
                }))
            }),
            glass_nav_item!({
                .label("Members".to_string())
                .icon(Some(html!("span", { .text("\u{1F465}") })))
                .active(is_members)
                .collapsed_signal(collapsed_signal.signal())
                .apply(Box::new(|b: dominator::DomBuilder<web_sys::HtmlElement>| b.attr("data-testid", "nav-members")))
                .on_click(Box::new(move || {
                    navigate(&Route::MemberManagement {
                        project_slug: slug_members.clone(),
                    });
                }))
            }),
        ])
        .footer(Some({
            let collapsed = state.sidebar_collapsed.clone();
            glass_button!({
                .content(Some(text("Toggle")))
                .variant(ButtonVariant::Ghost)
                .size(ButtonSize::Small)
                .apply(Box::new(|b: dominator::DomBuilder<web_sys::HtmlElement>| b.attr("data-testid", "sidebar-toggle")))
                .on_click(Box::new(move |_: events::Click| {
                    let current = collapsed.get();
                    collapsed.set(!current);
                }))
            })
        }))
    })
}

fn render_breadcrumbs(_state: Rc<AppState>, route: &Route) -> Dom {
    let items = build_breadcrumb_items(route);
    glass_breadcrumbs!({
        .items(items)
    })
}

fn build_breadcrumb_items(route: &Route) -> Vec<BreadcrumbItem> {
    let mut items = vec![BreadcrumbItem {
        label: "Home".into(),
        on_click: Some(Box::new(|| navigate(&Route::ProjectList))),
    }];

    match route {
        Route::ProjectList | Route::Login => {}
        Route::ProjectOverview { project_slug } => {
            items.push(BreadcrumbItem {
                label: project_slug.clone(),
                on_click: None,
            });
        }
        Route::PipelineList { project_slug } => {
            let slug = project_slug.clone();
            items.push(BreadcrumbItem {
                label: project_slug.clone(),
                on_click: Some(Box::new(move || {
                    navigate(&Route::ProjectOverview {
                        project_slug: slug.clone(),
                    });
                })),
            });
            items.push(BreadcrumbItem {
                label: "Pipelines".into(),
                on_click: None,
            });
        }
        Route::PipelineDetail {
            project_slug,
            pipeline_slug,
        } => {
            let slug = project_slug.clone();
            let slug2 = project_slug.clone();
            items.push(BreadcrumbItem {
                label: project_slug.clone(),
                on_click: Some(Box::new(move || {
                    navigate(&Route::ProjectOverview {
                        project_slug: slug.clone(),
                    });
                })),
            });
            items.push(BreadcrumbItem {
                label: "Pipelines".into(),
                on_click: Some(Box::new(move || {
                    navigate(&Route::PipelineList {
                        project_slug: slug2.clone(),
                    });
                })),
            });
            items.push(BreadcrumbItem {
                label: pipeline_slug.clone(),
                on_click: None,
            });
        }
        Route::RunDetail {
            project_slug,
            pipeline_slug,
            run_id,
        } => {
            let slug = project_slug.clone();
            let slug2 = project_slug.clone();
            let slug3 = project_slug.clone();
            let pslug = pipeline_slug.clone();
            items.push(BreadcrumbItem {
                label: project_slug.clone(),
                on_click: Some(Box::new(move || {
                    navigate(&Route::ProjectOverview {
                        project_slug: slug.clone(),
                    });
                })),
            });
            items.push(BreadcrumbItem {
                label: "Pipelines".into(),
                on_click: Some(Box::new(move || {
                    navigate(&Route::PipelineList {
                        project_slug: slug2.clone(),
                    });
                })),
            });
            items.push(BreadcrumbItem {
                label: pipeline_slug.clone(),
                on_click: Some(Box::new(move || {
                    navigate(&Route::PipelineDetail {
                        project_slug: slug3.clone(),
                        pipeline_slug: pslug.clone(),
                    });
                })),
            });
            let short_id = if run_id.len() > 8 {
                &run_id[..8]
            } else {
                run_id
            };
            items.push(BreadcrumbItem {
                label: format!("Run {short_id}"),
                on_click: None,
            });
        }
        Route::CompareSetup {
            project_slug,
            pipeline_slug,
        }
        | Route::CompareView {
            project_slug,
            pipeline_slug,
            ..
        } => {
            let slug = project_slug.clone();
            let slug2 = project_slug.clone();
            let slug3 = project_slug.clone();
            let pslug = pipeline_slug.clone();
            items.push(BreadcrumbItem {
                label: project_slug.clone(),
                on_click: Some(Box::new(move || {
                    navigate(&Route::ProjectOverview {
                        project_slug: slug.clone(),
                    });
                })),
            });
            items.push(BreadcrumbItem {
                label: "Pipelines".into(),
                on_click: Some(Box::new(move || {
                    navigate(&Route::PipelineList {
                        project_slug: slug2.clone(),
                    });
                })),
            });
            items.push(BreadcrumbItem {
                label: pipeline_slug.clone(),
                on_click: Some(Box::new(move || {
                    navigate(&Route::PipelineDetail {
                        project_slug: slug3.clone(),
                        pipeline_slug: pslug.clone(),
                    });
                })),
            });
            items.push(BreadcrumbItem {
                label: "Compare".into(),
                on_click: None,
            });
        }
        Route::ProjectSettings { project_slug } => {
            let slug = project_slug.clone();
            items.push(BreadcrumbItem {
                label: project_slug.clone(),
                on_click: Some(Box::new(move || {
                    navigate(&Route::ProjectOverview {
                        project_slug: slug.clone(),
                    });
                })),
            });
            items.push(BreadcrumbItem {
                label: "Settings".into(),
                on_click: None,
            });
        }
        Route::ApiKeyManagement { project_slug } => {
            let slug = project_slug.clone();
            let slug2 = project_slug.clone();
            items.push(BreadcrumbItem {
                label: project_slug.clone(),
                on_click: Some(Box::new(move || {
                    navigate(&Route::ProjectOverview {
                        project_slug: slug.clone(),
                    });
                })),
            });
            items.push(BreadcrumbItem {
                label: "Settings".into(),
                on_click: Some(Box::new(move || {
                    navigate(&Route::ProjectSettings {
                        project_slug: slug2.clone(),
                    });
                })),
            });
            items.push(BreadcrumbItem {
                label: "API Keys".into(),
                on_click: None,
            });
        }
        Route::MemberManagement { project_slug } => {
            let slug = project_slug.clone();
            let slug2 = project_slug.clone();
            items.push(BreadcrumbItem {
                label: project_slug.clone(),
                on_click: Some(Box::new(move || {
                    navigate(&Route::ProjectOverview {
                        project_slug: slug.clone(),
                    });
                })),
            });
            items.push(BreadcrumbItem {
                label: "Settings".into(),
                on_click: Some(Box::new(move || {
                    navigate(&Route::ProjectSettings {
                        project_slug: slug2.clone(),
                    });
                })),
            });
            items.push(BreadcrumbItem {
                label: "Members".into(),
                on_click: None,
            });
        }
    }

    items
}

fn render_page(state: Rc<AppState>, route: &Route) -> Dom {
    match route {
        Route::Login => pages::login::render(state),
        Route::ProjectList => pages::project_list::render(state),
        Route::ProjectOverview { project_slug } => {
            pages::project_overview::render(state, project_slug)
        }
        Route::PipelineList { project_slug } => pages::pipeline_list::render(state, project_slug),
        Route::PipelineDetail {
            project_slug,
            pipeline_slug,
        } => pages::pipeline_detail::render(state, project_slug, pipeline_slug),
        Route::RunDetail {
            project_slug,
            pipeline_slug,
            run_id,
        } => pages::run_detail::render(state, project_slug, pipeline_slug, run_id),
        Route::CompareSetup {
            project_slug,
            pipeline_slug,
        } => pages::compare_setup::render(state, project_slug, pipeline_slug),
        Route::CompareView {
            project_slug,
            pipeline_slug,
            run_a,
            run_b,
        } => pages::compare_view::render(state, project_slug, pipeline_slug, run_a, run_b),
        Route::ProjectSettings { project_slug } => pages::settings::render(state, project_slug),
        Route::ApiKeyManagement { project_slug } => pages::api_keys::render(state, project_slug),
        Route::MemberManagement { project_slug } => pages::members::render(state, project_slug),
    }
}
