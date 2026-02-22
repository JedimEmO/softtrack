mod common;

use serde_json::json;

// ---------------------------------------------------------------------------
// POST /api/projects  ->  201 Created
// ---------------------------------------------------------------------------

#[tokio::test]
async fn create_project_returns_201_with_project_data() {
    let server = common::test_app().await;

    let body = json!({
        "slug": "my-project",
        "name": "My Project",
        "description": "A test project"
    });

    let response = server.post("/api/projects").json(&body).await;
    response.assert_status(axum_test::http::StatusCode::CREATED);

    let project: serde_json::Value = response.json();
    assert_eq!(project["slug"], "my-project");
    assert_eq!(project["name"], "My Project");
    assert_eq!(project["description"], "A test project");
    assert!(project["id"].is_object() || project["id"].is_string(),
        "expected id to be present");
}

#[tokio::test]
async fn create_project_without_description() {
    let server = common::test_app().await;

    let body = json!({
        "slug": "no-desc",
        "name": "No Description"
    });

    let response = server.post("/api/projects").json(&body).await;
    response.assert_status(axum_test::http::StatusCode::CREATED);

    let project: serde_json::Value = response.json();
    assert_eq!(project["slug"], "no-desc");
    assert_eq!(project["name"], "No Description");
    assert!(project["description"].is_null());
}

#[tokio::test]
async fn create_duplicate_slug_returns_conflict() {
    let server = common::test_app().await;

    let body = json!({
        "slug": "dup",
        "name": "First"
    });

    let resp1 = server.post("/api/projects").json(&body).await;
    resp1.assert_status(axum_test::http::StatusCode::CREATED);

    let body2 = json!({
        "slug": "dup",
        "name": "Second"
    });

    let resp2 = server.post("/api/projects").json(&body2).await;
    resp2.assert_status(axum_test::http::StatusCode::CONFLICT);
}

// ---------------------------------------------------------------------------
// GET /api/projects  ->  200 OK
// ---------------------------------------------------------------------------

#[tokio::test]
async fn list_projects_returns_empty_list() {
    let server = common::test_app().await;

    let response = server.get("/api/projects").await;
    response.assert_status_ok();

    let body: serde_json::Value = response.json();
    let projects = body["projects"].as_array().expect("expected projects array");
    assert!(projects.is_empty());
}

#[tokio::test]
async fn list_projects_returns_created_projects() {
    let server = common::test_app().await;

    server
        .post("/api/projects")
        .json(&json!({"slug": "alpha", "name": "Alpha"}))
        .await;
    server
        .post("/api/projects")
        .json(&json!({"slug": "beta", "name": "Beta"}))
        .await;

    let response = server.get("/api/projects").await;
    response.assert_status_ok();

    let body: serde_json::Value = response.json();
    let projects = body["projects"].as_array().expect("expected projects array");
    assert_eq!(projects.len(), 2);
}

// ---------------------------------------------------------------------------
// GET /api/projects/{slug}  ->  200 OK
// ---------------------------------------------------------------------------

#[tokio::test]
async fn get_project_by_slug() {
    let server = common::test_app().await;

    server
        .post("/api/projects")
        .json(&json!({"slug": "webapp", "name": "Web App", "description": "The web app"}))
        .await;

    let response = server.get("/api/projects/webapp").await;
    response.assert_status_ok();

    let project: serde_json::Value = response.json();
    assert_eq!(project["slug"], "webapp");
    assert_eq!(project["name"], "Web App");
    assert_eq!(project["description"], "The web app");
}

#[tokio::test]
async fn get_nonexistent_project_returns_404() {
    let server = common::test_app().await;

    let response = server.get("/api/projects/does-not-exist").await;
    response.assert_status(axum_test::http::StatusCode::NOT_FOUND);
}

// ---------------------------------------------------------------------------
// PUT /api/projects/{slug}  ->  200 OK
// ---------------------------------------------------------------------------

