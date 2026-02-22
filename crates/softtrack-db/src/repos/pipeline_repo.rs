use async_trait::async_trait;
use sqlx::{PgPool, Row};

use softtrack_core::models::{NewPipeline, Pipeline, PipelineId, ProjectId, UpdatePipeline};
use softtrack_core::repositories::{Pagination, PipelineRepo, RepoError};

use super::project_repo::map_sqlx_error;

pub struct PgPipelineRepo {
    pool: PgPool,
}

impl PgPipelineRepo {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

fn row_to_pipeline(row: sqlx::postgres::PgRow) -> Result<Pipeline, RepoError> {
    Ok(Pipeline {
        id: PipelineId(row.try_get("id").map_err(|e| RepoError::Internal(e.to_string()))?),
        project_id: ProjectId(row.try_get("project_id").map_err(|e| RepoError::Internal(e.to_string()))?),
        slug: row.try_get("slug").map_err(|e| RepoError::Internal(e.to_string()))?,
        name: row.try_get("name").map_err(|e| RepoError::Internal(e.to_string()))?,
        description: row.try_get("description").map_err(|e| RepoError::Internal(e.to_string()))?,
        created_at: row.try_get("created_at").map_err(|e| RepoError::Internal(e.to_string()))?,
    })
}

#[async_trait]
impl PipelineRepo for PgPipelineRepo {
    async fn create(&self, pipeline: &NewPipeline) -> Result<Pipeline, RepoError> {
        let id = uuid::Uuid::new_v4();
        let row = sqlx::query(
            "INSERT INTO pipelines (id, project_id, slug, name, description)
             VALUES ($1, $2, $3, $4, $5)
             RETURNING id, project_id, slug, name, description, created_at",
        )
        .bind(id)
        .bind(pipeline.project_id.0)
        .bind(&pipeline.slug)
        .bind(&pipeline.name)
        .bind(&pipeline.description)
        .fetch_one(&self.pool)
        .await
        .map_err(map_sqlx_error)?;

        row_to_pipeline(row)
    }

    async fn get_by_id(&self, id: PipelineId) -> Result<Pipeline, RepoError> {
        let row = sqlx::query(
            "SELECT id, project_id, slug, name, description, created_at FROM pipelines WHERE id = $1",
        )
        .bind(id.0)
        .fetch_one(&self.pool)
        .await
        .map_err(map_sqlx_error)?;

        row_to_pipeline(row)
    }

    async fn get_by_slug(&self, project_id: ProjectId, slug: &str) -> Result<Pipeline, RepoError> {
        let row = sqlx::query(
            "SELECT id, project_id, slug, name, description, created_at
             FROM pipelines WHERE project_id = $1 AND slug = $2",
        )
        .bind(project_id.0)
        .bind(slug)
        .fetch_one(&self.pool)
        .await
        .map_err(map_sqlx_error)?;

        row_to_pipeline(row)
    }

    async fn list_by_project(
        &self,
        project_id: ProjectId,
        pagination: &Pagination,
    ) -> Result<Vec<Pipeline>, RepoError> {
        let rows = sqlx::query(
            "SELECT id, project_id, slug, name, description, created_at
             FROM pipelines WHERE project_id = $1
             ORDER BY created_at DESC LIMIT $2 OFFSET $3",
        )
        .bind(project_id.0)
        .bind(pagination.limit as i64)
        .bind(pagination.offset as i64)
        .fetch_all(&self.pool)
        .await
        .map_err(map_sqlx_error)?;

        rows.into_iter().map(row_to_pipeline).collect()
    }

    async fn update(
        &self,
        id: PipelineId,
        update: &UpdatePipeline,
    ) -> Result<Pipeline, RepoError> {
        let row = sqlx::query(
            "UPDATE pipelines
             SET name = COALESCE($2, name),
                 description = COALESCE($3, description)
             WHERE id = $1
             RETURNING id, project_id, slug, name, description, created_at",
        )
        .bind(id.0)
        .bind(&update.name)
        .bind(&update.description)
        .fetch_one(&self.pool)
        .await
        .map_err(map_sqlx_error)?;

        row_to_pipeline(row)
    }

    async fn delete(&self, id: PipelineId) -> Result<(), RepoError> {
        let result = sqlx::query("DELETE FROM pipelines WHERE id = $1")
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
