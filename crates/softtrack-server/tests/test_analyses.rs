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

/// Seed a run and upload a screenshot. Returns (run_id, screenshot_id).
async fn seed_run_with_screenshot(server: &axum_test::TestServer) -> (String, String) {
    let run_id = seed_run(server).await;

    // Upload a minimal PNG screenshot (1x1 pixel)
    let png_data: Vec<u8> = vec![
        0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, // PNG signature
        0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52, // IHDR chunk
        0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, // 1x1
        0x08, 0x02, 0x00, 0x00, 0x00, 0x90, 0x77, 0x53, 0xDE, // color type RGB
        0x00, 0x00, 0x00, 0x0C, 0x49, 0x44, 0x41, 0x54, // IDAT chunk
        0x08, 0xD7, 0x63, 0xF8, 0xCF, 0xC0, 0x00, 0x00, 0x00, 0x02, 0x00, 0x01, 0xE2, 0x21, 0xBC,
        0x33, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, // IEND chunk
        0xAE, 0x42, 0x60, 0x82,
    ];

    let boundary = "----boundary123";
    let body = format!(
        "--{boundary}\r\nContent-Disposition: form-data; name=\"name\"\r\n\r\nhomepage\r\n--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"homepage.png\"\r\nContent-Type: image/png\r\n\r\n"
    );
    let mut multipart_body = body.into_bytes();
    multipart_body.extend_from_slice(&png_data);
    multipart_body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());

    let url = format!("/api/runs/{run_id}/screenshots");
    let resp = server
        .post(&url)
        .content_type(&format!("multipart/form-data; boundary={boundary}"))
        .bytes(multipart_body.into())
        .await;

    let screenshot: serde_json::Value = resp.json();
    let screenshot_id = screenshot["screenshot"]["id"]
        .as_str()
        .expect("expected screenshot id")
        .to_string();

    (run_id, screenshot_id)
}

// ---------------------------------------------------------------------------
// POST /api/runs/{run_id}/analyses  ->  201 Created
// ---------------------------------------------------------------------------

#[tokio::test]
async fn submit_analyses_batch_returns_201() {
    let server = common::test_app().await;
    let run_id = seed_run(&server).await;

    let body = json!({
        "analyses": [
            {
                "name": "homepage-accessibility",
                "body": "All elements have appropriate ARIA labels. Color contrast meets WCAG AA.",
                "source_model": "claude-sonnet-4"
            },
            {
                "name": "homepage-layout",
                "body": "Minor alignment issue in footer. Header spacing looks good.",
                "source_model": "gpt-4o"
            }
        ]
    });

    let url = format!("/api/runs/{run_id}/analyses");
    let response = server.post(&url).json(&body).await;
    response.assert_status(axum_test::http::StatusCode::CREATED);

    let result: serde_json::Value = response.json();
    let analyses = result["analyses"]
        .as_array()
        .expect("expected analyses array");
    assert_eq!(analyses.len(), 2);

    assert_eq!(analyses[0]["name"], "homepage-accessibility");
    assert_eq!(
        analyses[0]["body"],
        "All elements have appropriate ARIA labels. Color contrast meets WCAG AA."
    );
    assert_eq!(analyses[0]["source_model"], "claude-sonnet-4");
    assert!(analyses[0]["screenshot_id"].is_null());

    assert_eq!(analyses[1]["name"], "homepage-layout");
    assert_eq!(analyses[1]["source_model"], "gpt-4o");
}

#[tokio::test]
async fn submit_empty_analyses_batch() {
    let server = common::test_app().await;
    let run_id = seed_run(&server).await;

    let body = json!({"analyses": []});

    let url = format!("/api/runs/{run_id}/analyses");
    let response = server.post(&url).json(&body).await;
    response.assert_status(axum_test::http::StatusCode::CREATED);

    let result: serde_json::Value = response.json();
    let analyses = result["analyses"]
        .as_array()
        .expect("expected analyses array");
    assert!(analyses.is_empty());
}

