use std::rc::Rc;

use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;

use crate::state::AppState;

#[derive(Debug, Clone, PartialEq)]
pub enum Route {
    ProjectList,
    Login,
    ProjectOverview {
        project_slug: String,
    },
    PipelineList {
        project_slug: String,
    },
    PipelineDetail {
        project_slug: String,
        pipeline_slug: String,
    },
    RunDetail {
        project_slug: String,
        pipeline_slug: String,
        run_id: String,
    },
    CompareSetup {
        project_slug: String,
        pipeline_slug: String,
    },
    CompareView {
        project_slug: String,
        pipeline_slug: String,
        run_a: String,
        run_b: String,
    },
    ProjectSettings {
        project_slug: String,
    },
    ApiKeyManagement {
        project_slug: String,
    },
    MemberManagement {
        project_slug: String,
    },
}

impl Route {
    pub fn from_hash(hash: &str) -> Self {
        let path = hash.trim_start_matches('#').trim_start_matches('/');
        let segments: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();

        match segments.as_slice() {
            [] => Route::ProjectList,
            ["login"] => Route::Login,
            [project_slug, "pipelines", pipeline_slug, "runs", run_id] => Route::RunDetail {
                project_slug: project_slug.to_string(),
                pipeline_slug: pipeline_slug.to_string(),
                run_id: run_id.to_string(),
            },
            [project_slug, "pipelines", pipeline_slug, "compare", a, b] => Route::CompareView {
                project_slug: project_slug.to_string(),
                pipeline_slug: pipeline_slug.to_string(),
                run_a: a.to_string(),
                run_b: b.to_string(),
            },
            [project_slug, "pipelines", pipeline_slug, "compare"] => Route::CompareSetup {
                project_slug: project_slug.to_string(),
                pipeline_slug: pipeline_slug.to_string(),
            },
            [project_slug, "pipelines", pipeline_slug] => Route::PipelineDetail {
                project_slug: project_slug.to_string(),
                pipeline_slug: pipeline_slug.to_string(),
            },
            [project_slug, "pipelines"] => Route::PipelineList {
                project_slug: project_slug.to_string(),
            },
            [project_slug, "settings", "api-keys"] => Route::ApiKeyManagement {
                project_slug: project_slug.to_string(),
            },
            [project_slug, "settings", "members"] => Route::MemberManagement {
                project_slug: project_slug.to_string(),
            },
            [project_slug, "settings"] => Route::ProjectSettings {
                project_slug: project_slug.to_string(),
            },
            [project_slug] => Route::ProjectOverview {
                project_slug: project_slug.to_string(),
            },
            _ => Route::ProjectList,
        }
    }

    pub fn to_hash(&self) -> String {
        match self {
            Route::ProjectList => "#/".to_string(),
            Route::Login => "#/login".to_string(),
            Route::ProjectOverview { project_slug } => format!("#/{project_slug}"),
            Route::PipelineList { project_slug } => format!("#/{project_slug}/pipelines"),
            Route::PipelineDetail {
                project_slug,
                pipeline_slug,
            } => format!("#/{project_slug}/pipelines/{pipeline_slug}"),
            Route::RunDetail {
                project_slug,
                pipeline_slug,
                run_id,
            } => format!("#/{project_slug}/pipelines/{pipeline_slug}/runs/{run_id}"),
            Route::CompareSetup {
                project_slug,
                pipeline_slug,
            } => format!("#/{project_slug}/pipelines/{pipeline_slug}/compare"),
            Route::CompareView {
                project_slug,
                pipeline_slug,
                run_a,
                run_b,
            } => format!("#/{project_slug}/pipelines/{pipeline_slug}/compare/{run_a}/{run_b}"),
            Route::ProjectSettings { project_slug } => format!("#/{project_slug}/settings"),
            Route::ApiKeyManagement { project_slug } => {
                format!("#/{project_slug}/settings/api-keys")
            }
            Route::MemberManagement { project_slug } => {
                format!("#/{project_slug}/settings/members")
            }
        }
    }

    pub fn project_slug(&self) -> Option<&str> {
        match self {
            Route::ProjectList | Route::Login => None,
            Route::ProjectOverview { project_slug }
            | Route::PipelineList { project_slug }
            | Route::PipelineDetail { project_slug, .. }
            | Route::RunDetail { project_slug, .. }
            | Route::CompareSetup { project_slug, .. }
            | Route::CompareView { project_slug, .. }
            | Route::ProjectSettings { project_slug }
            | Route::ApiKeyManagement { project_slug }
            | Route::MemberManagement { project_slug } => Some(project_slug),
        }
    }
}

pub fn navigate(route: &Route) {
    let window = web_sys::window().unwrap();
    let _ = window.location().set_hash(&route.to_hash());
}

pub fn start_router(state: Rc<AppState>) {
    // Parse initial route
    let window = web_sys::window().unwrap();
    let hash = window.location().hash().unwrap_or_default();
    state.route.set(Route::from_hash(&hash));

    // Listen for hashchange events
    let closure = Closure::wrap(Box::new(move |_: web_sys::HashChangeEvent| {
        let window = web_sys::window().unwrap();
        let hash = window.location().hash().unwrap_or_default();
        state.route.set(Route::from_hash(&hash));
    }) as Box<dyn FnMut(_)>);

    window
        .add_event_listener_with_callback("hashchange", closure.as_ref().unchecked_ref())
        .unwrap();
    closure.forget();
}
