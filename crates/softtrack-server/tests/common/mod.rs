use std::sync::Arc;

use axum_test::TestServer;
use softtrack_core::models::NewUser;
use softtrack_core::repositories::UserRepo;
use softtrack_core::test_utils::*;
use softtrack_diff::pixel_diff::DiffService;
use softtrack_server::app::{AppState, build_router};
use softtrack_server::config::AppConfig;

/// Build a [`TestServer`] backed entirely by in-memory repositories and storage,
/// also returning the `AppState` so tests can create additional users via repos.
pub async fn test_app_with_state() -> (TestServer, Arc<AppState>) {
    let blob_storage = Arc::new(InMemoryBlobStorage::new());
    let diff_service = Arc::new(DiffService::new(blob_storage.clone()));

    let config = AppConfig {
        host: "127.0.0.1".to_string(),
        port: 0,
        database_url: None,
        storage_path: "/tmp/softtrack-test".to_string(),
        jwt_secret: "test-secret-key-for-integration-tests".to_string(),
        in_memory: true,
        oauth_github_client_id: None,
        oauth_github_client_secret: None,
        oauth_redirect_base_url: None,
    };

    let user_repo = Arc::new(InMemoryUserRepo::new());

    let test_user = user_repo
        .create(&NewUser {
            email: "test@example.com".to_string(),
            display_name: "Test User".to_string(),
            avatar_url: None,
            oauth_provider: None,
            oauth_id: None,
        })
        .await
        .expect("failed to create test user");

    let token = softtrack_server::auth::provider::create_jwt(
        &test_user.id.0.to_string(),
        &config.jwt_secret,
        86400,
    )
    .expect("failed to create test JWT");

    let state = Arc::new(AppState {
        project_repo: Arc::new(InMemoryProjectRepo::new()),
        pipeline_repo: Arc::new(InMemoryPipelineRepo::new()),
        run_repo: Arc::new(InMemoryRunRepo::new()),
        metric_repo: Arc::new(InMemoryMetricRepo::new()),
        screenshot_repo: Arc::new(InMemoryScreenshotRepo::new()),
        analysis_repo: Arc::new(InMemoryAnalysisRepo::new()),
        baseline_repo: Arc::new(InMemoryBaselineRepo::new()),
        user_repo,
        api_key_repo: Arc::new(InMemoryApiKeyRepo::new()),
        project_member_repo: Arc::new(InMemoryProjectMemberRepo::new()),
        blob_storage,
        diff_service,
        local_provider: None,
        session_service: None,
        config,
    });

    let router = build_router(state.clone());
    let mut server = TestServer::new(router).expect("failed to create TestServer");
    server.add_header(
        http::header::AUTHORIZATION,
        format!("Bearer {}", token)
            .parse::<http::HeaderValue>()
            .unwrap(),
    );
    (server, state)
}

/// Build a [`TestServer`] backed entirely by in-memory repositories and storage.
///
/// Every call creates an isolated server with fresh (empty) state, so tests
/// never interfere with each other. A test user is created and its JWT is set
/// as the default `Authorization` header on all requests.
pub async fn test_app() -> TestServer {
    let blob_storage = Arc::new(InMemoryBlobStorage::new());
    let diff_service = Arc::new(DiffService::new(blob_storage.clone()));

    let config = AppConfig {
        host: "127.0.0.1".to_string(),
        port: 0,
        database_url: None,
        storage_path: "/tmp/softtrack-test".to_string(),
        jwt_secret: "test-secret-key-for-integration-tests".to_string(),
        in_memory: true,
        oauth_github_client_id: None,
        oauth_github_client_secret: None,
        oauth_redirect_base_url: None,
    };

    let user_repo = Arc::new(InMemoryUserRepo::new());

    // Create a test user so that JWT authentication succeeds.
    let test_user = user_repo
        .create(&NewUser {
            email: "test@example.com".to_string(),
            display_name: "Test User".to_string(),
            avatar_url: None,
            oauth_provider: None,
            oauth_id: None,
        })
        .await
        .expect("failed to create test user");

    let token = softtrack_server::auth::provider::create_jwt(
        &test_user.id.0.to_string(),
        &config.jwt_secret,
        86400,
    )
    .expect("failed to create test JWT");

    let state = Arc::new(AppState {
        project_repo: Arc::new(InMemoryProjectRepo::new()),
        pipeline_repo: Arc::new(InMemoryPipelineRepo::new()),
        run_repo: Arc::new(InMemoryRunRepo::new()),
        metric_repo: Arc::new(InMemoryMetricRepo::new()),
        screenshot_repo: Arc::new(InMemoryScreenshotRepo::new()),
        analysis_repo: Arc::new(InMemoryAnalysisRepo::new()),
        baseline_repo: Arc::new(InMemoryBaselineRepo::new()),
        user_repo,
        api_key_repo: Arc::new(InMemoryApiKeyRepo::new()),
        project_member_repo: Arc::new(InMemoryProjectMemberRepo::new()),
        blob_storage,
        diff_service,
        local_provider: None,
        session_service: None,
        config,
    });

    let router = build_router(state);
    let mut server = TestServer::new(router).expect("failed to create TestServer");
    server.add_header(
        http::header::AUTHORIZATION,
        format!("Bearer {}", token)
            .parse::<http::HeaderValue>()
            .unwrap(),
    );
    server
}