#[tokio::test]
async fn submit_analyses_for_nonexistent_run_returns_404() {
    let server = common::test_app().await;

    let fake_run_id = uuid::Uuid::new_v4();
    let body = json!({
        "analyses": [
            {
                "name": "test",
                "body": "Looks good."
            }
        ]
    });

    let url = format!("/api/runs/{fake_run_id}/analyses");
    let response = server.post(&url).json(&body).await;
    response.assert_status(axum_test::http::StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn submit_analysis_with_screenshot_id() {
    let server = common::test_app().await;
    let (run_id, screenshot_id) = seed_run_with_screenshot(&server).await;

    let body = json!({
        "analyses": [
            {
                "name": "homepage-accessibility",
                "body": "Screenshot passes all accessibility checks.",
                "source_model": "claude-sonnet-4",
                "screenshot_id": screenshot_id
            }
        ]
    });

    let url = format!("/api/runs/{run_id}/analyses");
    let response = server.post(&url).json(&body).await;
    response.assert_status(axum_test::http::StatusCode::CREATED);

    let result: serde_json::Value = response.json();
    let analyses = result["analyses"]
        .as_array()
        .expect("expected analyses array");
    assert_eq!(analyses.len(), 1);
    assert_eq!(analyses[0]["screenshot_id"], screenshot_id);
}

#[tokio::test]
async fn submit_analysis_without_source_model() {
    let server = common::test_app().await;
    let run_id = seed_run(&server).await;

    let body = json!({
        "analyses": [
            {
                "name": "manual-review",
                "body": "Looks fine to me."
            }
        ]
    });

    let url = format!("/api/runs/{run_id}/analyses");
    let response = server.post(&url).json(&body).await;
    response.assert_status(axum_test::http::StatusCode::CREATED);

    let result: serde_json::Value = response.json();
    let analyses = result["analyses"].as_array().unwrap();
    assert_eq!(analyses[0]["name"], "manual-review");
    assert!(analyses[0]["source_model"].is_null());
}

// ---------------------------------------------------------------------------
// GET /api/runs/{run_id}/analyses  ->  200 OK
// ---------------------------------------------------------------------------

#[tokio::test]
async fn get_analyses_by_run_returns_empty_when_none() {
    let server = common::test_app().await;
    let run_id = seed_run(&server).await;

    let url = format!("/api/runs/{run_id}/analyses");
    let response = server.get(&url).await;
    response.assert_status_ok();

    let result: serde_json::Value = response.json();
    let analyses = result["analyses"]
        .as_array()
        .expect("expected analyses array");
    assert!(analyses.is_empty());
}

#[tokio::test]
async fn get_analyses_by_run_returns_submitted_analyses() {
    let server = common::test_app().await;
    let run_id = seed_run(&server).await;

    let submit_body = json!({
        "analyses": [
            {"name": "a11y", "body": "OK", "source_model": "claude-sonnet-4"},
            {"name": "layout", "body": "Broken", "source_model": "gpt-4o"},
            {"name": "perf", "body": "Normal"}
        ]
    });

    let submit_url = format!("/api/runs/{run_id}/analyses");
    server.post(&submit_url).json(&submit_body).await;

    let get_url = format!("/api/runs/{run_id}/analyses");
    let response = server.get(&get_url).await;
    response.assert_status_ok();

    let result: serde_json::Value = response.json();
    let analyses = result["analyses"]
        .as_array()
        .expect("expected analyses array");
    assert_eq!(analyses.len(), 3);
}

// ---------------------------------------------------------------------------
// Run isolation
// ---------------------------------------------------------------------------

#[tokio::test]
async fn analyses_are_isolated_per_run() {
    let server = common::test_app().await;

    server
        .post("/api/projects")
        .json(&json!({"slug": "proj", "name": "Project"}))
        .await;
    server
        .post("/api/projects/proj/pipelines")
        .json(&json!({"slug": "pipe", "name": "Pipeline"}))
        .await;

    let resp1 = server
        .post("/api/projects/proj/pipelines/pipe/runs")
        .json(&json!({"commit_sha": "aaa", "branch": "main"}))
        .await;
    let run_id_1 = resp1.json::<serde_json::Value>()["id"]
        .as_str()
        .unwrap()
        .to_string();

    let resp2 = server
        .post("/api/projects/proj/pipelines/pipe/runs")
        .json(&json!({"commit_sha": "bbb", "branch": "main"}))
        .await;
    let run_id_2 = resp2.json::<serde_json::Value>()["id"]
        .as_str()
        .unwrap()
        .to_string();

    server
        .post(&format!("/api/runs/{run_id_1}/analyses"))
        .json(&json!({
            "analyses": [
                {"name": "a", "body": "ok"},
                {"name": "b", "body": "bad"}
            ]
        }))
        .await;

    server
        .post(&format!("/api/runs/{run_id_2}/analyses"))
        .json(&json!({
            "analyses": [
                {"name": "a", "body": "meh"}
            ]
        }))
        .await;

    let resp = server
        .get(&format!("/api/runs/{run_id_1}/analyses"))
        .await;
    resp.assert_status_ok();
    let body: serde_json::Value = resp.json();
    assert_eq!(body["analyses"].as_array().unwrap().len(), 2);

    let resp = server
        .get(&format!("/api/runs/{run_id_2}/analyses"))
        .await;
    resp.assert_status_ok();
    let body: serde_json::Value = resp.json();
    assert_eq!(body["analyses"].as_array().unwrap().len(), 1);
}

// ---------------------------------------------------------------------------
// Comparison
// ---------------------------------------------------------------------------

#[tokio::test]
async fn compare_analyses_between_runs() {
    let server = common::test_app().await;

    server
        .post("/api/projects")
        .json(&json!({"slug": "proj", "name": "Project"}))
        .await;
    server
        .post("/api/projects/proj/pipelines")
        .json(&json!({"slug": "pipe", "name": "Pipeline"}))
        .await;

    let resp1 = server
        .post("/api/projects/proj/pipelines/pipe/runs")
        .json(&json!({"commit_sha": "aaa", "branch": "main"}))
        .await;
    let run_id_1 = resp1.json::<serde_json::Value>()["id"]
        .as_str()
        .unwrap()
        .to_string();

    let resp2 = server
        .post("/api/projects/proj/pipelines/pipe/runs")
        .json(&json!({"commit_sha": "bbb", "branch": "main"}))
        .await;
    let run_id_2 = resp2.json::<serde_json::Value>()["id"]
        .as_str()
        .unwrap()
        .to_string();

    server
        .post(&format!("/api/runs/{run_id_1}/analyses"))
        .json(&json!({
            "analyses": [
                {"name": "a11y-check", "body": "Good accessibility overall.", "source_model": "claude-sonnet-4"},
                {"name": "layout-check", "body": "Minor spacing issue in nav.", "source_model": "gpt-4o"}
            ]
        }))
        .await;

    server
        .post(&format!("/api/runs/{run_id_2}/analyses"))
        .json(&json!({
            "analyses": [
                {"name": "a11y-check", "body": "Accessibility regression: missing alt text.", "source_model": "claude-sonnet-4"},
                {"name": "layout-check", "body": "All spacing issues fixed.", "source_model": "gpt-4o"}
            ]
        }))
        .await;

    let url = format!("/api/compare/runs/{run_id_1}/{run_id_2}/analyses");
    let response = server.get(&url).await;
    response.assert_status_ok();

    let result: serde_json::Value = response.json();
    let comparisons = result["comparisons"].as_array().unwrap();
    assert_eq!(comparisons.len(), 2);

    // Comparisons are sorted by name.
    assert_eq!(comparisons[0]["analysis_name"], "a11y-check");
    assert_eq!(comparisons[0]["body_a"], "Good accessibility overall.");
    assert_eq!(
        comparisons[0]["body_b"],
        "Accessibility regression: missing alt text."
    );

    assert_eq!(comparisons[1]["analysis_name"], "layout-check");
    assert_eq!(comparisons[1]["body_a"], "Minor spacing issue in nav.");
    assert_eq!(comparisons[1]["body_b"], "All spacing issues fixed.");
}

// ---------------------------------------------------------------------------
// Metadata field
// ---------------------------------------------------------------------------

#[tokio::test]
async fn submit_analysis_with_metadata() {
    let server = common::test_app().await;
    let run_id = seed_run(&server).await;

    let body = json!({
        "analyses": [
            {
                "name": "test",
                "body": "Analysis complete.",
                "source_model": "claude-sonnet-4",
                "metadata": {
                    "model_params": {"temperature": 0.2},
                    "findings": ["contrast ok", "labels present"]
                }
            }
        ]
    });

    let url = format!("/api/runs/{run_id}/analyses");
    let response = server.post(&url).json(&body).await;
    response.assert_status(axum_test::http::StatusCode::CREATED);

    let result: serde_json::Value = response.json();
    let analysis = &result["analyses"][0];
    assert_eq!(analysis["metadata"]["model_params"]["temperature"], 0.2);
    assert_eq!(analysis["metadata"]["findings"][0], "contrast ok");
}
