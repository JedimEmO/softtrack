use async_trait::async_trait;
use sqlx::{PgPool, Row};

use softtrack_core::models::{Baseline, BaselineId, NewBaseline, PipelineId, RunId, UserId};
use softtrack_core::repositories::{BaselineRepo, RepoError};

use super::project_repo::map_sqlx_error;

pub struct PgBaselineRepo {
    pool: PgPool,
}

impl PgBaselineRepo {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

fn row_to_baseline(row: sqlx::postgres::PgRow) -> Result<Baseline, RepoError> {
    Ok(Baseline {
        id: BaselineId(
            row.try_get("id")
                .map_err(|e| RepoError::Internal(e.to_string()))?,
        ),
        pipeline_id: PipelineId(
            row.try_get("pipeline_id")
                .map_err(|e| RepoError::Internal(e.to_string()))?,
        ),
        run_id: RunId(
            row.try_get("run_id")
                .map_err(|e| RepoError::Internal(e.to_string()))?,
        ),
        set_by: UserId(
            row.try_get("set_by")
                .map_err(|e| RepoError::Internal(e.to_string()))?,
        ),
        created_at: row
            .try_get("created_at")
            .map_err(|e| RepoError::Internal(e.to_string()))?,
        note: row
            .try_get("note")
            .map_err(|e| RepoError::Internal(e.to_string()))?,
    })
}

#[async_trait]
impl BaselineRepo for PgBaselineRepo {
    async fn set(&self, baseline: &NewBaseline) -> Result<Baseline, RepoError> {
        let id = uuid::Uuid::new_v4();
        let row = sqlx::query(
            "INSERT INTO baselines (id, pipeline_id, run_id, set_by, note)
             VALUES ($1, $2, $3, $4, $5)
             ON CONFLICT (pipeline_id) DO UPDATE
             SET run_id = EXCLUDED.run_id,
                 set_by = EXCLUDED.set_by,
                 note = EXCLUDED.note,
                 created_at = now(),
                 id = EXCLUDED.id
             RETURNING id, pipeline_id, run_id, set_by, created_at, note",
        )
        .bind(id)
        .bind(baseline.pipeline_id.0)
        .bind(baseline.run_id.0)
        .bind(baseline.set_by.0)
        .bind(&baseline.note)
        .fetch_one(&self.pool)
        .await
        .map_err(map_sqlx_error)?;

        row_to_baseline(row)
    }

    async fn get_by_pipeline(
        &self,
        pipeline_id: PipelineId,
    ) -> Result<Option<Baseline>, RepoError> {
        let row = sqlx::query(
            "SELECT id, pipeline_id, run_id, set_by, created_at, note
             FROM baselines WHERE pipeline_id = $1",
        )
        .bind(pipeline_id.0)
        .fetch_optional(&self.pool)
        .await
        .map_err(map_sqlx_error)?;

        match row {
            Some(r) => Ok(Some(row_to_baseline(r)?)),
            None => Ok(None),
        }
    }

    async fn delete(&self, pipeline_id: PipelineId) -> Result<(), RepoError> {
        sqlx::query("DELETE FROM baselines WHERE pipeline_id = $1")
            .bind(pipeline_id.0)
            .execute(&self.pool)
            .await
            .map_err(map_sqlx_error)?;
        Ok(())
    }
}
