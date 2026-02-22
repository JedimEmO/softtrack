use chrono::{DateTime, Utc};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::ProjectId;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
pub struct UserId(pub Uuid);

impl UserId {
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }
}

impl From<Uuid> for UserId {
    fn from(id: Uuid) -> Self {
        Self(id)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct User {
    pub id: UserId,
    pub email: String,
    pub display_name: String,
    pub avatar_url: Option<String>,
    pub oauth_provider: Option<String>,
    pub oauth_id: Option<String>,
    pub created_at: DateTime<Utc>,
    pub last_login: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct NewUser {
    pub email: String,
    pub display_name: String,
    pub avatar_url: Option<String>,
    pub oauth_provider: Option<String>,
    pub oauth_id: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ProjectRole {
    Admin,
    Member,
    Viewer,
}

impl ProjectRole {
    pub fn as_str(&self) -> &'static str {
        match self {
            ProjectRole::Admin => "admin",
            ProjectRole::Member => "member",
            ProjectRole::Viewer => "viewer",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "admin" => Some(ProjectRole::Admin),
            "member" => Some(ProjectRole::Member),
            "viewer" => Some(ProjectRole::Viewer),
            _ => None,
        }
    }

    pub fn permissions(&self) -> Vec<String> {
        match self {
            ProjectRole::Admin => vec![
                "project:create".into(),
                "project:read".into(),
                "project:write".into(),
                "project:delete".into(),
                "pipeline:create".into(),
                "pipeline:read".into(),
                "pipeline:write".into(),
                "pipeline:delete".into(),
                "run:create".into(),
                "run:read".into(),
                "metric:write".into(),
                "metric:read".into(),
                "screenshot:write".into(),
                "screenshot:read".into(),
                "analysis:write".into(),
                "analysis:read".into(),
                "api_key:manage".into(),
                "member:read".into(),
                "member:write".into(),
            ],
            ProjectRole::Member => vec![
                "project:create".into(),
                "project:read".into(),
                "project:write".into(),
                "pipeline:create".into(),
                "pipeline:read".into(),
                "pipeline:write".into(),
                "run:create".into(),
                "run:read".into(),
                "metric:write".into(),
                "metric:read".into(),
                "screenshot:write".into(),
                "screenshot:read".into(),
                "analysis:write".into(),
                "analysis:read".into(),
                "member:read".into(),
            ],
            ProjectRole::Viewer => vec![
                "project:read".into(),
                "pipeline:read".into(),
                "run:read".into(),
                "metric:read".into(),
                "screenshot:read".into(),
                "analysis:read".into(),
                "member:read".into(),
            ],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ProjectMember {
    pub project_id: ProjectId,
    pub user_id: UserId,
    pub role: ProjectRole,
    pub added_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct NewProjectMember {
    pub project_id: ProjectId,
    pub user_id: UserId,
    pub role: ProjectRole,
}
