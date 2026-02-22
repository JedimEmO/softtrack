use async_trait::async_trait;
use sqlx::{PgPool, Row};

use softtrack_core::models::{ApiKey, ApiKeyId, NewApiKey, ProjectId, UserId};
use softtrack_core::repositories::{ApiKeyRepo, RepoError};

use super::project_repo::map_sqlx_error;

pub struct PgApiKeyRepo {
    pool: PgPool,
}

impl PgApiKeyRepo {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

fn row_to_api_key(row: sqlx::postgres::PgRow) -> Result<ApiKey, RepoError> {
    Ok(ApiKey {
        id: ApiKeyId(
            row.try_get("id")
                .map_err(|e| RepoError::Internal(e.to_string()))?,
        ),
        project_id: ProjectId(
            row.try_get("project_id")
                .map_err(|e| RepoError::Internal(e.to_string()))?,
        ),
        name: row
            .try_get("name")
            .map_err(|e| RepoError::Internal(e.to_string()))?,
        key_hash: row
            .try_get("key_hash")
            .map_err(|e| RepoError::Internal(e.to_string()))?,
        key_prefix: row
            .try_get("key_prefix")
            .map_err(|e| RepoError::Internal(e.to_string()))?,
        created_by: UserId(
            row.try_get("created_by")
                .map_err(|e| RepoError::Internal(e.to_string()))?,
        ),
        created_at: row
            .try_get("created_at")
            .map_err(|e| RepoError::Internal(e.to_string()))?,
        last_used_at: row
            .try_get("last_used_at")
            .map_err(|e| RepoError::Internal(e.to_string()))?,
        expires_at: row
            .try_get("expires_at")
            .map_err(|e| RepoError::Internal(e.to_string()))?,
        revoked: row
            .try_get("revoked")
            .map_err(|e| RepoError::Internal(e.to_string()))?,
    })
}

#[async_trait]
impl ApiKeyRepo for PgApiKeyRepo {
    async fn create(&self, key: &NewApiKey) -> Result<ApiKey, RepoError> {
        let id = uuid::Uuid::new_v4();
        let row = sqlx::query(
            "INSERT INTO api_keys (id, project_id, name, key_hash, key_prefix, created_by, expires_at)
             VALUES ($1, $2, $3, $4, $5, $6, $7)
             RETURNING id, project_id, name, key_hash, key_prefix, created_by, created_at, last_used_at, expires_at, revoked",
        )
        .bind(id)
        .bind(key.project_id.0)
        .bind(&key.name)
        .bind(&key.key_hash)
        .bind(&key.key_prefix)
        .bind(key.created_by.0)
        .bind(key.expires_at)
        .fetch_one(&self.pool)
        .await
        .map_err(map_sqlx_error)?;

        row_to_api_key(row)
    }

    async fn get_by_id(&self, id: ApiKeyId) -> Result<ApiKey, RepoError> {
        let row = sqlx::query(
            "SELECT id, project_id, name, key_hash, key_prefix, created_by, created_at, last_used_at, expires_at, revoked
             FROM api_keys WHERE id = $1",
        )
        .bind(id.0)
        .fetch_one(&self.pool)
        .await
        .map_err(map_sqlx_error)?;

        row_to_api_key(row)
    }

    async fn list_by_project(&self, project_id: ProjectId) -> Result<Vec<ApiKey>, RepoError> {
        let rows = sqlx::query(
            "SELECT id, project_id, name, key_hash, key_prefix, created_by, created_at, last_used_at, expires_at, revoked
             FROM api_keys WHERE project_id = $1 ORDER BY created_at DESC",
        )
        .bind(project_id.0)
        .fetch_all(&self.pool)
        .await
        .map_err(map_sqlx_error)?;

        rows.into_iter().map(row_to_api_key).collect()
    }

    async fn get_by_prefix(&self, prefix: &str) -> Result<Vec<ApiKey>, RepoError> {
        let rows = sqlx::query(
            "SELECT id, project_id, name, key_hash, key_prefix, created_by, created_at, last_used_at, expires_at, revoked
             FROM api_keys WHERE key_prefix = $1 AND revoked = FALSE",
        )
        .bind(prefix)
        .fetch_all(&self.pool)
        .await
        .map_err(map_sqlx_error)?;

        rows.into_iter().map(row_to_api_key).collect()
    }

    async fn revoke(&self, id: ApiKeyId) -> Result<(), RepoError> {
        let result = sqlx::query("UPDATE api_keys SET revoked = TRUE WHERE id = $1")
            .bind(id.0)
            .execute(&self.pool)
            .await
            .map_err(map_sqlx_error)?;

        if result.rows_affected() == 0 {
            return Err(RepoError::NotFound);
        }
        Ok(())
    }

    async fn update_last_used(&self, id: ApiKeyId) -> Result<(), RepoError> {
        let result = sqlx::query("UPDATE api_keys SET last_used_at = now() WHERE id = $1")
            .bind(id.0)
            .execute(&self.pool)
            .await
            .map_err(map_sqlx_error)?;

        if result.rows_affected() == 0 {
            return Err(RepoError::NotFound);
        }
        Ok(())
    }
}
