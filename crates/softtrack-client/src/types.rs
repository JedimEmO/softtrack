pub use softtrack_core::models::{
    Analysis, AnalysisComparison, ImageFormat, Metric, MetricType, MetricUnit, Pipeline, Project,
    Run, RunStatus, Screenshot,
};

use serde::{Deserialize, Serialize};

// --- Request types ---

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateProjectRequest {
    pub slug: String,
    pub name: String,
    pub description: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreatePipelineRequest {
    pub slug: String,
    pub name: String,
    pub description: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateRunRequest {
    pub commit_sha: String,
    pub branch: String,
    pub metadata: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateRunRequest {
    pub status: RunStatus,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubmitMetricEntry {
    pub name: String,
    pub metric_type: MetricType,
    pub value: f64,
    pub unit: MetricUnit,
    pub context: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubmitMetricsRequest {
    pub metrics: Vec<SubmitMetricEntry>,
}

// --- Response wrappers ---

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectListResponse {
    pub projects: Vec<Project>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PipelineListResponse {
    pub pipelines: Vec<Pipeline>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunListResponse {
    pub runs: Vec<Run>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MetricListResponse {
    pub metrics: Vec<Metric>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScreenshotUploadResponse {
    pub screenshot: Screenshot,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubmitAnalysisEntry {
    pub name: String,
    pub body: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_model: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metadata: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub screenshot_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubmitAnalysesRequest {
    pub analyses: Vec<SubmitAnalysisEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnalysisListResponse {
    pub analyses: Vec<Analysis>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnalysisComparisonResponse {
    pub comparisons: Vec<AnalysisComparison>,
}
