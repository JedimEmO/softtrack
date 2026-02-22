use chrono::{DateTime, Utc};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::RunId;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
pub struct MetricId(pub Uuid);

impl MetricId {
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }
}

impl From<Uuid> for MetricId {
    fn from(id: Uuid) -> Self {
        Self(id)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum MetricType {
    Duration,
    Numeric,
    Percentage,
    Score,
    Size,
}

impl MetricType {
    pub fn as_str(&self) -> &'static str {
        match self {
            MetricType::Duration => "duration",
            MetricType::Numeric => "numeric",
            MetricType::Percentage => "percentage",
            MetricType::Score => "score",
            MetricType::Size => "size",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "duration" => Some(MetricType::Duration),
            "numeric" => Some(MetricType::Numeric),
            "percentage" => Some(MetricType::Percentage),
            "score" => Some(MetricType::Score),
            "size" => Some(MetricType::Size),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum MetricUnit {
    Milliseconds,
    Seconds,
    Count,
    Percent,
    Points,
    Bytes,
    Kilobytes,
    Megabytes,
}

impl MetricUnit {
    pub fn as_str(&self) -> &'static str {
        match self {
            MetricUnit::Milliseconds => "milliseconds",
            MetricUnit::Seconds => "seconds",
            MetricUnit::Count => "count",
            MetricUnit::Percent => "percent",
            MetricUnit::Points => "points",
            MetricUnit::Bytes => "bytes",
            MetricUnit::Kilobytes => "kilobytes",
            MetricUnit::Megabytes => "megabytes",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "milliseconds" => Some(MetricUnit::Milliseconds),
            "seconds" => Some(MetricUnit::Seconds),
            "count" => Some(MetricUnit::Count),
            "percent" => Some(MetricUnit::Percent),
            "points" => Some(MetricUnit::Points),
            "bytes" => Some(MetricUnit::Bytes),
            "kilobytes" => Some(MetricUnit::Kilobytes),
            "megabytes" => Some(MetricUnit::Megabytes),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct Metric {
    pub id: MetricId,
    pub run_id: RunId,
    pub name: String,
    pub metric_type: MetricType,
    pub value: f64,
    pub unit: MetricUnit,
    pub context: Option<String>,
    pub recorded_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct NewMetric {
    pub run_id: RunId,
    pub name: String,
    pub metric_type: MetricType,
    pub value: f64,
    pub unit: MetricUnit,
    pub context: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct MetricComparison {
    pub metric_name: String,
    pub metric_type: MetricType,
    pub unit: MetricUnit,
    pub value_a: f64,
    pub value_b: f64,
    pub delta: f64,
    pub delta_percentage: f64,
}
