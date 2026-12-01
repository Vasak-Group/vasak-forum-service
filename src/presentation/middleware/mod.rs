use crate::application::services::UserService;
use crate::config::AppConfig;
use crate::infrastructure::auth::AuthService;
use axum::{
    extract::Request,
    http::{HeaderName, HeaderValue, Method, StatusCode},
    middleware::Next,
    response::Response,
};
use std::str::FromStr;
use std::sync::Arc;
use tower_http::cors::{AllowHeaders, AllowMethods, AllowOrigin, CorsLayer};
use tower_http::trace::TraceLayer;
use tower_http::compression::CompressionLayer;
use tower_http::limit::RequestBodyLimitLayer;
use tower_http::timeout::TimeoutLayer;
use std::time::Duration;

pub fn cors_layer(config: &AppConfig) -> CorsLayer {
    let allowed_origins: Vec<HeaderValue> = config
        .cors
        .allowed_origins
        .iter()
        .filter_map(|o| o.parse().ok())
        .collect();

    let allowed_methods: Vec<Method> = config
        .cors
        .allowed_methods
        .iter()
        .filter_map(|m| m.parse().ok())
        .collect();

    let allowed_headers: Vec<HeaderName> = config
        .cors
        .allowed_headers
        .iter()
        .filter_map(|h| HeaderName::from_str(h).ok())
        .collect();

    CorsLayer::new()
        .allow_origin(if allowed_origins.is_empty() {
            AllowOrigin::any()
        } else {
            AllowOrigin::list(allowed_origins)
        })
        .allow_methods(AllowMethods::list(allowed_methods))
        .allow_headers(if allowed_headers.is_empty() {
            AllowHeaders::any()
        } else {
            AllowHeaders::list(allowed_headers)
        })
        .allow_credentials(config.cors.allow_credentials)
        .max_age(Duration::from_secs(config.cors.max_age as u64))
}

pub fn apply_layers<S>(router: axum::Router<S>, config: &AppConfig) -> axum::Router<S>
where
    S: Clone + Send + Sync + 'static,
{
    router
        .layer(TraceLayer::new_for_http())
        .layer(CompressionLayer::new())
        .layer(RequestBodyLimitLayer::new(10 * 1024 * 1024)) // 10MB
        .layer(TimeoutLayer::new(Duration::from_secs(30)))
        .layer(cors_layer(config))
}

pub async fn add_auth_extensions(
    mut request: Request,
    next: Next,
) -> Result<Response, StatusCode> {
    // This middleware adds the auth service to extensions for extractors
    // The actual services are added at the router level
    Ok(next.run(request).await)
}

pub fn create_router_with_state(
    user_service: Arc<UserService>,
    auth_service: Arc<AuthService>,
    config: Arc<AppConfig>,
) -> axum::Router {
    axum::Router::new()
        .layer(axum::Extension(user_service))
        .layer(axum::Extension(auth_service))
        .layer(axum::Extension(config))
}