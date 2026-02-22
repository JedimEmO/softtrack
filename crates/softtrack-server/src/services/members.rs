use std::sync::Arc;

use ras_auth_core::AuthenticatedUser;
use ras_rest_core::{RestError, RestResponse, RestResult};
use ras_rest_macro::rest_service;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use softtrack_core::models::{NewProjectMember, ProjectRole, UserId};
use softtrack_core::repositories::RepoError;

use crate::app::AppState;
use super::check_project_access;

// --- Request/Response types ---

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct AddMemberRequest {
    pub email: String,
    pub role: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct UpdateMemberRequest {
    pub role: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct MemberResponse {
    pub user_id: String,
    pub email: String,
    pub display_name: String,
    pub role: String,
    pub added_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct MemberListResponse {
    pub members: Vec<MemberResponse>,
}

// --- Service definition ---

rest_service!({
    service_name: MemberApi,
    base_path: "/api",
    endpoints: [
        POST WITH_PERMISSIONS(["member:write"]) projects/{slug: String}/members(AddMemberRequest) -> MemberResponse,
        GET  WITH_PERMISSIONS(["member:read"])  projects/{slug: String}/members() -> MemberListResponse,
        PUT  WITH_PERMISSIONS(["member:write"]) projects/{slug: String}/members/{user_id: String}(UpdateMemberRequest) -> MemberResponse,
        DELETE WITH_PERMISSIONS(["member:write"]) projects/{slug: String}/members/{user_id: String}() -> (),
    ]
});

fn map_repo_error(e: RepoError) -> RestError {
    match e {
        RepoError::NotFound => RestError::not_found("not found"),
        RepoError::Conflict(msg) => RestError::conflict(&msg),
        RepoError::Internal(msg) => RestError::internal_server_error(&msg),
    }
}

// --- Implementation ---

pub struct MemberServiceImpl {
    state: Arc<AppState>,
}

impl MemberServiceImpl {
    pub fn new(state: Arc<AppState>) -> Self {
        Self { state }
    }
}

#[async_trait::async_trait]
impl MemberApiTrait for MemberServiceImpl {
    async fn post_projects_by_slug_members(
        &self,
        user: &AuthenticatedUser,
        slug: String,
        req: AddMemberRequest,
    ) -> RestResult<MemberResponse> {
        let project = self
            .state
            .project_repo
            .get_by_slug(&slug)
            .await
            .map_err(map_repo_error)?;

        check_project_access(&self.state, user, project.id).await?;

        let role = ProjectRole::from_str(&req.role)
            .ok_or_else(|| RestError::bad_request("invalid role; must be admin, member, or viewer"))?;

        let target_user = self
            .state
            .user_repo
            .get_by_email(&req.email)
            .await
            .map_err(|e| RestError::internal_server_error(&e.to_string()))?
            .ok_or_else(|| RestError::not_found("user with that email not found"))?;

        let member = self
            .state
            .project_member_repo
            .add_member(&NewProjectMember {
                project_id: project.id,
                user_id: target_user.id,
                role,
            })
            .await
            .map_err(map_repo_error)?;

        Ok(RestResponse::created(MemberResponse {
            user_id: target_user.id.0.to_string(),
            email: target_user.email,
            display_name: target_user.display_name,
            role: member.role.as_str().to_string(),
            added_at: member.added_at.to_rfc3339(),
        }))
    }

    async fn get_projects_by_slug_members(
        &self,
        user: &AuthenticatedUser,
        slug: String,
    ) -> RestResult<MemberListResponse> {
        let project = self
            .state
            .project_repo
            .get_by_slug(&slug)
            .await
            .map_err(map_repo_error)?;

        check_project_access(&self.state, user, project.id).await?;

        let members = self
            .state
            .project_member_repo
            .list_by_project(project.id)
            .await
            .map_err(map_repo_error)?;

        let mut responses = Vec::with_capacity(members.len());
        for m in members {
            if let Ok(u) = self.state.user_repo.get_by_id(m.user_id).await {
                responses.push(MemberResponse {
                    user_id: m.user_id.0.to_string(),
                    email: u.email,
                    display_name: u.display_name,
                    role: m.role.as_str().to_string(),
                    added_at: m.added_at.to_rfc3339(),
                });
            }
        }

        Ok(RestResponse::ok(MemberListResponse { members: responses }))
    }

    async fn put_projects_by_slug_members_by_user_id(
        &self,
        user: &AuthenticatedUser,
        slug: String,
        user_id: String,
        req: UpdateMemberRequest,
    ) -> RestResult<MemberResponse> {
        let project = self
            .state
            .project_repo
            .get_by_slug(&slug)
            .await
            .map_err(map_repo_error)?;

        check_project_access(&self.state, user, project.id).await?;

        let role = ProjectRole::from_str(&req.role)
            .ok_or_else(|| RestError::bad_request("invalid role; must be admin, member, or viewer"))?;

        let target_user_id: UserId = uuid::Uuid::parse_str(&user_id)
            .map_err(|_| RestError::bad_request("invalid user ID"))?
            .into();

        self.state
            .project_member_repo
            .update_role(project.id, target_user_id, role)
            .await
            .map_err(map_repo_error)?;

        let target_user = self
            .state
            .user_repo
            .get_by_id(target_user_id)
            .await
            .map_err(map_repo_error)?;

        let member = self
            .state
            .project_member_repo
            .get_member(project.id, target_user_id)
            .await
            .map_err(map_repo_error)?
            .ok_or_else(|| RestError::not_found("member not found"))?;

        Ok(RestResponse::ok(MemberResponse {
            user_id: target_user.id.0.to_string(),
            email: target_user.email,
            display_name: target_user.display_name,
            role: member.role.as_str().to_string(),
            added_at: member.added_at.to_rfc3339(),
        }))
    }

    async fn delete_projects_by_slug_members_by_user_id(
        &self,
        user: &AuthenticatedUser,
        slug: String,
        user_id: String,
    ) -> RestResult<()> {
        let project = self
            .state
            .project_repo
            .get_by_slug(&slug)
            .await
            .map_err(map_repo_error)?;

        check_project_access(&self.state, user, project.id).await?;

        let target_user_id: UserId = uuid::Uuid::parse_str(&user_id)
            .map_err(|_| RestError::bad_request("invalid user ID"))?
            .into();

        self.state
            .project_member_repo
            .remove_member(project.id, target_user_id)
            .await
            .map_err(map_repo_error)?;

        Ok(RestResponse::no_content())
    }
}
