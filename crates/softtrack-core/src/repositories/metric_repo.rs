use async_trait::async_trait;

use crate::models::{Metric, MetricComparison, NewMetric, PipelineId, RunId};

use super::RepoError;

#[async_trait]
pub trait MetricRepo: Send + Sync {
    async fn create_batch(&self, metrics: &[NewMetric]) -> Result<Vec<Metric>, RepoError>;
    async fn list_by_run(&self, run_id: RunId) -> Result<Vec<Metric>, RepoError>;
    async fn get_history(
        &self,
        pipeline_id: PipelineId,
        metric_name: &str,
        limit: u32,
    ) -> Result<Vec<Metric>, RepoError>;
    async fn compare_runs(
        &self,
        run_a: RunId,
        run_b: RunId,
    ) -> Result<Vec<MetricComparison>, RepoError>;
}
