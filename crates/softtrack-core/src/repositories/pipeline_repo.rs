use async_trait::async_trait;

use crate::models::{NewPipeline, Pipeline, PipelineId, ProjectId, UpdatePipeline};

use super::{Pagination, RepoError};

#[async_trait]
pub trait PipelineRepo: Send + Sync {
    async fn create(&self, pipeline: &NewPipeline) -> Result<Pipeline, RepoError>;
    async fn get_by_id(&self, id: PipelineId) -> Result<Pipeline, RepoError>;
    async fn get_by_slug(&self, project_id: ProjectId, slug: &str) -> Result<Pipeline, RepoError>;
    async fn list_by_project(
        &self,
        project_id: ProjectId,
        pagination: &Pagination,
    ) -> Result<Vec<Pipeline>, RepoError>;
    async fn update(
        &self,
        id: PipelineId,
        update: &UpdatePipeline,
    ) -> Result<Pipeline, RepoError>;
    async fn delete(&self, id: PipelineId) -> Result<(), RepoError>;
}
