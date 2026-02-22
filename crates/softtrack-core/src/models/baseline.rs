use chrono::{DateTime, Utc};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{MetricType, PipelineId, RunId, UserId};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
pub struct BaselineId(pub Uuid);

impl BaselineId {
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }
}

impl From<Uuid> for BaselineId {
    fn from(id: Uuid) -> Self {
        Self(id)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct Baseline {
    pub id: BaselineId,
    pub pipeline_id: PipelineId,
    pub run_id: RunId,
    pub set_by: UserId,
    pub created_at: DateTime<Utc>,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct NewBaseline {
    pub pipeline_id: PipelineId,
    pub run_id: RunId,
    pub set_by: UserId,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ThresholdDirection {
    Upper,
    Lower,
}

impl ThresholdDirection {
    pub fn as_str(&self) -> &'static str {
        match self {
            ThresholdDirection::Upper => "upper",
            ThresholdDirection::Lower => "lower",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct MetricThreshold {
    pub id: Uuid,
    pub pipeline_id: PipelineId,
    pub metric_name: String,
    pub metric_type: MetricType,
    pub warning_value: Option<f64>,
    pub critical_value: Option<f64>,
    pub direction: ThresholdDirection,
}
