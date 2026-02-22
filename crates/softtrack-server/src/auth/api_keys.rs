use argon2::{
    password_hash::{rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use rand::Rng;

const API_KEY_PREFIX: &str = "stk_";
const API_KEY_RANDOM_LENGTH: usize = 48;

/// Generate a new API key. Returns (raw_key, key_hash, key_prefix).
pub fn generate_api_key() -> Result<(String, String, String), String> {
    let random_part: String = rand::thread_rng()
        .sample_iter(&rand::distributions::Alphanumeric)
        .take(API_KEY_RANDOM_LENGTH)
        .map(char::from)
        .collect();

    let raw_key = format!("{}{}", API_KEY_PREFIX, random_part);
    let key_prefix = raw_key[..12].to_string();

    let salt = SaltString::generate(&mut OsRng);
    let argon2 = Argon2::default();
    let key_hash = argon2
        .hash_password(raw_key.as_bytes(), &salt)
        .map_err(|e| format!("failed to hash API key: {}", e))?
        .to_string();

    Ok((raw_key, key_hash, key_prefix))
}

/// Verify a raw API key against a stored hash.
pub fn verify_api_key(raw_key: &str, key_hash: &str) -> bool {
    let parsed_hash = match PasswordHash::new(key_hash) {
        Ok(h) => h,
        Err(_) => return false,
    };
    Argon2::default()
        .verify_password(raw_key.as_bytes(), &parsed_hash)
        .is_ok()
}

/// Check if a token looks like an API key (starts with "stk_").
pub fn is_api_key(token: &str) -> bool {
    token.starts_with(API_KEY_PREFIX)
}

/// Extract the prefix used for database lookup (first 12 chars).
pub fn extract_prefix(raw_key: &str) -> &str {
    &raw_key[..raw_key.len().min(12)]
}
