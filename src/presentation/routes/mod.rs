use crate::application::handlers::{
    add_post_reaction, add_thread_reaction, get_notifications_summary, get_thread_watch_status,
    list_notifications, mark_notification_read, mark_notifications_read, search, unwatch_thread,
    unwatch_user, watch_thread, watch_user,
    ban_user, unban_user, list_moderation_logs, get_moderation_stats,
    create_user_note, get_user_notes, update_user_note, delete_user_note,
    list_resource_categories, create_resource_category, get_resource_category, update_resource_category, delete_resource_category,
    list_resources, create_resource, get_resource, update_resource, delete_resource,
    list_resource_versions, create_resource_version, update_resource_version, delete_resource_version,
    add_resource_tag, remove_resource_tag,
    add_resource_review, update_resource_review, delete_resource_review,
    *,
};
use crate::application::services::{NotificationService, ReactionService, WatchService};
use axum::{
    body::Body,
    http::{header, Response, StatusCode},
    routing::{delete, get, post, put},
    Router,
};
use std::sync::Arc;
use tower_http::services::ServeDir;
use utoipa::OpenApi;
use utoipa_swagger_ui::SwaggerUi;


#[derive(OpenApi)]
#[openapi(
    paths(
        register, login, refresh_token, me, update_profile, change_password,
        list_categories, create_category, get_category, update_category, delete_category,
        list_threads, create_thread, get_thread, get_thread_by_slug, update_thread, delete_thread,
        list_posts, create_post, update_post, mark_solution, unmark_solution, delete_post,
        list_users, update_user, get_gamification_profile, create_report, list_reports, resolve_report,
        add_post_reaction, add_thread_reaction,
        list_notifications, get_notifications_summary, mark_notification_read, mark_notifications_read,
        watch_thread, unwatch_thread, get_thread_watch_status, watch_user, unwatch_user,
        ban_user, unban_user, list_moderation_logs, get_moderation_stats,
        create_user_note, get_user_notes, update_user_note, delete_user_note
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
            crate::domain::models::ReactionType,
            crate::domain::models::ReactionCountsResponse,
            crate::domain::models::AddReactionRequest,
            crate::domain::models::AddThreadReactionRequest,
            crate::domain::models::Notification,
            crate::domain::models::NotificationResponse,
            crate::domain::models::NotificationsSummaryResponse,
            crate::domain::models::MarkNotificationsReadRequest,
            crate::domain::models::ThreadWatch,
            crate::domain::models::UserWatch,
            crate::domain::models::ThreadWatchRequest,
            crate::domain::models::UserWatchRequest,
            crate::domain::models::NotificationListParams,
            crate::domain::models::AdminUserListParams,
            crate::domain::models::ModerationAction,
            crate::domain::models::ModerationLog,
            crate::domain::models::ModerationLogWithContext,
            crate::domain::models::ModerationLogListParams,
            crate::domain::models::UserNote,
            crate::domain::models::UserNoteWithContext,
            crate::domain::models::CreateUserNoteRequest,
            crate::domain::models::UpdateUserNoteRequest,
            crate::domain::models::BanUserRequest,
            crate::domain::models::UnbanUserRequest,
            crate::domain::models::ModerationStats,
            crate::domain::models::AdminUserListParams,
            crate::domain::models::NotificationType,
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
        (name = "reports", description = "Content reports"),
        (name = "reactions", description = "Reactions"),
        (name = "notifications", description = "Notifications"),
        (name = "watches", description = "Thread and user watches")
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
    forum_service: Arc<crate::application::services::ForumService>,
    resource_service: Arc<crate::application::services::ResourceService>,
    thread_service: Arc<crate::application::services::ThreadService>,
    post_service: Arc<crate::application::services::PostService>,
    report_service: Arc<crate::application::services::ReportService>,
    gamification_engine: Arc<dyn vasak_gamification::engine::GamificationEngine>,
    pool: sqlx::PgPool,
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

    let forum_routes = Router::new()
        .route("/:category_id/forums", get(list_forums))
        .route("/:category_id/forums", post(create_forum));

    let forum_single_routes = Router::new()
        .route("/forums/:id", get(get_forum))
        .route("/forums/:id", put(update_forum))
        .route("/forums/:id", delete(delete_forum));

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
        .route("/:thread_id/posts", post(create_post))
        .route("/:thread_id/poll/vote", post(vote_poll));

    let post_routes = Router::new()
        .route("/:id", put(update_post))
        .route("/:id", delete(delete_post))
        .route("/:id/solution", post(mark_solution))
        .route("/:id/solution", delete(unmark_solution))
        .route("/:id/reactions", post(add_post_reaction));

    let user_routes = Router::new()
        .route("/", get(list_users))
        .route("/online", get(list_online_users))
        .route("/me/online", post(set_user_online))
        .route("/me/offline", post(set_user_offline))
        .route("/:id", put(update_user))
        .route("/:id/online", get(check_user_online))
        .route("/:id/gamification", get(get_gamification_profile));

    let report_routes = Router::new()
        .route("/", get(list_reports))
        .route("/", post(create_report))
        .route("/:id/resolve", put(resolve_report));

    let reaction_routes = Router::new()
        .route("/posts/:post_id/reactions", post(add_post_reaction))
        .route("/threads/:thread_id/reactions", post(add_thread_reaction));

    let notification_routes = Router::new()
        .route("/", get(list_notifications))
        .route("/summary", get(get_notifications_summary))
        .route("/:id/read", put(mark_notification_read))
        .route("/read", put(mark_notifications_read));

    let watch_routes = Router::new()
        .route("/threads/:thread_id/watch", post(watch_thread))
        .route("/threads/:thread_id/watch", delete(unwatch_thread))
        .route("/threads/:thread_id/watch", get(get_thread_watch_status))
        .route("/users/:user_id/watch", post(watch_user))
        .route("/users/:user_id/watch", delete(unwatch_user));

    let moderation_routes = Router::new()
        .route("/users/:user_id/ban", post(ban_user))
        .route("/users/:user_id/unban", post(unban_user))
        .route("/moderation-logs", get(list_moderation_logs))
        .route("/moderation-stats", get(get_moderation_stats))
        .route("/users/:user_id/notes", post(create_user_note))
        .route("/users/:user_id/notes", get(get_user_notes))
        .route("/user-notes/:note_id", put(update_user_note))
        .route("/user-notes/:note_id", delete(delete_user_note));

    let resource_routes = Router::new()
        .route("/categories", get(list_resource_categories))
        .route("/categories", post(create_resource_category))
        .route("/categories/:id", get(get_resource_category))
        .route("/categories/:id", put(update_resource_category))
        .route("/categories/:id", delete(delete_resource_category))
        .route(
            "/by-slug/:category_slug/:resource_slug",
            get(get_resource_by_slug),
        )
        .route("/", get(list_resources))
        .route("/", post(create_resource))
        .route("/:id", get(get_resource))
        .route("/:id", put(update_resource))
        .route("/:id", delete(delete_resource))
        .route("/:id/download", post(track_resource_download))
        .route("/:id/versions", get(list_resource_versions))
        .route("/:id/versions", post(create_resource_version))
        .route("/:id/versions/:version_id", put(update_resource_version))
        .route(
            "/:id/versions/:version_id",
            delete(delete_resource_version),
        )
        .route("/:id/tags", get(list_resource_tags))
        .route("/:id/tags", post(add_resource_tag))
        .route("/:id/tags/:tag_id", delete(remove_resource_tag))
        .route("/:id/reviews", get(list_resource_reviews))
        .route("/:id/reviews", post(add_resource_review))
        .route("/:id/reviews/:review_id", put(update_resource_review))
        .route("/:id/reviews/:review_id", delete(delete_resource_review));

    let api_routes = Router::new()
        .nest("/auth", auth_routes)
        .nest("/categories", category_routes)
        .nest("/categories", forum_routes)
        .nest("/resources", resource_routes)
        .merge(forum_single_routes)
        .nest("/threads", thread_routes)
        .nest("/posts", post_routes)
        .nest("/users", user_routes)
        .nest("/reports", report_routes)
        .nest("/reactions", reaction_routes)
        .nest("/notifications", notification_routes)
        .nest("/watches", watch_routes)
        .nest("/admin", moderation_routes)
        .route("/search", get(search));

    let reaction_service = Arc::new(ReactionService::new(
        pool.clone(),
        Some(gamification_engine.clone()),
    ));
    let notification_service = Arc::new(NotificationService::new(pool.clone()));
    let watch_service = Arc::new(WatchService::new(pool.clone()));

    let app_state = crate::application::handlers::AppState {
        user_service: user_service.clone(),
        category_service,
        forum_service,
        resource_service,
        thread_service,
        post_service,
        report_service,
        reaction_service,
        notification_service,
        watch_service,
    };

    let spa_dir = std::env::var("SPA_DIR").unwrap_or_else(|_| "../vasak-forum-web/dist".to_string());

    Router::new()
        .nest("/api", api_routes)
        .merge(SwaggerUi::new("/swagger-ui").url("/api-docs/openapi.json", ApiDoc::openapi()))
        // Serve static assets (JS, CSS, images, favicon, etc.)
        .nest_service("/assets", ServeDir::new(format!("{}/assets", spa_dir)))
        .route_service("/favicon.svg", ServeDir::new(&spa_dir).fallback(get(serve_favicon)))
        // All other non-API routes serve static file if present, otherwise SPA index.html
        .fallback(get(spa_fallback))
        // Los extractores AuthUser y OptionalAuthUser leen los servicios de las extensiones.
        .layer(axum::Extension(auth_service))
        .layer(axum::Extension(user_service))
        .layer(axum::Extension(spa_dir))
        .with_state(app_state)
}

