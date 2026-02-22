use async_trait::async_trait;

use crate::models::{NewProject, Project, ProjectId, UpdateProject};

use super::{Pagination, RepoError};

#[async_trait]
pub trait ProjectRepo: Send + Sync {
    async fn create(&self, project: &NewProject) -> Result<Project, RepoError>;
    async fn get_by_id(&self, id: ProjectId) -> Result<Project, RepoError>;
    async fn get_by_slug(&self, slug: &str) -> Result<Project, RepoError>;
    async fn list(&self, pagination: &Pagination) -> Result<Vec<Project>, RepoError>;
    async fn update(&self, id: ProjectId, update: &UpdateProject) -> Result<Project, RepoError>;
    async fn delete(&self, id: ProjectId) -> Result<(), RepoError>;
}
