//! SQLx implementation of authentication repositories.

use crate::domain::{AdminUser, PaginatedResponse, PaginationParams, User, UserProfile, UserRole};
use crate::repo::UserRepository;
use anyhow::Result;
use sqlx::{PgPool, Row};
use uuid::Uuid;

/// Concrete SQLx store implementing all repository traits
#[derive(Clone)]
pub struct SqlxAuthStore {
    pool: PgPool,
}

impl SqlxAuthStore {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait::async_trait]
impl UserRepository for SqlxAuthStore {
    async fn create(&self, user: &User) -> Result<User> {
        let role_str = user.role.to_str();
        let row = sqlx::query(
            r#"
            INSERT INTO users (id, email, username, password_hash, display_name, avatar_url, bio,
                               role, is_email_verified, is_active, last_login_at, created_at, updated_at)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8::user_role, $9, $10, $11, $12, $13)
            RETURNING id, email, username, password_hash, display_name, avatar_url, bio,
                      role, is_email_verified, is_active, last_login_at, created_at, updated_at
            "#,
        )
        .bind(user.id)
        .bind(&user.email)
        .bind(&user.username)
        .bind(&user.password_hash)
        .bind(&user.display_name)
        .bind(&user.avatar_url)
        .bind(&user.bio)
        .bind(role_str)
        .bind(user.is_email_verified)
        .bind(user.is_active)
        .bind(user.last_login_at)
        .bind(user.created_at)
        .bind(user.updated_at)
        .fetch_one(&self.pool)
        .await?;

