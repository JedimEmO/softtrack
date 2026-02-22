use std::sync::Arc;

use axum::Router;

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
        .auth_provider(auth)
        .build();

    Router::new()
        .merge(project_router)
        .merge(pipeline_router)
        .merge(run_router)
        .merge(metric_router)
        .merge(screenshot_router)
        .merge(analysis_router)
        .merge(auth_router)
        .merge(api_key_router)
}
