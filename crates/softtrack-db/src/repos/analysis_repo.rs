use async_trait::async_trait;
use sqlx::{PgPool, Row};

use softtrack_core::models::{
    Analysis, AnalysisComparison, AnalysisId, NewAnalysis, PipelineId, RunId, ScreenshotId,
};
use softtrack_core::repositories::{AnalysisRepo, RepoError};

use super::project_repo::map_sqlx_error;

pub struct PgAnalysisRepo {
    pool: PgPool,
}

impl PgAnalysisRepo {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

fn row_to_analysis(row: sqlx::postgres::PgRow) -> Result<Analysis, RepoError> {
    let screenshot_uuid: Option<uuid::Uuid> = row
        .try_get("screenshot_id")
        .map_err(|e| RepoError::Internal(e.to_string()))?;

    Ok(Analysis {
        id: AnalysisId(
            row.try_get("id")
                .map_err(|e| RepoError::Internal(e.to_string()))?,
        ),
        run_id: RunId(
            row.try_get("run_id")
                .map_err(|e| RepoError::Internal(e.to_string()))?,
        ),
        screenshot_id: screenshot_uuid.map(ScreenshotId),
        name: row
            .try_get("name")
            .map_err(|e| RepoError::Internal(e.to_string()))?,
        body: row
            .try_get("body")
            .map_err(|e| RepoError::Internal(e.to_string()))?,
        source_model: row
            .try_get("source_model")
            .map_err(|e| RepoError::Internal(e.to_string()))?,
        metadata: row
            .try_get("metadata")
            .map_err(|e| RepoError::Internal(e.to_string()))?,
        created_at: row
            .try_get("created_at")
            .map_err(|e| RepoError::Internal(e.to_string()))?,
    })
}

#[async_trait]
impl AnalysisRepo for PgAnalysisRepo {
    async fn create_batch(&self, analyses: &[NewAnalysis]) -> Result<Vec<Analysis>, RepoError> {
        let mut created = Vec::with_capacity(analyses.len());

        for a in analyses {
            let id = uuid::Uuid::new_v4();
            let row = sqlx::query(
                "INSERT INTO analyses (id, run_id, screenshot_id, name, body, source_model, metadata)
                 VALUES ($1, $2, $3, $4, $5, $6, $7)
                 RETURNING id, run_id, screenshot_id, name, body, source_model, metadata, created_at",
            )
            .bind(id)
            .bind(a.run_id.0)
            .bind(a.screenshot_id.map(|s| s.0))
            .bind(&a.name)
            .bind(&a.body)
            .bind(&a.source_model)
            .bind(&a.metadata)
            .fetch_one(&self.pool)
            .await
            .map_err(map_sqlx_error)?;

            created.push(row_to_analysis(row)?);
        }

        Ok(created)
    }

    async fn list_by_run(&self, run_id: RunId) -> Result<Vec<Analysis>, RepoError> {
        let rows = sqlx::query(
            "SELECT id, run_id, screenshot_id, name, body, source_model, metadata, created_at
             FROM analyses WHERE run_id = $1 ORDER BY created_at",
        )
        .bind(run_id.0)
        .fetch_all(&self.pool)
        .await
        .map_err(map_sqlx_error)?;

        rows.into_iter().map(row_to_analysis).collect()
    }

    async fn get_history(
        &self,
        pipeline_id: PipelineId,
        name: &str,
        limit: u32,
    ) -> Result<Vec<Analysis>, RepoError> {
        let rows = sqlx::query(
            "SELECT a.id, a.run_id, a.screenshot_id, a.name, a.body, a.source_model, a.metadata, a.created_at
             FROM analyses a
             JOIN runs r ON a.run_id = r.id
             WHERE r.pipeline_id = $1 AND a.name = $2
             ORDER BY a.created_at DESC
             LIMIT $3",
        )
        .bind(pipeline_id.0)
        .bind(name)
        .bind(limit as i64)
        .fetch_all(&self.pool)
        .await
        .map_err(map_sqlx_error)?;

        rows.into_iter().map(row_to_analysis).collect()
    }

    async fn compare_runs(
        &self,
        run_a: RunId,
        run_b: RunId,
    ) -> Result<Vec<AnalysisComparison>, RepoError> {
        let rows = sqlx::query(
            "SELECT
                a.name AS analysis_name,
                a.body AS body_a,
                b.body AS body_b,
                a.source_model AS source_model_a,
                b.source_model AS source_model_b
             FROM analyses a
             JOIN analyses b ON a.name = b.name
             WHERE a.run_id = $1 AND b.run_id = $2
             ORDER BY a.name",
        )
        .bind(run_a.0)
        .bind(run_b.0)
        .fetch_all(&self.pool)
        .await
        .map_err(map_sqlx_error)?;

        let mut comparisons = Vec::new();
        for row in rows {
            comparisons.push(AnalysisComparison {
                analysis_name: row
                    .try_get("analysis_name")
                    .map_err(|e| RepoError::Internal(e.to_string()))?,
                body_a: row
                    .try_get("body_a")
                    .map_err(|e| RepoError::Internal(e.to_string()))?,
                body_b: row
                    .try_get("body_b")
                    .map_err(|e| RepoError::Internal(e.to_string()))?,
                source_model_a: row
                    .try_get("source_model_a")
                    .map_err(|e| RepoError::Internal(e.to_string()))?,
                source_model_b: row
                    .try_get("source_model_b")
                    .map_err(|e| RepoError::Internal(e.to_string()))?,
            });
        }

        Ok(comparisons)
    }
}
