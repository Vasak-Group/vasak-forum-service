//! User management service.

use crate::domain::{
    AdminUser, AuthResponse, LoginRequest, PaginationParams, RegisterRequest, UpdateUserRequest,
    User, UserProfile, UserRole,
};
use crate::events::EventPublisher;
use crate::service::auth::AuthService;
use anyhow::{anyhow, Result};
use std::sync::Arc;
use uuid::Uuid;
use validator::Validate;

/// User service for registration, authentication, and profile management
pub struct UserService {
    user_repo: Arc<dyn crate::repo::UserRepository>,
    auth: Arc<AuthService>,
    event_publisher: Option<Arc<dyn EventPublisher>>,
}

impl UserService {
    pub fn new(
        user_repo: Arc<dyn crate::repo::UserRepository>,
        auth: Arc<AuthService>,
        event_publisher: Option<Arc<dyn EventPublisher>>,
    ) -> Self {
        Self {
            user_repo,
            auth,
            event_publisher,
        }
    }

    async fn emit_gamification_event(&self, event: vasak_gamification::GamificationEvent) {
        if let Some(publisher) = &self.event_publisher {
            let _ = publisher.publish(event).await;
        }
    }

    pub async fn register(&self, req: RegisterRequest) -> Result<AuthResponse> {
        req.validate()?;

        // Check if email or username already exists
        if self.user_repo.find_by_email(&req.email).await?.is_some() {
            return Err(anyhow!("Email already registered"));
        }
        if self
            .user_repo
            .find_by_username(&req.username)
            .await?
            .is_some()
        {
            return Err(anyhow!("Username already taken"));
        }

        let password_hash = self.auth.hash_password(&req.password)?;
        let now = chrono::Utc::now();
        let user = User {
            id: Uuid::new_v4(),
            email: req.email,
            username: req.username,
            password_hash,
            display_name: req.display_name,
            avatar_url: None,
            bio: None,
            role: UserRole::User,
            is_email_verified: true, // shortcut: sin flujo de verificacion, se verifica al registrar
            is_active: true,
            last_login_at: None,
            created_at: now,
            updated_at: now,
        };

        let user = self.user_repo.create(&user).await?;
        let (access_token, refresh_token) = self.auth.generate_token_pair(&user)?;

        // Emit gamification event for registration
        self.emit_gamification_event(vasak_gamification::GamificationEvent::UserRegistered {
            user_id: user.id,
            timestamp: chrono::Utc::now(),
        })
        .await;

        Ok(AuthResponse {
            access_token,
            refresh_token,
            token_type: "Bearer".to_string(),
            expires_in: self.auth.config.access_token_ttl_minutes * 60,
            user: user.into(),
        })
    }

    pub async fn login(&self, req: LoginRequest) -> Result<AuthResponse> {
        let user = self
            .user_repo
            .find_by_email_or_username(&req.email)
            .await?
            .ok_or_else(|| anyhow!("Invalid credentials"))?;

        if !user.is_active {
            return Err(anyhow!("Account is deactivated"));
        }

        if !self
            .auth
            .verify_password(&req.password, &user.password_hash)?
        {
            return Err(anyhow!("Invalid credentials"));
        }

        let (access_token, refresh_token) = self.auth.generate_token_pair(&user)?;

        // Emit gamification event for daily login
        self.emit_gamification_event(vasak_gamification::GamificationEvent::UserLoggedIn {
            user_id: user.id,
            timestamp: chrono::Utc::now(),
        })
        .await;

        Ok(AuthResponse {
            access_token,
            refresh_token,
            token_type: "Bearer".to_string(),
            expires_in: self.auth.config.access_token_ttl_minutes * 60,
            user: user.into(),
        })
    }

    pub async fn refresh_token(&self, refresh_token: &str) -> Result<AuthResponse> {
        let claims = self.auth.validate_refresh_token(refresh_token)?;
        let user_id = Uuid::parse_str(&claims.sub)?;
        let user = self
            .user_repo
            .find_by_id(user_id)
            .await?
            .ok_or_else(|| anyhow!("User not found"))?;

        if !user.is_active {
            return Err(anyhow!("Account is deactivated"));
        }

        let (access_token, new_refresh_token) = self.auth.generate_token_pair(&user)?;

        Ok(AuthResponse {
            access_token,
            refresh_token: new_refresh_token,
            token_type: "Bearer".to_string(),
            expires_in: self.auth.config.access_token_ttl_minutes * 60,
            user: user.into(),
        })
    }

    pub async fn get_profile(&self, user_id: Uuid) -> Result<UserProfile> {
        let user = self
            .user_repo
            .find_by_id(user_id)
            .await?
            .ok_or_else(|| anyhow!("User not found"))?;
        Ok(user.into())
    }

