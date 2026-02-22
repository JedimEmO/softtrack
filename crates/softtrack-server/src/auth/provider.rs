use std::collections::HashSet;
use std::sync::Arc;

use ras_auth_core::{AuthError, AuthFuture, AuthProvider, AuthenticatedUser};

use softtrack_core::models::ProjectRole;
use softtrack_core::repositories::{ApiKeyRepo, UserRepo};

use crate::config::AppConfig;

use super::api_keys;

/// Auth provider that supports both JWT tokens and API keys (stk_ prefix).
#[derive(Clone)]
pub struct SoftTrackAuthProvider {
    user_repo: Arc<dyn UserRepo>,
    api_key_repo: Arc<dyn ApiKeyRepo>,
    jwt_secret: String,
}

impl SoftTrackAuthProvider {
    pub fn new(
        user_repo: Arc<dyn UserRepo>,
        api_key_repo: Arc<dyn ApiKeyRepo>,
        config: &AppConfig,
    ) -> Self {
        Self {
            user_repo,
            api_key_repo,
            jwt_secret: config.jwt_secret.clone(),
        }
    }

    async fn authenticate_api_key(&self, token: &str) -> Result<AuthenticatedUser, AuthError> {
        let prefix = api_keys::extract_prefix(token);

        let candidates = self
            .api_key_repo
            .get_by_prefix(prefix)
            .await
            .map_err(|e| AuthError::Internal(e.to_string()))?;

        for key in &candidates {
            if key.revoked {
                continue;
            }

            if let Some(expires_at) = key.expires_at {
                if expires_at < chrono::Utc::now() {
                    continue;
                }
            }

            if api_keys::verify_api_key(token, &key.key_hash) {
                // Update last_used timestamp (fire and forget)
                let _ = self.api_key_repo.update_last_used(key.id).await;

                // API keys get Member-level granular permissions
                let permissions: HashSet<String> =
                    ProjectRole::Member.permissions().into_iter().collect();

                return Ok(AuthenticatedUser {
                    user_id: format!("apikey:{}", key.id.0),
                    permissions,
                    metadata: Some(serde_json::json!({
                        "auth_type": "api_key",
                        "project_id": key.project_id.0.to_string(),
                        "key_name": key.name,
                    })),
                });
            }
        }

        Err(AuthError::InvalidToken)
    }

    async fn authenticate_jwt(&self, token: &str) -> Result<AuthenticatedUser, AuthError> {
        let claims = decode_jwt(token, &self.jwt_secret)?;

        let user_id = uuid::Uuid::parse_str(&claims.sub)
            .map_err(|_| AuthError::InvalidToken)?;

        // Verify user exists
        let _user = self
            .user_repo
            .get_by_id(user_id.into())
            .await
            .map_err(|_| AuthError::InvalidToken)?;

        // JWT users get Admin-level granular permissions at the macro layer.
        // Project membership is enforced in service handlers.
        let permissions: HashSet<String> =
            ProjectRole::Admin.permissions().into_iter().collect();
        Ok(AuthenticatedUser {
            user_id: user_id.to_string(),
            permissions,
            metadata: Some(serde_json::json!({
                "auth_type": "jwt",
            })),
        })
    }
}

impl AuthProvider for SoftTrackAuthProvider {
    fn authenticate(&self, token: String) -> AuthFuture<'_> {
        Box::pin(async move {
            if api_keys::is_api_key(&token) {
                self.authenticate_api_key(&token).await
            } else {
                self.authenticate_jwt(&token).await
            }
        })
    }
}

// --- JWT helpers ---

#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub struct JwtClaims {
    pub sub: String,        // user ID
    pub exp: i64,           // expiration timestamp
    pub iat: i64,           // issued at
}

pub fn create_jwt(user_id: &str, secret: &str, expires_in_secs: i64) -> Result<String, AuthError> {
    let now = chrono::Utc::now().timestamp();
    let claims = JwtClaims {
        sub: user_id.to_string(),
        exp: now + expires_in_secs,
        iat: now,
    };

    let header = base64_url_encode(&serde_json::to_vec(&serde_json::json!({
        "alg": "HS256",
        "typ": "JWT"
    })).map_err(|e| AuthError::Internal(e.to_string()))?);

    let payload = base64_url_encode(
        &serde_json::to_vec(&claims).map_err(|e| AuthError::Internal(e.to_string()))?,
    );

    let signing_input = format!("{}.{}", header, payload);
    let signature = hmac_sha256(signing_input.as_bytes(), secret.as_bytes());
    let signature_b64 = base64_url_encode(&signature);

    Ok(format!("{}.{}.{}", header, payload, signature_b64))
}

