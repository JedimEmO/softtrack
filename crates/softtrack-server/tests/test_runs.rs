mod common;

use serde_json::json;

/// Helper: creates a project and a pipeline, returns nothing (assumes success).
async fn seed_project_and_pipeline(server: &axum_test::TestServer) {
    server
        .post("/api/projects")
        .json(&json!({"slug": "proj", "name": "Project"}))
        .await;

    server
        .post("/api/projects/proj/pipelines")
        .json(&json!({"slug": "pipe", "name": "Pipeline"}))
        .await;
}

// ---------------------------------------------------------------------------
// POST /api/projects/{slug}/pipelines/{pipeline}/runs  ->  201 Created
// ---------------------------------------------------------------------------

#[tokio::test]
async fn create_run_returns_201() {
    let server = common::test_app().await;
    seed_project_and_pipeline(&server).await;

    let body = json!({
        "commit_sha": "abc123def456",
        "branch": "main",
        "metadata": {"ci": "github-actions"}
    });

    let response = server
        .post("/api/projects/proj/pipelines/pipe/runs")
        .json(&body)
        .await;
    response.assert_status(axum_test::http::StatusCode::CREATED);

    let run: serde_json::Value = response.json();
    assert_eq!(run["commit_sha"], "abc123def456");
    assert_eq!(run["branch"], "main");
    assert_eq!(run["status"], "in_progress");
    assert_eq!(run["metadata"]["ci"], "github-actions");
    assert!(run["finished_at"].is_null());
}

#[tokio::test]
async fn create_run_without_metadata() {
    let server = common::test_app().await;
    seed_project_and_pipeline(&server).await;

    let body = json!({
        "commit_sha": "deadbeef",
        "branch": "feature/x"
    });

    let response = server
        .post("/api/projects/proj/pipelines/pipe/runs")
        .json(&body)
        .await;
    response.assert_status(axum_test::http::StatusCode::CREATED);

    let run: serde_json::Value = response.json();
    assert_eq!(run["commit_sha"], "deadbeef");
    assert_eq!(run["branch"], "feature/x");
    assert!(run["metadata"].is_null());
}

#[tokio::test]
async fn create_run_for_nonexistent_pipeline_returns_404() {
    let server = common::test_app().await;

    // Create project but no pipeline.
    server
        .post("/api/projects")
        .json(&json!({"slug": "proj", "name": "Project"}))
        .await;

    let body = json!({
        "commit_sha": "abc123",
        "branch": "main"
    });

    let response = server
        .post("/api/projects/proj/pipelines/nope/runs")
        .json(&body)
        .await;
    response.assert_status(axum_test::http::StatusCode::NOT_FOUND);
}

// ---------------------------------------------------------------------------
// GET /api/projects/{slug}/pipelines/{pipeline}/runs  ->  200 OK
// ---------------------------------------------------------------------------

#[tokio::test]
async fn list_runs_returns_empty_when_none_exist() {
    let server = common::test_app().await;
    seed_project_and_pipeline(&server).await;

    let response = server
        .get("/api/projects/proj/pipelines/pipe/runs")
        .await;
    response.assert_status_ok();

    let body: serde_json::Value = response.json();
    let runs = body["runs"].as_array().expect("expected runs array");
    assert!(runs.is_empty());
}

#[tokio::test]
async fn list_runs_returns_created_runs() {
    let server = common::test_app().await;
    seed_project_and_pipeline(&server).await;

    server
        .post("/api/projects/proj/pipelines/pipe/runs")
        .json(&json!({"commit_sha": "aaa", "branch": "main"}))
        .await;
    server
        .post("/api/projects/proj/pipelines/pipe/runs")
        .json(&json!({"commit_sha": "bbb", "branch": "main"}))
        .await;

    let response = server
        .get("/api/projects/proj/pipelines/pipe/runs")
        .await;
    response.assert_status_ok();

    let body: serde_json::Value = response.json();
    let runs = body["runs"].as_array().expect("expected runs array");
    assert_eq!(runs.len(), 2);
}

// ---------------------------------------------------------------------------
// GET /api/projects/{slug}/pipelines/{pipeline}/runs/{run_id}  ->  200 OK
// ---------------------------------------------------------------------------

#[tokio::test]
async fn get_run_by_id() {
    let server = common::test_app().await;
    seed_project_and_pipeline(&server).await;

    let create_response = server
        .post("/api/projects/proj/pipelines/pipe/runs")
        .json(&json!({"commit_sha": "sha111", "branch": "main"}))
        .await;
    let created_run: serde_json::Value = create_response.json();
    let run_id = created_run["id"].as_str().expect("expected run id as string");

    let url = format!("/api/projects/proj/pipelines/pipe/runs/{run_id}");
    let response = server.get(&url).await;
    response.assert_status_ok();

    let run: serde_json::Value = response.json();
    assert_eq!(run["commit_sha"], "sha111");
    assert_eq!(run["branch"], "main");
}

// ---------------------------------------------------------------------------
// PATCH /api/projects/{slug}/pipelines/{pipeline}/runs/{run_id}  ->  200 OK
// ---------------------------------------------------------------------------

#[tokio::test]
async fn update_run_status_to_completed() {
    let server = common::test_app().await;
    seed_project_and_pipeline(&server).await;

    let create_response = server
        .post("/api/projects/proj/pipelines/pipe/runs")
        .json(&json!({"commit_sha": "sha222", "branch": "main"}))
        .await;
    let created_run: serde_json::Value = create_response.json();
    let run_id = created_run["id"].as_str().expect("expected run id as string");

    let url = format!("/api/projects/proj/pipelines/pipe/runs/{run_id}");
    let response = server
        .patch(&url)
        .json(&json!({"status": "completed"}))
        .await;
    response.assert_status_ok();

    let run: serde_json::Value = response.json();
    assert_eq!(run["status"], "completed");
    assert!(
        !run["finished_at"].is_null(),
        "finished_at should be set when status is completed"
    );
}

#[tokio::test]
async fn update_run_status_to_failed() {
    let server = common::test_app().await;
    seed_project_and_pipeline(&server).await;

    let create_response = server
        .post("/api/projects/proj/pipelines/pipe/runs")
        .json(&json!({"commit_sha": "sha333", "branch": "develop"}))
        .await;
    let created_run: serde_json::Value = create_response.json();
    let run_id = created_run["id"].as_str().expect("expected run id as string");

    let url = format!("/api/projects/proj/pipelines/pipe/runs/{run_id}");
    let response = server
        .patch(&url)
        .json(&json!({"status": "failed"}))
        .await;
    response.assert_status_ok();

    let run: serde_json::Value = response.json();
    assert_eq!(run["status"], "failed");
    assert!(
        !run["finished_at"].is_null(),
        "finished_at should be set when status is failed"
    );
}

#[tokio::test]
async fn update_run_status_keeps_in_progress() {
    let server = common::test_app().await;
    seed_project_and_pipeline(&server).await;

    let create_response = server
        .post("/api/projects/proj/pipelines/pipe/runs")
        .json(&json!({"commit_sha": "sha444", "branch": "main"}))
        .await;
    let created_run: serde_json::Value = create_response.json();
    let run_id = created_run["id"].as_str().expect("expected run id as string");

    let url = format!("/api/projects/proj/pipelines/pipe/runs/{run_id}");
    let response = server
        .patch(&url)
        .json(&json!({"status": "in_progress"}))
        .await;
    response.assert_status_ok();

    let run: serde_json::Value = response.json();
    assert_eq!(run["status"], "in_progress");
    assert!(
        run["finished_at"].is_null(),
        "finished_at should remain null for in_progress"
    );
}