    // El extractor de autenticación usa esto: una cuenta desactivada pierde el
    // acceso aunque su JWT siga vigente.
    pub async fn get_active_profile(&self, user_id: Uuid) -> Result<UserProfile> {
        let user = self
            .user_repo
            .find_by_id(user_id)
            .await?
            .ok_or_else(|| anyhow!("User not found"))?;
        if !user.is_active {
            return Err(anyhow!("Account is deactivated"));
        }
        Ok(user.into())
    }

    pub async fn update_profile(
        &self,
        user_id: Uuid,
        display_name: Option<String>,
        bio: Option<String>,
        avatar_url: Option<String>,
    ) -> Result<UserProfile> {
        let user = self
            .user_repo
            .update_profile(user_id, display_name, bio, avatar_url)
            .await?;
        Ok(user.into())
    }

    pub async fn change_password(
        &self,
        user_id: Uuid,
        current_password: &str,
        new_password: &str,
    ) -> Result<()> {
        let user = self
            .user_repo
            .find_by_id(user_id)
            .await?
            .ok_or_else(|| anyhow!("User not found"))?;

        if !self
            .auth
            .verify_password(current_password, &user.password_hash)?
        {
            return Err(anyhow!("Current password is incorrect"));
        }

        let new_hash = self.auth.hash_password(new_password)?;
        self.user_repo.update_password(user_id, &new_hash).await?;
        Ok(())
    }

    pub async fn search_users(
        &self,
        query: &str,
        limit: i64,
    ) -> Result<Vec<crate::domain::UserProfile>> {
        self.user_repo.search(query, limit).await
    }

    pub async fn list_users(
        &self,
        actor_role: UserRole,
        pagination: &PaginationParams,
        role: Option<UserRole>,
        is_active: Option<bool>,
    ) -> Result<crate::domain::PaginatedResponse<crate::domain::AdminUser>> {
        if !actor_role.is_moderator_or_admin() {
            return Err(anyhow!("Insufficient permissions"));
        }
        self.user_repo.list(pagination, role, is_active).await
    }

    pub async fn update_user(
        &self,
        actor_id: Uuid,
        target_id: Uuid,
        actor_role: UserRole,
        req: UpdateUserRequest,
    ) -> Result<AdminUser> {
        authorize_admin_change(actor_id, target_id, actor_role, &req)?;
        let user = self
            .user_repo
            .update_admin_fields(target_id, req.role, req.is_active)
            .await?
            .ok_or_else(|| anyhow!("User not found"))?;
        Ok(user)
    }
}

/// Authorization check for admin user modifications
pub fn authorize_admin_change(
    actor_id: Uuid,
    target_id: Uuid,
    actor_role: UserRole,
    req: &UpdateUserRequest,
) -> Result<()> {
    if !actor_role.is_admin() {
        return Err(anyhow!("Insufficient permissions"));
    }
    if req.role.is_none() && req.is_active.is_none() {
        return Err(anyhow!("No fields to update"));
    }
    if actor_id == target_id && (req.role.is_some() || req.is_active.is_some()) {
        return Err(anyhow!("Insufficient permissions"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(role: Option<UserRole>, is_active: Option<bool>) -> UpdateUserRequest {
        UpdateUserRequest { role, is_active }
    }

    #[test]
    fn un_admin_puede_cambiar_el_rol_de_otro_usuario() {
        let actor = Uuid::new_v4();
        let target = Uuid::new_v4();
        assert!(authorize_admin_change(
            actor,
            target,
            UserRole::Admin,
            &request(Some(UserRole::Moderator), None)
        )
        .is_ok());
    }

    #[test]
    fn un_admin_puede_desactivar_a_otro_usuario() {
        let actor = Uuid::new_v4();
        let target = Uuid::new_v4();
        assert!(authorize_admin_change(
            actor,
            target,
            UserRole::Admin,
            &request(None, Some(false))
        )
        .is_ok());
    }

    #[test]
    fn un_no_admin_no_puede_cambiar_usuarios() {
        for role in [UserRole::User, UserRole::Moderator] {
            let actor = Uuid::new_v4();
            let target = Uuid::new_v4();
            let result =
                authorize_admin_change(actor, target, role, &request(Some(UserRole::Admin), None));
            assert!(result.is_err());
        }
    }

    #[test]
    fn una_peticion_vacia_se_rechaza() {
        let actor = Uuid::new_v4();
        let target = Uuid::new_v4();
        assert!(
            authorize_admin_change(actor, target, UserRole::Admin, &request(None, None)).is_err()
        );
    }

    #[test]
    fn un_admin_no_puede_cambiar_su_propio_rol_ni_estado() {
        let actor = Uuid::new_v4();
        for req in [
            request(Some(UserRole::User), None),
            request(None, Some(false)),
            request(Some(UserRole::User), Some(false)),
        ] {
            assert!(authorize_admin_change(actor, actor, UserRole::Admin, &req).is_err());
        }
    }
}
