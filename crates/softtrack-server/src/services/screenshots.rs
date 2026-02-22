use std::sync::Arc;

use axum::body::Body;
use axum::extract::Multipart;
use axum::response::{IntoResponse, Response};
use http::StatusCode;
use ras_auth_core::AuthenticatedUser;
use ras_file_macro::file_service;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use softtrack_core::models::{ImageFormat, NewScreenshot, RunId, Screenshot};
use softtrack_core::repositories::RepoError;

use crate::app::AppState;
use super::resolve_project_for_run;

// --- Response types ---

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ScreenshotUploadResponse {
    pub screenshot: Screenshot,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ScreenshotListResponse {
    pub screenshots: Vec<Screenshot>,
}

// --- Service definition ---

file_service!({
    service_name: ScreenshotFileService,
    base_path: "/api",
    body_limit: 52428800,
    endpoints: [
        UPLOAD WITH_PERMISSIONS(["screenshot:write"]) runs/{run_id: String}/screenshots() -> ScreenshotUploadResponse,
        DOWNLOAD WITH_PERMISSIONS(["screenshot:read"]) screenshots/{id: String}/image(),
        DOWNLOAD WITH_PERMISSIONS(["screenshot:read"]) runs/{run_id: String}/screenshots/list() -> ScreenshotListResponse,
    ]
});

// --- Implementation ---

#[derive(Clone)]
pub struct ScreenshotServiceImpl {
    state: Arc<AppState>,
}

impl ScreenshotServiceImpl {
    pub fn new(state: Arc<AppState>) -> Self {
        Self { state }
    }
}

/// Check project access for a run_id in file service context.
/// Maps authorization failures to NotFound (don't reveal resource existence).
async fn check_run_access(
    state: &AppState,
    user: &AuthenticatedUser,
    run_id: RunId,
) -> Result<(), ScreenshotFileServiceFileError> {
    let project_id = resolve_project_for_run(state, run_id)
        .await
        .map_err(|_| ScreenshotFileServiceFileError::NotFound)?;
    super::check_project_access(state, user, project_id)
        .await
        .map_err(|_| ScreenshotFileServiceFileError::NotFound)?;
    Ok(())
}

#[async_trait::async_trait]
impl ScreenshotFileServiceTrait for ScreenshotServiceImpl {
    async fn runs_screenshots(
        &self,
        user: &AuthenticatedUser,
        run_id: String,
        mut multipart: Multipart,
    ) -> Result<ScreenshotUploadResponse, ScreenshotFileServiceFileError> {
        let run_uuid: RunId = uuid::Uuid::parse_str(&run_id)
            .map_err(|_| ScreenshotFileServiceFileError::UploadFailed("invalid run ID".into()))?
            .into();

        // Verify run exists
        self.state
            .run_repo
            .get_by_id(run_uuid)
            .await
            .map_err(|_| ScreenshotFileServiceFileError::UploadFailed("run not found".into()))?;

        check_run_access(&self.state, user, run_uuid).await?;

        let mut name = String::new();
        let mut workflow: Option<String> = None;
        let mut image_data: Option<Vec<u8>> = None;
        let mut file_name = String::new();

        while let Some(field) = multipart
            .next_field()
            .await
            .map_err(|e| ScreenshotFileServiceFileError::UploadFailed(e.to_string()))?
        {
            let field_name = field.name().unwrap_or("").to_string();
            match field_name.as_str() {
                "name" => {
                    name = field
                        .text()
                        .await
                        .map_err(|e| ScreenshotFileServiceFileError::UploadFailed(e.to_string()))?;
                }
                "workflow" => {
                    workflow = Some(
                        field
                            .text()
                            .await
                            .map_err(|e| {
                                ScreenshotFileServiceFileError::UploadFailed(e.to_string())
                            })?,
                    );
                }
                "file" => {
                    file_name = field.file_name().unwrap_or("screenshot.png").to_string();
                    image_data = Some(
                        field
                            .bytes()
                            .await
                            .map_err(|e| {
                                ScreenshotFileServiceFileError::UploadFailed(e.to_string())
                            })?
                            .to_vec(),
                    );
                }
                _ => {}
            }
        }

        let data = image_data
            .ok_or_else(|| ScreenshotFileServiceFileError::UploadFailed("no file field".into()))?;

        if name.is_empty() {
            name = file_name.clone();
        }

        // Detect format from extension
        let format = if file_name.ends_with(".png") {
            ImageFormat::Png
        } else if file_name.ends_with(".jpg") || file_name.ends_with(".jpeg") {
            ImageFormat::Jpeg
        } else if file_name.ends_with(".webp") {
            ImageFormat::Webp
        } else {
            ImageFormat::Png
        };

        // Calculate content hash
        let content_hash = format!("{:x}", Sha256::digest(&data));
        let file_size = data.len() as u64;

        // Try to get image dimensions
        let (width, height) = image::load_from_memory(&data)
            .map(|img| (img.width(), img.height()))
            .unwrap_or((0, 0));

        // Store in blob storage
        let storage_key = format!("screenshots/{}/{}.{}", run_uuid.0, name, format.extension());
        self.state
            .blob_storage
            .put(&storage_key, &data, format.content_type())
            .await
            .map_err(|e| ScreenshotFileServiceFileError::Internal(e.to_string()))?;

        // Create record
        let screenshot = self
            .state
            .screenshot_repo
            .create(&NewScreenshot {
                run_id: run_uuid,
                name,
                workflow,
                storage_key,
                content_hash,
                width,
                height,
                format,
                file_size,
            })
            .await
            .map_err(|e| ScreenshotFileServiceFileError::Internal(e.to_string()))?;

        Ok(ScreenshotUploadResponse { screenshot })
    }

    async fn screenshots_image(
        &self,
        user: &AuthenticatedUser,
        id: String,
    ) -> Result<impl IntoResponse, ScreenshotFileServiceFileError> {
        let screenshot_uuid = uuid::Uuid::parse_str(&id)
            .map_err(|_| ScreenshotFileServiceFileError::NotFound)?;

        let screenshot = self
            .state
            .screenshot_repo
            .get_by_id(screenshot_uuid.into())
            .await
            .map_err(|e| match e {
                RepoError::NotFound => ScreenshotFileServiceFileError::NotFound,
                _ => ScreenshotFileServiceFileError::Internal(e.to_string()),
            })?;

        check_run_access(&self.state, user, screenshot.run_id).await?;

        let data = self
            .state
            .blob_storage
            .get(&screenshot.storage_key)
            .await
            .map_err(|e| ScreenshotFileServiceFileError::DownloadFailed(e.to_string()))?;

        Ok(Response::builder()
            .status(StatusCode::OK)
            .header("content-type", screenshot.format.content_type())
            .header(
                "content-disposition",
                format!(
                    "inline; filename=\"{}.{}\"",
                    screenshot.name,
                    screenshot.format.extension()
                ),
            )
            .body(Body::from(data))
            .unwrap())
    }

    async fn runs_screenshots_list(
        &self,
        user: &AuthenticatedUser,
        run_id: String,
    ) -> Result<impl IntoResponse, ScreenshotFileServiceFileError> {
        let run_uuid: RunId = uuid::Uuid::parse_str(&run_id)
            .map_err(|_| ScreenshotFileServiceFileError::NotFound)?
            .into();

        check_run_access(&self.state, user, run_uuid).await?;

        let screenshots = self
            .state
            .screenshot_repo
            .list_by_run(run_uuid)
            .await
            .map_err(|e| ScreenshotFileServiceFileError::Internal(e.to_string()))?;

        Ok(axum::Json(ScreenshotListResponse { screenshots }))
    }
}
