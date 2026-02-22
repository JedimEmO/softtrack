use std::rc::Rc;

use gloo_net::http::Request;
use serde::de::DeserializeOwned;
use serde::Serialize;
use wasm_bindgen_futures::spawn_local;

use crate::models::*;
use crate::router::{navigate, Route};
use crate::state::AppState;

const BASE_URL: &str = "http://localhost:3000/api";

pub struct ApiClient;

#[derive(Debug)]
pub enum ApiError {
    Unauthorized,
    Other(String),
}

impl std::fmt::Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ApiError::Unauthorized => write!(f, "Not authenticated"),
            ApiError::Other(msg) => write!(f, "{msg}"),
        }
    }
}

impl ApiClient {
    fn auth_header(state: &AppState) -> Option<String> {
        state
            .auth_token
            .get_cloned()
            .map(|t| format!("Bearer {t}"))
    }

    /// Check if we have a token. If not, redirect to login and return error.
    fn require_auth(state: &AppState) -> Result<String, ApiError> {
        match Self::auth_header(state) {
            Some(auth) => Ok(auth),
            None => {
                navigate(&Route::Login);
                Err(ApiError::Unauthorized)
            }
        }
    }

    fn handle_status(status: u16, status_text: &str, state: &AppState) -> ApiError {
        if status == 401 || status == 403 {
            state.clear_auth();
            navigate(&Route::Login);
            ApiError::Unauthorized
        } else {
            ApiError::Other(format!("HTTP {status}: {status_text}"))
        }
    }

    async fn get<T: DeserializeOwned>(state: &AppState, path: &str) -> Result<T, ApiError> {
        let auth = Self::require_auth(state)?;
        let url = format!("{BASE_URL}{path}");
        let resp = Request::get(&url)
            .header("Authorization", &auth)
            .send()
            .await
            .map_err(|e| ApiError::Other(e.to_string()))?;
        if !resp.ok() {
            return Err(Self::handle_status(resp.status(), &resp.status_text(), state));
        }
        resp.json::<T>()
            .await
            .map_err(|e| ApiError::Other(e.to_string()))
    }

    async fn post_unauth<B: Serialize, T: DeserializeOwned>(
        path: &str,
        body: &B,
    ) -> Result<T, ApiError> {
        let url = format!("{BASE_URL}{path}");
        let resp = Request::post(&url)
            .header("Content-Type", "application/json")
            .json(body)
            .map_err(|e| ApiError::Other(e.to_string()))?
            .send()
            .await
            .map_err(|e| ApiError::Other(e.to_string()))?;
        if !resp.ok() {
            return Err(ApiError::Other(format!(
                "HTTP {}: {}",
                resp.status(),
                resp.status_text()
            )));
        }
        resp.json::<T>()
            .await
            .map_err(|e| ApiError::Other(e.to_string()))
    }

    async fn post<B: Serialize, T: DeserializeOwned>(
        state: &AppState,
        path: &str,
        body: &B,
    ) -> Result<T, ApiError> {
        let auth = Self::require_auth(state)?;
        let url = format!("{BASE_URL}{path}");
        let resp = Request::post(&url)
            .header("Content-Type", "application/json")
            .header("Authorization", &auth)
            .json(body)
            .map_err(|e| ApiError::Other(e.to_string()))?
            .send()
            .await
            .map_err(|e| ApiError::Other(e.to_string()))?;
        if !resp.ok() {
            return Err(Self::handle_status(resp.status(), &resp.status_text(), state));
        }
        resp.json::<T>()
            .await
            .map_err(|e| ApiError::Other(e.to_string()))
    }

    async fn put<B: Serialize, T: DeserializeOwned>(
        state: &AppState,
        path: &str,
        body: &B,
    ) -> Result<T, ApiError> {
        let auth = Self::require_auth(state)?;
        let url = format!("{BASE_URL}{path}");
        let resp = Request::put(&url)
            .header("Content-Type", "application/json")
            .header("Authorization", &auth)
            .json(body)
            .map_err(|e| ApiError::Other(e.to_string()))?
            .send()
            .await
            .map_err(|e| ApiError::Other(e.to_string()))?;
        if !resp.ok() {
            return Err(Self::handle_status(resp.status(), &resp.status_text(), state));
        }
        resp.json::<T>()
            .await
            .map_err(|e| ApiError::Other(e.to_string()))
    }

