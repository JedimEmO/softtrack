use std::sync::Arc;

use axum::extract::{Path, Query, State};
use axum::response::Response;
use axum::Router;
use http::StatusCode;

use ras_identity_local::LocalUserProvider;
use ras_identity_session::SessionService;
use softtrack_core::repositories::*;
use softtrack_core::storage::BlobStorage;
use softtrack_diff::pixel_diff::DiffService;

use crate::auth::SoftTrackAuthProvider;
use crate::config::AppConfig;

pub struct AppState {
    pub project_repo: Arc<dyn ProjectRepo>,
    pub pipeline_repo: Arc<dyn PipelineRepo>,
    pub run_repo: Arc<dyn RunRepo>,
    pub metric_repo: Arc<dyn MetricRepo>,
    pub screenshot_repo: Arc<dyn ScreenshotRepo>,
    pub analysis_repo: Arc<dyn AnalysisRepo>,
    pub baseline_repo: Arc<dyn BaselineRepo>,
    pub user_repo: Arc<dyn UserRepo>,
    pub api_key_repo: Arc<dyn ApiKeyRepo>,
    pub project_member_repo: Arc<dyn ProjectMemberRepo>,
    pub blob_storage: Arc<dyn BlobStorage>,
    pub diff_service: Arc<DiffService>,
    pub local_provider: Option<Arc<LocalUserProvider>>,
    pub session_service: Option<Arc<SessionService>>,
    pub config: AppConfig,
}

pub fn build_router(state: Arc<AppState>) -> Router {
    use crate::services;

    let auth = SoftTrackAuthProvider::new(
        state.user_repo.clone(),
        state.api_key_repo.clone(),
        &state.config,
    );

    let project_service = services::projects::ProjectServiceImpl::new(state.clone());
    let pipeline_service = services::pipelines::PipelineServiceImpl::new(state.clone());
    let run_service = services::runs::RunServiceImpl::new(state.clone());
    let metric_service = services::metrics::MetricServiceImpl::new(state.clone());
    let screenshot_service = services::screenshots::ScreenshotServiceImpl::new(state.clone());
    let analysis_service = services::analyses::AnalysisServiceImpl::new(state.clone());
    let auth_service = services::auth::AuthServiceImpl::new(state.clone());
    let api_key_service = services::api_keys::ApiKeyServiceImpl::new(state.clone());
    let member_service = services::members::MemberServiceImpl::new(state.clone());

    let project_router = services::projects::ProjectApiBuilder::new(project_service)
        .auth_provider(auth.clone())
        .build();
    let pipeline_router = services::pipelines::PipelineApiBuilder::new(pipeline_service)
        .auth_provider(auth.clone())
        .build();
    let run_router = services::runs::RunApiBuilder::new(run_service)
        .auth_provider(auth.clone())
        .build();
    let metric_router = services::metrics::MetricApiBuilder::new(metric_service)
        .auth_provider(auth.clone())
        .build();
    let screenshot_router =
        services::screenshots::ScreenshotFileServiceBuilder::new(screenshot_service)
            .auth_provider(auth.clone())
            .build();
    let analysis_router = services::analyses::AnalysisApiBuilder::new(analysis_service)
        .auth_provider(auth.clone())
        .build();
    let auth_router = services::auth::AuthApiBuilder::new(auth_service)
        .auth_provider(auth.clone())
        .build();
    let api_key_router = services::api_keys::ApiKeyApiBuilder::new(api_key_service)
        .auth_provider(auth.clone())
        .build();
    let member_router = services::members::MemberApiBuilder::new(member_service)
        .auth_provider(auth)
        .build();

    let ras_router = Router::new()
        .merge(project_router)
        .merge(pipeline_router)
        .merge(run_router)
        .merge(metric_router)
        .merge(screenshot_router)
        .merge(analysis_router)
        .merge(auth_router)
        .merge(api_key_router)
        .merge(member_router);

    // Stateful routes for screenshot viewing via query-param auth (for <img> tags)
    let view_router = Router::new()
        .route(
            "/api/screenshots/{id}/view",
            axum::routing::get(screenshot_view_handler),
        )
        .route(
            "/api/screenshots/{id_a}/{id_b}/diff",
            axum::routing::get(screenshot_diff_handler),
        )
        .with_state(state);

    view_router.merge(ras_router)
}

#[derive(serde::Deserialize)]
struct TokenQuery {
    token: String,
}

