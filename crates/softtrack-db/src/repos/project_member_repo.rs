use async_trait::async_trait;
use sqlx::{PgPool, Row};

use softtrack_core::models::{NewProjectMember, ProjectId, ProjectMember, ProjectRole, UserId};
use softtrack_core::repositories::{ProjectMemberRepo, RepoError};

use super::project_repo::map_sqlx_error;

pub struct PgProjectMemberRepo {
    pool: PgPool,
}

impl PgProjectMemberRepo {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

fn row_to_member(row: sqlx::postgres::PgRow) -> Result<ProjectMember, RepoError> {
    let role_str: String = row
        .try_get("role")
        .map_err(|e| RepoError::Internal(e.to_string()))?;

    Ok(ProjectMember {
        project_id: ProjectId(
            row.try_get("project_id")
                .map_err(|e| RepoError::Internal(e.to_string()))?,
        ),
        user_id: UserId(
            row.try_get("user_id")
                .map_err(|e| RepoError::Internal(e.to_string()))?,
        ),
        role: ProjectRole::from_str(&role_str)
            .ok_or_else(|| RepoError::Internal(format!("invalid project role: {role_str}")))?,
        added_at: row
            .try_get("added_at")
            .map_err(|e| RepoError::Internal(e.to_string()))?,
    })
}

#[async_trait]
impl ProjectMemberRepo for PgProjectMemberRepo {
    async fn add_member(&self, member: &NewProjectMember) -> Result<ProjectMember, RepoError> {
        let row = sqlx::query(
            "INSERT INTO project_members (project_id, user_id, role)
             VALUES ($1, $2, $3)
             RETURNING project_id, user_id, role, added_at",
        )
        .bind(member.project_id.0)
        .bind(member.user_id.0)
        .bind(member.role.as_str())
        .fetch_one(&self.pool)
        .await
        .map_err(map_sqlx_error)?;

        row_to_member(row)
    }

    async fn get_member(
        &self,
        project_id: ProjectId,
        user_id: UserId,
    ) -> Result<Option<ProjectMember>, RepoError> {
        let row = sqlx::query(
            "SELECT project_id, user_id, role, added_at
             FROM project_members WHERE project_id = $1 AND user_id = $2",
        )
        .bind(project_id.0)
        .bind(user_id.0)
        .fetch_optional(&self.pool)
        .await
        .map_err(map_sqlx_error)?;

        match row {
            Some(r) => Ok(Some(row_to_member(r)?)),
            None => Ok(None),
        }
    }

    async fn list_by_project(
        &self,
        project_id: ProjectId,
    ) -> Result<Vec<ProjectMember>, RepoError> {
        let rows = sqlx::query(
            "SELECT project_id, user_id, role, added_at
             FROM project_members WHERE project_id = $1 ORDER BY added_at",
        )
        .bind(project_id.0)
        .fetch_all(&self.pool)
        .await
        .map_err(map_sqlx_error)?;

        rows.into_iter().map(row_to_member).collect()
    }

    async fn update_role(
        &self,
        project_id: ProjectId,
        user_id: UserId,
        role: ProjectRole,
    ) -> Result<(), RepoError> {
        let result = sqlx::query(
            "UPDATE project_members SET role = $3 WHERE project_id = $1 AND user_id = $2",
        )
        .bind(project_id.0)
        .bind(user_id.0)
        .bind(role.as_str())
        .execute(&self.pool)
        .await
        .map_err(map_sqlx_error)?;

        if result.rows_affected() == 0 {
            return Err(RepoError::NotFound);
        }
        Ok(())
    }

    async fn remove_member(
        &self,
        project_id: ProjectId,
        user_id: UserId,
    ) -> Result<(), RepoError> {
        let result =
            sqlx::query("DELETE FROM project_members WHERE project_id = $1 AND user_id = $2")
                .bind(project_id.0)
                .bind(user_id.0)
                .execute(&self.pool)
                .await
                .map_err(map_sqlx_error)?;

        if result.rows_affected() == 0 {
            return Err(RepoError::NotFound);
        }
        Ok(())
    }

    async fn list_by_user(&self, user_id: UserId) -> Result<Vec<ProjectMember>, RepoError> {
        let rows = sqlx::query(
            "SELECT project_id, user_id, role, added_at
             FROM project_members WHERE user_id = $1 ORDER BY added_at",
        )
        .bind(user_id.0)
        .fetch_all(&self.pool)
        .await
        .map_err(map_sqlx_error)?;

        rows.into_iter().map(row_to_member).collect()
    }
}
