pub mod project_repo;
pub mod pipeline_repo;
pub mod run_repo;
pub mod metric_repo;
pub mod screenshot_repo;
pub mod analysis_repo;
pub mod baseline_repo;
pub mod user_repo;
pub mod api_key_repo;
pub mod project_member_repo;

pub use project_repo::*;
pub use pipeline_repo::*;
pub use run_repo::*;
pub use metric_repo::*;
pub use screenshot_repo::*;
pub use analysis_repo::*;
pub use baseline_repo::*;
pub use user_repo::*;
pub use api_key_repo::*;
pub use project_member_repo::*;

use thiserror::Error;

#[derive(Debug, Error)]
pub enum RepoError {
    #[error("not found")]
    NotFound,
    #[error("conflict: {0}")]
    Conflict(String),
    #[error("internal error: {0}")]
    Internal(String),
}

#[derive(Debug, Clone)]
pub struct Pagination {
    pub offset: u32,
    pub limit: u32,
}

impl Default for Pagination {
    fn default() -> Self {
        Self {
            offset: 0,
            limit: 50,
        }
    }
}
