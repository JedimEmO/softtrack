use async_trait::async_trait;

use crate::models::{Analysis, AnalysisComparison, NewAnalysis, PipelineId, RunId};

use super::RepoError;

#[async_trait]
pub trait AnalysisRepo: Send + Sync {
    async fn create_batch(&self, analyses: &[NewAnalysis]) -> Result<Vec<Analysis>, RepoError>;
    async fn list_by_run(&self, run_id: RunId) -> Result<Vec<Analysis>, RepoError>;
    async fn get_history(
        &self,
        pipeline_id: PipelineId,
        name: &str,
        limit: u32,
    ) -> Result<Vec<Analysis>, RepoError>;
    async fn compare_runs(
        &self,
        run_a: RunId,
        run_b: RunId,
    ) -> Result<Vec<AnalysisComparison>, RepoError>;
}
