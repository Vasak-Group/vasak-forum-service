use crate::application::handlers::{search, *};
use axum::{
    routing::{delete, get, post, put},
    Router,
};
use std::sync::Arc;
use utoipa::OpenApi;
use utoipa_swagger_ui::SwaggerUi;

use vasak_gamification::engine::GamificationEngine;

#[derive(OpenApi)]
#[openapi(
    paths(
        register, login, refresh_token, me, update_profile, change_password,
        list_categories, create_category, get_category, update_category, delete_category,
        list_threads, create_thread, get_thread, get_thread_by_slug, update_thread, delete_thread,
        list_posts, create_post, update_post, mark_solution, unmark_solution, delete_post,
        list_users, update_user, get_gamification_profile, create_report, list_reports, resolve_report
    ),
    components(
        schemas(
            crate::domain::models::RegisterRequest,
            crate::domain::models::LoginRequest,
            crate::domain::models::RefreshTokenRequest,
            crate::domain::models::AuthResponse,
            crate::domain::models::UserProfile,
            crate::domain::models::CreateCategoryRequest,
            crate::domain::models::UpdateCategoryRequest,
            crate::domain::models::Category,
            crate::domain::models::CategoryResponse,
            crate::domain::models::CreateThreadRequest,
            crate::domain::models::UpdateThreadRequest,
            crate::domain::models::ThreadWithDetails,
            crate::domain::models::Thread,
            crate::domain::models::CreatePostRequest,
            crate::domain::models::UpdatePostRequest,
            crate::domain::models::PostWithAuthor,
            crate::domain::models::Post,
            crate::domain::models::PaginatedResponse<crate::domain::models::ThreadWithDetails>,
            crate::domain::models::PaginatedResponse<crate::domain::models::PostWithAuthor>,
            crate::domain::models::PaginatedResponse<crate::domain::models::AdminUser>,
            crate::domain::models::AdminUser,
            crate::domain::models::PaginatedResponse<crate::domain::models::ReportWithContext>,
            crate::domain::models::Report,
            crate::domain::models::ReportWithContext,
            crate::domain::models::ReportStatus,
            crate::domain::models::ReportTarget,
            crate::domain::models::UpdateUserRequest,
            crate::domain::models::CreateReportRequest,
            crate::domain::models::ResolveReportRequest,
            crate::domain::models::ErrorResponse,
            crate::domain::models::MessageResponse,
            crate::domain::models::UserRole,
            crate::domain::models::GamificationProfile,
            crate::domain::models::GamificationRankInfo,
            crate::domain::models::SpecialRankInfo,
            crate::domain::models::AchievementInfo,
            crate::application::handlers::UpdateProfileRequest,
            crate::application::handlers::ChangePasswordRequest,
        )
    ),
    tags(
        (name = "auth", description = "Authentication endpoints"),
        (name = "categories", description = "Forum category management"),
        (name = "threads", description = "Thread/discussion management"),
        (name = "posts", description = "Post/reply management"),
        (name = "admin", description = "User administration"),
        (name = "reports", description = "Content reports")
    ),
    info(
        title = "Vasak Forum API",
        version = "0.1.0",
        description = "REST API for VasakOS Forum"
    ),
    servers(
        (url = "http://localhost:3000", description = "Development server"),
    ),
    security(
        ("bearer_auth" = [])
    )
)]
pub struct ApiDoc;

pub fn create_router(
    user_service: Arc<crate::application::services::UserService>,
    auth_service: Arc<crate::infrastructure::auth::AuthService>,
    category_service: Arc<crate::application::services::CategoryService>,
    thread_service: Arc<crate::application::services::ThreadService>,
    post_service: Arc<crate::application::services::PostService>,
    report_service: Arc<crate::application::services::ReportService>,
    _gamification_engine: Arc<dyn vasak_gamification::engine::GamificationEngine>,
) -> Router {
    let auth_routes = Router::new()
        .route("/register", post(register))
        .route("/login", post(login))
        .route("/refresh", post(refresh_token))
        .route("/me", get(me))
        .route("/me", put(update_profile))
        .route("/password", put(change_password));

    let category_routes = Router::new()
        .route("/", get(list_categories))
        .route("/", post(create_category))
        .route("/:id", get(get_category))
        .route("/:id", put(update_category))
        .route("/:id", delete(delete_category));

    let thread_routes = Router::new()
        .route("/", get(list_threads))
        .route("/", post(create_thread))
        .route("/:id", get(get_thread))
        .route("/:id", put(update_thread))
        .route("/:id", delete(delete_thread))
        .route(
            "/by-slug/:category_slug/:thread_slug",
            get(get_thread_by_slug),
        )
        .route("/:thread_id/posts", get(list_posts))
        .route("/:thread_id/posts", post(create_post));

    let post_routes = Router::new()
        .route("/:id", put(update_post))
        .route("/:id", delete(delete_post))
        .route("/:id/solution", post(mark_solution))
        .route("/:id/solution", delete(unmark_solution));

    let user_routes = Router::new()
        .route("/", get(list_users))
        .route("/:id", put(update_user))
        .route("/:id/gamification", get(get_gamification_profile));

    let report_routes = Router::new()
        .route("/", get(list_reports))
        .route("/", post(create_report))
        .route("/:id/resolve", put(resolve_report));

    let api_routes = Router::new()
        .nest("/auth", auth_routes)
        .nest("/categories", category_routes)
        .nest("/threads", thread_routes)
        .nest("/posts", post_routes)
        .nest("/users", user_routes)
        .nest("/reports", report_routes)
        .route("/search", get(search));

    let app_state = crate::application::handlers::AppState {
        user_service: user_service.clone(),
        category_service,
        thread_service,
        post_service,
        report_service,
    };

    Router::new()
        .nest("/api", api_routes)
        .merge(SwaggerUi::new("/swagger-ui").url("/api-docs/openapi.json", ApiDoc::openapi()))
        // Los extractores AuthUser y OptionalAuthUser leen los servicios de las extensiones.
        .layer(axum::Extension(auth_service))
        .layer(axum::Extension(user_service))
        .with_state(app_state)
}
