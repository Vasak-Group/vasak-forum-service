//! Repository traits for the authentication module.

use crate::domain::{
    AdminUser, PaginatedResponse, PaginationParams, UpdateUserRequest, User, UserProfile, UserRole,
};
use anyhow::Result;
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use uuid::Uuid;

/// Repository for user management
#[async_trait]
pub trait UserRepository: Send + Sync {
    async fn create(&self, user: &User) -> Result<User>;
    async fn find_by_id(&self, id: Uuid) -> Result<Option<User>>;
    async fn find_by_email(&self, email: &str) -> Result<Option<User>>;
    async fn find_by_username(&self, username: &str) -> Result<Option<User>>;
    async fn find_by_email_or_username(&self, identifier: &str) -> Result<Option<User>>;
    async fn update_profile(
        &self,
        id: Uuid,
        display_name: Option<String>,
        bio: Option<String>,
        avatar_url: Option<String>,
    ) -> Result<User>;
    async fn update_password(&self, id: Uuid, new_hash: &str) -> Result<()>;
    async fn update_last_login(&self, id: Uuid) -> Result<()>;
    async fn update_admin_fields(
        &self,
        id: Uuid,
        role: Option<UserRole>,
        is_active: Option<bool>,
    ) -> Result<Option<AdminUser>>;
    async fn search(&self, query: &str, limit: i64) -> Result<Vec<UserProfile>>;
    async fn list(
        &self,
        pagination: &PaginationParams,
        role: Option<UserRole>,
        is_active: Option<bool>,
    ) -> Result<PaginatedResponse<AdminUser>>;
}

/// Repository for auth-related operations (tokens, etc.)
#[async_trait]
pub trait AuthRepository: Send + Sync {
    async fn store_refresh_token(
        &self,
        user_id: Uuid,
        token_hash: &str,
        expires_at: DateTime<Utc>,
    ) -> Result<()>;
    async fn validate_refresh_token(&self, user_id: Uuid, token_hash: &str) -> Result<bool>;
    async fn revoke_refresh_token(&self, user_id: Uuid) -> Result<()>;
    async fn revoke_all_refresh_tokens(&self, user_id: Uuid) -> Result<()>;
}
/// SQLx implementation of all repository traits
pub mod sqlx_store;
pub use sqlx_store::SqlxAuthStore;
