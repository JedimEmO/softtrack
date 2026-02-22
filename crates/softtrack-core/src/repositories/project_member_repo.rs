use async_trait::async_trait;

use crate::models::{NewProjectMember, ProjectId, ProjectMember, ProjectRole, UserId};

use super::RepoError;

#[async_trait]
pub trait ProjectMemberRepo: Send + Sync {
    async fn add_member(&self, member: &NewProjectMember) -> Result<ProjectMember, RepoError>;
    async fn get_member(
        &self,
        project_id: ProjectId,
        user_id: UserId,
    ) -> Result<Option<ProjectMember>, RepoError>;
    async fn list_by_project(
        &self,
        project_id: ProjectId,
    ) -> Result<Vec<ProjectMember>, RepoError>;
    async fn update_role(
        &self,
        project_id: ProjectId,
        user_id: UserId,
        role: ProjectRole,
    ) -> Result<(), RepoError>;
    async fn remove_member(
        &self,
        project_id: ProjectId,
        user_id: UserId,
    ) -> Result<(), RepoError>;
    async fn list_by_user(&self, user_id: UserId) -> Result<Vec<ProjectMember>, RepoError>;
}
