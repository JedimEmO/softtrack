use std::path::Path;

use reqwest::multipart;

use crate::types::*;

// --- Error type ---

#[derive(Debug, thiserror::Error)]
pub enum ClientError {
    #[error("HTTP error: {0}")]
    Http(#[from] reqwest::Error),
    #[error("API error ({status}): {message}")]
    Api { status: u16, message: String },
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
}

pub type Result<T> = std::result::Result<T, ClientError>;

// --- Client ---

pub struct SoftTrackClient {
    http: reqwest::Client,
    base_url: String,
    api_key: Option<String>,
}

impl SoftTrackClient {
    pub fn new(base_url: &str) -> Self {
        Self {
            http: reqwest::Client::new(),
            base_url: base_url.trim_end_matches('/').to_string(),
            api_key: None,
        }
    }

    pub fn with_api_key(mut self, key: &str) -> Self {
        self.api_key = Some(key.to_string());
        self
    }

    fn url(&self, path: &str) -> String {
        format!("{}/api{}", self.base_url, path)
    }

    fn request(&self, method: reqwest::Method, path: &str) -> reqwest::RequestBuilder {
        let mut req = self.http.request(method, self.url(path));
        if let Some(ref key) = self.api_key {
            req = req.header("Authorization", format!("Bearer {}", key));
        }
        req
    }

    async fn handle_response<T: serde::de::DeserializeOwned>(
        &self,
        response: reqwest::Response,
    ) -> Result<T> {
        let status = response.status();
        if !status.is_success() {
            let message = response
                .text()
                .await
                .unwrap_or_else(|_| "unknown error".to_string());
            return Err(ClientError::Api {
                status: status.as_u16(),
                message,
            });
        }
        response.json::<T>().await.map_err(ClientError::Http)
    }

    // --- Projects ---

    pub async fn create_project(&self, req: &CreateProjectRequest) -> Result<Project> {
        let resp = self
            .request(reqwest::Method::POST, "/projects")
            .json(req)
            .send()
            .await?;
        self.handle_response(resp).await
    }

    pub async fn list_projects(&self) -> Result<Vec<Project>> {
        let resp = self
            .request(reqwest::Method::GET, "/projects")
            .send()
            .await?;
        let list: ProjectListResponse = self.handle_response(resp).await?;
        Ok(list.projects)
    }

    pub async fn get_project(&self, slug: &str) -> Result<Project> {
        let resp = self
            .request(reqwest::Method::GET, &format!("/projects/{}", slug))
            .send()
            .await?;
        self.handle_response(resp).await
    }

    // --- Pipelines ---

    pub async fn create_pipeline(
        &self,
        project_slug: &str,
        req: &CreatePipelineRequest,
    ) -> Result<Pipeline> {
        let resp = self
            .request(
                reqwest::Method::POST,
                &format!("/projects/{}/pipelines", project_slug),
            )
            .json(req)
            .send()
            .await?;
        self.handle_response(resp).await
    }

    pub async fn list_pipelines(&self, project_slug: &str) -> Result<Vec<Pipeline>> {
        let resp = self
            .request(
                reqwest::Method::GET,
                &format!("/projects/{}/pipelines", project_slug),
            )
            .send()
            .await?;
        let list: PipelineListResponse = self.handle_response(resp).await?;
        Ok(list.pipelines)
    }

    // --- Runs ---

    pub async fn create_run(
        &self,
        project_slug: &str,
        pipeline_slug: &str,
        req: &CreateRunRequest,
    ) -> Result<Run> {
        let resp = self
            .request(
                reqwest::Method::POST,
                &format!(
                    "/projects/{}/pipelines/{}/runs",
                    project_slug, pipeline_slug
                ),
            )
            .json(req)
            .send()
            .await?;
        self.handle_response(resp).await
    }

    pub async fn list_runs(
        &self,
        project_slug: &str,
        pipeline_slug: &str,
    ) -> Result<Vec<Run>> {
        let resp = self
            .request(
                reqwest::Method::GET,
                &format!(
                    "/projects/{}/pipelines/{}/runs",
                    project_slug, pipeline_slug
                ),
            )
            .send()
            .await?;
        let list: RunListResponse = self.handle_response(resp).await?;
        Ok(list.runs)
    }

