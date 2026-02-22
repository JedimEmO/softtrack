use async_trait::async_trait;
use sqlx::{PgPool, Row};

use softtrack_core::models::{ImageFormat, NewScreenshot, RunId, Screenshot, ScreenshotId};
use softtrack_core::repositories::{RepoError, ScreenshotRepo};

use super::project_repo::map_sqlx_error;

pub struct PgScreenshotRepo {
    pool: PgPool,
}

impl PgScreenshotRepo {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

fn row_to_screenshot(row: sqlx::postgres::PgRow) -> Result<Screenshot, RepoError> {
    let format_str: String = row
        .try_get("format")
        .map_err(|e| RepoError::Internal(e.to_string()))?;

    Ok(Screenshot {
        id: ScreenshotId(
            row.try_get("id")
                .map_err(|e| RepoError::Internal(e.to_string()))?,
        ),
        run_id: RunId(
            row.try_get("run_id")
                .map_err(|e| RepoError::Internal(e.to_string()))?,
        ),
        name: row
            .try_get("name")
            .map_err(|e| RepoError::Internal(e.to_string()))?,
        workflow: row
            .try_get("workflow")
            .map_err(|e| RepoError::Internal(e.to_string()))?,
        storage_key: row
            .try_get("storage_key")
            .map_err(|e| RepoError::Internal(e.to_string()))?,
        content_hash: row
            .try_get("content_hash")
            .map_err(|e| RepoError::Internal(e.to_string()))?,
        width: row
            .try_get::<i32, _>("width")
            .map_err(|e| RepoError::Internal(e.to_string()))? as u32,
        height: row
            .try_get::<i32, _>("height")
            .map_err(|e| RepoError::Internal(e.to_string()))? as u32,
        format: ImageFormat::from_str(&format_str)
            .ok_or_else(|| RepoError::Internal(format!("invalid image format: {format_str}")))?,
        file_size: row
            .try_get::<i64, _>("file_size")
            .map_err(|e| RepoError::Internal(e.to_string()))? as u64,
        captured_at: row
            .try_get("captured_at")
            .map_err(|e| RepoError::Internal(e.to_string()))?,
    })
}

#[async_trait]
impl ScreenshotRepo for PgScreenshotRepo {
    async fn create(&self, screenshot: &NewScreenshot) -> Result<Screenshot, RepoError> {
        let id = uuid::Uuid::new_v4();
        let row = sqlx::query(
            "INSERT INTO screenshots (id, run_id, name, workflow, storage_key, content_hash, width, height, format, file_size)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
             RETURNING id, run_id, name, workflow, storage_key, content_hash, width, height, format, file_size, captured_at",
        )
        .bind(id)
        .bind(screenshot.run_id.0)
        .bind(&screenshot.name)
        .bind(&screenshot.workflow)
        .bind(&screenshot.storage_key)
        .bind(&screenshot.content_hash)
        .bind(screenshot.width as i32)
        .bind(screenshot.height as i32)
        .bind(screenshot.format.as_str())
        .bind(screenshot.file_size as i64)
        .fetch_one(&self.pool)
        .await
        .map_err(map_sqlx_error)?;

        row_to_screenshot(row)
    }

    async fn get_by_id(&self, id: ScreenshotId) -> Result<Screenshot, RepoError> {
        let row = sqlx::query(
            "SELECT id, run_id, name, workflow, storage_key, content_hash, width, height, format, file_size, captured_at
             FROM screenshots WHERE id = $1",
        )
        .bind(id.0)
        .fetch_one(&self.pool)
        .await
        .map_err(map_sqlx_error)?;

        row_to_screenshot(row)
    }

    async fn list_by_run(&self, run_id: RunId) -> Result<Vec<Screenshot>, RepoError> {
        let rows = sqlx::query(
            "SELECT id, run_id, name, workflow, storage_key, content_hash, width, height, format, file_size, captured_at
             FROM screenshots WHERE run_id = $1 ORDER BY captured_at",
        )
        .bind(run_id.0)
        .fetch_all(&self.pool)
        .await
        .map_err(map_sqlx_error)?;

        rows.into_iter().map(row_to_screenshot).collect()
    }

    async fn find_matching(
        &self,
        run_id: RunId,
        name: &str,
        workflow: Option<&str>,
    ) -> Result<Option<Screenshot>, RepoError> {
        let row = sqlx::query(
            "SELECT id, run_id, name, workflow, storage_key, content_hash, width, height, format, file_size, captured_at
             FROM screenshots
             WHERE run_id = $1 AND name = $2 AND ($3::TEXT IS NULL AND workflow IS NULL OR workflow = $3)",
        )
        .bind(run_id.0)
        .bind(name)
        .bind(workflow)
        .fetch_optional(&self.pool)
        .await
        .map_err(map_sqlx_error)?;

        match row {
            Some(r) => Ok(Some(row_to_screenshot(r)?)),
            None => Ok(None),
        }
    }
}
