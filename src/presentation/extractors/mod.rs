use crate::application::services::UserService;
use crate::domain::models::{UserProfile, UserRole};
use crate::infrastructure::auth::AuthService;
use axum::{
    async_trait,
    extract::FromRequestParts,
    http::{request::Parts, HeaderMap, StatusCode},
    RequestPartsExt,
};
use std::sync::Arc;
use uuid::Uuid;

pub struct AuthUser(pub UserProfile);

#[async_trait]
impl<S> FromRequestParts<S> for AuthUser
where
    S: Send + Sync,
{
    type Rejection = (StatusCode, &'static str);

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        let headers = parts
            .extract::<HeaderMap>()
            .await
            .map_err(|_| (StatusCode::BAD_REQUEST, "Invalid headers"))?;

        let auth_service = parts.extensions.get::<Arc<AuthService>>().ok_or((
            StatusCode::INTERNAL_SERVER_ERROR,
            "Auth service not configured",
        ))?;

        let user_service = parts.extensions.get::<Arc<UserService>>().ok_or((
            StatusCode::INTERNAL_SERVER_ERROR,
            "User service not configured",
        ))?;

        let auth_header = headers
            .get("authorization")
            .ok_or((StatusCode::UNAUTHORIZED, "Missing authorization header"))?
            .to_str()
            .map_err(|_| (StatusCode::UNAUTHORIZED, "Invalid authorization header"))?;

        let token = AuthService::extract_token_from_header(auth_header)
            .map_err(|_| (StatusCode::UNAUTHORIZED, "Invalid token format"))?;

        let claims = auth_service
            .validate_access_token(&token)
            .map_err(|_| (StatusCode::UNAUTHORIZED, "Invalid or expired token"))?;

        let user_id = Uuid::parse_str(&claims.sub)
            .map_err(|_| (StatusCode::UNAUTHORIZED, "Invalid user ID in token"))?;

        let user = user_service
            .get_active_profile(user_id)
            .await
            .map_err(|_| (StatusCode::UNAUTHORIZED, "User not found or deactivated"))?;

        if !user.is_email_verified {
            return Err((StatusCode::UNAUTHORIZED, "Email not verified"));
        }

        Ok(AuthUser(user))
    }
}

pub struct OptionalAuthUser(pub Option<UserProfile>);

#[async_trait]
impl<S> FromRequestParts<S> for OptionalAuthUser
where
    S: Send + Sync,
{
    type Rejection = (StatusCode, &'static str);

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        let headers = parts
            .extract::<HeaderMap>()
            .await
            .map_err(|_| (StatusCode::BAD_REQUEST, "Invalid headers"))?;

        let auth_service = parts.extensions.get::<Arc<AuthService>>();
        let user_service = parts.extensions.get::<Arc<UserService>>();

        let auth_header = match headers.get("authorization") {
            Some(h) => h.to_str().ok(),
            None => return Ok(OptionalAuthUser(None)),
        };

        let token = match auth_header {
            Some(h) => match AuthService::extract_token_from_header(h) {
                Ok(t) => t,
                Err(_) => return Ok(OptionalAuthUser(None)),
            },
            None => return Ok(OptionalAuthUser(None)),
        };

        let claims = match auth_service.and_then(|s| s.validate_access_token(&token).ok()) {
            Some(c) => c,
            None => return Ok(OptionalAuthUser(None)),
        };

        let user_id = match Uuid::parse_str(&claims.sub).ok() {
            Some(id) => id,
            None => return Ok(OptionalAuthUser(None)),
        };

        let user = if let Some(svc) = user_service {
            match svc.get_active_profile(user_id).await {
                Ok(u) if u.is_email_verified => Some(u),
                _ => None,
            }
        } else {
            None
        };

        Ok(OptionalAuthUser(user))
    }
}

pub struct RequireRole(pub Vec<UserRole>);

#[async_trait]
impl<S> FromRequestParts<S> for RequireRole
where
    S: Send + Sync,
{
    type Rejection = (StatusCode, &'static str);

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        let auth_user = parts
            .extensions
            .get::<AuthUser>()
            .ok_or((StatusCode::UNAUTHORIZED, "Authentication required"))?;

        if !auth_user.0.role.is_any_of(&Self::default_roles()) {
            return Err((StatusCode::FORBIDDEN, "Insufficient permissions"));
        }

        Ok(RequireRole(Self::default_roles()))
    }
}

impl RequireRole {
    pub fn moderator() -> Vec<UserRole> {
        vec![UserRole::Admin, UserRole::Moderator]
    }

    pub fn admin() -> Vec<UserRole> {
        vec![UserRole::Admin]
    }

    fn default_roles() -> Vec<UserRole> {
        vec![UserRole::Admin, UserRole::Moderator]
    }
}

impl UserRole {
    pub fn is_any_of(&self, roles: &[UserRole]) -> bool {
        roles.contains(self)
    }

    pub fn is_moderator_or_admin(&self) -> bool {
        matches!(self, UserRole::Moderator | UserRole::Admin)
    }

    pub fn is_admin(&self) -> bool {
        matches!(self, UserRole::Admin)
    }
}