    async fn delete(state: &AppState, path: &str) -> Result<(), ApiError> {
        let auth = Self::require_auth(state)?;
        let url = format!("{BASE_URL}{path}");
        let resp = Request::delete(&url)
            .header("Authorization", &auth)
            .send()
            .await
            .map_err(|e| ApiError::Other(e.to_string()))?;
        if !resp.ok() {
            return Err(Self::handle_status(resp.status(), &resp.status_text(), state));
        }
        Ok(())
    }

    // --- Auth (unauthenticated endpoints) ---

    pub async fn register(req: &RegisterRequest) -> Result<TokenResponse, ApiError> {
        Self::post_unauth("/auth/register", req).await
    }

    pub async fn login(req: &LoginRequest) -> Result<TokenResponse, ApiError> {
        Self::post_unauth("/auth/login", req).await
    }

    pub async fn oauth_begin(provider: &str) -> Result<OAuthBeginResponse, ApiError> {
        Self::post_unauth(
            "/auth/oauth/begin",
            &OAuthBeginRequest {
                provider: provider.to_string(),
            },
        )
        .await
    }

    pub async fn oauth_callback(req: &OAuthCallbackRequest) -> Result<TokenResponse, ApiError> {
        Self::post_unauth("/auth/oauth/callback", req).await
    }

    pub async fn refresh_token(token: &str) -> Result<TokenResponse, ApiError> {
        Self::post_unauth(
            "/auth/refresh",
            &RefreshRequest {
                token: token.to_string(),
            },
        )
        .await
    }

    pub async fn get_me(state: &AppState) -> Result<UserResponse, ApiError> {
        Self::get(state, "/auth/me").await
    }

    // --- Projects ---

    pub async fn list_projects(state: &AppState) -> Result<ProjectListResponse, ApiError> {
        Self::get(state, "/projects").await
    }

    pub async fn get_project(state: &AppState, slug: &str) -> Result<Project, ApiError> {
        Self::get(state, &format!("/projects/{slug}")).await
    }

    pub async fn create_project(
        state: &AppState,
        req: &CreateProjectRequest,
    ) -> Result<Project, ApiError> {
        Self::post(state, "/projects", req).await
    }

    pub async fn update_project(
        state: &AppState,
        slug: &str,
        req: &UpdateProjectRequest,
    ) -> Result<Project, ApiError> {
        Self::put(state, &format!("/projects/{slug}"), req).await
    }

    pub async fn delete_project(state: &AppState, slug: &str) -> Result<(), ApiError> {
        Self::delete(state, &format!("/projects/{slug}")).await
    }

    // --- Pipelines ---

    pub async fn list_pipelines(
        state: &AppState,
        project_slug: &str,
    ) -> Result<PipelineListResponse, ApiError> {
        Self::get(state, &format!("/projects/{project_slug}/pipelines")).await
    }

    pub async fn get_pipeline(
        state: &AppState,
        project_slug: &str,
        pipeline_slug: &str,
    ) -> Result<Pipeline, ApiError> {
        Self::get(
            state,
            &format!("/projects/{project_slug}/pipelines/{pipeline_slug}"),
        )
        .await
    }

    pub async fn create_pipeline(
        state: &AppState,
        project_slug: &str,
        req: &CreatePipelineRequest,
    ) -> Result<Pipeline, ApiError> {
        Self::post(
            state,
            &format!("/projects/{project_slug}/pipelines"),
            req,
        )
        .await
    }

    // --- Runs ---

    pub async fn list_runs(
        state: &AppState,
        project_slug: &str,
        pipeline_slug: &str,
    ) -> Result<RunListResponse, ApiError> {
        Self::get(
            state,
            &format!("/projects/{project_slug}/pipelines/{pipeline_slug}/runs"),
        )
        .await
    }

    pub async fn get_run(
        state: &AppState,
        project_slug: &str,
        pipeline_slug: &str,
        run_id: &str,
    ) -> Result<Run, ApiError> {
        Self::get(
            state,
            &format!("/projects/{project_slug}/pipelines/{pipeline_slug}/runs/{run_id}"),
        )
        .await
    }

    // --- Metrics ---

    pub async fn list_run_metrics(
        state: &AppState,
        run_id: &str,
    ) -> Result<MetricListResponse, ApiError> {
        Self::get(state, &format!("/runs/{run_id}/metrics")).await
    }

    pub async fn get_metric_history(
        state: &AppState,
        pipeline_id: &str,
        metric_name: &str,
        limit: u32,
    ) -> Result<MetricListResponse, ApiError> {
        Self::get(
            state,
            &format!(
                "/pipelines/{pipeline_id}/metrics/history?name={}&limit={limit}",
                js_sys::encode_uri_component(metric_name)
            ),
        )
        .await
    }