pub fn decode_jwt(token: &str, secret: &str) -> Result<JwtClaims, AuthError> {
    let parts: Vec<&str> = token.split('.').collect();
    if parts.len() != 3 {
        return Err(AuthError::InvalidToken);
    }

    // Verify signature
    let signing_input = format!("{}.{}", parts[0], parts[1]);
    let expected_sig = hmac_sha256(signing_input.as_bytes(), secret.as_bytes());
    let actual_sig = base64_url_decode(parts[2]).map_err(|_| AuthError::InvalidToken)?;

    if expected_sig != actual_sig {
        return Err(AuthError::InvalidToken);
    }

    // Decode payload
    let payload_bytes = base64_url_decode(parts[1]).map_err(|_| AuthError::InvalidToken)?;
    let claims: JwtClaims =
        serde_json::from_slice(&payload_bytes).map_err(|_| AuthError::InvalidToken)?;

    // Check expiration
    let now = chrono::Utc::now().timestamp();
    if claims.exp < now {
        return Err(AuthError::TokenExpired);
    }

    Ok(claims)
}

fn hmac_sha256(data: &[u8], key: &[u8]) -> Vec<u8> {
    use sha2::{Digest, Sha256};

    // HMAC: H((K ^ opad) || H((K ^ ipad) || message))
    let mut padded_key = vec![0u8; 64];
    if key.len() > 64 {
        let hash = Sha256::digest(key);
        padded_key[..32].copy_from_slice(&hash);
    } else {
        padded_key[..key.len()].copy_from_slice(key);
    }

    let mut ipad = vec![0x36u8; 64];
    let mut opad = vec![0x5cu8; 64];
    for i in 0..64 {
        ipad[i] ^= padded_key[i];
        opad[i] ^= padded_key[i];
    }

    let mut inner_hasher = Sha256::new();
    inner_hasher.update(&ipad);
    inner_hasher.update(data);
    let inner_hash = inner_hasher.finalize();

    let mut outer_hasher = Sha256::new();
    outer_hasher.update(&opad);
    outer_hasher.update(&inner_hash);
    outer_hasher.finalize().to_vec()
}

fn base64_url_encode(data: &[u8]) -> String {
    let mut result = String::new();
    let alphabet = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

    let mut i = 0;
    while i < data.len() {
        let b0 = data[i] as u32;
        let b1 = if i + 1 < data.len() { data[i + 1] as u32 } else { 0 };
        let b2 = if i + 2 < data.len() { data[i + 2] as u32 } else { 0 };

        let triple = (b0 << 16) | (b1 << 8) | b2;

        result.push(alphabet[((triple >> 18) & 0x3F) as usize] as char);
        result.push(alphabet[((triple >> 12) & 0x3F) as usize] as char);

        if i + 1 < data.len() {
            result.push(alphabet[((triple >> 6) & 0x3F) as usize] as char);
        }
        if i + 2 < data.len() {
            result.push(alphabet[(triple & 0x3F) as usize] as char);
        }

        i += 3;
    }

    result
}

fn base64_url_decode(input: &str) -> Result<Vec<u8>, String> {
    let mut result = Vec::new();
    let bytes: Vec<u8> = input
        .bytes()
        .map(|b| match b {
            b'A'..=b'Z' => Ok(b - b'A'),
            b'a'..=b'z' => Ok(b - b'a' + 26),
            b'0'..=b'9' => Ok(b - b'0' + 52),
            b'-' => Ok(62),
            b'_' => Ok(63),
            _ => Err("invalid base64url character".to_string()),
        })
        .collect::<Result<_, _>>()?;

    let mut i = 0;
    while i < bytes.len() {
        let b0 = bytes[i] as u32;
        let b1 = if i + 1 < bytes.len() { bytes[i + 1] as u32 } else { 0 };
        let b2 = if i + 2 < bytes.len() { bytes[i + 2] as u32 } else { 0 };
        let b3 = if i + 3 < bytes.len() { bytes[i + 3] as u32 } else { 0 };

        let triple = (b0 << 18) | (b1 << 12) | (b2 << 6) | b3;

        result.push(((triple >> 16) & 0xFF) as u8);
        if i + 2 < bytes.len() {
            result.push(((triple >> 8) & 0xFF) as u8);
        }
        if i + 3 < bytes.len() {
            result.push((triple & 0xFF) as u8);
        }

        i += 4;
    }

    Ok(result)
}
