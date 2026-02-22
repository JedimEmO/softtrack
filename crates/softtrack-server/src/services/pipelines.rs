use std::sync::Arc;

use ras_auth_core::AuthenticatedUser;
use ras_rest_core::{RestError, RestResponse, RestResult};
use ras_rest_macro::rest_service;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use softtrack_core::models::{NewPipeline, Pipeline, UpdatePipeline};
use softtrack_core::repositories::{Pagination, RepoError};

use crate::app::AppState;
use super::check_project_access;

// --- Request/Response types ---

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct CreatePipelineRequest {
    pub slug: String,
    pub name: String,
    pub description: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct UpdatePipelineRequest {
    pub name: Option<String>,
    pub description: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct PipelineListResponse {
    pub pipelines: Vec<Pipeline>,
}

// --- Service definition ---

rest_service!({
    service_name: PipelineApi,
    base_path: "/api",
    endpoints: [
        POST WITH_PERMISSIONS(["pipeline:create"]) projects/{slug: String}/pipelines(CreatePipelineRequest) -> Pipeline,
        GET WITH_PERMISSIONS(["pipeline:read"]) projects/{slug: String}/pipelines() -> PipelineListResponse,
        GET WITH_PERMISSIONS(["pipeline:read"]) projects/{slug: String}/pipelines/{pipeline_slug: String}() -> Pipeline,
        PUT WITH_PERMISSIONS(["pipeline:write"]) projects/{slug: String}/pipelines/{pipeline_slug: String}(UpdatePipelineRequest) -> Pipeline,
        DELETE WITH_PERMISSIONS(["pipeline:delete"]) projects/{slug: String}/pipelines/{pipeline_slug: String}() -> (),
    ]
});

// --- Implementation ---

pub struct PipelineServiceImpl {
    state: Arc<AppState>,
}

impl PipelineServiceImpl {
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
impl PipelineApiTrait for PipelineServiceImpl {
    async fn post_projects_by_slug_pipelines(
        &self,
        user: &AuthenticatedUser,
        slug: String,
        req: CreatePipelineRequest,
    ) -> RestResult<Pipeline> {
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
            .create(&NewPipeline {
                project_id: project.id,
                slug: req.slug,
                name: req.name,
                description: req.description,
            })
            .await
            .map_err(map_repo_error)?;

        Ok(RestResponse::created(pipeline))
    }

    async fn get_projects_by_slug_pipelines(
        &self,
        user: &AuthenticatedUser,
        slug: String,
    ) -> RestResult<PipelineListResponse> {
        let project = self
            .state
            .project_repo
            .get_by_slug(&slug)
            .await
            .map_err(map_repo_error)?;

        check_project_access(&self.state, user, project.id).await?;

        let pipelines = self
            .state
            .pipeline_repo
            .list_by_project(project.id, &Pagination::default())
            .await
            .map_err(map_repo_error)?;

        Ok(RestResponse::ok(PipelineListResponse { pipelines }))
    }

    async fn get_projects_by_slug_pipelines_by_pipeline_slug(
        &self,
        user: &AuthenticatedUser,
        slug: String,
        pipeline_slug: String,
    ) -> RestResult<Pipeline> {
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
            .get_by_slug(project.id, &pipeline_slug)
            .await
            .map_err(map_repo_error)?;

        Ok(RestResponse::ok(pipeline))
    }

    async fn put_projects_by_slug_pipelines_by_pipeline_slug(
        &self,
        user: &AuthenticatedUser,
        slug: String,
        pipeline_slug: String,
        req: UpdatePipelineRequest,
    ) -> RestResult<Pipeline> {
        let project = self
            .state
            .project_repo
            .get_by_slug(&slug)
            .await
            .map_err(map_repo_error)?;

        check_project_access(&self.state, user, project.id).await?;

        let existing = self
            .state
            .pipeline_repo
            .get_by_slug(project.id, &pipeline_slug)
            .await
            .map_err(map_repo_error)?;

        let pipeline = self
            .state
            .pipeline_repo
            .update(
                existing.id,
                &UpdatePipeline {
                    name: req.name,
                    description: req.description,
                },
            )
            .await
            .map_err(map_repo_error)?;

        Ok(RestResponse::ok(pipeline))
    }

    async fn delete_projects_by_slug_pipelines_by_pipeline_slug(
        &self,
        user: &AuthenticatedUser,
        slug: String,
        pipeline_slug: String,
    ) -> RestResult<()> {
        let project = self
            .state
            .project_repo
            .get_by_slug(&slug)
            .await
            .map_err(map_repo_error)?;

        check_project_access(&self.state, user, project.id).await?;

        let existing = self
            .state
            .pipeline_repo
            .get_by_slug(project.id, &pipeline_slug)
            .await
            .map_err(map_repo_error)?;

        self.state
            .pipeline_repo
            .delete(existing.id)
            .await
            .map_err(map_repo_error)?;

        Ok(RestResponse::no_content())
    }
}
