use async_trait::async_trait;

use crate::models::{NewUser, User, UserId};

use super::RepoError;

#[async_trait]
pub trait UserRepo: Send + Sync {
    async fn create(&self, user: &NewUser) -> Result<User, RepoError>;
    async fn get_by_id(&self, id: UserId) -> Result<User, RepoError>;
    async fn get_by_email(&self, email: &str) -> Result<Option<User>, RepoError>;
    async fn get_by_oauth(
        &self,
        provider: &str,
        oauth_id: &str,
    ) -> Result<Option<User>, RepoError>;
    async fn update_last_login(&self, id: UserId) -> Result<(), RepoError>;
}
