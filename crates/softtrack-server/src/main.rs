use std::sync::Arc;

use clap::Parser;
use tracing_subscriber::EnvFilter;

mod app;
mod auth;
mod config;
mod services;

use config::AppConfig;

#[derive(Parser)]
#[command(name = "softtrack-server", about = "SoftTrack CI/CD metrics server")]
struct Cli {
    /// Run with in-memory stores (no database required)
    #[arg(long, env = "SOFTTRACK_IN_MEMORY")]
    in_memory: bool,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env().add_directive("softtrack=info".parse()?))
        .init();

    let cli = Cli::parse();

    let mut config = AppConfig::from_env().expect("Failed to load config from environment");
    config.in_memory = config.in_memory || cli.in_memory;

    let state = if config.in_memory {
        build_in_memory_state(config.clone())
    } else {
        build_pg_state(&config).await?
    };

    let app = app::build_router(state);
    let app = app.layer(tower_http::cors::CorsLayer::permissive());

    let addr = format!("{}:{}", config.host, config.port);
    if config.in_memory {
        tracing::info!("Starting SoftTrack server on {} (in-memory mode)", addr);
    } else {
        tracing::info!("Starting SoftTrack server on {}", addr);
    }

    let listener = tokio::net::TcpListener::bind(&addr).await?;
    axum::serve(listener, app).await?;

    Ok(())
}

fn build_in_memory_state(config: AppConfig) -> Arc<app::AppState> {
    use softtrack_core::test_utils::*;

    let blob_storage = Arc::new(InMemoryBlobStorage::new());
    let diff_service = Arc::new(softtrack_diff::pixel_diff::DiffService::new(
        blob_storage.clone(),
    ));

    let local_provider = Arc::new(ras_identity_local::LocalUserProvider::new());

    Arc::new(app::AppState {
        project_repo: Arc::new(InMemoryProjectRepo::new()),
        pipeline_repo: Arc::new(InMemoryPipelineRepo::new()),
        run_repo: Arc::new(InMemoryRunRepo::new()),
        metric_repo: Arc::new(InMemoryMetricRepo::new()),
        screenshot_repo: Arc::new(InMemoryScreenshotRepo::new()),
        analysis_repo: Arc::new(InMemoryAnalysisRepo::new()),
        baseline_repo: Arc::new(InMemoryBaselineRepo::new()),
        user_repo: Arc::new(InMemoryUserRepo::new()),
        api_key_repo: Arc::new(InMemoryApiKeyRepo::new()),
        project_member_repo: Arc::new(InMemoryProjectMemberRepo::new()),
        blob_storage,
        diff_service,
        local_provider: Some(local_provider),
        session_service: None,
        config,
    })
}

async fn build_pg_state(config: &AppConfig) -> anyhow::Result<Arc<app::AppState>> {
    let database_url = config
        .database_url
        .as_deref()
        .expect("SOFTTRACK_DATABASE_URL is required when not running in --in-memory mode");

    let pool = softtrack_db::pool::create_pool(database_url).await?;

    // Run migrations
    sqlx::migrate!("../softtrack-db/migrations")
        .run(&pool)
        .await?;

    let blob_storage = Arc::new(softtrack_storage::local::LocalStorage::new(
        &config.storage_path,
    ));
    let diff_service = Arc::new(softtrack_diff::pixel_diff::DiffService::new(
        blob_storage.clone(),
    ));

    // Set up OAuth2 session service if configured
    let session_service = setup_session_service(config).await;

    let local_provider = Arc::new(ras_identity_local::LocalUserProvider::new());

    Ok(Arc::new(app::AppState {
        project_repo: Arc::new(softtrack_db::repos::project_repo::PgProjectRepo::new(
            pool.clone(),
        )),
        pipeline_repo: Arc::new(softtrack_db::repos::pipeline_repo::PgPipelineRepo::new(
            pool.clone(),
        )),
        run_repo: Arc::new(softtrack_db::repos::run_repo::PgRunRepo::new(pool.clone())),
        metric_repo: Arc::new(softtrack_db::repos::metric_repo::PgMetricRepo::new(
            pool.clone(),
        )),
        screenshot_repo: Arc::new(
            softtrack_db::repos::screenshot_repo::PgScreenshotRepo::new(pool.clone()),
        ),
        analysis_repo: Arc::new(
            softtrack_db::repos::analysis_repo::PgAnalysisRepo::new(pool.clone()),
        ),
        baseline_repo: Arc::new(softtrack_db::repos::baseline_repo::PgBaselineRepo::new(
            pool.clone(),
        )),
        user_repo: Arc::new(softtrack_db::repos::user_repo::PgUserRepo::new(pool.clone())),
        api_key_repo: Arc::new(softtrack_db::repos::api_key_repo::PgApiKeyRepo::new(
            pool.clone(),
        )),
        project_member_repo: Arc::new(
            softtrack_db::repos::project_member_repo::PgProjectMemberRepo::new(pool.clone()),
        ),
        blob_storage,
        diff_service,
        local_provider: Some(local_provider),
        session_service,
        config: config.clone(),
    }))
}

async fn setup_session_service(
    config: &AppConfig,
) -> Option<Arc<ras_identity_session::SessionService>> {
    let (client_id, client_secret) = match (
        &config.oauth_github_client_id,
        &config.oauth_github_client_secret,
    ) {
        (Some(id), Some(secret)) => (id.clone(), secret.clone()),
        _ => {
            tracing::info!("OAuth2 not configured (missing SOFTTRACK_OAUTH_GITHUB_CLIENT_ID/SECRET)");
            return None;
        }
    };

    let redirect_base = config
        .oauth_redirect_base_url
        .clone()
        .unwrap_or_else(|| format!("http://{}:{}", config.host, config.port));

    let mut session_config = ras_identity_session::SessionConfig::default();
    session_config.jwt_secret = config.jwt_secret.clone();

    let session_service = ras_identity_session::SessionService::new(session_config);

    // Configure GitHub OAuth2 provider
    let github_config = ras_identity_oauth2::OAuth2ProviderConfig {
        provider_id: "github".to_string(),
        client_id,
        client_secret,
        authorization_endpoint: "https://github.com/login/oauth/authorize".to_string(),
        token_endpoint: "https://github.com/login/oauth/access_token".to_string(),
        userinfo_endpoint: Some("https://api.github.com/user".to_string()),
        redirect_uri: format!("{}/api/auth/oauth/callback", redirect_base),
        scopes: vec!["user:email".to_string()],
        auth_params: std::collections::HashMap::new(),
        use_pkce: true,
        user_info_mapping: None,
    };

    let state_store = Arc::new(ras_identity_oauth2::InMemoryStateStore::new());
    let mut oauth2_provider = ras_identity_oauth2::OAuth2Provider::new(
        ras_identity_oauth2::OAuth2Config::default(),
        state_store,
    );
    oauth2_provider.add_provider(github_config);

    session_service
        .register_provider(Box::new(oauth2_provider))
        .await;

    tracing::info!("OAuth2 GitHub provider configured");
    Some(Arc::new(session_service))
}
