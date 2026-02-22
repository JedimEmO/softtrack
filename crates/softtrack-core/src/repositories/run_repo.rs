use async_trait::async_trait;
use chrono::{DateTime, Utc};

use crate::models::{NewRun, PipelineId, Run, RunFilter, RunId, RunStatus};

use super::RepoError;

#[async_trait]
pub trait RunRepo: Send + Sync {
    async fn create(&self, run: &NewRun) -> Result<Run, RepoError>;
    async fn get_by_id(&self, id: RunId) -> Result<Run, RepoError>;
    async fn list_by_pipeline(
        &self,
        pipeline_id: PipelineId,
        filter: &RunFilter,
    ) -> Result<Vec<Run>, RepoError>;
    async fn update_status(
        &self,
        id: RunId,
        status: RunStatus,
        finished_at: Option<DateTime<Utc>>,
    ) -> Result<(), RepoError>;
    async fn get_by_commit(
        &self,
        pipeline_id: PipelineId,
        sha: &str,
    ) -> Result<Vec<Run>, RepoError>;
}
