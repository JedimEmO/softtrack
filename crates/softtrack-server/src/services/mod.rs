pub mod projects;
pub mod pipelines;
pub mod runs;
pub mod metrics;
pub mod screenshots;
pub mod analyses;
pub mod auth;
pub mod api_keys;
pub mod members;

use ras_auth_core::AuthenticatedUser;
use ras_rest_core::RestError;
use softtrack_core::models::ProjectId;

use crate::app::AppState;

/// Verify the authenticated user has access to the given project.
/// - API key users: checks metadata.project_id matches
/// - JWT users: checks project_member_repo for membership
pub async fn check_project_access(
    state: &AppState,
    user: &AuthenticatedUser,
    project_id: ProjectId,
) -> Result<(), RestError> {
    let auth_type = user
        .metadata
        .as_ref()
        .and_then(|m| m.get("auth_type"))
        .and_then(|v| v.as_str());

    match auth_type {
        Some("api_key") => {
            let key_project_id = user
                .metadata
                .as_ref()
                .and_then(|m| m.get("project_id"))
                .and_then(|v| v.as_str())
                .and_then(|s| uuid::Uuid::parse_str(s).ok());
            match key_project_id {
                Some(id) if id == project_id.0 => Ok(()),
                _ => Err(RestError::forbidden(
                    "API key not authorized for this project",
                )),
            }
        }
        Some("jwt") => {
            let user_id = uuid::Uuid::parse_str(&user.user_id)
                .map_err(|_| RestError::forbidden("invalid user ID"))?;
            let member = state
                .project_member_repo
                .get_member(project_id, user_id.into())
                .await
                .map_err(|_| RestError::internal_server_error("membership check failed"))?;
            match member {
                Some(_) => Ok(()),
                None => Err(RestError::forbidden("not a member of this project")),
            }
        }
        _ => Err(RestError::forbidden("unknown auth type")),
    }
}

/// Resolve the project that owns a given run (run → pipeline → project).
pub async fn resolve_project_for_run(
    state: &AppState,
    run_id: softtrack_core::models::RunId,
) -> Result<ProjectId, RestError> {
    let run = state
        .run_repo
        .get_by_id(run_id)
        .await
        .map_err(|_| RestError::not_found("run not found"))?;
    let pipeline = state
        .pipeline_repo
        .get_by_id(run.pipeline_id)
        .await
        .map_err(|_| RestError::not_found("pipeline not found"))?;
    Ok(pipeline.project_id)
}

/// Resolve the project that owns a given pipeline.
pub async fn resolve_project_for_pipeline(
    state: &AppState,
    pipeline_id: softtrack_core::models::PipelineId,
) -> Result<ProjectId, RestError> {
    let pipeline = state
        .pipeline_repo
        .get_by_id(pipeline_id)
        .await
        .map_err(|_| RestError::not_found("pipeline not found"))?;
    Ok(pipeline.project_id)
}
