use async_trait::async_trait;
use sqlx::{PgPool, Row};

use softtrack_core::models::{
    Metric, MetricComparison, MetricId, MetricType, MetricUnit, NewMetric, PipelineId, RunId,
};
use softtrack_core::repositories::{MetricRepo, RepoError};

use super::project_repo::map_sqlx_error;

pub struct PgMetricRepo {
    pool: PgPool,
}

impl PgMetricRepo {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

fn row_to_metric(row: sqlx::postgres::PgRow) -> Result<Metric, RepoError> {
    let metric_type_str: String = row
        .try_get("metric_type")
        .map_err(|e| RepoError::Internal(e.to_string()))?;
    let unit_str: String = row
        .try_get("unit")
        .map_err(|e| RepoError::Internal(e.to_string()))?;

    Ok(Metric {
        id: MetricId(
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
        metric_type: MetricType::from_str(&metric_type_str)
            .ok_or_else(|| RepoError::Internal(format!("invalid metric type: {metric_type_str}")))?,
        value: row
            .try_get("value")
            .map_err(|e| RepoError::Internal(e.to_string()))?,
        unit: MetricUnit::from_str(&unit_str)
            .ok_or_else(|| RepoError::Internal(format!("invalid metric unit: {unit_str}")))?,
        context: row
            .try_get("context")
            .map_err(|e| RepoError::Internal(e.to_string()))?,
        recorded_at: row
            .try_get("recorded_at")
            .map_err(|e| RepoError::Internal(e.to_string()))?,
    })
}

#[async_trait]
impl MetricRepo for PgMetricRepo {
    async fn create_batch(&self, metrics: &[NewMetric]) -> Result<Vec<Metric>, RepoError> {
        let mut created = Vec::with_capacity(metrics.len());

        for m in metrics {
            let id = uuid::Uuid::new_v4();
            let row = sqlx::query(
                "INSERT INTO metrics (id, run_id, name, metric_type, value, unit, context)
                 VALUES ($1, $2, $3, $4, $5, $6, $7)
                 RETURNING id, run_id, name, metric_type, value, unit, context, recorded_at",
            )
            .bind(id)
            .bind(m.run_id.0)
            .bind(&m.name)
            .bind(m.metric_type.as_str())
            .bind(m.value)
            .bind(m.unit.as_str())
            .bind(&m.context)
            .fetch_one(&self.pool)
            .await
            .map_err(map_sqlx_error)?;

            created.push(row_to_metric(row)?);
        }

        Ok(created)
    }

    async fn list_by_run(&self, run_id: RunId) -> Result<Vec<Metric>, RepoError> {
        let rows = sqlx::query(
            "SELECT id, run_id, name, metric_type, value, unit, context, recorded_at
             FROM metrics WHERE run_id = $1 ORDER BY recorded_at",
        )
        .bind(run_id.0)
        .fetch_all(&self.pool)
        .await
        .map_err(map_sqlx_error)?;

        rows.into_iter().map(row_to_metric).collect()
    }

    async fn get_history(
        &self,
        pipeline_id: PipelineId,
        metric_name: &str,
        limit: u32,
    ) -> Result<Vec<Metric>, RepoError> {
        let rows = sqlx::query(
            "SELECT m.id, m.run_id, m.name, m.metric_type, m.value, m.unit, m.context, m.recorded_at
             FROM metrics m
             JOIN runs r ON m.run_id = r.id
             WHERE r.pipeline_id = $1 AND m.name = $2
             ORDER BY m.recorded_at DESC
             LIMIT $3",
        )
        .bind(pipeline_id.0)
        .bind(metric_name)
        .bind(limit as i64)
        .fetch_all(&self.pool)
        .await
        .map_err(map_sqlx_error)?;

        rows.into_iter().map(row_to_metric).collect()
    }

    async fn compare_runs(
        &self,
        run_a: RunId,
        run_b: RunId,
    ) -> Result<Vec<MetricComparison>, RepoError> {
        let rows = sqlx::query(
            "SELECT
                a.name AS metric_name,
                a.metric_type,
                a.unit,
                a.value AS value_a,
                b.value AS value_b,
                (b.value - a.value) AS delta,
                CASE WHEN a.value != 0 THEN ((b.value - a.value) / a.value) * 100.0 ELSE 0.0 END AS delta_percentage
             FROM metrics a
             JOIN metrics b ON a.name = b.name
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
            let metric_type_str: String = row
                .try_get("metric_type")
                .map_err(|e| RepoError::Internal(e.to_string()))?;
            let unit_str: String = row
                .try_get("unit")
                .map_err(|e| RepoError::Internal(e.to_string()))?;

            comparisons.push(MetricComparison {
                metric_name: row
                    .try_get("metric_name")
                    .map_err(|e| RepoError::Internal(e.to_string()))?,
                metric_type: MetricType::from_str(&metric_type_str).ok_or_else(|| {
                    RepoError::Internal(format!("invalid metric type: {metric_type_str}"))
                })?,
                unit: MetricUnit::from_str(&unit_str).ok_or_else(|| {
                    RepoError::Internal(format!("invalid metric unit: {unit_str}"))
                })?,
                value_a: row
                    .try_get("value_a")
                    .map_err(|e| RepoError::Internal(e.to_string()))?,
                value_b: row
                    .try_get("value_b")
                    .map_err(|e| RepoError::Internal(e.to_string()))?,
                delta: row
                    .try_get("delta")
                    .map_err(|e| RepoError::Internal(e.to_string()))?,
                delta_percentage: row
                    .try_get("delta_percentage")
                    .map_err(|e| RepoError::Internal(e.to_string()))?,
            });
        }

        Ok(comparisons)
    }
}
