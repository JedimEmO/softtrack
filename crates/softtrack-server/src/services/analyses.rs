use std::sync::Arc;

use ras_auth_core::AuthenticatedUser;
use ras_rest_core::{RestError, RestResponse, RestResult};
use ras_rest_macro::rest_service;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use softtrack_core::models::{Analysis, AnalysisComparison, NewAnalysis, RunId, ScreenshotId};
use softtrack_core::repositories::RepoError;

use crate::app::AppState;
use super::{check_project_access, resolve_project_for_pipeline, resolve_project_for_run};

// --- Request/Response types ---

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct SubmitAnalysisEntry {
    pub name: String,
    pub body: String,
    pub source_model: Option<String>,
    pub metadata: Option<serde_json::Value>,
    pub screenshot_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct SubmitAnalysesRequest {
    pub analyses: Vec<SubmitAnalysisEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct AnalysisListResponse {
    pub analyses: Vec<Analysis>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct AnalysisComparisonResponse {
    pub comparisons: Vec<AnalysisComparison>,
}

// --- Service definition ---

rest_service!({
    service_name: AnalysisApi,
    base_path: "/api",
    endpoints: [
        POST WITH_PERMISSIONS(["analysis:write"]) runs/{run_id: String}/analyses(SubmitAnalysesRequest) -> AnalysisListResponse,
        GET WITH_PERMISSIONS(["analysis:read"]) runs/{run_id: String}/analyses() -> AnalysisListResponse,
        GET WITH_PERMISSIONS(["analysis:read"]) pipelines/{pipeline_id: String}/analyses/history ? name: String & limit: Option<u32> () -> AnalysisListResponse,
        GET WITH_PERMISSIONS(["analysis:read"]) compare/runs/{run_a: String}/{run_b: String}/analyses() -> AnalysisComparisonResponse,
    ]
});

// --- Implementation ---

pub struct AnalysisServiceImpl {
    state: Arc<AppState>,
}

impl AnalysisServiceImpl {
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

fn parse_uuid(s: &str) -> Result<uuid::Uuid, RestError> {
    uuid::Uuid::parse_str(s).map_err(|_| RestError::bad_request("invalid UUID"))
}

#[async_trait::async_trait]
impl AnalysisApiTrait for AnalysisServiceImpl {
    async fn post_runs_by_run_id_analyses(
        &self,
        user: &AuthenticatedUser,
        run_id: String,
        req: SubmitAnalysesRequest,
    ) -> RestResult<AnalysisListResponse> {
        let run_uuid: RunId = parse_uuid(&run_id)?.into();

        // Verify run exists
        self.state
            .run_repo
            .get_by_id(run_uuid)
            .await
            .map_err(map_repo_error)?;

        let project_id = resolve_project_for_run(&self.state, run_uuid).await?;
        check_project_access(&self.state, user, project_id).await?;

        // Parse and validate screenshot_ids
        let mut new_analyses = Vec::with_capacity(req.analyses.len());
        for a in req.analyses {
            let screenshot_id = match a.screenshot_id {
                Some(ref sid) => {
                    let screenshot_uuid: ScreenshotId = parse_uuid(sid)?.into();
                    // Verify screenshot belongs to this run
                    let screenshot = self
                        .state
                        .screenshot_repo
                        .get_by_id(screenshot_uuid)
                        .await
                        .map_err(|_| {
                            RestError::bad_request("screenshot not found")
                        })?;
                    if screenshot.run_id != run_uuid {
                        return Err(RestError::bad_request(
                            "screenshot does not belong to this run",
                        ));
                    }
                    Some(screenshot_uuid)
                }
                None => None,
            };

            new_analyses.push(NewAnalysis {
                run_id: run_uuid,
                screenshot_id,
                name: a.name,
                body: a.body,
                source_model: a.source_model,
                metadata: a.metadata,
            });
        }

        let analyses = self
            .state
            .analysis_repo
            .create_batch(&new_analyses)
            .await
            .map_err(map_repo_error)?;

        Ok(RestResponse::created(AnalysisListResponse { analyses }))
    }

    async fn get_runs_by_run_id_analyses(
        &self,
        user: &AuthenticatedUser,
        run_id: String,
    ) -> RestResult<AnalysisListResponse> {
        let run_uuid: RunId = parse_uuid(&run_id)?.into();

        let project_id = resolve_project_for_run(&self.state, run_uuid).await?;
        check_project_access(&self.state, user, project_id).await?;

        let analyses = self
            .state
            .analysis_repo
            .list_by_run(run_uuid)
            .await
            .map_err(map_repo_error)?;

        Ok(RestResponse::ok(AnalysisListResponse { analyses }))
    }

    async fn get_pipelines_by_pipeline_id_analyses_history(
        &self,
        user: &AuthenticatedUser,
        pipeline_id: String,
        name: String,
        limit: Option<u32>,
    ) -> RestResult<AnalysisListResponse> {
        let pipeline_uuid = parse_uuid(&pipeline_id)?.into();
        let limit = limit.unwrap_or(50);

        let project_id = resolve_project_for_pipeline(&self.state, pipeline_uuid).await?;
        check_project_access(&self.state, user, project_id).await?;

        let analyses = self
            .state
            .analysis_repo
            .get_history(pipeline_uuid, &name, limit)
            .await
            .map_err(map_repo_error)?;

        Ok(RestResponse::ok(AnalysisListResponse { analyses }))
    }

    async fn get_compare_runs_by_run_a_by_run_b_analyses(
        &self,
        user: &AuthenticatedUser,
        run_a: String,
        run_b: String,
    ) -> RestResult<AnalysisComparisonResponse> {
        let run_a_uuid: RunId = parse_uuid(&run_a)?.into();
        let run_b_uuid: RunId = parse_uuid(&run_b)?.into();

        let project_id = resolve_project_for_run(&self.state, run_a_uuid).await?;
        check_project_access(&self.state, user, project_id).await?;

        let comparisons = self
            .state
            .analysis_repo
            .compare_runs(run_a_uuid, run_b_uuid)
            .await
            .map_err(map_repo_error)?;

        Ok(RestResponse::ok(AnalysisComparisonResponse { comparisons }))
    }
}
