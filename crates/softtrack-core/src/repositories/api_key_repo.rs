use async_trait::async_trait;

use crate::models::{ApiKey, ApiKeyId, NewApiKey, ProjectId};

use super::RepoError;

#[async_trait]
pub trait ApiKeyRepo: Send + Sync {
    async fn create(&self, key: &NewApiKey) -> Result<ApiKey, RepoError>;
    async fn get_by_id(&self, id: ApiKeyId) -> Result<ApiKey, RepoError>;
    async fn list_by_project(&self, project_id: ProjectId) -> Result<Vec<ApiKey>, RepoError>;
    async fn get_by_prefix(&self, prefix: &str) -> Result<Vec<ApiKey>, RepoError>;
    async fn revoke(&self, id: ApiKeyId) -> Result<(), RepoError>;
    async fn update_last_used(&self, id: ApiKeyId) -> Result<(), RepoError>;
}
