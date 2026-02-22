mod common;

use serde_json::json;

/// Seed a project, pipeline, and a run. Returns the run ID as a string.
async fn seed_run(server: &axum_test::TestServer) -> String {
    server
        .post("/api/projects")
        .json(&json!({"slug": "proj", "name": "Project"}))
        .await;

    server
        .post("/api/projects/proj/pipelines")
        .json(&json!({"slug": "pipe", "name": "Pipeline"}))
        .await;

    let resp = server
        .post("/api/projects/proj/pipelines/pipe/runs")
        .json(&json!({"commit_sha": "abc123", "branch": "main"}))
        .await;

    let run: serde_json::Value = resp.json();
    run["id"].as_str().expect("expected run id").to_string()
}

// ---------------------------------------------------------------------------
// POST /api/runs/{run_id}/metrics  ->  201 Created
// ---------------------------------------------------------------------------

#[tokio::test]
async fn submit_metrics_batch_returns_201() {
    let server = common::test_app().await;
    let run_id = seed_run(&server).await;

    let body = json!({
        "metrics": [
            {
                "name": "page_load_time",
                "metric_type": "duration",
                "value": 1250.5,
                "unit": "milliseconds",
                "context": "homepage"
            },
            {
                "name": "bundle_size",
                "metric_type": "size",
                "value": 256.0,
                "unit": "kilobytes"
            }
        ]
    });

    let url = format!("/api/runs/{run_id}/metrics");
    let response = server.post(&url).json(&body).await;
    response.assert_status(axum_test::http::StatusCode::CREATED);

    let result: serde_json::Value = response.json();
    let metrics = result["metrics"].as_array().expect("expected metrics array");
    assert_eq!(metrics.len(), 2);

    // Verify first metric.
    assert_eq!(metrics[0]["name"], "page_load_time");
    assert_eq!(metrics[0]["metric_type"], "duration");
    assert_eq!(metrics[0]["value"], 1250.5);
    assert_eq!(metrics[0]["unit"], "milliseconds");
    assert_eq!(metrics[0]["context"], "homepage");

    // Verify second metric.
    assert_eq!(metrics[1]["name"], "bundle_size");
    assert_eq!(metrics[1]["metric_type"], "size");
    assert_eq!(metrics[1]["value"], 256.0);
    assert_eq!(metrics[1]["unit"], "kilobytes");
    assert!(metrics[1]["context"].is_null());
}

#[tokio::test]
async fn submit_empty_metrics_batch() {
    let server = common::test_app().await;
    let run_id = seed_run(&server).await;

    let body = json!({"metrics": []});

    let url = format!("/api/runs/{run_id}/metrics");
    let response = server.post(&url).json(&body).await;
    response.assert_status(axum_test::http::StatusCode::CREATED);

    let result: serde_json::Value = response.json();
    let metrics = result["metrics"].as_array().expect("expected metrics array");
    assert!(metrics.is_empty());
}

#[tokio::test]
async fn submit_metrics_for_nonexistent_run_returns_404() {
    let server = common::test_app().await;

    let fake_run_id = uuid::Uuid::new_v4();
    let body = json!({
        "metrics": [
            {
                "name": "test",
                "metric_type": "numeric",
                "value": 42.0,
                "unit": "count"
            }
        ]
    });

    let url = format!("/api/runs/{fake_run_id}/metrics");
    let response = server.post(&url).json(&body).await;
    response.assert_status(axum_test::http::StatusCode::NOT_FOUND);
}

// ---------------------------------------------------------------------------
// GET /api/runs/{run_id}/metrics  ->  200 OK
// ---------------------------------------------------------------------------

#[tokio::test]
async fn get_metrics_by_run_returns_empty_when_none() {
    let server = common::test_app().await;
    let run_id = seed_run(&server).await;

    let url = format!("/api/runs/{run_id}/metrics");
    let response = server.get(&url).await;
    response.assert_status_ok();

    let result: serde_json::Value = response.json();
    let metrics = result["metrics"].as_array().expect("expected metrics array");
    assert!(metrics.is_empty());
}

#[tokio::test]
async fn get_metrics_by_run_returns_submitted_metrics() {
    let server = common::test_app().await;
    let run_id = seed_run(&server).await;

    // Submit some metrics.
    let submit_body = json!({
        "metrics": [
            {
                "name": "lcp",
                "metric_type": "duration",
                "value": 2500.0,
                "unit": "milliseconds"
            },
            {
                "name": "cls",
                "metric_type": "score",
                "value": 0.1,
                "unit": "points"
            },
            {
                "name": "fid",
                "metric_type": "duration",
                "value": 100.0,
                "unit": "milliseconds"
            }
        ]
    });

    let submit_url = format!("/api/runs/{run_id}/metrics");
    server.post(&submit_url).json(&submit_body).await;

    // Now retrieve them.
    let get_url = format!("/api/runs/{run_id}/metrics");
    let response = server.get(&get_url).await;
    response.assert_status_ok();

    let result: serde_json::Value = response.json();
    let metrics = result["metrics"].as_array().expect("expected metrics array");
    assert_eq!(metrics.len(), 3);
}

// ---------------------------------------------------------------------------
// Metric types coverage
// ---------------------------------------------------------------------------