/// Serves screenshot images with auth via `?token=` query parameter.
/// This allows `<img src="...">` tags to load authenticated images.
async fn screenshot_view_handler(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Query(query): Query<TokenQuery>,
) -> Response {
    use crate::auth::provider::decode_jwt;

    // Validate the JWT from query param
    let claims = match decode_jwt(&query.token, &state.config.jwt_secret) {
        Ok(c) => c,
        Err(_) => {
            return Response::builder()
                .status(StatusCode::UNAUTHORIZED)
                .body(axum::body::Body::empty())
                .unwrap();
        }
    };

    let user_id = match uuid::Uuid::parse_str(&claims.sub) {
        Ok(id) => id,
        Err(_) => {
            return Response::builder()
                .status(StatusCode::UNAUTHORIZED)
                .body(axum::body::Body::empty())
                .unwrap();
        }
    };

    // Verify user exists
    if state.user_repo.get_by_id(user_id.into()).await.is_err() {
        return Response::builder()
            .status(StatusCode::UNAUTHORIZED)
            .body(axum::body::Body::empty())
            .unwrap();
    }

    // Load screenshot
    let screenshot_uuid = match uuid::Uuid::parse_str(&id) {
        Ok(id) => id,
        Err(_) => {
            return Response::builder()
                .status(StatusCode::NOT_FOUND)
                .body(axum::body::Body::empty())
                .unwrap();
        }
    };

    let screenshot = match state.screenshot_repo.get_by_id(screenshot_uuid.into()).await {
        Ok(s) => s,
        Err(_) => {
            return Response::builder()
                .status(StatusCode::NOT_FOUND)
                .body(axum::body::Body::empty())
                .unwrap();
        }
    };

    // Load image data from blob storage
    let data = match state.blob_storage.get(&screenshot.storage_key).await {
        Ok(d) => d,
        Err(_) => {
            return Response::builder()
                .status(StatusCode::INTERNAL_SERVER_ERROR)
                .body(axum::body::Body::empty())
                .unwrap();
        }
    };

    Response::builder()
        .status(StatusCode::OK)
        .header("content-type", screenshot.format.content_type())
        .header("cache-control", "private, max-age=3600")
        .body(axum::body::Body::from(data))
        .unwrap()
}

#[derive(serde::Deserialize)]
struct DiffPath {
    id_a: String,
    id_b: String,
}

/// Serves a pixel-diff PNG comparing two screenshots, with auth via `?token=` query parameter.
async fn screenshot_diff_handler(
    State(state): State<Arc<AppState>>,
    Path(path): Path<DiffPath>,
    Query(query): Query<TokenQuery>,
) -> Response {
    use crate::auth::provider::decode_jwt;

    // Validate the JWT from query param
    let claims = match decode_jwt(&query.token, &state.config.jwt_secret) {
        Ok(c) => c,
        Err(_) => {
            return Response::builder()
                .status(StatusCode::UNAUTHORIZED)
                .body(axum::body::Body::empty())
                .unwrap();
        }
    };

    let user_id = match uuid::Uuid::parse_str(&claims.sub) {
        Ok(id) => id,
        Err(_) => {
            return Response::builder()
                .status(StatusCode::UNAUTHORIZED)
                .body(axum::body::Body::empty())
                .unwrap();
        }
    };

    // Verify user exists
    if state.user_repo.get_by_id(user_id.into()).await.is_err() {
        return Response::builder()
            .status(StatusCode::UNAUTHORIZED)
            .body(axum::body::Body::empty())
            .unwrap();
    }

    // Parse screenshot IDs
    let uuid_a = match uuid::Uuid::parse_str(&path.id_a) {
        Ok(id) => id,
        Err(_) => {
            return Response::builder()
                .status(StatusCode::NOT_FOUND)
                .body(axum::body::Body::empty())
                .unwrap();
        }
    };
    let uuid_b = match uuid::Uuid::parse_str(&path.id_b) {
        Ok(id) => id,
        Err(_) => {
            return Response::builder()
                .status(StatusCode::NOT_FOUND)
                .body(axum::body::Body::empty())
                .unwrap();
        }
    };

    // Load both screenshots
    let screenshot_a = match state.screenshot_repo.get_by_id(uuid_a.into()).await {
        Ok(s) => s,
        Err(_) => {
            return Response::builder()
                .status(StatusCode::NOT_FOUND)
                .body(axum::body::Body::empty())
                .unwrap();
        }
    };
    let screenshot_b = match state.screenshot_repo.get_by_id(uuid_b.into()).await {
        Ok(s) => s,
        Err(_) => {
            return Response::builder()
                .status(StatusCode::NOT_FOUND)
                .body(axum::body::Body::empty())
                .unwrap();
        }
    };

    // Compute the diff
    let diff_result = match state.diff_service.compare(&screenshot_a, &screenshot_b).await {
        Ok(r) => r,
        Err(softtrack_diff::pixel_diff::DiffError::DimensionMismatch(..)) => {
            return Response::builder()
                .status(StatusCode::UNPROCESSABLE_ENTITY)
                .body(axum::body::Body::empty())
                .unwrap();
        }
        Err(_) => {
            return Response::builder()
                .status(StatusCode::INTERNAL_SERVER_ERROR)
                .body(axum::body::Body::empty())
                .unwrap();
        }
    };

    Response::builder()
        .status(StatusCode::OK)
        .header("content-type", "image/png")
        .header("cache-control", "private, max-age=3600")
        .header("x-diff-change-percentage", format!("{:.2}", diff_result.change_percentage))
        .header("x-diff-changed-pixels", diff_result.changed_pixels.to_string())
        .header("x-diff-total-pixels", diff_result.total_pixels.to_string())
        .body(axum::body::Body::from(diff_result.diff_image))
        .unwrap()
}
