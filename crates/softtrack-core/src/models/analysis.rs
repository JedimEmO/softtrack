use chrono::{DateTime, Utc};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{RunId, ScreenshotId};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
pub struct AnalysisId(pub Uuid);

impl AnalysisId {
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }
}

impl From<Uuid> for AnalysisId {
    fn from(id: Uuid) -> Self {
        Self(id)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct Analysis {
    pub id: AnalysisId,
    pub run_id: RunId,
    pub screenshot_id: Option<ScreenshotId>,
    pub name: String,
    pub body: String,
    pub source_model: Option<String>,
    pub metadata: Option<serde_json::Value>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct NewAnalysis {
    pub run_id: RunId,
    pub screenshot_id: Option<ScreenshotId>,
    pub name: String,
    pub body: String,
    pub source_model: Option<String>,
    pub metadata: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct AnalysisComparison {
    pub analysis_name: String,
    pub body_a: String,
    pub body_b: String,
    pub source_model_a: Option<String>,
    pub source_model_b: Option<String>,
}
