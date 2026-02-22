use async_trait::async_trait;
use sqlx::{PgPool, Row};

use softtrack_core::models::{NewUser, User, UserId};
use softtrack_core::repositories::{RepoError, UserRepo};

use super::project_repo::map_sqlx_error;

pub struct PgUserRepo {
    pool: PgPool,
}

impl PgUserRepo {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

fn row_to_user(row: sqlx::postgres::PgRow) -> Result<User, RepoError> {
    Ok(User {
        id: UserId(
            row.try_get("id")
                .map_err(|e| RepoError::Internal(e.to_string()))?,
        ),
        email: row
            .try_get("email")
            .map_err(|e| RepoError::Internal(e.to_string()))?,
        display_name: row
            .try_get("display_name")
            .map_err(|e| RepoError::Internal(e.to_string()))?,
        avatar_url: row
            .try_get("avatar_url")
            .map_err(|e| RepoError::Internal(e.to_string()))?,
        oauth_provider: row
            .try_get("oauth_provider")
            .map_err(|e| RepoError::Internal(e.to_string()))?,
        oauth_id: row
            .try_get("oauth_id")
            .map_err(|e| RepoError::Internal(e.to_string()))?,
        created_at: row
            .try_get("created_at")
            .map_err(|e| RepoError::Internal(e.to_string()))?,
        last_login: row
            .try_get("last_login")
            .map_err(|e| RepoError::Internal(e.to_string()))?,
    })
}

#[async_trait]
impl UserRepo for PgUserRepo {
    async fn create(&self, user: &NewUser) -> Result<User, RepoError> {
        let id = uuid::Uuid::new_v4();
        let row = sqlx::query(
            "INSERT INTO users (id, email, display_name, avatar_url, oauth_provider, oauth_id)
             VALUES ($1, $2, $3, $4, $5, $6)
             RETURNING id, email, display_name, avatar_url, oauth_provider, oauth_id, created_at, last_login",
        )
        .bind(id)
        .bind(&user.email)
        .bind(&user.display_name)
        .bind(&user.avatar_url)
        .bind(&user.oauth_provider)
        .bind(&user.oauth_id)
        .fetch_one(&self.pool)
        .await
        .map_err(map_sqlx_error)?;

        row_to_user(row)
    }

    async fn get_by_id(&self, id: UserId) -> Result<User, RepoError> {
        let row = sqlx::query(
            "SELECT id, email, display_name, avatar_url, oauth_provider, oauth_id, created_at, last_login
             FROM users WHERE id = $1",
        )
        .bind(id.0)
        .fetch_one(&self.pool)
        .await
        .map_err(map_sqlx_error)?;

        row_to_user(row)
    }

    async fn get_by_email(&self, email: &str) -> Result<Option<User>, RepoError> {
        let row = sqlx::query(
            "SELECT id, email, display_name, avatar_url, oauth_provider, oauth_id, created_at, last_login
             FROM users WHERE email = $1",
        )
        .bind(email)
        .fetch_optional(&self.pool)
        .await
        .map_err(map_sqlx_error)?;

        match row {
            Some(r) => Ok(Some(row_to_user(r)?)),
            None => Ok(None),
        }
    }

    async fn get_by_oauth(
        &self,
        provider: &str,
        oauth_id: &str,
    ) -> Result<Option<User>, RepoError> {
        let row = sqlx::query(
            "SELECT id, email, display_name, avatar_url, oauth_provider, oauth_id, created_at, last_login
             FROM users WHERE oauth_provider = $1 AND oauth_id = $2",
        )
        .bind(provider)
        .bind(oauth_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(map_sqlx_error)?;

        match row {
            Some(r) => Ok(Some(row_to_user(r)?)),
            None => Ok(None),
        }
    }

    async fn update_last_login(&self, id: UserId) -> Result<(), RepoError> {
        let result = sqlx::query("UPDATE users SET last_login = now() WHERE id = $1")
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
