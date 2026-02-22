use std::sync::Arc;

use chrono::Utc;
use ras_auth_core::AuthenticatedUser;
use ras_rest_core::{RestError, RestResponse, RestResult};
use ras_rest_macro::rest_service;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use softtrack_core::models::{NewRun, Run, RunFilter, RunStatus};
use softtrack_core::repositories::RepoError;

use crate::app::AppState;
use super::check_project_access;

// --- Request/Response types ---

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct CreateRunRequest {
    pub commit_sha: String,
    pub branch: String,
    pub metadata: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct UpdateRunRequest {
    pub status: RunStatus,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct RunListResponse {
    pub runs: Vec<Run>,
}

// --- Service definition ---

rest_service!({
    service_name: RunApi,
    base_path: "/api",
    endpoints: [
        POST WITH_PERMISSIONS(["run:create"]) projects/{slug: String}/pipelines/{pipeline: String}/runs(CreateRunRequest) -> Run,
        GET WITH_PERMISSIONS(["run:read"]) projects/{slug: String}/pipelines/{pipeline: String}/runs() -> RunListResponse,
        GET WITH_PERMISSIONS(["run:read"]) projects/{slug: String}/pipelines/{pipeline: String}/runs/{run_id: String}() -> Run,
        PATCH WITH_PERMISSIONS(["run:create"]) projects/{slug: String}/pipelines/{pipeline: String}/runs/{run_id: String}(UpdateRunRequest) -> Run,
    ]
});

// --- Implementation ---

pub struct RunServiceImpl {
    state: Arc<AppState>,
}

impl RunServiceImpl {
    pub fn new(state: Arc<AppState>) -> Self {
        Self { state }
    }
}

fn map_repo_error(e: RepoError) -> RestError {
    match e {
        RepoError::NotFound => RestError::not_found("not found"),
        RepoError::Conflict(msg) => RestError::conflict(&msg),
        RepoError::Internal(msg) => RestError::internal_server_error(&msg),
    }
}

#[async_trait::async_trait]
impl RunApiTrait for RunServiceImpl {
    async fn post_projects_by_slug_pipelines_by_pipeline_runs(
        &self,
        user: &AuthenticatedUser,
        slug: String,
        pipeline: String,
        req: CreateRunRequest,
    ) -> RestResult<Run> {
        let project = self
            .state
            .project_repo
            .get_by_slug(&slug)
            .await
            .map_err(map_repo_error)?;

        check_project_access(&self.state, user, project.id).await?;

        let pipeline = self
            .state
            .pipeline_repo
            .get_by_slug(project.id, &pipeline)
            .await
            .map_err(map_repo_error)?;

        let run = self
            .state
            .run_repo
            .create(&NewRun {
                pipeline_id: pipeline.id,
                commit_sha: req.commit_sha,
                branch: req.branch,
                metadata: req.metadata,
            })
            .await
            .map_err(map_repo_error)?;

        Ok(RestResponse::created(run))
    }

    async fn get_projects_by_slug_pipelines_by_pipeline_runs(
        &self,
        user: &AuthenticatedUser,
        slug: String,
        pipeline: String,
    ) -> RestResult<RunListResponse> {
        let project = self
            .state
            .project_repo
            .get_by_slug(&slug)
            .await
            .map_err(map_repo_error)?;

        check_project_access(&self.state, user, project.id).await?;

        let pipeline = self
            .state
            .pipeline_repo
            .get_by_slug(project.id, &pipeline)
            .await
            .map_err(map_repo_error)?;

        let runs = self
            .state
            .run_repo
            .list_by_pipeline(pipeline.id, &RunFilter::default())
            .await
            .map_err(map_repo_error)?;

        Ok(RestResponse::ok(RunListResponse { runs }))
    }

    async fn get_projects_by_slug_pipelines_by_pipeline_runs_by_run_id(
        &self,
        user: &AuthenticatedUser,
        slug: String,
        _pipeline: String,
        run_id: String,
    ) -> RestResult<Run> {
        let project = self
            .state
            .project_repo
            .get_by_slug(&slug)
            .await
            .map_err(map_repo_error)?;

        check_project_access(&self.state, user, project.id).await?;

        let run_uuid = uuid::Uuid::parse_str(&run_id)
            .map_err(|_| RestError::bad_request("invalid run ID"))?;

        let run = self
            .state
            .run_repo
            .get_by_id(run_uuid.into())
            .await
            .map_err(map_repo_error)?;

        Ok(RestResponse::ok(run))
    }

    async fn patch_projects_by_slug_pipelines_by_pipeline_runs_by_run_id(
        &self,
        user: &AuthenticatedUser,
        slug: String,
        _pipeline: String,
        run_id: String,
        req: UpdateRunRequest,
    ) -> RestResult<Run> {
        let project = self
            .state
            .project_repo
            .get_by_slug(&slug)
            .await
            .map_err(map_repo_error)?;

        check_project_access(&self.state, user, project.id).await?;

        let run_uuid = uuid::Uuid::parse_str(&run_id)
            .map_err(|_| RestError::bad_request("invalid run ID"))?;

        let finished_at = match req.status {
            RunStatus::Completed | RunStatus::Failed => Some(Utc::now()),
            RunStatus::InProgress => None,
        };

        self.state
            .run_repo
            .update_status(run_uuid.into(), req.status, finished_at)
            .await
            .map_err(map_repo_error)?;

        let run = self
            .state
            .run_repo
            .get_by_id(run_uuid.into())
            .await
            .map_err(map_repo_error)?;

        Ok(RestResponse::ok(run))
    }
}
