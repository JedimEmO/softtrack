use std::sync::Arc;

use ras_auth_core::AuthenticatedUser;
use ras_rest_core::{RestError, RestResponse, RestResult};
use ras_rest_macro::rest_service;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use softtrack_core::models::{
    Metric, MetricComparison, MetricType, MetricUnit, NewMetric, RunId,
};
use softtrack_core::repositories::RepoError;

use crate::app::AppState;
use super::{check_project_access, resolve_project_for_pipeline, resolve_project_for_run};

// --- Request/Response types ---

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct SubmitMetricEntry {
    pub name: String,
    pub metric_type: MetricType,
    pub value: f64,
    pub unit: MetricUnit,
    pub context: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct SubmitMetricsRequest {
    pub metrics: Vec<SubmitMetricEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct MetricListResponse {
    pub metrics: Vec<Metric>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct MetricComparisonResponse {
    pub comparisons: Vec<MetricComparison>,
}

// --- Service definition ---

rest_service!({
    service_name: MetricApi,
    base_path: "/api",
    endpoints: [
        POST WITH_PERMISSIONS(["metric:write"]) runs/{run_id: String}/metrics(SubmitMetricsRequest) -> MetricListResponse,
        GET WITH_PERMISSIONS(["metric:read"]) runs/{run_id: String}/metrics() -> MetricListResponse,
        GET WITH_PERMISSIONS(["metric:read"]) pipelines/{pipeline_id: String}/metrics/history ? name: String & limit: Option<u32> () -> MetricListResponse,
        GET WITH_PERMISSIONS(["metric:read"]) compare/runs/{run_a: String}/{run_b: String}/metrics() -> MetricComparisonResponse,
    ]
});

// --- Implementation ---

pub struct MetricServiceImpl {
    state: Arc<AppState>,
}

impl MetricServiceImpl {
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
impl MetricApiTrait for MetricServiceImpl {
    async fn post_runs_by_run_id_metrics(
        &self,
        user: &AuthenticatedUser,
        run_id: String,
        req: SubmitMetricsRequest,
    ) -> RestResult<MetricListResponse> {
        let run_uuid: RunId = parse_uuid(&run_id)?.into();

        // Verify run exists
        self.state
            .run_repo
            .get_by_id(run_uuid)
            .await
            .map_err(map_repo_error)?;

        let project_id = resolve_project_for_run(&self.state, run_uuid).await?;
        check_project_access(&self.state, user, project_id).await?;

        let new_metrics: Vec<NewMetric> = req
            .metrics
            .into_iter()
            .map(|m| NewMetric {
                run_id: run_uuid,
                name: m.name,
                metric_type: m.metric_type,
                value: m.value,
                unit: m.unit,
                context: m.context,
            })
            .collect();

        let metrics = self
            .state
            .metric_repo
            .create_batch(&new_metrics)
            .await
            .map_err(map_repo_error)?;

        Ok(RestResponse::created(MetricListResponse { metrics }))
    }

    async fn get_runs_by_run_id_metrics(
        &self,
        user: &AuthenticatedUser,
        run_id: String,
    ) -> RestResult<MetricListResponse> {
        let run_uuid: RunId = parse_uuid(&run_id)?.into();

        let project_id = resolve_project_for_run(&self.state, run_uuid).await?;
        check_project_access(&self.state, user, project_id).await?;

        let metrics = self
            .state
            .metric_repo
            .list_by_run(run_uuid)
            .await
            .map_err(map_repo_error)?;

        Ok(RestResponse::ok(MetricListResponse { metrics }))
    }

    async fn get_pipelines_by_pipeline_id_metrics_history(
        &self,
        user: &AuthenticatedUser,
        pipeline_id: String,
        name: String,
        limit: Option<u32>,
    ) -> RestResult<MetricListResponse> {
        let pipeline_uuid = parse_uuid(&pipeline_id)?.into();
        let limit = limit.unwrap_or(50);

        let project_id = resolve_project_for_pipeline(&self.state, pipeline_uuid).await?;
        check_project_access(&self.state, user, project_id).await?;

        let metrics = self
            .state
            .metric_repo
            .get_history(pipeline_uuid, &name, limit)
            .await
            .map_err(map_repo_error)?;

        Ok(RestResponse::ok(MetricListResponse { metrics }))
    }

    async fn get_compare_runs_by_run_a_by_run_b_metrics(
        &self,
        user: &AuthenticatedUser,
        run_a: String,
        run_b: String,
    ) -> RestResult<MetricComparisonResponse> {
        let run_a_uuid: RunId = parse_uuid(&run_a)?.into();
        let run_b_uuid: RunId = parse_uuid(&run_b)?.into();

        // Check membership for run_a's project (both runs should belong to same project)
        let project_id = resolve_project_for_run(&self.state, run_a_uuid).await?;
        check_project_access(&self.state, user, project_id).await?;

        let comparisons = self
            .state
            .metric_repo
            .compare_runs(run_a_uuid, run_b_uuid)
            .await
            .map_err(map_repo_error)?;

        Ok(RestResponse::ok(MetricComparisonResponse { comparisons }))
    }
}