// Serve favicon.ico and favicon.svg
async fn serve_favicon() -> Response<Body> {
    const FAVICON_SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32">
  <defs>
    <linearGradient id="grad" x1="0%" y1="0%" x2="100%" y2="100%">
      <stop offset="0%" style="stop-color:#6366F1;stop-opacity:1" />
      <stop offset="100%" style="stop-color:#8B5CF6;stop-opacity:1" />
    </linearGradient>
  </defs>
  <rect width="32" height="32" rx="6" fill="url(#grad)"/>
  <path d="M16 4C10.477 4 4 9.477 4 16s5.477 12 12 12 12-5.477 12-12S23.523 4 16 4zm0 22c-5.523 0-10-4.477-10-10S6.477 6 16 6s10 4.477 10 10-4.477 10-10 10zm-1-11h2v6h-2zm0 8h2v2h-2z" fill="white"/>
</svg>"#;
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "image/svg+xml")
        .body(Body::from(FAVICON_SVG))
        .unwrap()
}

// Fallback handler for SPA routing - serves static file if it exists, otherwise index.html
async fn spa_fallback(
    spa_dir: axum::extract::Extension<String>,
    uri: axum::http::Uri,
) -> Response<Body> {
    let path = uri.path();

    // Return JSON 404 for unknown API paths instead of returning index.html
    if path.starts_with("/api/") || path == "/api" {
        return Response::builder()
            .status(StatusCode::NOT_FOUND)
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(r#"{"error":"Endpoint not found","code":"NOT_FOUND"}"#))
            .unwrap();
    }

    let base_dir = std::path::Path::new(&*spa_dir);
    let trimmed = path.trim_start_matches('/');

    // Try serving a real static file from spa_dir (e.g. /icons.svg, /robots.txt)
    if !trimmed.is_empty() && !trimmed.contains("..") {
        let candidate = base_dir.join(trimmed);
        if candidate.is_file() {
            if let Ok(content) = tokio::fs::read(&candidate).await {
                let content_type = match candidate.extension().and_then(|e| e.to_str()) {
                    Some("html") => "text/html; charset=utf-8",
                    Some("js") | Some("mjs") => "application/javascript; charset=utf-8",
                    Some("css") => "text/css; charset=utf-8",
                    Some("svg") => "image/svg+xml",
                    Some("png") => "image/png",
                    Some("jpg") | Some("jpeg") => "image/jpeg",
                    Some("webp") => "image/webp",
                    Some("ico") => "image/x-icon",
                    Some("json") => "application/json",
                    Some("woff2") => "font/woff2",
                    Some("woff") => "font/woff",
                    Some("txt") => "text/plain; charset=utf-8",
                    _ => "application/octet-stream",
                };
                return Response::builder()
                    .status(StatusCode::OK)
                    .header(header::CONTENT_TYPE, content_type)
                    .body(Body::from(content))
                    .unwrap();
            }
        }
    }

    let index_path = base_dir.join("index.html");
    match tokio::fs::read(&index_path).await {
        Ok(content) => Response::builder()
            .status(StatusCode::OK)
            .header(header::CONTENT_TYPE, "text/html; charset=utf-8")
            .body(Body::from(content))
            .unwrap(),
        Err(_) => Response::builder()
            .status(StatusCode::NOT_FOUND)
            .body(Body::from("SPA index.html not found"))
            .unwrap(),
    }
}