        Ok(User {
            id: row.get("id"),
            email: row.get("email"),
            username: row.get("username"),
            password_hash: row.get("password_hash"),
            display_name: row.get("display_name"),
            avatar_url: row.get("avatar_url"),
            bio: row.get("bio"),
            role: row.get("role"),
            is_email_verified: row.get("is_email_verified"),
            is_active: row.get("is_active"),
            last_login_at: row.get("last_login_at"),
            created_at: row.get("created_at"),
            updated_at: row.get("updated_at"),
        })
    }

    async fn find_by_id(&self, id: Uuid) -> Result<Option<User>> {
        sqlx::query!(
            r#"
            SELECT id, email, username, password_hash, display_name, avatar_url, bio,
                   role as "role: UserRole", is_email_verified, is_active, last_login_at, created_at, updated_at
            FROM users
            WHERE id = $1
            "#,
            id
        )
        .fetch_optional(&self.pool)
        .await
        .map(|opt| opt.map(|r| User {
            id: r.id,
            email: r.email,
            username: r.username,
            password_hash: r.password_hash,
            display_name: r.display_name,
            avatar_url: r.avatar_url,
            bio: r.bio,
            role: r.role,
            is_email_verified: r.is_email_verified,
            is_active: r.is_active,
            last_login_at: r.last_login_at,
            created_at: r.created_at,
            updated_at: r.updated_at,
        }))
        .map_err(Into::into)
    }

    async fn find_by_email(&self, email: &str) -> Result<Option<User>> {
        sqlx::query!(
            r#"
            SELECT id, email, username, password_hash, display_name, avatar_url, bio,
                   role as "role: UserRole", is_email_verified, is_active, last_login_at, created_at, updated_at
            FROM users
            WHERE email = $1
            "#,
            email
        )
        .fetch_optional(&self.pool)
        .await
        .map(|opt| opt.map(|r| User {
            id: r.id,
            email: r.email,
            username: r.username,
            password_hash: r.password_hash,
            display_name: r.display_name,
            avatar_url: r.avatar_url,
            bio: r.bio,
            role: r.role,
            is_email_verified: r.is_email_verified,
            is_active: r.is_active,
            last_login_at: r.last_login_at,
            created_at: r.created_at,
            updated_at: r.updated_at,
        }))
        .map_err(Into::into)
    }

    async fn find_by_username(&self, username: &str) -> Result<Option<User>> {
        sqlx::query!(
            r#"
            SELECT id, email, username, password_hash, display_name, avatar_url, bio,
                   role as "role: UserRole", is_email_verified, is_active, last_login_at, created_at, updated_at
            FROM users
            WHERE username = $1
            "#,
            username
        )
        .fetch_optional(&self.pool)
        .await
        .map(|opt| opt.map(|r| User {
            id: r.id,
            email: r.email,
            username: r.username,
            password_hash: r.password_hash,
            display_name: r.display_name,
            avatar_url: r.avatar_url,
            bio: r.bio,
            role: r.role,
            is_email_verified: r.is_email_verified,
            is_active: r.is_active,
            last_login_at: r.last_login_at,
            created_at: r.created_at,
            updated_at: r.updated_at,
        }))
        .map_err(Into::into)
    }

    async fn find_by_email_or_username(&self, identifier: &str) -> Result<Option<User>> {
        sqlx::query!(
            r#"
            SELECT id, email, username, password_hash, display_name, avatar_url, bio,
                   role as "role: UserRole", is_email_verified, is_active, last_login_at, created_at, updated_at
            FROM users
            WHERE email = $1 OR username = $1
            "#,
            identifier
        )
        .fetch_optional(&self.pool)
        .await
        .map(|opt| opt.map(|r| User {
            id: r.id,
            email: r.email,
            username: r.username,
            password_hash: r.password_hash,
            display_name: r.display_name,
            avatar_url: r.avatar_url,
            bio: r.bio,
            role: r.role,
            is_email_verified: r.is_email_verified,
            is_active: r.is_active,
            last_login_at: r.last_login_at,
            created_at: r.created_at,
            updated_at: r.updated_at,
        }))
        .map_err(Into::into)
    }

    async fn update_profile(
        &self,
        id: Uuid,
        display_name: Option<String>,
        bio: Option<String>,
        avatar_url: Option<String>,
    ) -> Result<User> {
        sqlx::query!(
            r#"
            UPDATE users
            SET display_name = COALESCE($2, display_name),
                bio = COALESCE($3, bio),
                avatar_url = COALESCE($4, avatar_url),
                updated_at = NOW()
            WHERE id = $1
            RETURNING id, email, username, password_hash, display_name, avatar_url, bio,
                      role as "role: UserRole", is_email_verified, is_active, last_login_at, created_at, updated_at
            "#,
            id, display_name, bio, avatar_url
        )
        .fetch_one(&self.pool)
        .await
        .map(|r| User {
            id: r.id,
            email: r.email,
            username: r.username,
            password_hash: r.password_hash,
            display_name: r.display_name,
            avatar_url: r.avatar_url,
            bio: r.bio,
            role: r.role,
            is_email_verified: r.is_email_verified,
            is_active: r.is_active,
            last_login_at: r.last_login_at,
            created_at: r.created_at,
            updated_at: r.updated_at,
        })
        .map_err(Into::into)
    }

    async fn update_password(&self, id: Uuid, new_hash: &str) -> Result<()> {
        sqlx::query!(
            "UPDATE users SET password_hash = $2, updated_at = NOW() WHERE id = $1",
            id,
            new_hash
        )
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn update_last_login(&self, id: Uuid) -> Result<()> {
        sqlx::query!(
            "UPDATE users SET last_login_at = NOW(), updated_at = NOW() WHERE id = $1",
            id
        )
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn update_admin_fields(
        &self,
        id: Uuid,
        role: Option<crate::domain::UserRole>,
        is_active: Option<bool>,
    ) -> Result<Option<crate::domain::AdminUser>> {
        let role_str = role.map(|r| r.to_str());
        let row = sqlx::query(
            r#"
            UPDATE users
            SET role = COALESCE($2::user_role, role),
                is_active = COALESCE($3, is_active),
                updated_at = NOW()
            WHERE id = $1
            RETURNING id, email, username, display_name, avatar_url, bio,
                      role, is_email_verified, is_active, created_at
            "#,
        )
        .bind(id)
        .bind(role_str)
        .bind(is_active)
        .fetch_optional(&self.pool)
        .await?
        .map(|r| crate::domain::AdminUser {
            id: r.get("id"),
            email: r.get("email"),
            username: r.get("username"),
            display_name: r.get("display_name"),
            avatar_url: r.get("avatar_url"),
            bio: None, // Not selected
            role: r.get("role"),
            is_email_verified: true, // Not selected, default
            is_active: r.get("is_active"),
            created_at: r.get("created_at"),
        });
        Ok(row)
    }

    async fn search(&self, query: &str, limit: i64) -> Result<Vec<crate::domain::UserProfile>> {
        sqlx::query!(
            r#"
            SELECT id, email, username, display_name, avatar_url, bio,
                   role as "role: UserRole", is_email_verified, created_at
            FROM users
            WHERE username ILIKE $1 OR email ILIKE $1
            LIMIT $2
            "#,
            format!("%{}%", query),
            limit
        )
        .fetch_all(&self.pool)
        .await
        .map(|rows| {
            rows.into_iter()
                .map(|r| crate::domain::UserProfile {
                    id: r.id,
                    email: r.email,
                    username: r.username,
                    display_name: r.display_name,
                    avatar_url: r.avatar_url,
                    bio: r.bio,
                    role: r.role,
                    is_email_verified: r.is_email_verified,
                    created_at: r.created_at,
                })
                .collect()
        })
        .map_err(Into::into)
    }

    async fn list(
        &self,
        pagination: &crate::domain::PaginationParams,
        role: Option<crate::domain::UserRole>,
        is_active: Option<bool>,
    ) -> Result<crate::domain::PaginatedResponse<crate::domain::AdminUser>> {
        let offset = pagination.offset() as i64;
        let limit = pagination.limit() as i64;
        let role_str = role.map(|r| r.to_str());

        let total: i64 = sqlx::query_scalar::<_, i64>(
            r#"
            SELECT COUNT(*) FROM users
            WHERE ($1::user_role IS NULL OR role = $1::user_role)
            AND ($2 IS NULL OR is_active = $2)
            "#,
        )
        .bind(role_str)
        .bind(is_active)
        .fetch_one(&self.pool)
        .await?;

        let rows = sqlx::query(
            r#"
            SELECT id, email, username, display_name, avatar_url, bio,
                   role, is_email_verified, is_active, created_at
            FROM users
            WHERE ($1::user_role IS NULL OR role = $1::user_role)
            AND ($2 IS NULL OR is_active = $2)
            ORDER BY created_at DESC
            LIMIT $3 OFFSET $4
            "#,
        )
        .bind(role_str)
        .bind(is_active)
        .bind(limit)
        .bind(offset)
        .fetch_all(&self.pool)
        .await?;

        let data = rows
            .into_iter()
            .map(|r| crate::domain::AdminUser {
                id: r.get("id"),
                email: r.get("email"),
                username: r.get("username"),
                display_name: r.get("display_name"),
                avatar_url: r.get("avatar_url"),
                bio: r.get("bio"),
                role: r.get("role"),
                is_email_verified: r.get("is_email_verified"),
                is_active: r.get("is_active"),
                created_at: r.get("created_at"),
            })
            .collect();

        let total_pages = ((total as f64) / pagination.per_page as f64).ceil() as u32;

        Ok(crate::domain::PaginatedResponse {
            data,
            total,
            page: pagination.page,
            per_page: pagination.per_page,
            total_pages,
        })
    }
}

#[async_trait::async_trait]
impl crate::repo::AuthRepository for SqlxAuthStore {
    async fn store_refresh_token(
        &self,
        user_id: Uuid,
        token_hash: &str,
        expires_at: chrono::DateTime<chrono::Utc>,
    ) -> Result<()> {
        sqlx::query!(
            "INSERT INTO refresh_tokens (user_id, token_hash, expires_at) VALUES ($1, $2, $3)
             ON CONFLICT (user_id) DO UPDATE SET token_hash = $2, expires_at = $3",
            user_id,
            token_hash,
            expires_at
        )
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn validate_refresh_token(&self, user_id: Uuid, token_hash: &str) -> Result<bool> {
        let exists: Option<bool> = sqlx::query_scalar!(
            "SELECT EXISTS(SELECT 1 FROM refresh_tokens WHERE user_id = $1 AND token_hash = $2 AND expires_at > NOW())",
            user_id, token_hash
        )
        .fetch_one(&self.pool)
        .await?;
        Ok(exists.unwrap_or(false))
    }

    async fn revoke_refresh_token(&self, user_id: Uuid) -> Result<()> {
        sqlx::query!("DELETE FROM refresh_tokens WHERE user_id = $1", user_id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    async fn revoke_all_refresh_tokens(&self, user_id: Uuid) -> Result<()> {
        sqlx::query!("DELETE FROM refresh_tokens WHERE user_id = $1", user_id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }
}
