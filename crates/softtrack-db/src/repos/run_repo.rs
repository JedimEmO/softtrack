use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::{PgPool, Row};

use softtrack_core::models::{NewRun, PipelineId, Run, RunFilter, RunId, RunStatus};
use softtrack_core::repositories::{RepoError, RunRepo};

use super::project_repo::map_sqlx_error;

pub struct PgRunRepo {
    pool: PgPool,
}

impl PgRunRepo {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

fn row_to_run(row: sqlx::postgres::PgRow) -> Result<Run, RepoError> {
    let status_str: String = row.try_get("status").map_err(|e| RepoError::Internal(e.to_string()))?;
    let status = RunStatus::from_str(&status_str)
        .ok_or_else(|| RepoError::Internal(format!("invalid run status: {}", status_str)))?;

    Ok(Run {
        id: RunId(row.try_get("id").map_err(|e| RepoError::Internal(e.to_string()))?),
        pipeline_id: PipelineId(row.try_get("pipeline_id").map_err(|e| RepoError::Internal(e.to_string()))?),
        commit_sha: row.try_get("commit_sha").map_err(|e| RepoError::Internal(e.to_string()))?,
        branch: row.try_get("branch").map_err(|e| RepoError::Internal(e.to_string()))?,
        status,
        started_at: row.try_get("started_at").map_err(|e| RepoError::Internal(e.to_string()))?,
        finished_at: row.try_get("finished_at").map_err(|e| RepoError::Internal(e.to_string()))?,
        metadata: row.try_get("metadata").map_err(|e| RepoError::Internal(e.to_string()))?,
        created_at: row.try_get("created_at").map_err(|e| RepoError::Internal(e.to_string()))?,
    })
}

#[async_trait]
impl RunRepo for PgRunRepo {
    async fn create(&self, run: &NewRun) -> Result<Run, RepoError> {
        let id = uuid::Uuid::new_v4();
        let now = Utc::now();
        let row = sqlx::query(
            "INSERT INTO runs (id, pipeline_id, commit_sha, branch, status, started_at, metadata)
             VALUES ($1, $2, $3, $4, $5, $6, $7)
             RETURNING id, pipeline_id, commit_sha, branch, status, started_at, finished_at, metadata, created_at",
        )
        .bind(id)
        .bind(run.pipeline_id.0)
        .bind(&run.commit_sha)
        .bind(&run.branch)
        .bind(RunStatus::InProgress.as_str())
        .bind(now)
        .bind(&run.metadata)
        .fetch_one(&self.pool)
        .await
        .map_err(map_sqlx_error)?;

        row_to_run(row)
    }

    async fn get_by_id(&self, id: RunId) -> Result<Run, RepoError> {
        let row = sqlx::query(
            "SELECT id, pipeline_id, commit_sha, branch, status, started_at, finished_at, metadata, created_at
             FROM runs WHERE id = $1",
        )
        .bind(id.0)
        .fetch_one(&self.pool)
        .await
        .map_err(map_sqlx_error)?;

        row_to_run(row)
    }

    async fn list_by_pipeline(
        &self,
        pipeline_id: PipelineId,
        filter: &RunFilter,
    ) -> Result<Vec<Run>, RepoError> {
        let limit = filter.limit.unwrap_or(50) as i64;
        let offset = filter.offset.unwrap_or(0) as i64;
        let status = filter.status.map(|s| s.as_str().to_string());

        let rows = sqlx::query(
            "SELECT id, pipeline_id, commit_sha, branch, status, started_at, finished_at, metadata, created_at
             FROM runs
             WHERE pipeline_id = $1
               AND ($2::TEXT IS NULL OR branch = $2)
               AND ($3::TEXT IS NULL OR status = $3)
             ORDER BY created_at DESC
             LIMIT $4 OFFSET $5",
        )
        .bind(pipeline_id.0)
        .bind(filter.branch.as_deref())
        .bind(status.as_deref())
        .bind(limit)
        .bind(offset)
        .fetch_all(&self.pool)
        .await
        .map_err(map_sqlx_error)?;

        rows.into_iter().map(row_to_run).collect()
    }

    async fn update_status(
        &self,
        id: RunId,
        status: RunStatus,
        finished_at: Option<DateTime<Utc>>,
    ) -> Result<(), RepoError> {
        let result = sqlx::query("UPDATE runs SET status = $2, finished_at = $3 WHERE id = $1")
            .bind(id.0)
            .bind(status.as_str())
            .bind(finished_at)
            .execute(&self.pool)
            .await
            .map_err(map_sqlx_error)?;

        if result.rows_affected() == 0 {
            return Err(RepoError::NotFound);
        }
        Ok(())
    }

    async fn get_by_commit(
        &self,
        pipeline_id: PipelineId,
        sha: &str,
    ) -> Result<Vec<Run>, RepoError> {
        let rows = sqlx::query(
            "SELECT id, pipeline_id, commit_sha, branch, status, started_at, finished_at, metadata, created_at
             FROM runs
             WHERE pipeline_id = $1 AND commit_sha = $2
             ORDER BY created_at DESC",
        )
        .bind(pipeline_id.0)
        .bind(sha)
        .fetch_all(&self.pool)
        .await
        .map_err(map_sqlx_error)?;

        rows.into_iter().map(row_to_run).collect()
    }
}