    pub async fn compare_metrics(
        state: &AppState,
        run_a: &str,
        run_b: &str,
    ) -> Result<MetricComparisonResponse, ApiError> {
        Self::get(state, &format!("/compare/runs/{run_a}/{run_b}/metrics")).await
    }

    // --- Screenshots ---

    pub async fn list_screenshots(
        state: &AppState,
        run_id: &str,
    ) -> Result<ScreenshotListResponse, ApiError> {
        Self::get(state, &format!("/runs/{run_id}/screenshots/list")).await
    }

    pub fn screenshot_image_url(state: &AppState, screenshot_id: &str) -> String {
        let token = state.auth_token.lock_ref().clone().unwrap_or_default();
        format!("{BASE_URL}/screenshots/{screenshot_id}/view?token={token}")
    }

    pub fn diff_image_url(state: &AppState, screenshot_id_a: &str, screenshot_id_b: &str) -> String {
        let token = state.auth_token.lock_ref().clone().unwrap_or_default();
        format!("{BASE_URL}/screenshots/{screenshot_id_a}/{screenshot_id_b}/diff?token={token}")
    }

    // --- Analyses ---

    pub async fn list_run_analyses(
        state: &AppState,
        run_id: &str,
    ) -> Result<AnalysisListResponse, ApiError> {
        Self::get(state, &format!("/runs/{run_id}/analyses")).await
    }

    pub async fn get_analysis_history(
        state: &AppState,
        pipeline_id: &str,
        analysis_name: &str,
        limit: u32,
    ) -> Result<AnalysisListResponse, ApiError> {
        Self::get(
            state,
            &format!(
                "/pipelines/{pipeline_id}/analyses/history?name={}&limit={limit}",
                js_sys::encode_uri_component(analysis_name)
            ),
        )
        .await
    }

    pub async fn compare_analyses(
        state: &AppState,
        run_a: &str,
        run_b: &str,
    ) -> Result<AnalysisComparisonResponse, ApiError> {
        Self::get(
            state,
            &format!("/compare/runs/{run_a}/{run_b}/analyses"),
        )
        .await
    }

    // --- Members ---

    pub async fn list_members(
        state: &AppState,
        project_slug: &str,
    ) -> Result<MemberListResponse, ApiError> {
        Self::get(state, &format!("/projects/{project_slug}/members")).await
    }

    pub async fn add_member(
        state: &AppState,
        project_slug: &str,
        req: &AddMemberRequest,
    ) -> Result<MemberResponse, ApiError> {
        Self::post(state, &format!("/projects/{project_slug}/members"), req).await
    }

    pub async fn update_member_role(
        state: &AppState,
        project_slug: &str,
        user_id: &str,
        req: &UpdateMemberRequest,
    ) -> Result<MemberResponse, ApiError> {
        Self::put(
            state,
            &format!("/projects/{project_slug}/members/{user_id}"),
            req,
        )
        .await
    }

    pub async fn remove_member(
        state: &AppState,
        project_slug: &str,
        user_id: &str,
    ) -> Result<(), ApiError> {
        Self::delete(
            state,
            &format!("/projects/{project_slug}/members/{user_id}"),
        )
        .await
    }

    // --- API Keys ---

    pub async fn list_api_keys(
        state: &AppState,
        project_id: &str,
    ) -> Result<ApiKeyListResponse, ApiError> {
        Self::get(state, &format!("/projects/{project_id}/api_keys")).await
    }

    pub async fn create_api_key(
        state: &AppState,
        project_id: &str,
        req: &CreateApiKeyRequest,
    ) -> Result<ApiKeyCreatedResponse, ApiError> {
        Self::post(state, &format!("/projects/{project_id}/api_keys"), req).await
    }

    pub async fn revoke_api_key(
        state: &AppState,
        project_id: &str,
        key_id: &str,
    ) -> Result<(), ApiError> {
        Self::delete(
            state,
            &format!("/projects/{project_id}/api_keys/{key_id}"),
        )
        .await
    }
}

/// Helper to run an async task that loads data into state.
pub fn spawn_api_call<F>(state: Rc<AppState>, f: F)
where
    F: std::future::Future<Output = ()> + 'static,
{
    state.loading.set(true);
    state.error.set(None);
    spawn_local(async move {
        f.await;
    });
}