    pub async fn update_run(
        &self,
        project_slug: &str,
        pipeline_slug: &str,
        run_id: &str,
        req: &UpdateRunRequest,
    ) -> Result<Run> {
        let resp = self
            .request(
                reqwest::Method::PATCH,
                &format!(
                    "/projects/{}/pipelines/{}/runs/{}",
                    project_slug, pipeline_slug, run_id
                ),
            )
            .json(req)
            .send()
            .await?;
        self.handle_response(resp).await
    }

    // --- Metrics ---

    pub async fn submit_metrics(
        &self,
        run_id: &str,
        req: &SubmitMetricsRequest,
    ) -> Result<Vec<Metric>> {
        let resp = self
            .request(
                reqwest::Method::POST,
                &format!("/runs/{}/metrics", run_id),
            )
            .json(req)
            .send()
            .await?;
        let list: MetricListResponse = self.handle_response(resp).await?;
        Ok(list.metrics)
    }

    pub async fn get_run_metrics(&self, run_id: &str) -> Result<Vec<Metric>> {
        let resp = self
            .request(
                reqwest::Method::GET,
                &format!("/runs/{}/metrics", run_id),
            )
            .send()
            .await?;
        let list: MetricListResponse = self.handle_response(resp).await?;
        Ok(list.metrics)
    }

    // --- Analyses ---

    pub async fn submit_analyses(
        &self,
        run_id: &str,
        req: &SubmitAnalysesRequest,
    ) -> Result<Vec<Analysis>> {
        let resp = self
            .request(
                reqwest::Method::POST,
                &format!("/runs/{}/analyses", run_id),
            )
            .json(req)
            .send()
            .await?;
        let list: AnalysisListResponse = self.handle_response(resp).await?;
        Ok(list.analyses)
    }

    pub async fn get_run_analyses(&self, run_id: &str) -> Result<Vec<Analysis>> {
        let resp = self
            .request(
                reqwest::Method::GET,
                &format!("/runs/{}/analyses", run_id),
            )
            .send()
            .await?;
        let list: AnalysisListResponse = self.handle_response(resp).await?;
        Ok(list.analyses)
    }

    pub async fn upload_screenshot_with_analysis(
        &self,
        run_id: &str,
        name: &str,
        workflow: Option<&str>,
        file_path: &Path,
        analysis: SubmitAnalysisEntry,
    ) -> Result<(Screenshot, Vec<Analysis>)> {
        let screenshot = self
            .upload_screenshot(run_id, name, workflow, file_path)
            .await?;

        let mut entry = analysis;
        entry.screenshot_id = Some(screenshot.id.0.to_string());

        let analyses = self
            .submit_analyses(
                run_id,
                &SubmitAnalysesRequest {
                    analyses: vec![entry],
                },
            )
            .await?;

        Ok((screenshot, analyses))
    }

    // --- Screenshots ---

    pub async fn upload_screenshot(
        &self,
        run_id: &str,
        name: &str,
        workflow: Option<&str>,
        file_path: &Path,
    ) -> Result<Screenshot> {
        let file_bytes = tokio::fs::read(file_path).await?;
        let file_name = file_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("screenshot.png")
            .to_string();

        let file_part = multipart::Part::bytes(file_bytes)
            .file_name(file_name)
            .mime_str("application/octet-stream")?;

        let mut form = multipart::Form::new()
            .text("name", name.to_string())
            .part("file", file_part);

        if let Some(wf) = workflow {
            form = form.text("workflow", wf.to_string());
        }

        let url = self.url(&format!("/runs/{}/screenshots", run_id));
        let mut req = self.http.post(&url).multipart(form);
        if let Some(ref key) = self.api_key {
            req = req.header("Authorization", format!("Bearer {}", key));
        }

        let resp = req.send().await?;
        let upload_resp: ScreenshotUploadResponse = self.handle_response(resp).await?;
        Ok(upload_resp.screenshot)
    }
}