#[tokio::test]
async fn update_project_name() {
    let server = common::test_app().await;

    server
        .post("/api/projects")
        .json(&json!({"slug": "proj", "name": "Original"}))
        .await;

    let response = server
        .put("/api/projects/proj")
        .json(&json!({"name": "Updated"}))
        .await;
    response.assert_status_ok();

    let project: serde_json::Value = response.json();
    assert_eq!(project["name"], "Updated");
    assert_eq!(project["slug"], "proj");
}

#[tokio::test]
async fn update_project_description() {
    let server = common::test_app().await;

    server
        .post("/api/projects")
        .json(&json!({"slug": "proj", "name": "Test"}))
        .await;

    let response = server
        .put("/api/projects/proj")
        .json(&json!({"description": "New description"}))
        .await;
    response.assert_status_ok();

    let project: serde_json::Value = response.json();
    assert_eq!(project["description"], "New description");
}

#[tokio::test]
async fn update_nonexistent_project_returns_404() {
    let server = common::test_app().await;

    let response = server
        .put("/api/projects/ghost")
        .json(&json!({"name": "Ghost"}))
        .await;
    response.assert_status(axum_test::http::StatusCode::NOT_FOUND);
}

// ---------------------------------------------------------------------------
// DELETE /api/projects/{slug}  ->  204 No Content
// ---------------------------------------------------------------------------

#[tokio::test]
async fn delete_project() {
    let server = common::test_app().await;

    server
        .post("/api/projects")
        .json(&json!({"slug": "to-delete", "name": "Delete Me"}))
        .await;

    let response = server.delete("/api/projects/to-delete").await;
    response.assert_status(axum_test::http::StatusCode::NO_CONTENT);

    // Verify it is gone.
    let get_response = server.get("/api/projects/to-delete").await;
    get_response.assert_status(axum_test::http::StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn delete_nonexistent_project_returns_404() {
    let server = common::test_app().await;

    let response = server.delete("/api/projects/nope").await;
    response.assert_status(axum_test::http::StatusCode::NOT_FOUND);
}

// ---------------------------------------------------------------------------
// POST /api/projects/{slug}/pipelines  ->  201 Created
// ---------------------------------------------------------------------------

#[tokio::test]
async fn create_pipeline_under_project() {
    let server = common::test_app().await;

    // Create the parent project first.
    server
        .post("/api/projects")
        .json(&json!({"slug": "proj", "name": "Project"}))
        .await;

    let body = json!({
        "slug": "ci-pipeline",
        "name": "CI Pipeline",
        "description": "Continuous integration"
    });

    let response = server
        .post("/api/projects/proj/pipelines")
        .json(&body)
        .await;
    response.assert_status(axum_test::http::StatusCode::CREATED);

    let pipeline: serde_json::Value = response.json();
    assert_eq!(pipeline["slug"], "ci-pipeline");
    assert_eq!(pipeline["name"], "CI Pipeline");
    assert_eq!(pipeline["description"], "Continuous integration");
}

#[tokio::test]
async fn create_pipeline_for_nonexistent_project_returns_404() {
    let server = common::test_app().await;

    let body = json!({
        "slug": "pipe",
        "name": "Pipeline"
    });

    let response = server
        .post("/api/projects/no-project/pipelines")
        .json(&body)
        .await;
    response.assert_status(axum_test::http::StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn list_pipelines_for_project() {
    let server = common::test_app().await;

    server
        .post("/api/projects")
        .json(&json!({"slug": "proj", "name": "Project"}))
        .await;

    server
        .post("/api/projects/proj/pipelines")
        .json(&json!({"slug": "pipe-a", "name": "Pipeline A"}))
        .await;
    server
        .post("/api/projects/proj/pipelines")
        .json(&json!({"slug": "pipe-b", "name": "Pipeline B"}))
        .await;

    let response = server.get("/api/projects/proj/pipelines").await;
    response.assert_status_ok();

    let body: serde_json::Value = response.json();
    let pipelines = body["pipelines"].as_array().expect("expected pipelines array");
    assert_eq!(pipelines.len(), 2);
}
