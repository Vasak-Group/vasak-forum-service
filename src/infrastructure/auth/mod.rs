use crate::config::JwtConfig;
use crate::domain::models::{Claims, TokenType, User};
use anyhow::{anyhow, Result};
use argon2::{Argon2, PasswordHash, PasswordVerifier};
use chrono::{Duration, Utc};
use jsonwebtoken::{decode, encode, Algorithm, DecodingKey, EncodingKey, Header, Validation};

pub struct AuthService {
    pub config: JwtConfig,
    encoding_key: EncodingKey,
    decoding_key: DecodingKey,
    argon2: Argon2<'static>,
}

impl AuthService {
    pub fn new(config: JwtConfig) -> Self {
        let encoding_key = EncodingKey::from_secret(config.secret.as_bytes());
        let decoding_key = DecodingKey::from_secret(config.secret.as_bytes());
        let argon2 = Argon2::default();

        Self {
            config,
            encoding_key,
            decoding_key,
            argon2,
        }
    }

    pub fn hash_password(&self, password: &str) -> Result<String> {
        let salt = argon2::password_hash::SaltString::generate(&mut rand::rngs::OsRng);
        let password_hash = argon2::password_hash::PasswordHasher::hash_password(
            &self.argon2,
            password.as_bytes(),
            &salt,
        )?;
        Ok(password_hash.to_string())
    }

    pub fn verify_password(&self, password: &str, hash: &str) -> Result<bool> {
        let parsed_hash = PasswordHash::new(hash)?;
        Ok(self
            .argon2
            .verify_password(password.as_bytes(), &parsed_hash)
            .is_ok())
    }

    pub fn generate_access_token(&self, user: &User) -> Result<String> {
        let now = Utc::now();
        let exp = now + Duration::minutes(self.config.access_token_ttl_minutes);

        let claims = Claims {
            sub: user.id.to_string(),
            email: user.email.clone(),
            username: user.username.clone(),
            role: user.role,
            iat: now.timestamp(),
            exp: exp.timestamp(),
            iss: self.config.issuer.clone(),
            aud: self.config.audience.clone(),
            token_type: TokenType::Access,
        };

        encode(&Header::default(), &claims, &self.encoding_key)
            .map_err(|e| anyhow!("Failed to encode access token: {}", e))
    }

    pub fn generate_refresh_token(&self, user: &User) -> Result<String> {
        let now = Utc::now();
        let exp = now + Duration::days(self.config.refresh_token_ttl_days);

        let claims = Claims {
            sub: user.id.to_string(),
            email: user.email.clone(),
            username: user.username.clone(),
            role: user.role,
            iat: now.timestamp(),
            exp: exp.timestamp(),
            iss: self.config.issuer.clone(),
            aud: self.config.audience.clone(),
            token_type: TokenType::Refresh,
        };

        encode(&Header::default(), &claims, &self.encoding_key)
            .map_err(|e| anyhow!("Failed to encode refresh token: {}", e))
    }

    pub fn generate_token_pair(&self, user: &User) -> Result<(String, String)> {
        let access = self.generate_access_token(user)?;
        let refresh = self.generate_refresh_token(user)?;
        Ok((access, refresh))
    }

    pub fn validate_access_token(&self, token: &str) -> Result<Claims> {
        self.validate_token(token, TokenType::Access)
    }

    pub fn validate_refresh_token(&self, token: &str) -> Result<Claims> {
        self.validate_token(token, TokenType::Refresh)
    }

    fn validate_token(&self, token: &str, expected_type: TokenType) -> Result<Claims> {
        let mut validation = Validation::new(Algorithm::HS256);
        validation.set_issuer(&[&self.config.issuer]);
        validation.set_audience(&[&self.config.audience]);
        validation.validate_exp = true;

        let token_data = decode::<Claims>(token, &self.decoding_key, &validation)
            .map_err(|e| anyhow!("Invalid token: {}", e))?;

        if token_data.claims.token_type != expected_type {
            return Err(anyhow!("Invalid token type"));
        }

        Ok(token_data.claims)
    }

    pub fn extract_token_from_header(auth_header: &str) -> Result<String> {
        let parts: Vec<&str> = auth_header.split_whitespace().collect();
        if parts.len() != 2 || parts[0].to_lowercase() != "bearer" {
            return Err(anyhow!("Invalid authorization header format"));
        }
        Ok(parts[1].to_string())
    }
}

impl Default for AuthService {
    fn default() -> Self {
        Self::new(crate::config::JwtConfig::default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::models::{User, UserRole};
    use chrono::Utc;
    use uuid::Uuid;

    fn test_user() -> User {
        User {
            id: Uuid::new_v4(),
            email: "test@example.com".to_string(),
            username: "testuser".to_string(),
            password_hash: "hash".to_string(),
            display_name: None,
            avatar_url: None,
            bio: None,
            role: UserRole::User,
            is_email_verified: true,
            is_active: true,
            last_login_at: None,
            created_at: Utc::now(),
            updated_at: Utc::now(),
            banned_until: None,
            ban_reason: None,
            banned_by: None,
            total_xp: 0,
            current_level: 1,
            streak_days: 0,
            last_activity_at: None,            streak_frozen: Some(false),            karma: 0,            warning_level: "active".to_string(),            warning_count: 0,            is_online: false,            last_seen_at: None,
        }
    }

    #[test]
    fn test_password_hash_and_verify() {
        let auth = AuthService::default();
        let password = "secure_password_123";
        let hash = auth.hash_password(password).unwrap();
        assert!(auth.verify_password(password, &hash).unwrap());
        assert!(!auth.verify_password("wrong_password", &hash).unwrap());
    }

    #[test]
    fn test_token_generation_and_validation() {
        let auth = AuthService::default();
        let user = test_user();

        let (access, refresh) = auth.generate_token_pair(&user).unwrap();

        let access_claims = auth.validate_access_token(&access).unwrap();
        assert_eq!(access_claims.sub, user.id.to_string());
        assert_eq!(access_claims.token_type, TokenType::Access);

        let refresh_claims = auth.validate_refresh_token(&refresh).unwrap();
        assert_eq!(refresh_claims.sub, user.id.to_string());
        assert_eq!(refresh_claims.token_type, TokenType::Refresh);
    }

    #[test]
    fn test_invalid_token_rejected() {
        let auth = AuthService::default();
        assert!(auth.validate_access_token("invalid.token.here").is_err());
    }
}
