use std::sync::Arc;

use ras_auth_core::AuthenticatedUser;
use ras_rest_core::{RestError, RestResponse, RestResult};
use ras_rest_macro::rest_service;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use softtrack_core::models::{NewProject, NewProjectMember, Project, ProjectRole, UpdateProject};
use softtrack_core::repositories::RepoError;

use crate::app::AppState;
use super::check_project_access;

// --- Request/Response types ---

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct CreateProjectRequest {
    pub slug: String,
    pub name: String,
    pub description: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct UpdateProjectRequest {
    pub name: Option<String>,
    pub description: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ProjectListResponse {
    pub projects: Vec<Project>,
}

// --- Service definition ---

rest_service!({
    service_name: ProjectApi,
    base_path: "/api",
    endpoints: [
        POST WITH_PERMISSIONS(["project:create"]) projects(CreateProjectRequest) -> Project,
        GET WITH_PERMISSIONS(["project:read"]) projects() -> ProjectListResponse,
        GET WITH_PERMISSIONS(["project:read"]) projects/{slug: String}() -> Project,
        PUT WITH_PERMISSIONS(["project:write"]) projects/{slug: String}(UpdateProjectRequest) -> Project,
        DELETE WITH_PERMISSIONS(["project:delete"]) projects/{slug: String}() -> (),
    ]
});

// --- Implementation ---

pub struct ProjectServiceImpl {
    state: Arc<AppState>,
}

impl ProjectServiceImpl {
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
impl ProjectApiTrait for ProjectServiceImpl {
    async fn post_projects(&self, user: &AuthenticatedUser, req: CreateProjectRequest) -> RestResult<Project> {
        let project = self
            .state
            .project_repo
            .create(&NewProject {
                slug: req.slug,
                name: req.name,
                description: req.description,
            })
            .await
            .map_err(map_repo_error)?;

        // Auto-add creator as Admin member
        if let Ok(user_id) = uuid::Uuid::parse_str(&user.user_id) {
            let _ = self
                .state
                .project_member_repo
                .add_member(&NewProjectMember {
                    project_id: project.id,
                    user_id: user_id.into(),
                    role: ProjectRole::Admin,
                })
                .await;
        }

        Ok(RestResponse::created(project))
    }

    async fn get_projects(&self, user: &AuthenticatedUser) -> RestResult<ProjectListResponse> {
        let user_id: softtrack_core::models::UserId = uuid::Uuid::parse_str(&user.user_id)
            .map_err(|_| RestError::internal_server_error("invalid user ID"))?
            .into();

        let memberships = self
            .state
            .project_member_repo
            .list_by_user(user_id)
            .await
            .map_err(map_repo_error)?;

        let mut projects = Vec::with_capacity(memberships.len());
        for membership in memberships {
            match self.state.project_repo.get_by_id(membership.project_id).await {
                Ok(project) => projects.push(project),
                Err(RepoError::NotFound) => continue, // stale membership
                Err(e) => return Err(map_repo_error(e)),
            }
        }

        Ok(RestResponse::ok(ProjectListResponse { projects }))
    }

    async fn get_projects_by_slug(&self, user: &AuthenticatedUser, slug: String) -> RestResult<Project> {
        let project = self
            .state
            .project_repo
            .get_by_slug(&slug)
            .await
            .map_err(map_repo_error)?;

        check_project_access(&self.state, user, project.id).await?;

        Ok(RestResponse::ok(project))
    }

    async fn put_projects_by_slug(
        &self,
        user: &AuthenticatedUser,
        slug: String,
        req: UpdateProjectRequest,
    ) -> RestResult<Project> {
        let existing = self
            .state
            .project_repo
            .get_by_slug(&slug)
            .await
            .map_err(map_repo_error)?;

        check_project_access(&self.state, user, existing.id).await?;

        let project = self
            .state
            .project_repo
            .update(
                existing.id,
                &UpdateProject {
                    name: req.name,
                    description: req.description,
                },
            )
            .await
            .map_err(map_repo_error)?;

        Ok(RestResponse::ok(project))
    }

    async fn delete_projects_by_slug(&self, user: &AuthenticatedUser, slug: String) -> RestResult<()> {
        let existing = self
            .state
            .project_repo
            .get_by_slug(&slug)
            .await
            .map_err(map_repo_error)?;

        check_project_access(&self.state, user, existing.id).await?;

        self.state
            .project_repo
            .delete(existing.id)
            .await
            .map_err(map_repo_error)?;

        Ok(RestResponse::no_content())
    }
}
