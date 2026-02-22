use async_trait::async_trait;
use sqlx::PgPool;
use sqlx::Row;

use softtrack_core::models::{NewProject, Project, ProjectId, UpdateProject};
use softtrack_core::repositories::{Pagination, ProjectRepo, RepoError};

pub struct PgProjectRepo {
    pool: PgPool,
}

impl PgProjectRepo {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

pub(crate) fn map_sqlx_error(e: sqlx::Error) -> RepoError {
    match &e {
        sqlx::Error::RowNotFound => RepoError::NotFound,
        sqlx::Error::Database(db_err) if db_err.is_unique_violation() => {
            RepoError::Conflict(db_err.message().to_string())
        }
        _ => RepoError::Internal(e.to_string()),
    }
}

fn row_to_project(row: sqlx::postgres::PgRow) -> Result<Project, RepoError> {
    Ok(Project {
        id: ProjectId(row.try_get("id").map_err(|e| RepoError::Internal(e.to_string()))?),
        slug: row.try_get("slug").map_err(|e| RepoError::Internal(e.to_string()))?,
        name: row.try_get("name").map_err(|e| RepoError::Internal(e.to_string()))?,
        description: row.try_get("description").map_err(|e| RepoError::Internal(e.to_string()))?,
        created_at: row.try_get("created_at").map_err(|e| RepoError::Internal(e.to_string()))?,
        updated_at: row.try_get("updated_at").map_err(|e| RepoError::Internal(e.to_string()))?,
    })
}

#[async_trait]
impl ProjectRepo for PgProjectRepo {
    async fn create(&self, project: &NewProject) -> Result<Project, RepoError> {
        let id = uuid::Uuid::new_v4();
        let row = sqlx::query(
            "INSERT INTO projects (id, slug, name, description)
             VALUES ($1, $2, $3, $4)
             RETURNING id, slug, name, description, created_at, updated_at",
        )
        .bind(id)
        .bind(&project.slug)
        .bind(&project.name)
        .bind(&project.description)
        .fetch_one(&self.pool)
        .await
        .map_err(map_sqlx_error)?;

        row_to_project(row)
    }

    async fn get_by_id(&self, id: ProjectId) -> Result<Project, RepoError> {
        let row = sqlx::query(
            "SELECT id, slug, name, description, created_at, updated_at FROM projects WHERE id = $1",
        )
        .bind(id.0)
        .fetch_one(&self.pool)
        .await
        .map_err(map_sqlx_error)?;

        row_to_project(row)
    }

    async fn get_by_slug(&self, slug: &str) -> Result<Project, RepoError> {
        let row = sqlx::query(
            "SELECT id, slug, name, description, created_at, updated_at FROM projects WHERE slug = $1",
        )
        .bind(slug)
        .fetch_one(&self.pool)
        .await
        .map_err(map_sqlx_error)?;

        row_to_project(row)
    }

    async fn list(&self, pagination: &Pagination) -> Result<Vec<Project>, RepoError> {
        let rows = sqlx::query(
            "SELECT id, slug, name, description, created_at, updated_at
             FROM projects ORDER BY created_at DESC LIMIT $1 OFFSET $2",
        )
        .bind(pagination.limit as i64)
        .bind(pagination.offset as i64)
        .fetch_all(&self.pool)
        .await
        .map_err(map_sqlx_error)?;

        rows.into_iter().map(row_to_project).collect()
    }

    async fn update(&self, id: ProjectId, update: &UpdateProject) -> Result<Project, RepoError> {
        let row = sqlx::query(
            "UPDATE projects
             SET name = COALESCE($2, name),
                 description = COALESCE($3, description),
                 updated_at = now()
             WHERE id = $1
             RETURNING id, slug, name, description, created_at, updated_at",
        )
        .bind(id.0)
        .bind(&update.name)
        .bind(&update.description)
        .fetch_one(&self.pool)
        .await
        .map_err(map_sqlx_error)?;

        row_to_project(row)
    }

    async fn delete(&self, id: ProjectId) -> Result<(), RepoError> {
        let result = sqlx::query("DELETE FROM projects WHERE id = $1")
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
