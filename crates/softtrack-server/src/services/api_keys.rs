use std::sync::Arc;

use ras_auth_core::AuthenticatedUser;
use ras_rest_core::{RestError, RestResponse, RestResult};
use ras_rest_macro::rest_service;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use softtrack_core::models::{ApiKeyCreatedResponse, ApiKeyId, ApiKeyResponse, NewApiKey, ProjectId, UserId};
use softtrack_core::repositories::RepoError;

use crate::app::AppState;
use crate::auth::api_keys;
use super::check_project_access;

// --- Request/Response types ---

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct CreateApiKeyRequest {
    pub name: String,
    pub expires_in_days: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ApiKeyListResponse {
    pub api_keys: Vec<ApiKeyResponse>,
}

// --- Service definition ---

rest_service!({
    service_name: ApiKeyApi,
    base_path: "/api",
    endpoints: [
        POST WITH_PERMISSIONS(["api_key:manage"]) projects/{project_id: String}/api_keys(CreateApiKeyRequest) -> ApiKeyCreatedResponse,
        GET WITH_PERMISSIONS(["api_key:manage"]) projects/{project_id: String}/api_keys() -> ApiKeyListResponse,
        DELETE WITH_PERMISSIONS(["api_key:manage"]) projects/{project_id: String}/api_keys/{key_id: String}() -> (),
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

pub struct ApiKeyServiceImpl {
    state: Arc<AppState>,
}

impl ApiKeyServiceImpl {
    pub fn new(state: Arc<AppState>) -> Self {
        Self { state }
    }
}

#[async_trait::async_trait]
impl ApiKeyApiTrait for ApiKeyServiceImpl {
    async fn post_projects_by_project_id_api_keys(
        &self,
        user: &AuthenticatedUser,
        project_id: String,
        req: CreateApiKeyRequest,
    ) -> RestResult<ApiKeyCreatedResponse> {
        let project_uuid: ProjectId = uuid::Uuid::parse_str(&project_id)
            .map_err(|_| RestError::bad_request("invalid project ID"))?
            .into();

        // Verify project exists
        self.state
            .project_repo
            .get_by_id(project_uuid)
            .await
            .map_err(map_repo_error)?;

        check_project_access(&self.state, user, project_uuid).await?;

        // Generate the API key
        let (raw_key, key_hash, key_prefix) =
            api_keys::generate_api_key()
                .map_err(|e| RestError::internal_server_error(&e))?;

        let expires_at = req.expires_in_days.map(|days| {
            chrono::Utc::now() + chrono::Duration::days(days as i64)
        });

        let created_by: UserId = uuid::Uuid::parse_str(&user.user_id)
            .map_err(|_| RestError::internal_server_error("invalid user ID in auth context"))?
            .into();

        let new_key = NewApiKey {
            project_id: project_uuid,
            name: req.name.clone(),
            key_hash,
            key_prefix: key_prefix.clone(),
            created_by,
            expires_at,
        };

        let api_key = self
            .state
            .api_key_repo
            .create(&new_key)
            .await
            .map_err(map_repo_error)?;

        Ok(RestResponse::created(ApiKeyCreatedResponse {
            id: api_key.id,
            raw_key,
            key_prefix,
            name: req.name,
        }))
    }

    async fn get_projects_by_project_id_api_keys(
        &self,
        user: &AuthenticatedUser,
        project_id: String,
    ) -> RestResult<ApiKeyListResponse> {
        let project_uuid: ProjectId = uuid::Uuid::parse_str(&project_id)
            .map_err(|_| RestError::bad_request("invalid project ID"))?
            .into();

        check_project_access(&self.state, user, project_uuid).await?;

        let keys = self
            .state
            .api_key_repo
            .list_by_project(project_uuid)
            .await
            .map_err(map_repo_error)?;

        let responses: Vec<ApiKeyResponse> = keys
            .into_iter()
            .map(|k| ApiKeyResponse {
                id: k.id,
                project_id: k.project_id,
                name: k.name,
                key_prefix: k.key_prefix,
                created_at: k.created_at,
                last_used_at: k.last_used_at,
                expires_at: k.expires_at,
                revoked: k.revoked,
            })
            .collect();

        Ok(RestResponse::ok(ApiKeyListResponse { api_keys: responses }))
    }

    async fn delete_projects_by_project_id_api_keys_by_key_id(
        &self,
        user: &AuthenticatedUser,
        project_id: String,
        key_id: String,
    ) -> RestResult<()> {
        let project_uuid: ProjectId = uuid::Uuid::parse_str(&project_id)
            .map_err(|_| RestError::bad_request("invalid project ID"))?
            .into();

        check_project_access(&self.state, user, project_uuid).await?;

        let key_uuid: ApiKeyId = uuid::Uuid::parse_str(&key_id)
            .map_err(|_| RestError::bad_request("invalid key ID"))?
            .into();

        self.state
            .api_key_repo
            .revoke(key_uuid)
            .await
            .map_err(map_repo_error)?;

        Ok(RestResponse::no_content())
    }
}