#[tokio::test]
async fn submit_all_metric_types() {
    let server = common::test_app().await;
    let run_id = seed_run(&server).await;

    let body = json!({
        "metrics": [
            {"name": "dur", "metric_type": "duration", "value": 100.0, "unit": "milliseconds"},
            {"name": "num", "metric_type": "numeric", "value": 42.0, "unit": "count"},
            {"name": "pct", "metric_type": "percentage", "value": 95.5, "unit": "percent"},
            {"name": "scr", "metric_type": "score", "value": 0.9, "unit": "points"},
            {"name": "sz", "metric_type": "size", "value": 1024.0, "unit": "bytes"}
        ]
    });

    let url = format!("/api/runs/{run_id}/metrics");
    let response = server.post(&url).json(&body).await;
    response.assert_status(axum_test::http::StatusCode::CREATED);

    let result: serde_json::Value = response.json();
    let metrics = result["metrics"].as_array().expect("expected metrics array");
    assert_eq!(metrics.len(), 5);

    // Verify each metric type was accepted.
    let types: Vec<&str> = metrics
        .iter()
        .map(|m| m["metric_type"].as_str().unwrap())
        .collect();
    assert!(types.contains(&"duration"));
    assert!(types.contains(&"numeric"));
    assert!(types.contains(&"percentage"));
    assert!(types.contains(&"score"));
    assert!(types.contains(&"size"));
}

// ---------------------------------------------------------------------------
// Metric units coverage
// ---------------------------------------------------------------------------

#[tokio::test]
async fn submit_all_metric_units() {
    let server = common::test_app().await;
    let run_id = seed_run(&server).await;

    let body = json!({
        "metrics": [
            {"name": "a", "metric_type": "duration", "value": 1.0, "unit": "milliseconds"},
            {"name": "b", "metric_type": "duration", "value": 2.0, "unit": "seconds"},
            {"name": "c", "metric_type": "numeric", "value": 3.0, "unit": "count"},
            {"name": "d", "metric_type": "percentage", "value": 4.0, "unit": "percent"},
            {"name": "e", "metric_type": "score", "value": 5.0, "unit": "points"},
            {"name": "f", "metric_type": "size", "value": 6.0, "unit": "bytes"},
            {"name": "g", "metric_type": "size", "value": 7.0, "unit": "kilobytes"},
            {"name": "h", "metric_type": "size", "value": 8.0, "unit": "megabytes"}
        ]
    });

    let url = format!("/api/runs/{run_id}/metrics");
    let response = server.post(&url).json(&body).await;
    response.assert_status(axum_test::http::StatusCode::CREATED);

    let result: serde_json::Value = response.json();
    let metrics = result["metrics"].as_array().expect("expected metrics array");
    assert_eq!(metrics.len(), 8);
}

// ---------------------------------------------------------------------------
// Multiple runs, metrics isolation
// ---------------------------------------------------------------------------

#[tokio::test]
async fn metrics_are_isolated_per_run() {
    let server = common::test_app().await;

    // Seed project and pipeline.
    server
        .post("/api/projects")
        .json(&json!({"slug": "proj", "name": "Project"}))
        .await;
    server
        .post("/api/projects/proj/pipelines")
        .json(&json!({"slug": "pipe", "name": "Pipeline"}))
        .await;

    // Create two runs.
    let resp1 = server
        .post("/api/projects/proj/pipelines/pipe/runs")
        .json(&json!({"commit_sha": "aaa", "branch": "main"}))
        .await;
    let run1: serde_json::Value = resp1.json();
    let run_id_1 = run1["id"].as_str().unwrap();

    let resp2 = server
        .post("/api/projects/proj/pipelines/pipe/runs")
        .json(&json!({"commit_sha": "bbb", "branch": "main"}))
        .await;
    let run2: serde_json::Value = resp2.json();
    let run_id_2 = run2["id"].as_str().unwrap();

    // Submit metrics to run 1.
    server
        .post(&format!("/api/runs/{run_id_1}/metrics"))
        .json(&json!({
            "metrics": [
                {"name": "metric_a", "metric_type": "numeric", "value": 10.0, "unit": "count"},
                {"name": "metric_b", "metric_type": "numeric", "value": 20.0, "unit": "count"}
            ]
        }))
        .await;

    // Submit metrics to run 2.
    server
        .post(&format!("/api/runs/{run_id_2}/metrics"))
        .json(&json!({
            "metrics": [
                {"name": "metric_a", "metric_type": "numeric", "value": 30.0, "unit": "count"}
            ]
        }))
        .await;

    // Get metrics for run 1 -> should have 2.
    let resp = server
        .get(&format!("/api/runs/{run_id_1}/metrics"))
        .await;
    resp.assert_status_ok();
    let body: serde_json::Value = resp.json();
    assert_eq!(body["metrics"].as_array().unwrap().len(), 2);

    // Get metrics for run 2 -> should have 1.
    let resp = server
        .get(&format!("/api/runs/{run_id_2}/metrics"))
        .await;
    resp.assert_status_ok();
    let body: serde_json::Value = resp.json();
    assert_eq!(body["metrics"].as_array().unwrap().len(), 1);
}
