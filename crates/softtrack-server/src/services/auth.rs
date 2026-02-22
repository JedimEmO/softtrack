use std::sync::Arc;

use ras_auth_core::AuthenticatedUser;
use ras_rest_core::{RestError, RestResponse, RestResult};
use ras_rest_macro::rest_service;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use softtrack_core::models::{NewUser, User};

use crate::app::AppState;

// --- Request/Response types ---

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct RegisterRequest {
    pub email: String,
    pub password: String,
    pub display_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct LoginRequest {
    pub email: String,
    pub password: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct OAuthBeginRequest {
    pub provider: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct OAuthBeginResponse {
    pub authorization_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct OAuthCallbackRequest {
    pub provider: String,
    pub code: String,
    pub state: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct TokenResponse {
    pub token: String,
    pub user: User,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct RefreshRequest {
    pub token: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct UserResponse {
    pub user: User,
}

// --- Service definition ---

rest_service!({
    service_name: AuthApi,
    base_path: "/api/auth",
    endpoints: [
        POST UNAUTHORIZED register(RegisterRequest) -> TokenResponse,
        POST UNAUTHORIZED login(LoginRequest) -> TokenResponse,
        POST UNAUTHORIZED oauth/begin(OAuthBeginRequest) -> OAuthBeginResponse,
        POST UNAUTHORIZED oauth/callback(OAuthCallbackRequest) -> TokenResponse,
        POST UNAUTHORIZED refresh(RefreshRequest) -> TokenResponse,
        GET WITH_PERMISSIONS([]) me() -> UserResponse,
    ]
});

// --- Implementation ---

pub struct AuthServiceImpl {
    state: Arc<AppState>,
}

impl AuthServiceImpl {
    pub fn new(state: Arc<AppState>) -> Self {
        Self { state }
    }
}

#[async_trait::async_trait]
impl AuthApiTrait for AuthServiceImpl {
    async fn post_register(
        &self,
        req: RegisterRequest,
    ) -> RestResult<TokenResponse> {
        // Check if email already exists
        if let Ok(Some(_)) = self.state.user_repo.get_by_email(&req.email).await {
            return Err(RestError::conflict("email already registered"));
        }

        // Add credentials to LocalUserProvider (handles Argon2 hashing)
        let local_provider = self
            .state
            .local_provider
            .as_ref()
            .ok_or_else(|| RestError::internal_server_error("local auth not configured"))?;

        local_provider
            .add_user(
                req.email.clone(),
                req.password,
                Some(req.email.clone()),
                Some(req.display_name.clone()),
            )
            .await
            .map_err(|e| RestError::internal_server_error(&e.to_string()))?;

        // Create user record in our database
        let user = self
            .state
            .user_repo
            .create(&NewUser {
                email: req.email,
                display_name: req.display_name,
                avatar_url: None,
                oauth_provider: None,
                oauth_id: None,
            })
            .await
            .map_err(|e| RestError::internal_server_error(&e.to_string()))?;

        // Issue JWT
        let token = crate::auth::provider::create_jwt(
            &user.id.0.to_string(),
            &self.state.config.jwt_secret,
            86400,
        )
        .map_err(|e| RestError::internal_server_error(&e.to_string()))?;

        Ok(RestResponse::created(TokenResponse { token, user }))
    }

    async fn post_login(
        &self,
        req: LoginRequest,
    ) -> RestResult<TokenResponse> {
        let local_provider = self
            .state
            .local_provider
            .as_ref()
            .ok_or_else(|| RestError::internal_server_error("local auth not configured"))?;

        // Verify credentials through LocalUserProvider (Argon2 verification)
        let payload = serde_json::json!({
            "username": req.email,
            "password": req.password,
        });

        use ras_identity_core::IdentityProvider;
        local_provider
            .verify(payload)
            .await
            .map_err(|_| RestError::unauthorized("invalid email or password"))?;

        // Look up our user record
        let user = self
            .state
            .user_repo
            .get_by_email(&req.email)
            .await
            .map_err(|e| RestError::internal_server_error(&e.to_string()))?
            .ok_or_else(|| RestError::unauthorized("invalid email or password"))?;

        let _ = self.state.user_repo.update_last_login(user.id).await;

        // Issue JWT
        let token = crate::auth::provider::create_jwt(
            &user.id.0.to_string(),
            &self.state.config.jwt_secret,
            86400,
        )
        .map_err(|e| RestError::internal_server_error(&e.to_string()))?;

        Ok(RestResponse::ok(TokenResponse { token, user }))
    }

    async fn post_oauth_begin(
        &self,
        req: OAuthBeginRequest,
    ) -> RestResult<OAuthBeginResponse> {
        use ras_identity_oauth2::{OAuth2AuthPayload, OAuth2Response};

        let session_service = self
            .state
            .session_service
            .as_ref()
            .ok_or_else(|| RestError::internal_server_error("OAuth not configured"))?;

        let payload = serde_json::to_value(OAuth2AuthPayload::StartFlow {
            provider_id: req.provider.clone(),
            additional_params: None,
        })
        .map_err(|e| RestError::internal_server_error(&e.to_string()))?;

        match session_service.begin_session("oauth2", payload).await {
            Ok(_) => Err(RestError::internal_server_error(
                "unexpected success from StartFlow",
            )),
            Err(ras_identity_session::SessionError::IdentityError(
                ras_identity_core::IdentityError::ProviderError(json_str),
            )) => {
                let response: OAuth2Response = serde_json::from_str(&json_str)
                    .map_err(|e| RestError::internal_server_error(&e.to_string()))?;

                match response {
                    OAuth2Response::AuthorizationUrl { url, .. } => {
                        Ok(RestResponse::ok(OAuthBeginResponse {
                            authorization_url: url,
                        }))
                    }
                    OAuth2Response::Error { message } => {
                        Err(RestError::internal_server_error(&message))
                    }
                }
            }
            Err(e) => Err(RestError::internal_server_error(&e.to_string())),
        }
    }

    async fn post_oauth_callback(
        &self,
        req: OAuthCallbackRequest,
    ) -> RestResult<TokenResponse> {
        use ras_identity_oauth2::OAuth2AuthPayload;

        let session_service = self
            .state
            .session_service
            .as_ref()
            .ok_or_else(|| RestError::internal_server_error("OAuth not configured"))?;

        let payload = serde_json::to_value(OAuth2AuthPayload::Callback {
            provider_id: req.provider.clone(),
            code: req.code,
            state: req.state,
            error: None,
            error_description: None,
        })
        .map_err(|e| RestError::internal_server_error(&e.to_string()))?;

        let jwt = session_service
            .begin_session("oauth2", payload)
            .await
            .map_err(|e| RestError::internal_server_error(&e.to_string()))?;

        let claims = session_service
            .verify_session(&jwt)
            .await
            .map_err(|e| RestError::internal_server_error(&e.to_string()))?;

        let user = self
            .find_or_create_user(
                &req.provider,
                &claims.sub,
                claims.email.as_deref(),
                claims.display_name.as_deref(),
            )
            .await?;

        let token = crate::auth::provider::create_jwt(
            &user.id.0.to_string(),
            &self.state.config.jwt_secret,
            86400,
        )
        .map_err(|e| RestError::internal_server_error(&e.to_string()))?;

        Ok(RestResponse::ok(TokenResponse { token, user }))
    }

    async fn post_refresh(
        &self,
        req: RefreshRequest,
    ) -> RestResult<TokenResponse> {
        let claims =
            crate::auth::provider::decode_jwt(&req.token, &self.state.config.jwt_secret)
                .map_err(|_| RestError::unauthorized("invalid or expired token"))?;

        let user_id = uuid::Uuid::parse_str(&claims.sub)
            .map_err(|_| RestError::unauthorized("invalid token"))?;

        let user = self
            .state
            .user_repo
            .get_by_id(user_id.into())
            .await
            .map_err(|_| RestError::unauthorized("user not found"))?;

        let token = crate::auth::provider::create_jwt(
            &user.id.0.to_string(),
            &self.state.config.jwt_secret,
            86400,
        )
        .map_err(|e| RestError::internal_server_error(&e.to_string()))?;

        Ok(RestResponse::ok(TokenResponse { token, user }))
    }

    async fn get_me(&self, user: &AuthenticatedUser) -> RestResult<UserResponse> {
        let user_id = uuid::Uuid::parse_str(&user.user_id)
            .map_err(|_| RestError::unauthorized("invalid token"))?;
        let user = self
            .state
            .user_repo
            .get_by_id(user_id.into())
            .await
            .map_err(|_| RestError::unauthorized("user not found"))?;
        Ok(RestResponse::ok(UserResponse { user }))
    }
}

impl AuthServiceImpl {
    async fn find_or_create_user(
        &self,
        provider: &str,
        oauth_id: &str,
        email: Option<&str>,
        display_name: Option<&str>,
    ) -> Result<User, RestError> {
        if let Some(user) = self
            .state
            .user_repo
            .get_by_oauth(provider, oauth_id)
            .await
            .map_err(|e| RestError::internal_server_error(&e.to_string()))?
        {
            let _ = self.state.user_repo.update_last_login(user.id).await;
            return Ok(user);
        }

        let new_user = NewUser {
            email: email.unwrap_or("").to_string(),
            display_name: display_name.unwrap_or("User").to_string(),
            avatar_url: None,
            oauth_provider: Some(provider.to_string()),
            oauth_id: Some(oauth_id.to_string()),
        };

        let user = self
            .state
            .user_repo
            .create(&new_user)
            .await
            .map_err(|e| RestError::internal_server_error(&e.to_string()))?;

        Ok(user)
    }
}
