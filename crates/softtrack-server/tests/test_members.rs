mod common;

use softtrack_core::models::NewUser;

// ---------------------------------------------------------------------------
// Helper: create a project via HTTP, return slug
// ---------------------------------------------------------------------------
async fn create_project(server: &axum_test::TestServer, slug: &str, name: &str) {
    server
        .post("/api/projects")
        .json(&serde_json::json!({
            "slug": slug,
            "name": name,
        }))
        .await
        .assert_status(http::StatusCode::CREATED);
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[tokio::test]
async fn add_member_by_email() {
    let (server, state) = common::test_app_with_state().await;

    // Create a second user directly in the repo
    let user2 = state
        .user_repo
        .create(&NewUser {
            email: "user2@example.com".to_string(),
            display_name: "User Two".to_string(),
            avatar_url: None,
            oauth_provider: None,
            oauth_id: None,
        })
        .await
        .unwrap();

    create_project(&server, "proj-1", "Project 1").await;

    let resp = server
        .post("/api/projects/proj-1/members")
        .json(&serde_json::json!({
            "email": "user2@example.com",
            "role": "viewer",
        }))
        .await;

    resp.assert_status(http::StatusCode::CREATED);

    let body: serde_json::Value = resp.json();
    assert_eq!(body["email"], "user2@example.com");
    assert_eq!(body["role"], "viewer");
    assert_eq!(body["user_id"], user2.id.0.to_string());
}

#[tokio::test]
async fn add_nonexistent_email_returns_404() {
    let (server, _state) = common::test_app_with_state().await;

    create_project(&server, "proj-1", "Project 1").await;

    let resp = server
        .post("/api/projects/proj-1/members")
        .json(&serde_json::json!({
            "email": "nobody@example.com",
            "role": "viewer",
        }))
        .await;

    resp.assert_status(http::StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn list_members_includes_creator_as_admin() {
    let (server, _state) = common::test_app_with_state().await;

    create_project(&server, "proj-1", "Project 1").await;

    let resp = server.get("/api/projects/proj-1/members").await;
    resp.assert_status_ok();

    let body: serde_json::Value = resp.json();
    let members = body["members"].as_array().unwrap();
    assert_eq!(members.len(), 1);
    assert_eq!(members[0]["email"], "test@example.com");
    assert_eq!(members[0]["role"], "admin");
}

#[tokio::test]
async fn update_member_role() {
    let (server, state) = common::test_app_with_state().await;

    let user2 = state
        .user_repo
        .create(&NewUser {
            email: "user2@example.com".to_string(),
            display_name: "User Two".to_string(),
            avatar_url: None,
            oauth_provider: None,
            oauth_id: None,
        })
        .await
        .unwrap();

    create_project(&server, "proj-1", "Project 1").await;

    // Add user2 as viewer
    server
        .post("/api/projects/proj-1/members")
        .json(&serde_json::json!({
            "email": "user2@example.com",
            "role": "viewer",
        }))
        .await
        .assert_status(http::StatusCode::CREATED);

    // Update to member
    let resp = server
        .put(&format!("/api/projects/proj-1/members/{}", user2.id.0))
        .json(&serde_json::json!({
            "role": "member",
        }))
        .await;

    resp.assert_status_ok();
    let body: serde_json::Value = resp.json();
    assert_eq!(body["role"], "member");
}

#[tokio::test]
async fn remove_member() {
    let (server, state) = common::test_app_with_state().await;

    let user2 = state
        .user_repo
        .create(&NewUser {
            email: "user2@example.com".to_string(),
            display_name: "User Two".to_string(),
            avatar_url: None,
            oauth_provider: None,
            oauth_id: None,
        })
        .await
        .unwrap();

    create_project(&server, "proj-1", "Project 1").await;

    // Add user2
    server
        .post("/api/projects/proj-1/members")
        .json(&serde_json::json!({
            "email": "user2@example.com",
            "role": "viewer",
        }))
        .await
        .assert_status(http::StatusCode::CREATED);

    // Remove user2
    let resp = server
        .delete(&format!("/api/projects/proj-1/members/{}", user2.id.0))
        .await;
    resp.assert_status(http::StatusCode::NO_CONTENT);

    // Verify only creator remains
    let list_resp = server.get("/api/projects/proj-1/members").await;
    let body: serde_json::Value = list_resp.json();
    let members = body["members"].as_array().unwrap();
    assert_eq!(members.len(), 1);
}

#[tokio::test]
async fn list_projects_only_returns_user_projects() {
    let (server, state) = common::test_app_with_state().await;

    // User A (test@example.com) creates a project
    create_project(&server, "proj-a", "Project A").await;

    // Create user B and get a JWT for them
    let user_b = state
        .user_repo
        .create(&NewUser {
            email: "userb@example.com".to_string(),
            display_name: "User B".to_string(),
            avatar_url: None,
            oauth_provider: None,
            oauth_id: None,
        })
        .await
        .unwrap();

    let token_b = softtrack_server::auth::provider::create_jwt(
        &user_b.id.0.to_string(),
        "test-secret-key-for-integration-tests",
        86400,
    )
    .unwrap();

    // User B lists projects — should be empty
    let auth_b = format!("Bearer {}", token_b);
    let resp = server
        .get("/api/projects")
        .clear_headers()
        .authorization(&auth_b)
        .await;

    resp.assert_status_ok();
    let body: serde_json::Value = resp.json();
    let projects = body["projects"].as_array().unwrap();
    assert!(projects.is_empty(), "user B should see no projects");

    // Add user B as member of proj-a
    server
        .post("/api/projects/proj-a/members")
        .json(&serde_json::json!({
            "email": "userb@example.com",
            "role": "viewer",
        }))
        .await
        .assert_status(http::StatusCode::CREATED);

    // User B lists projects — should now see proj-a
    let resp = server
        .get("/api/projects")
        .clear_headers()
        .authorization(&auth_b)
        .await;

    resp.assert_status_ok();
    let body: serde_json::Value = resp.json();
    let projects = body["projects"].as_array().unwrap();
    assert_eq!(projects.len(), 1);
    assert_eq!(projects[0]["slug"], "proj-a");
}
