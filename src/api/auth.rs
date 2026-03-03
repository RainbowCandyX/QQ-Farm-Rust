use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::sync::Arc;
use tokio::sync::RwLock;

pub type SharedTokenStore = Arc<RwLock<TokenStore>>;

pub struct TokenStore {
    valid_tokens: HashSet<String>,
}

impl TokenStore {
    pub fn new() -> Self {
        Self {
            valid_tokens: HashSet::new(),
        }
    }

    pub fn generate_token(&mut self) -> String {
        let token = uuid::Uuid::new_v4().to_string().replace('-', "");
        self.valid_tokens.insert(token.clone());
        token
    }

    pub fn validate_token(&self, token: &str) -> bool {
        self.valid_tokens.contains(token)
    }

    pub fn remove_token(&mut self, token: &str) {
        self.valid_tokens.remove(token);
    }
}

/// Hash a password with SHA256
pub fn hash_password(password: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(password.as_bytes());
    hex::encode(hasher.finalize())
}

/// Verify a password against a hash
pub fn verify_password(password: &str, hash: &str) -> bool {
    if hash.is_empty() {
        // No password set, use default
        return password == crate::config::constants::DEFAULT_ADMIN_PASSWORD;
    }
    hash_password(password) == hash
}
