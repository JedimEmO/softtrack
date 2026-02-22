use async_trait::async_trait;

use crate::models::{NewScreenshot, RunId, Screenshot, ScreenshotId};

use super::RepoError;

#[async_trait]
pub trait ScreenshotRepo: Send + Sync {
    async fn create(&self, screenshot: &NewScreenshot) -> Result<Screenshot, RepoError>;
    async fn get_by_id(&self, id: ScreenshotId) -> Result<Screenshot, RepoError>;
    async fn list_by_run(&self, run_id: RunId) -> Result<Vec<Screenshot>, RepoError>;
    async fn find_matching(
        &self,
        run_id: RunId,
        name: &str,
        workflow: Option<&str>,
    ) -> Result<Option<Screenshot>, RepoError>;
}
