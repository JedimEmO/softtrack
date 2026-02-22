use async_trait::async_trait;

use crate::models::{Baseline, NewBaseline, PipelineId};

use super::RepoError;

#[async_trait]
pub trait BaselineRepo: Send + Sync {
    async fn set(&self, baseline: &NewBaseline) -> Result<Baseline, RepoError>;
    async fn get_by_pipeline(&self, pipeline_id: PipelineId) -> Result<Option<Baseline>, RepoError>;
    async fn delete(&self, pipeline_id: PipelineId) -> Result<(), RepoError>;
}
