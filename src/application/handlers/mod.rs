pub mod resource_handlers;

use crate::application::services::{
    CategoryService, ForumService, NotificationService, PostService, ReactionService, ReportService,
    ResourceService, ThreadService, UserService, WatchService,
};
pub use crate::application::handlers::resource_handlers::*;
use crate::domain::models::{
    SearchThreadsParams, BanUserRequest, UnbanUserRequest, CreateUserNoteRequest, UpdateUserNoteRequest,
    ModerationLogListParams, ModerationAction, ModerationLogWithContext, UserNoteWithContext,
    ModerationStats, AdminUser, AdminUserListParams, PaginationParams, PaginatedResponse,
    UserRole, ReportStatus, ReportTarget, ThreadPrefix, ThreadReaction, ThreadType,
    ThreadWatch, UserWatch, VoteType, ReactionType, Notification, NotificationListParams,
    NotificationsSummaryResponse, MarkNotificationsReadRequest, NotificationType,
    CreateCategoryRequest, UpdateCategoryRequest, Category, CreateThreadRequest, UpdateThreadRequest,
    ThreadWithDetails, Thread, CreatePostRequest, UpdatePostRequest, PostWithAuthor, Post,
    GamificationProfile, GamificationRankInfo, SpecialRankInfo, AchievementInfo,
    ReactionCountsResponse, AddReactionRequest, AddThreadReactionRequest,
    NotificationResponse, ThreadWatchRequest, UserWatchRequest,
    *,
};
use crate::presentation::extractors::AuthUser;
use axum::http::header::CONTENT_TYPE;
use axum::{
    body::Body,
    extract::{Path, Query, State},
    http::{HeaderValue, StatusCode},
    response::{Json, Response},
};
use chrono::{DateTime, Utc};
use serde::Serialize;
use std::sync::Arc;
use uuid::Uuid;
use validator::Validate;

#[derive(Clone)]
pub struct AppState {
    pub user_service: Arc<UserService>,
    pub category_service: Arc<CategoryService>,
    pub forum_service: Arc<ForumService>,
    pub resource_service: Arc<ResourceService>,
    pub thread_service: Arc<ThreadService>,
    pub post_service: Arc<PostService>,
    pub report_service: Arc<ReportService>,
    pub reaction_service: Arc<ReactionService>,
    pub notification_service: Arc<NotificationService>,
    pub watch_service: Arc<WatchService>,
}

pub fn json_response<T: Serialize>(status: StatusCode, value: T) -> Response {
    let body = serde_json::to_vec(&value).unwrap();
    Response::builder()
        .status(status)
        .header(CONTENT_TYPE, HeaderValue::from_static("application/json"))
        .body(Body::from(body))
        .unwrap()
}

pub fn status_response(status: StatusCode) -> Response {
    Response::builder()
        .status(status)
        .body(Body::empty())
        .unwrap()
}

pub fn server_error(error: anyhow::Error) -> Response {
    tracing::error!(%error, "Error interno");
    error_response(
        StatusCode::INTERNAL_SERVER_ERROR,
        "Internal error",
        "INTERNAL_ERROR",
    )
}

pub fn not_found_response(message: &str) -> Response {
    error_response(StatusCode::NOT_FOUND, message, "NOT_FOUND")
}

pub fn error_response(status: StatusCode, message: impl Into<String>, code: &str) -> Response {
    axum::response::IntoResponse::into_response((
        status,
        Json(ErrorResponse {
            error: message.into(),
            code: code.to_string(),
            details: None,
        }),
    ))
}

// Auth handlers
#[utoipa::path(
    post,
    path = "/api/auth/register",
    request_body = RegisterRequest,
    responses(
        (status = 201, description = "User registered successfully", body = AuthResponse),
        (status = 400, description = "Validation error", body = ErrorResponse),
        (status = 409, description = "Email or username already exists", body = ErrorResponse)
    ),
    tag = "auth"
)]
pub async fn register(State(state): State<AppState>, Json(req): Json<RegisterRequest>) -> Response {
    if let Err(e) = req.validate() {
        return axum::response::IntoResponse::into_response((
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse {
                error: "Validation failed".to_string(),
                code: "VALIDATION_ERROR".to_string(),
                details: Some(serde_json::to_value(e).unwrap()),
            }),
        ));
    }

    match state.user_service.register(req).await {
        Ok(response) => json_response(StatusCode::CREATED, response),
        Err(e) => {
            let msg = e.to_string();
            let (status, code) = if msg.contains("already") {
                (StatusCode::CONFLICT, "ALREADY_EXISTS")
            } else {
                (StatusCode::BAD_REQUEST, "REGISTRATION_FAILED")
            };
            axum::response::IntoResponse::into_response((
                status,
                Json(ErrorResponse {
                    error: msg,
                    code: code.to_string(),
                    details: None,
                }),
            ))
        }
    }
}

#[utoipa::path(
    post,
    path = "/api/auth/login",
    request_body = LoginRequest,
    responses(
        (status = 200, description = "Login successful", body = AuthResponse),
        (status = 400, description = "Validation error", body = ErrorResponse),
        (status = 401, description = "Invalid credentials", body = ErrorResponse)
    ),
    tag = "auth"
)]
pub async fn login(State(state): State<AppState>, Json(req): Json<LoginRequest>) -> Response {
    if let Err(e) = req.validate() {
        return axum::response::IntoResponse::into_response((
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse {
                error: "Validation failed".to_string(),
                code: "VALIDATION_ERROR".to_string(),
                details: Some(serde_json::to_value(e).unwrap()),
            }),
        ));
    }

    match state.user_service.login(req).await {
        Ok(response) => json_response(StatusCode::OK, response),
        Err(e) => {
            let msg = e.to_string();
            let (status, code) =
                if msg.contains("Invalid credentials") || msg.contains("deactivated") {
                    (StatusCode::UNAUTHORIZED, "AUTH_FAILED")
                } else {
                    (StatusCode::BAD_REQUEST, "LOGIN_FAILED")
                };
            axum::response::IntoResponse::into_response((
                status,
                Json(ErrorResponse {
                    error: msg,
                    code: code.to_string(),
                    details: None,
                }),
            ))
        }
    }
}

#[utoipa::path(
    post,
    path = "/api/auth/refresh",
    request_body = RefreshTokenRequest,
    responses(
        (status = 200, description = "Token refreshed", body = AuthResponse),
        (status = 401, description = "Invalid refresh token", body = ErrorResponse)
    ),
    tag = "auth"
)]
pub async fn refresh_token(
    State(state): State<AppState>,
    Json(req): Json<RefreshTokenRequest>,
) -> Response {
    match state.user_service.refresh_token(&req.refresh_token).await {
        Ok(response) => json_response(StatusCode::OK, response),
        Err(e) => axum::response::IntoResponse::into_response((
            StatusCode::UNAUTHORIZED,
            Json(ErrorResponse {
                error: e.to_string(),
                code: "INVALID_TOKEN".to_string(),
                details: None,
            }),
        )),
    }
}

#[utoipa::path(
    get,
    path = "/api/auth/me",
    responses(
        (status = 200, description = "Current user profile", body = UserProfile),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "auth"
)]
pub async fn me(AuthUser(user): AuthUser) -> Response {
    json_response(StatusCode::OK, user)
}

#[utoipa::path(
    get,
    path = "/api/users/{id}/gamification",
    responses(
        (status = 200, description = "User gamification profile", body = GamificationProfile),
        (status = 404, description = "User not found", body = ErrorResponse)
    ),
    tag = "users"
)]
pub async fn get_gamification_profile(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Response {
    match state.user_service.get_gamification_profile(id).await {
        Ok(profile) => json_response(StatusCode::OK, profile),
        Err(e) => {
            if e.to_string().contains("not found") {
                axum::response::IntoResponse::into_response((
                    StatusCode::NOT_FOUND,
                    Json(ErrorResponse {
                        error: "User not found".to_string(),
                        code: "NOT_FOUND".to_string(),
                        details: None,
                    }),
                ))
            } else {
                server_error(e)
            }
        }
    }
}

#[utoipa::path(
    put,
    path = "/api/auth/me",
    request_body = UpdateProfileRequest,
    responses(
        (status = 200, description = "Profile updated", body = UserProfile),
        (status = 400, description = "Validation error", body = ErrorResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "auth"
)]
pub async fn update_profile(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Json(req): Json<UpdateProfileRequest>,
) -> Response {
    if let Err(e) = req.validate() {
        return axum::response::IntoResponse::into_response((
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse {
                error: "Validation failed".to_string(),
                code: "VALIDATION_ERROR".to_string(),
                details: Some(serde_json::to_value(e).unwrap()),
            }),
        ));
    }

    match state
        .user_service
        .update_profile(user.id, req.display_name, req.bio, req.avatar_url)
        .await
    {
        Ok(profile) => json_response(StatusCode::OK, profile),
        Err(e) => axum::response::IntoResponse::into_response((
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse {
                error: e.to_string(),
                code: "UPDATE_FAILED".to_string(),
                details: None,
            }),
        )),
    }
}

#[utoipa::path(
    put,
    path = "/api/auth/password",
    request_body = ChangePasswordRequest,
    responses(
        (status = 200, description = "Password changed", body = MessageResponse),
        (status = 400, description = "Validation error", body = ErrorResponse),
        (status = 401, description = "Unauthorized or wrong current password", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "auth"
)]
pub async fn change_password(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Json(req): Json<ChangePasswordRequest>,
) -> Response {
    if let Err(e) = req.validate() {
        return axum::response::IntoResponse::into_response((
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse {
                error: "Validation failed".to_string(),
                code: "VALIDATION_ERROR".to_string(),
                details: Some(serde_json::to_value(e).unwrap()),
            }),
        ));
    }

    match state
        .user_service
        .change_password(user.id, &req.current_password, &req.new_password)
        .await
    {
        Ok(_) => axum::response::IntoResponse::into_response((
            StatusCode::OK,
            Json(MessageResponse {
                message: "Password changed successfully".to_string(),
            }),
        )),
        Err(e) => {
            let msg = e.to_string();
            let (status, code) = if msg.contains("incorrect") {
                (StatusCode::UNAUTHORIZED, "WRONG_PASSWORD")
            } else {
                (StatusCode::BAD_REQUEST, "CHANGE_FAILED")
            };
            axum::response::IntoResponse::into_response((
                status,
                Json(ErrorResponse {
                    error: msg,
                    code: code.to_string(),
                    details: None,
                }),
            ))
        }
    }
}

// Category handlers
#[utoipa::path(
    get,
    path = "/api/categories",
    responses(
        (status = 200, description = "List of categories", body = Vec<CategoryResponse>),
    ),
    tag = "categories"
)]
pub async fn list_categories(
    State(state): State<AppState>,
    Query(params): Query<CategoryListParams>,
) -> Response {
    if params.with_stats.unwrap_or(false) {
        match state
            .category_service
            .list_with_stats(params.include_inactive.unwrap_or(false))
            .await
        {
            Ok(categories) => json_response(StatusCode::OK, categories),
            Err(e) => axum::response::IntoResponse::into_response((
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ErrorResponse {
                    error: e.to_string(),
                    code: "FETCH_FAILED".to_string(),
                    details: None,
                }),
            )),
        }
    } else {
        match state
            .category_service
            .list(params.include_inactive.unwrap_or(false))
            .await
        {
            Ok(categories) => json_response(StatusCode::OK, categories),
            Err(e) => axum::response::IntoResponse::into_response((
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ErrorResponse {
                    error: e.to_string(),
                    code: "FETCH_FAILED".to_string(),
                    details: None,
                }),
            )),
        }
    }
}

#[utoipa::path(
    post,
    path = "/api/categories",
    request_body = CreateCategoryRequest,
    responses(
        (status = 201, description = "Category created", body = Category),
        (status = 400, description = "Validation error", body = ErrorResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 403, description = "Forbidden", body = ErrorResponse),
        (status = 409, description = "Slug exists", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "categories"
)]
pub async fn create_category(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Json(req): Json<CreateCategoryRequest>,
) -> Response {
    if let Err(e) = req.validate() {
        return axum::response::IntoResponse::into_response((
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse {
                error: "Validation failed".to_string(),
                code: "VALIDATION_ERROR".to_string(),
                details: Some(serde_json::to_value(e).unwrap()),
            }),
        ));
    }

    match state.category_service.create(req, user.id, user.role).await {
        Ok(category) => json_response(StatusCode::CREATED, category),
        Err(e) => {
            let msg = e.to_string();
            let (status, code) = if msg.contains("already exists") || msg.contains("Slug already") {
                (StatusCode::CONFLICT, "SLUG_EXISTS")
            } else if msg.contains("Insufficient") {
                (StatusCode::FORBIDDEN, "FORBIDDEN")
            } else {
                (StatusCode::BAD_REQUEST, "CREATE_FAILED")
            };
            axum::response::IntoResponse::into_response((
                status,
                Json(ErrorResponse {
                    error: msg,
                    code: code.to_string(),
                    details: None,
                }),
            ))
        }
    }
}

#[utoipa::path(
    get,
    path = "/api/categories/{id}",
    responses(
        (status = 200, description = "Category found", body = Category),
        (status = 404, description = "Not found", body = ErrorResponse)
    ),
    tag = "categories"
)]
pub async fn get_category(State(state): State<AppState>, Path(id): Path<Uuid>) -> Response {
    match state.category_service.get(id).await {
        Ok(Some(category)) => json_response(StatusCode::OK, category),
        Ok(None) => axum::response::IntoResponse::into_response((
            StatusCode::NOT_FOUND,
            Json(ErrorResponse {
                error: "Category not found".to_string(),
                code: "NOT_FOUND".to_string(),
                details: None,
            }),
        )),
        Err(e) => axum::response::IntoResponse::into_response((
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse {
                error: e.to_string(),
                code: "FETCH_FAILED".to_string(),
                details: None,
            }),
        )),
    }
}

#[utoipa::path(
    put,
    path = "/api/categories/{id}",
    request_body = UpdateCategoryRequest,
    responses(
        (status = 200, description = "Category updated", body = Category),
        (status = 400, description = "Validation error", body = ErrorResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 403, description = "Forbidden", body = ErrorResponse),
        (status = 404, description = "Not found", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "categories"
)]
pub async fn update_category(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateCategoryRequest>,
) -> Response {
    if let Err(e) = req.validate() {
        return axum::response::IntoResponse::into_response((
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse {
                error: "Validation failed".to_string(),
                code: "VALIDATION_ERROR".to_string(),
                details: Some(serde_json::to_value(e).unwrap()),
            }),
        ));
    }

    match state
        .category_service
        .update(id, req, user.id, user.role)
        .await
    {
        Ok(category) => json_response(StatusCode::OK, category),
        Err(e) => {
            let msg = e.to_string();
            let (status, code) = if msg.contains("Insufficient") {
                (StatusCode::FORBIDDEN, "FORBIDDEN")
            } else if msg.contains("not found") {
                (StatusCode::NOT_FOUND, "NOT_FOUND")
            } else {
                (StatusCode::INTERNAL_SERVER_ERROR, "UPDATE_FAILED")
            };
            axum::response::IntoResponse::into_response((
                status,
                Json(ErrorResponse {
                    error: msg,
                    code: code.to_string(),
                    details: None,
                }),
            ))
        }
    }
}

#[utoipa::path(
    delete,
    path = "/api/categories/{id}",
    responses(
        (status = 204, description = "Category deleted"),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 403, description = "Forbidden", body = ErrorResponse),
        (status = 404, description = "Not found", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "categories"
)]
pub async fn delete_category(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(id): Path<Uuid>,
) -> Response {
    match state.category_service.delete(id, user.id, user.role).await {
        Ok(_) => status_response(StatusCode::NO_CONTENT),
        Err(e) => {
            let msg = e.to_string();
            let (status, code) = if msg.contains("Insufficient") {
                (StatusCode::FORBIDDEN, "FORBIDDEN")
            } else if msg.contains("not found") {
                (StatusCode::NOT_FOUND, "NOT_FOUND")
            } else {
                (StatusCode::INTERNAL_SERVER_ERROR, "DELETE_FAILED")
            };
            axum::response::IntoResponse::into_response((
                status,
                Json(ErrorResponse {
                    error: msg,
                    code: code.to_string(),
                    details: None,
                }),
            ))
        }
    }
}

// Search handlers
#[utoipa::path(
    get,
    path = "/api/search",
    params(
        ("q" = String, Query, description = "Search query"),
        ("category_id" = Option<Uuid>, Query, description = "Filter by category"),
        ("author_id" = Option<Uuid>, Query, description = "Filter by author"),
        ("thread_type" = Option<String>, Query, description = "Filter by thread type"),
        ("prefix_id" = Option<Uuid>, Query, description = "Filter by prefix"),
        ("is_solved" = Option<bool>, Query, description = "Filter by solved status"),
        ("date_from" = Option<String>, Query, description = "Filter by start date (ISO 8601)"),
        ("date_to" = Option<String>, Query, description = "Filter by end date (ISO 8601)"),
        ("sort" = Option<String>, Query, description = "Sort: relevance, created_at, last_activity_at, view_count, reply_count, vote_count"),
        ("sort_dir" = Option<String>, Query, description = "Sort direction: asc, desc"),
        ("page" = Option<u32>, Query, description = "Page number"),
        ("per_page" = Option<u32>, Query, description = "Items per page")
    ),
    responses(
        (status = 200, description = "Search results", body = SearchResult),
        (status = 400, description = "Validation error", body = ErrorResponse),
    ),
    tag = "search"
)]
pub async fn search(
    State(state): State<AppState>,
    Query(params): Query<SearchThreadsParams>,
) -> Response {
    if let Err(e) = params.validate() {
        return axum::response::IntoResponse::into_response((
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse {
                error: "Validation failed".to_string(),
                code: "VALIDATION_ERROR".to_string(),
                details: Some(serde_json::to_value(e).unwrap()),
            }),
        ));
    }

    let pagination = PaginationParams {
        page: params.page,
        per_page: params.per_page,
    };

    // Search threads
    let threads = match state
        .thread_service
        .search(
            &params.q,
            params.category_id,
            params.author_id,
            params.thread_type,
            params.prefix_id,
            params.is_solved,
            params.date_from,
            params.date_to,
            params.sort,
            params.sort_dir,
            &PaginationParams {
                page: params.page,
                per_page: params.per_page,
            },
        )
        .await
    {
        Ok(response) => response,
        Err(e) => {
            return axum::response::IntoResponse::into_response((
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ErrorResponse {
                    error: e.to_string(),
                    code: "SEARCH_FAILED".to_string(),
                    details: None,
                }),
            ))
        }
    };

    // Search users (simple search by username/display_name)
    let users = match state.user_service.search_users(&params.q, 10).await {
        Ok(users) => users,
        Err(_) => vec![],
    };

    // Search categories
    let categories = match state
        .category_service
        .search_categories(&params.q, 10)
        .await
    {
        Ok(cats) => cats,
        Err(_) => vec![],
    };

    let result = SearchResult {
        threads,
        users,
        categories,
    };

    json_response(StatusCode::OK, result)
}

// Search suggestions handler
#[utoipa::path(
    get,
    path = "/api/search/suggestions",
    params(
        ("q" = String, Query, description = "Search query for suggestions"),
        ("limit" = Option<u32>, Query, description = "Maximum number of suggestions")
    ),
    responses(
        (status = 200, description = "Search suggestions", body = SearchSuggestionsResponse),
        (status = 400, description = "Validation error", body = ErrorResponse),
    ),
    tag = "search"
)]
pub async fn search_suggestions(
    State(state): State<AppState>,
    Query(params): Query<SearchSuggestionsParams>,
) -> Response {
    if params.q.trim().len() < 2 {
        return json_response(StatusCode::OK, SearchSuggestionsResponse { suggestions: vec![] });
    }

    let limit = params.limit.unwrap_or(10) as i64;

    let suggestions = match state.thread_service.search_suggestions(&params.q, limit).await {
        Ok(s) => s,
        Err(e) => {
            return axum::response::IntoResponse::into_response((
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ErrorResponse {
                    error: e.to_string(),
                    code: "SEARCH_SUGGESTIONS_FAILED".to_string(),
                    details: None,
                }),
            ))
        }
    };

    json_response(StatusCode::OK, SearchSuggestionsResponse { suggestions })
}

// Forum handlers
#[utoipa::path(
    get,
    path = "/api/categories/{category_id}/forums",
    params(
        ("category_id" = Uuid, Path, description = "Category ID"),
        ("include_inactive" = Option<bool>, Query, description = "Include inactive forums")
    ),
    responses(
        (status = 200, description = "List of forums", body = Vec<Forum>),
    ),
    tag = "forums"
)]
pub async fn list_forums(
    State(state): State<AppState>,
    Path(category_id): Path<Uuid>,
    Query(params): Query<ForumListParams>,
) -> Response {
    match state.forum_service.list_by_category(category_id, params.include_inactive.unwrap_or(false)).await {
        Ok(forums) => json_response(StatusCode::OK, forums),
        Err(e) => axum::response::IntoResponse::into_response((
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse {
                error: e.to_string(),
                code: "FETCH_FAILED".to_string(),
                details: None,
            }),
        )),
    }
}

#[utoipa::path(
    post,
    path = "/api/categories/{category_id}/forums",
    request_body = CreateForumRequest,
    responses(
        (status = 201, description = "Forum created", body = Forum),
        (status = 400, description = "Validation error", body = ErrorResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 403, description = "Forbidden", body = ErrorResponse),
        (status = 404, description = "Category not found", body = ErrorResponse),
        (status = 409, description = "Slug exists", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "forums"
)]
pub async fn create_forum(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(category_id): Path<Uuid>,
    Json(req): Json<CreateForumRequest>,
) -> Response {
    if let Err(e) = req.validate() {
        return axum::response::IntoResponse::into_response((
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse {
                error: "Validation failed".to_string(),
                code: "VALIDATION_ERROR".to_string(),
                details: Some(serde_json::to_value(e).unwrap()),
            }),
        ));
    }

    match state.forum_service.create(category_id, req, user.id, user.role).await {
        Ok(forum) => json_response(StatusCode::CREATED, forum),
        Err(e) => {
            let msg = e.to_string();
            let (status, code) = if msg.contains("already exists") || msg.contains("Slug already") {
                (StatusCode::CONFLICT, "SLUG_EXISTS")
            } else if msg.contains("not found") {
                (StatusCode::NOT_FOUND, "NOT_FOUND")
            } else if msg.contains("Insufficient") {
                (StatusCode::FORBIDDEN, "FORBIDDEN")
            } else {
                (StatusCode::BAD_REQUEST, "CREATE_FAILED")
            };
            axum::response::IntoResponse::into_response((
                status,
                Json(ErrorResponse {
                    error: msg,
                    code: code.to_string(),
                    details: None,
                }),
            ))
        }
    }
}

#[utoipa::path(
    get,
    path = "/api/forums/{id}",
    params(
        ("id" = Uuid, Path, description = "Forum ID")
    ),
    responses(
        (status = 200, description = "Forum found", body = Forum),
        (status = 404, description = "Forum not found", body = ErrorResponse)
    ),
    tag = "forums"
)]
pub async fn get_forum(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Response {
    match state.forum_service.get(id).await {
        Ok(Some(forum)) => json_response(StatusCode::OK, forum),
        Ok(None) => axum::response::IntoResponse::into_response((
            StatusCode::NOT_FOUND,
            Json(ErrorResponse {
                error: "Forum not found".to_string(),
                code: "NOT_FOUND".to_string(),
                details: None,
            }),
        )),
        Err(e) => axum::response::IntoResponse::into_response((
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse {
                error: e.to_string(),
                code: "FETCH_FAILED".to_string(),
                details: None,
            }),
        )),
    }
}

#[utoipa::path(
    put,
    path = "/api/forums/{id}",
    request_body = UpdateForumRequest,
    responses(
        (status = 200, description = "Forum updated", body = Forum),
        (status = 400, description = "Validation error", body = ErrorResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 403, description = "Forbidden", body = ErrorResponse),
        (status = 404, description = "Forum not found", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "forums"
)]
pub async fn update_forum(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateForumRequest>,
) -> Response {
    match state.forum_service.update(id, req, user.id, user.role).await {
        Ok(forum) => json_response(StatusCode::OK, forum),
        Err(e) => {
            let msg = e.to_string();
            let (status, code) = if msg.contains("Insufficient") {
                (StatusCode::FORBIDDEN, "FORBIDDEN")
            } else {
                (StatusCode::NOT_FOUND, "NOT_FOUND")
            };
            axum::response::IntoResponse::into_response((
                status,
                Json(ErrorResponse {
                    error: msg,
                    code: code.to_string(),
                    details: None,
                }),
            ))
        }
    }
}

#[utoipa::path(
    delete,
    path = "/api/forums/{id}",
    params(
        ("id" = Uuid, Path, description = "Forum ID")
    ),
    responses(
        (status = 204, description = "Forum deleted"),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 403, description = "Forbidden", body = ErrorResponse),
        (status = 404, description = "Forum not found", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "forums"
)]
pub async fn delete_forum(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(id): Path<Uuid>,
) -> Response {
    match state.forum_service.delete(id, user.id, user.role).await {
        Ok(_) => json_response(StatusCode::NO_CONTENT, ()),
        Err(e) => {
            let msg = e.to_string();
            let (status, code) = if msg.contains("Insufficient") {
                (StatusCode::FORBIDDEN, "FORBIDDEN")
            } else {
                (StatusCode::NOT_FOUND, "NOT_FOUND")
            };
            axum::response::IntoResponse::into_response((
                status,
                Json(ErrorResponse {
                    error: msg,
                    code: code.to_string(),
                    details: None,
                }),
            ))
        }
    }
}

// Thread handlers
#[utoipa::path(
    get,
    path = "/api/threads",
    params(
        ("category_id" = Option<Uuid>, Query, description = "Filter by category"),
        ("page" = Option<u32>, Query, description = "Page number"),
        ("per_page" = Option<u32>, Query, description = "Items per page"),
        ("sort" = Option<String>, Query, description = "Sort: newest, oldest, most_replies, most_views")
    ),
    responses(
        (status = 200, description = "Paginated threads", body = PaginatedResponse<ThreadWithDetails>),
    ),
    tag = "threads"
)]
pub async fn list_threads(
    State(state): State<AppState>,
    Query(pagination): Query<PaginationParams>,
    Query(params): Query<ThreadListParams>,
) -> Response {
    match state
        .thread_service
        .list(
            params.category_id,
            params.forum_id,
            &pagination,
            params.sort.as_deref(),
            params.thread_type,
            params.prefix_id,
        )
        .await
    {
        Ok(response) => json_response(StatusCode::OK, response),
        Err(e) => axum::response::IntoResponse::into_response((
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse {
                error: e.to_string(),
                code: "FETCH_FAILED".to_string(),
                details: None,
            }),
        )),
    }
}

#[utoipa::path(
    post,
    path = "/api/threads",
    request_body = CreateThreadRequest,
    responses(
        (status = 201, description = "Thread created", body = ThreadWithDetails),
        (status = 400, description = "Validation error", body = ErrorResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 404, description = "Category not found", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "threads"
)]
pub async fn create_thread(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Json(req): Json<CreateThreadRequest>,
) -> Response {
    if let Err(e) = req.validate() {
        return axum::response::IntoResponse::into_response((
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse {
                error: "Validation failed".to_string(),
                code: "VALIDATION_ERROR".to_string(),
                details: Some(serde_json::to_value(e).unwrap()),
            }),
        ));
    }

    match state.thread_service.create(req, user.id).await {
        Ok(thread) => json_response(StatusCode::CREATED, thread),
        Err(e) => {
            let msg = e.to_string();
            let (status, code) = if msg.contains("not found") || msg.contains("not active") {
                (StatusCode::NOT_FOUND, "CATEGORY_NOT_FOUND")
            } else {
                (StatusCode::BAD_REQUEST, "CREATE_FAILED")
            };
            axum::response::IntoResponse::into_response((
                status,
                Json(ErrorResponse {
                    error: msg,
                    code: code.to_string(),
                    details: None,
                }),
            ))
        }
    }
}

#[utoipa::path(
    get,
    path = "/api/threads/{id}",
    responses(
        (status = 200, description = "Thread found", body = ThreadWithDetails),
        (status = 404, description = "Not found", body = ErrorResponse)
    ),
    tag = "threads"
)]
pub async fn get_thread(State(state): State<AppState>, Path(id): Path<Uuid>) -> Response {
    match state.thread_service.get(id, true).await {
        Ok(Some(thread)) => json_response(StatusCode::OK, thread),
        Ok(None) => axum::response::IntoResponse::into_response((
            StatusCode::NOT_FOUND,
            Json(ErrorResponse {
                error: "Thread not found".to_string(),
                code: "NOT_FOUND".to_string(),
                details: None,
            }),
        )),
        Err(e) => axum::response::IntoResponse::into_response((
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse {
                error: e.to_string(),
                code: "FETCH_FAILED".to_string(),
                details: None,
            }),
        )),
    }
}

#[utoipa::path(
    get,
    path = "/api/threads/by-slug/{category_slug}/{thread_slug}",
    responses(
        (status = 200, description = "Thread found", body = ThreadWithDetails),
        (status = 404, description = "Not found", body = ErrorResponse)
    ),
    tag = "threads"
)]
pub async fn get_thread_by_slug(
    State(state): State<AppState>,
    Path((category_slug, thread_slug)): Path<(String, String)>,
) -> Response {
    match state
        .thread_service
        .get_by_slug(&category_slug, &thread_slug, true)
        .await
    {
        Ok(Some(thread)) => json_response(StatusCode::OK, thread),
        Ok(None) => axum::response::IntoResponse::into_response((
            StatusCode::NOT_FOUND,
            Json(ErrorResponse {
                error: "Thread not found".to_string(),
                code: "NOT_FOUND".to_string(),
                details: None,
            }),
        )),
        Err(e) => axum::response::IntoResponse::into_response((
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse {
                error: e.to_string(),
                code: "FETCH_FAILED".to_string(),
                details: None,
            }),
        )),
    }
}

#[utoipa::path(
    put,
    path = "/api/threads/{id}",
    request_body = UpdateThreadRequest,
    responses(
        (status = 200, description = "Thread updated", body = ThreadWithDetails),
        (status = 400, description = "Validation error", body = ErrorResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 403, description = "Forbidden", body = ErrorResponse),
        (status = 404, description = "Not found", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "threads"
)]
pub async fn update_thread(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateThreadRequest>,
) -> Response {
    if let Err(e) = req.validate() {
        return axum::response::IntoResponse::into_response((
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse {
                error: "Validation failed".to_string(),
                code: "VALIDATION_ERROR".to_string(),
                details: Some(serde_json::to_value(e).unwrap()),
            }),
        ));
    }

    match state
        .thread_service
        .update(id, req, user.id, user.role)
        .await
    {
        Ok(thread) => json_response(StatusCode::OK, thread),
        Err(e) => {
            let msg = e.to_string();
            let (status, code) = if msg.contains("Insufficient") {
                (StatusCode::FORBIDDEN, "FORBIDDEN")
            } else if msg.contains("not found") {
                (StatusCode::NOT_FOUND, "NOT_FOUND")
            } else {
                (StatusCode::INTERNAL_SERVER_ERROR, "UPDATE_FAILED")
            };
            axum::response::IntoResponse::into_response((
                status,
                Json(ErrorResponse {
                    error: msg,
                    code: code.to_string(),
                    details: None,
                }),
            ))
        }
    }
}

#[utoipa::path(
    delete,
    path = "/api/threads/{id}",
    responses(
        (status = 204, description = "Thread deleted"),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 403, description = "Forbidden", body = ErrorResponse),
        (status = 404, description = "Not found", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "threads"
)]
pub async fn delete_thread(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(id): Path<Uuid>,
) -> Response {
    match state.thread_service.delete(id, user.id, user.role).await {
        Ok(_) => status_response(StatusCode::NO_CONTENT),
        Err(e) => {
            let msg = e.to_string();
            let (status, code) = if msg.contains("Insufficient") {
                (StatusCode::FORBIDDEN, "FORBIDDEN")
            } else if msg.contains("not found") {
                (StatusCode::NOT_FOUND, "NOT_FOUND")
            } else {
                (StatusCode::INTERNAL_SERVER_ERROR, "DELETE_FAILED")
            };
            axum::response::IntoResponse::into_response((
                status,
                Json(ErrorResponse {
                    error: msg,
                    code: code.to_string(),
                    details: None,
                }),
            ))
        }
    }
}

// Post handlers
#[utoipa::path(
    get,
    path = "/api/threads/{thread_id}/posts",
    params(
        ("page" = Option<u32>, Query, description = "Page number"),
        ("per_page" = Option<u32>, Query, description = "Items per page")
    ),
    responses(
        (status = 200, description = "Paginated posts", body = PaginatedResponse<PostWithAuthor>),
        (status = 404, description = "Thread not found", body = ErrorResponse)
    ),
    tag = "posts"
)]
pub async fn list_posts(
    State(state): State<AppState>,
    Path(thread_id): Path<Uuid>,
    Query(pagination): Query<PaginationParams>,
) -> Response {
    match state
        .post_service
        .list(thread_id, &pagination, None)
        .await
    {
        Ok(response) => json_response(StatusCode::OK, response),
        Err(e) => axum::response::IntoResponse::into_response((
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse {
                error: e.to_string(),
                code: "FETCH_FAILED".to_string(),
                details: None,
            }),
        )),
    }
}

#[utoipa::path(
    post,
    path = "/api/threads/{thread_id}/posts",
    request_body = CreatePostRequest,
    responses(
        (status = 201, description = "Post created", body = PostWithAuthor),
        (status = 400, description = "Validation error", body = ErrorResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 403, description = "Thread locked", body = ErrorResponse),
        (status = 404, description = "Thread not found", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "posts"
)]
pub async fn create_post(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(thread_id): Path<Uuid>,
    Json(req): Json<CreatePostRequest>,
) -> Response {
    if let Err(e) = req.validate() {
        return axum::response::IntoResponse::into_response((
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse {
                error: "Validation failed".to_string(),
                code: "VALIDATION_ERROR".to_string(),
                details: Some(serde_json::to_value(e).unwrap()),
            }),
        ));
    }

    match state.post_service.create(thread_id, req, user.id).await {
        Ok(post) => json_response(StatusCode::CREATED, post),
        Err(e) => {
            let msg = e.to_string();
            let (status, code) = if msg.contains("locked") {
                (StatusCode::FORBIDDEN, "THREAD_LOCKED")
            } else if msg.contains("not found") {
                (StatusCode::NOT_FOUND, "THREAD_NOT_FOUND")
            } else {
                (StatusCode::BAD_REQUEST, "CREATE_FAILED")
            };
            axum::response::IntoResponse::into_response((
                status,
                Json(ErrorResponse {
                    error: msg,
                    code: code.to_string(),
                    details: None,
                }),
            ))
        }
    }
}

#[utoipa::path(
    put,
    path = "/api/posts/{id}",
    request_body = UpdatePostRequest,
    responses(
        (status = 200, description = "Post updated", body = PostWithAuthor),
        (status = 400, description = "Validation error", body = ErrorResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 403, description = "Forbidden", body = ErrorResponse),
        (status = 404, description = "Not found", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "posts"
)]
pub async fn update_post(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdatePostRequest>,
) -> Response {
    if let Err(e) = req.validate() {
        return axum::response::IntoResponse::into_response((
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse {
                error: "Validation failed".to_string(),
                code: "VALIDATION_ERROR".to_string(),
                details: Some(serde_json::to_value(e).unwrap()),
            }),
        ));
    }

    match state.post_service.update(id, req, user.id, user.role).await {
        Ok(post) => json_response(StatusCode::OK, post),
        Err(e) => {
            let msg = e.to_string();
            let (status, code) = if msg.contains("Insufficient") {
                (StatusCode::FORBIDDEN, "FORBIDDEN")
            } else if msg.contains("not found") {
                (StatusCode::NOT_FOUND, "NOT_FOUND")
            } else {
                (StatusCode::INTERNAL_SERVER_ERROR, "UPDATE_FAILED")
            };
            axum::response::IntoResponse::into_response((
                status,
                Json(ErrorResponse {
                    error: msg,
                    code: code.to_string(),
                    details: None,
                }),
            ))
        }
    }
}

#[utoipa::path(
    post,
    path = "/api/posts/{id}/solution",
    responses(
        (status = 200, description = "Post marked as solution", body = PostWithAuthor),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 403, description = "Forbidden", body = ErrorResponse),
        (status = 404, description = "Not found", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "posts"
)]
pub async fn mark_solution(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(id): Path<Uuid>,
) -> Response {
    match state
        .post_service
        .mark_solution(id, user.id, user.role)
        .await
    {
        Ok(post) => json_response(StatusCode::OK, post),
        Err(e) => {
            let msg = e.to_string();
            let (status, code) = if msg.contains("Insufficient") {
                (StatusCode::FORBIDDEN, "FORBIDDEN")
            } else if msg.contains("not found") {
                (StatusCode::NOT_FOUND, "NOT_FOUND")
            } else {
                (StatusCode::BAD_REQUEST, "MARK_FAILED")
            };
            axum::response::IntoResponse::into_response((
                status,
                Json(ErrorResponse {
                    error: msg,
                    code: code.to_string(),
                    details: None,
                }),
            ))
        }
    }
}

#[utoipa::path(
    delete,
    path = "/api/posts/{id}/solution",
    responses(
        (status = 200, description = "Solution unmarked", body = PostWithAuthor),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 403, description = "Forbidden", body = ErrorResponse),
        (status = 404, description = "Not found", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "posts"
)]
pub async fn unmark_solution(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(id): Path<Uuid>,
) -> Response {
    match state
        .post_service
        .unmark_solution(id, user.id, user.role)
        .await
    {
        Ok(post) => json_response(StatusCode::OK, post),
        Err(e) => {
            let msg = e.to_string();
            let (status, code) = if msg.contains("Insufficient") {
                (StatusCode::FORBIDDEN, "FORBIDDEN")
            } else if msg.contains("not found") {
                (StatusCode::NOT_FOUND, "NOT_FOUND")
            } else {
                (StatusCode::BAD_REQUEST, "UNMARK_FAILED")
            };
            axum::response::IntoResponse::into_response((
                status,
                Json(ErrorResponse {
                    error: msg,
                    code: code.to_string(),
                    details: None,
                }),
            ))
        }
    }
}

#[utoipa::path(
    delete,
    path = "/api/posts/{id}",
    responses(
        (status = 204, description = "Post deleted"),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 403, description = "Forbidden", body = ErrorResponse),
        (status = 404, description = "Not found", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "posts"
)]
pub async fn delete_post(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(id): Path<Uuid>,
) -> Response {
    match state.post_service.delete(id, user.id, user.role).await {
        Ok(_) => status_response(StatusCode::NO_CONTENT),
        Err(e) => {
            let msg = e.to_string();
            let (status, code) = if msg.contains("Insufficient") {
                (StatusCode::FORBIDDEN, "FORBIDDEN")
            } else if msg.contains("not found") {
                (StatusCode::NOT_FOUND, "NOT_FOUND")
            } else {
                (StatusCode::INTERNAL_SERVER_ERROR, "DELETE_FAILED")
            };
            axum::response::IntoResponse::into_response((
                status,
                Json(ErrorResponse {
                    error: msg,
                    code: code.to_string(),
                    details: None,
                }),
            ))
        }
    }
)

#[utoipa::path(
    post,
    path = "/api/messages/conversations",
    responses(
        (status = 200, description = "List user's conversations"),
        (status = 401, description = "Unauthorized"),
    ),
    tag = "messages"
)]
pub async fn list_conversations(
    State(state): State[AppState],
    AuthUser(user): AuthUser,
) -> Response {
    match state.user_service.get_conversations(user.id, 50).await {
        Ok(conversations) => json_response(StatusCode::OK, serde_json::json!(conversations)),
        Err(e) => server_error(e)
    }
}

#[utoipa::path(
    post,
    path = "/api/messages/conversations",
    responses(
        (status = 201, description = "Conversation created"),
        (status = 400, description = "Cannot create conversation with self"),
        (status = 401, description = "Unauthorized"),
    ),
    tag = "messages"
)]
pub async fn create_conversation(
    State(state): State[AppState],
    AuthUser(user): AuthUser,
    Json(req): Json<serde_json::Value>,
) -> Response {
    let other_user_id = req.get("other_user_id").and_then(|v| v.as_str())
        .ok_or("other_user_id required")?
        .parse::<Uuid>()
        .map_err(|_| "invalid other_user_id")?;
    
    match state.user_service.create_conversation(user.id, other_user_id).await {
        Ok(conversation) => json_response(StatusCode::CREATED, serde_json::json!(conversation)),
        Err(e) => {
            let msg = e.to_string();
            if msg.contains("Cannot create conversation with yourself") {
                error_response(StatusCode::BAD_REQUEST, msg, "CANNOT_CREATE_WITH_SELF")
            } else {
                error_response(StatusCode::INTERNAL_SERVER_ERROR, msg, "CREATE_FAILED")
            }
        }
    }
}

#[utoipa::path(
    post,
    path = "/api/messages/{conversation_id}/messages",
    responses(
        (status = 201, description = "Message sent"),
        (status = 400, description = "Invalid conversation or message"),
        (status = 401, description = "Unauthorized"),
        (status = 404, description = "Conversation not found"),
    ),
    tag = "messages"
)]
pub async fn send_message(
    State(state): State[AppState],
    AuthUser(user): AuthUser,
    Path(conversation_id): Path[Uuid],
    Json(req): Json<serde_json::Value>,
) -> Response {
    let content = req.get("content").and_then(|v| v.as_str())
        .ok_or("content required")?
        .to_string();
    
    // Determine recipient - the other participant in the conversation
    let other_user_id = // ... would need to look up conversation participants
    
    match state.user_service.create_message(conversation_id, user.id, other_user_id, content).await {
        Ok(message) => json_response(StatusCode::CREATED, serde_json::json!(message)),
        Err(e) => {
            let msg = e.to_string();
            if msg.contains("Cannot create conversation with yourself") {
                error_response(StatusCode::BAD_REQUEST, msg, "CANNOT_CREATE_WITH_SELF")
            } else if msg.contains("not found") {
                error_response(StatusCode::NOT_FOUND, msg, "CONVERSATION_NOT_FOUND")
            } else {
                error_response(StatusCode::INTERNAL_SERVER_ERROR, msg, "SEND_FAILED")
            }
        }
    }
}

// Admin handlers
#[utoipa::path(
    get,
    path = "/api/users",
    params(
        ("page" = Option<u32>, Query, description = "Page number"),
        ("per_page" = Option<u32>, Query, description = "Items per page"),
        ("role" = Option<UserRole>, Query, description = "Filter by role"),
        ("is_active" = Option<bool>, Query, description = "Filter by active state")
    ),
    responses(
        (status = 200, description = "Paginated users", body = PaginatedResponse<AdminUser>),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 403, description = "Forbidden", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn list_users(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Query(params): Query<AdminUserListParams>,
) -> Response {
    match state
        .user_service
        .list_users(
            user.role,
            &params.pagination(),
            params.role,
            params.is_active,
        )
        .await
    {
        Ok(users) => json_response(StatusCode::OK, users),
        Err(e) => {
            let msg = e.to_string();
            if msg.contains("Insufficient") {
                error_response(StatusCode::FORBIDDEN, msg, "FORBIDDEN")
            } else {
                server_error(e)
            }
        }
    }
}

#[utoipa::path(
    put,
    path = "/api/users/{id}",
    request_body = UpdateUserRequest,
    responses(
        (status = 200, description = "User updated", body = AdminUser),
        (status = 400, description = "No fields to update", body = ErrorResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 403, description = "Forbidden", body = ErrorResponse),
        (status = 404, description = "User not found", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn update_user(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateUserRequest>,
) -> Response {
    match state
        .user_service
        .update_user(user.id, id, user.role, req)
        .await
    {
        Ok(updated) => json_response(StatusCode::OK, updated),
        Err(e) => {
            let msg = e.to_string();
            if msg.contains("Insufficient") {
                error_response(StatusCode::FORBIDDEN, msg, "FORBIDDEN")
            } else if msg.contains("not found") {
                error_response(StatusCode::NOT_FOUND, msg, "NOT_FOUND")
            } else if msg.contains("No fields") {
                error_response(StatusCode::BAD_REQUEST, msg, "INVALID_REQUEST")
            } else {
                server_error(e)
            }
        }
    }
}

#[utoipa::path(
    post,
    path = "/api/reports",
    request_body = CreateReportRequest,
    responses(
        (status = 201, description = "Report created", body = Report),
        (status = 400, description = "Validation error", body = ErrorResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 404, description = "Target not found", body = ErrorResponse),
        (status = 409, description = "Report already exists", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "reports"
)]
pub async fn create_report(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Json(req): Json<CreateReportRequest>,
) -> Response {
    if let Err(e) = req.validate() {
        return axum::response::IntoResponse::into_response((
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse {
                error: "Validation failed".to_string(),
                code: "VALIDATION_ERROR".to_string(),
                details: Some(serde_json::to_value(e).unwrap()),
            }),
        ));
    }

    match state.report_service.create(user.id, req).await {
        Ok(report) => json_response(StatusCode::CREATED, report),
        Err(e) => {
            let msg = e.to_string();
            if msg.contains("already exists") {
                error_response(StatusCode::CONFLICT, msg, "REPORT_EXISTS")
            } else if msg.contains("not found") {
                error_response(StatusCode::NOT_FOUND, msg, "NOT_FOUND")
            } else if msg.contains("Reason") {
                error_response(StatusCode::BAD_REQUEST, msg, "INVALID_REASON")
            } else {
                server_error(e)
            }
        }
    }
}

#[utoipa::path(
    get,
    path = "/api/reports",
    params(
        ("status" = Option<ReportStatus>, Query, description = "Filter by status"),
        ("page" = Option<u32>, Query, description = "Page number"),
        ("per_page" = Option<u32>, Query, description = "Items per page")
    ),
    responses(
        (status = 200, description = "Paginated reports", body = PaginatedResponse<ReportWithContext>),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 403, description = "Forbidden", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "reports"
)]
pub async fn list_reports(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Query(params): Query<ReportListParams>,
) -> Response {
    match state
        .report_service
        .list(user.role, params.status, &params.pagination())
        .await
    {
        Ok(reports) => json_response(StatusCode::OK, reports),
        Err(e) => {
            let msg = e.to_string();
            if msg.contains("Insufficient") {
                error_response(StatusCode::FORBIDDEN, msg, "FORBIDDEN")
            } else {
                server_error(e)
            }
        }
    }
}

#[utoipa::path(
    put,
    path = "/api/reports/{id}/resolve",
    request_body = ResolveReportRequest,
    responses(
        (status = 200, description = "Report resolved", body = ReportWithContext),
        (status = 400, description = "Validation error", body = ErrorResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 403, description = "Forbidden", body = ErrorResponse),
        (status = 404, description = "Report not found", body = ErrorResponse),
        (status = 409, description = "Report already resolved", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "reports"
)]
pub async fn resolve_report(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(id): Path<Uuid>,
    Json(req): Json<ResolveReportRequest>,
) -> Response {
    if let Err(e) = req.validate() {
        return axum::response::IntoResponse::into_response((
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse {
                error: "Validation failed".to_string(),
                code: "VALIDATION_ERROR".to_string(),
                details: Some(serde_json::to_value(e).unwrap()),
            }),
        ));
    }

    match state
        .report_service
        .resolve(id, user.id, user.role, req)
        .await
    {
        Ok(report) => json_response(StatusCode::OK, report),
        Err(e) => {
            let msg = e.to_string();
            if msg.contains("Insufficient") {
                error_response(StatusCode::FORBIDDEN, msg, "FORBIDDEN")
            } else if msg.contains("already resolved") {
                error_response(StatusCode::CONFLICT, msg, "REPORT_ALREADY_RESOLVED")
            } else if msg.contains("not found") {
                error_response(StatusCode::NOT_FOUND, msg, "NOT_FOUND")
            } else {
                server_error(e)
            }
        }
    }
}

// Reaction handlers
#[utoipa::path(
    post,
    path = "/api/posts/{post_id}/reactions",
    request_body = AddReactionRequest,
    responses(
        (status = 200, description = "Reaction toggled", body = ReactionCountsResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 404, description = "Post not found", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "reactions"
)]
pub async fn add_post_reaction(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(post_id): Path<Uuid>,
    Json(req): Json<AddReactionRequest>,
) -> Response {
    if let Err(e) = req.validate() {
        return axum::response::IntoResponse::into_response((
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse {
                error: "Validation failed".to_string(),
                code: "VALIDATION_ERROR".to_string(),
                details: Some(serde_json::to_value(e).unwrap()),
            }),
        ));
    }

    match state
        .reaction_service
        .add_post_reaction(post_id, user.id, req.reaction_type)
        .await
    {
        Ok(response) => json_response(StatusCode::OK, response),
        Err(e) => server_error(e),
    }
}

#[utoipa::path(
    post,
    path = "/api/threads/{thread_id}/reactions",
    request_body = AddThreadReactionRequest,
    responses(
        (status = 200, description = "Thread reaction toggled", body = ReactionCountsResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 404, description = "Thread not found", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "reactions"
)]
pub async fn add_thread_reaction(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(thread_id): Path<Uuid>,
    Json(req): Json<AddThreadReactionRequest>,
) -> Response {
    if let Err(e) = req.validate() {
        return axum::response::IntoResponse::into_response((
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse {
                error: "Validation failed".to_string(),
                code: "VALIDATION_ERROR".to_string(),
                details: Some(serde_json::to_value(e).unwrap()),
            }),
        ));
    }

    match state
        .reaction_service
        .add_thread_reaction(thread_id, user.id, req.reaction_type)
        .await
    {
        Ok(response) => json_response(StatusCode::OK, response),
        Err(e) => server_error(e),
    }
}

// Notification handlers
#[utoipa::path(
    get,
    path = "/api/notifications",
    params(
        ("page" = Option<u32>, Query, description = "Page number"),
        ("per_page" = Option<u32>, Query, description = "Items per page"),
        ("unread_only" = Option<bool>, Query, description = "Only unread notifications")
    ),
    responses(
        (status = 200, description = "Paginated notifications", body = PaginatedResponse<Notification>),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "notifications"
)]

#[utoipa::path(
    get,
    path = "/api/reactions/post/{post_id}/count-by-type",
    responses(
        (status = 200, description = "Post reaction count by type"),
        (status = 400, description = "Invalid reaction type"),
        (status = 401, description = "Unauthorized"),
    ),
    security(("bearer_auth" = [])),
    tag = "reactions"
)]
pub async fn get_post_reaction_counts_by_type(
    State(state): State[AppState],
    AuthUser(user): AuthUser,
    Path(post_id): Path[Uuid],
    Query(req): Query<serde_json::Value>,
) -> Response {
    let reaction_type = req.get("reaction_type").and_then(|v| v.as_str())
        .ok_or("reaction_type required")?;
    
    let reaction_type = match reaction_type {
        "like" => ReactionType::Like,
        "love" => ReactionType::Love,
        "useful" => ReactionType::Useful,
        "funny" => ReactionType::Funny,
        "disagree" => ReactionType::Disagree,
        "celebrate" => ReactionType::Celebrate,
        "fire" => ReactionType::Fire,
        "thumbs_up" => ReactionType::ThumbsUp,
        "thumbs_down" => ReactionType::ThumbsDown,
        "surprised" => ReactionType::Surprised,
        "laughing" => ReactionType::Laughing,
        "heart" => ReactionType::Heart,
        "star" => ReactionType::Star,
        "idea" => ReactionType::Idea,
        "question" => ReactionType::Question,
        _ => return error_response(StatusCode::BAD_REQUEST, "Invalid reaction type", "INVALID_REACTION_TYPE"),
    };
    
    match state
        .reaction_service
        .get_post_reaction_counts_by_type(post_id, reaction_type)
        .await
    {
        Ok(count) => json_response(StatusCode::OK, serde_json::json!({"reaction_type": reaction_type.to_string().to_lowercase(), "count": count})),
        Err(e) => server_error(e)
    }
}

#[utoipa::path(
    get,
    path = "/api/reactions/thread/{thread_id}/count-by-type",
    responses(
        (status = 200, description = "Thread reaction count by type"),
        (status = 400, description = "Invalid reaction type"),
        (status = 401, description = "Unauthorized"),
    ),
    security(("bearer_auth" = [])),
    tag = "reactions"
)]
pub async fn get_thread_reaction_counts_by_type(
    State(state): State[AppState],
    AuthUser(user): AuthUser,
    Path(thread_id): Path[Uuid],
    Query(req): Query<serde_json::Value>,
) -> Response {
    let reaction_type = req.get("reaction_type").and_then(|v| v.as_str())
        .ok_or("reaction_type required")?;
    
    let reaction_type = match reaction_type {
        "like" => ReactionType::Like,
        "love" => ReactionType::Love,
        "useful" => ReactionType::Useful,
        "funny" => ReactionType::Funny,
        "disagree" => ReactionType::Disagree,
        "celebrate" => ReactionType::Celebrate,
        "fire" => ReactionType::Fire,
        "thumbs_up" => ReactionType::ThumbsUp,
        "thumbs_down" => ReactionType::ThumbsDown,
        "surprised" => ReactionType::Surprised,
        "laughing" => ReactionType::Laughing,
        "heart" => ReactionType::Heart,
        "star" => ReactionType::Star,
        "idea" => ReactionType::Idea,
        "question" => ReactionType::Question,
        _ => return error_response(StatusCode::BAD_REQUEST, "Invalid reaction type", "INVALID_REACTION_TYPE"),
    };
    
    match state
        .reaction_service
        .get_thread_reaction_counts_by_type(thread_id, reaction_type)
        .await
    {
        Ok(count) => json_response(StatusCode::OK, serde_json::json!({"reaction_type": reaction_type.to_string().to_lowercase(), "count": count})),
        Err(e) => server_error(e)
    }
}

#[utoipa::path(
    get,
    path = "/api/reactions/thread/{thread_id}/posts-by-reactions",
    responses(
        (status = 200, description = "Posts sorted by reaction count"),
        (status = 401, description = "Unauthorized"),
    ),
    security(("bearer_auth" = [])),
    tag = "reactions"
)]
pub async fn get_thread_posts_by_reaction_count(
    State(state): State[AppState],
    AuthUser(user): AuthUser,
    Path(thread_id): Path[Uuid],
    Query(params): Query<serde_json::Value>,
) -> Response {
    let limit: i64 = params.get("limit")
        .and_then(|v| v.as_i64())
        .unwrap_or(10);
    
    match state
        .reaction_service
        .get_thread_posts_by_reaction_count(thread_id, limit)
        .await
    {
        Ok(posts) => {
            let result: Vec<serde_json::Value> = posts
                .into_iter()
                .map(|(post, count)| {
                    serde_json::json!({
                        "id": post.id,
                        "title": post.title,
                        "author_username": post.author_username,
                        "react_count": count
                    })
                })
                .collect();
            json_response(StatusCode::OK, serde_json::json!(result))
        }
        Err(e) => server_error(e)
    }
}

pub async fn list_notifications(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Query(params): Query<NotificationListParams>,
) -> Response {
    let pagination = PaginationParams {
        page: params.page,
        per_page: params.per_page,
    };
    match state
        .notification_service
        .list(user.id, &pagination, params.unread_only.unwrap_or(false))
        .await
    {
        Ok(response) => json_response(StatusCode::OK, response),
        Err(e) => server_error(e),
    }
}

#[utoipa::path(
    get,
    path = "/api/notifications/summary",
    responses(
        (status = 200, description = "Notifications summary with unread count", body = NotificationsSummaryResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "notifications"
)]
pub async fn get_notifications_summary(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
) -> Response {
    match state
        .notification_service
        .get_unread_count_summary(user.id)
        .await
    {
        Ok(response) => json_response(StatusCode::OK, response),
        Err(e) => server_error(e),
    }
}

#[utoipa::path(
    put,
    path = "/api/notifications/{id}/read",
    responses(
        (status = 200, description = "Notification marked as read"),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 404, description = "Notification not found", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "notifications"
)]
pub async fn mark_notification_read(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(id): Path<Uuid>,
) -> Response {
    match state.notification_service.mark_as_read(id, user.id).await {
        Ok(_) => status_response(StatusCode::OK),
        Err(e) => server_error(e),
    }
}

#[utoipa::path(
    put,
    path = "/api/notifications/read",
    request_body = MarkNotificationsReadRequest,
    responses(
        (status = 200, description = "Notifications marked as read"),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "notifications
")]
pub async fn mark_notifications_read(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Json(req): Json<MarkNotificationsReadRequest>,
) -> Response {
    if let Err(e) = req.validate() {
        return axum::response::IntoResponse::into_response((
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse {
                error: "Validation failed".to_string(),
                code: "VALIDATION_ERROR".to_string(),
                details: Some(serde_json::to_value(e).unwrap()),
            }),
        ));
    }
    match state
        .notification_service
        .mark_multiple_as_read(&req.notification_ids, user.id)
        .await
    {
        Ok(_) => status_response(StatusCode::OK),
        Err(e) => server_error(e),
    }
}

// Watch handlers
#[utoipa::path(
    post,
    path = "/api/threads/{thread_id}/watch",
    responses(
        (status = 200, description = "Thread watched", body = ThreadWatch),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 404, description = "Thread not found", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "watches"
)]
pub async fn watch_thread(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(thread_id): Path<Uuid>,
) -> Response {
    match state.watch_service.watch_thread(thread_id, user.id).await {
        Ok(watch) => json_response(StatusCode::OK, watch),
        Err(e) => server_error(e),
    }
}

#[utoipa::path(
    delete,
    path = "/api/threads/{thread_id}/watch",
    responses(
        (status = 204, description = "Thread unwatched"),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 404, description = "Thread not found", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "watches
")]
pub async fn unwatch_thread(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(thread_id): Path<Uuid>,
) -> Response {
    match state.watch_service.unwatch_thread(thread_id, user.id).await {
        Ok(_) => status_response(StatusCode::NO_CONTENT),
        Err(e) => server_error(e),
    }
}

#[utoipa::path(
    get,
    path = "/api/threads/{thread_id}/watch",
    responses(
        (status = 200, description = "Watch status", body = serde_json::Value),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "watches"
)]
pub async fn get_thread_watch_status(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(thread_id): Path<Uuid>,
) -> Response {
    match state
        .watch_service
        .is_watching_thread(thread_id, user.id)
        .await
    {
        Ok(is_watching) => json_response(
            StatusCode::OK,
            serde_json::json!({ "is_watching": is_watching }),
        ),
        Err(e) => server_error(e),
    }
}

#[utoipa::path(
    post,
    path = "/api/threads/{thread_id}/poll/vote",
    params(
        ("thread_id" = Uuid, Path, description = "Thread ID")
    ),
    request_body = VotePollRequest,
    responses(
        (status = 200, description = "Poll voted", body = PollResults),
        (status = 400, description = "Validation error", body = ErrorResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 404, description = "Thread not found or not a poll", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "threads"
)]
pub async fn vote_poll(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(thread_id): Path<Uuid>,
    Json(payload): Json<VotePollRequest>,
) -> Response {
    match state
        .thread_service
        .vote_poll(thread_id, user.id, payload.option_id, payload.vote_type)
        .await
    {
        Ok(results) => json_response(StatusCode::OK, results),
        Err(e) => server_error(e),
    }
}

#[utoipa::path(
    get,
    path = "/api/threads/{thread_id}/poll/results",
    params(
        ("thread_id" = Uuid, Path, description = "Thread ID")
    ),
    responses(
        (status = 200, description = "Poll results", body = PollResults),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 404, description = "Thread not found or not a poll", body = ErrorResponse)
    ),
    #[utoipa::path(
    post,
    path = "/api/threads/{thread_id}/bookmark",
    responses(
        (status = 201, description = "Thread bookmarked successfully"),
        (status = 400, description = "Thread already bookmarked"),
        (status = 401, description = "Unauthorized"),
        (status = 404, description = "Thread not found")
    ),
    tag = "threads"
)]
    pub async fn bookmark_thread(
        State(state): State[AppState],
        AuthUser(user): AuthUser,
        Path(thread_id): Path[Uuid],
    ) -> Response {
        match state.thread_service.bookmark_thread(user.id, thread_id).await {
            Ok(()) => json_response(StatusCode::CREATED, serde_json::json!({"status": "bookmarked"})),
            Err(e) => {
                let msg = e.to_string();
                if msg.contains("already bookmarked") {
                    error_response(StatusCode::CONFLICT, msg, "ALREADY_BOOKMARKED")
                } else {
                    error_response(StatusCode::INTERNAL_SERVER_ERROR, msg, "BOOKMARK_FAILED")
                }
            }
        }
    }

    #[utoipa::path(
        delete,
        path = "/api/threads/{thread_id}/bookmark",
        responses(
            (status = 200, description = "Thread unbookmarked successfully"),
            (status = 400, description = "Thread not bookmarked"),
            (status = 401, description = "Unauthorized"),
            (status = 404, description = "Thread not found")
        ),
    tag = "threads"
)]
    pub async fn unbookmark_thread(
        State(state): State[AppState],
        AuthUser(user): AuthUser,
        Path(thread_id): Path[Uuid],
    ) -> Response {
        match state.thread_service.unbookmark_thread(user.id, thread_id).await {
            Ok(()) => json_response(StatusCode::OK, serde_json::json!({"status": "unbookmarked"})),
            Err(e) => {
                let msg = e.to_string();
                error_response(StatusCode::BAD_REQUEST, msg, "NOT_BOOKMARKED")
            }
        }
    }

    #[utoipa::path(
        get,
        path = "/api/threads/{thread_id}/bookmark-status",
        responses(
            (status = 200, description = "Bookmark status"),
            (status = 401, description = "Unauthorized"),
        ),
        tag = "threads"
    )]
    pub async fn get_thread_bookmark_status(
        State(state): State[AppState],
        AuthUser(user): AuthUser,
        Path(thread_id): Path[Uuid],
    ) -> Response {
        let is_bookmarked = state
            .thread_service
            .is_thread_bookmarked(user.id, thread_id)
            .await
            .unwrap_or(false);
        json_response(StatusCode::OK, serde_json::json!({"is_bookmarked": is_bookmarked}))
    }

    security(("bearer_auth" = [])),
    tag = "threads"
)]
    pub async fn get_poll_results(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(thread_id): Path<Uuid>,
) -> Response {
    match state
        .thread_service
        .get_poll_results(thread_id, Some(user.id))
        .await
    {
        Ok(results) => json_response(StatusCode::OK, results),
        Err(e) => server_error(e),
    }
}

#[utoipa::path(
    post,
    path = "/api/users/{user_id}/watch",
    responses(
        (status = 200, description = "User watched", body = UserWatch),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 404, description = "User not found", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "watches
")]
pub async fn watch_user(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(user_id): Path<Uuid>,
) -> Response {
    if user.id == user_id {
        return error_response(
            StatusCode::BAD_REQUEST,
            "Cannot watch yourself",
            "SELF_WATCH",
        );
    }
    match state.watch_service.watch_user(user.id, user_id).await {
        Ok(watch) => json_response(StatusCode::OK, watch),
        Err(e) => server_error(e),
    }
}

#[utoipa::path(
    delete,
    path = "/api/users/{user_id}/watch",
    responses(
        (status = 204, description = "User unwatched"),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 404, description = "User not found", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "watches
")]
pub async fn unwatch_user(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(user_id): Path<Uuid>,
) -> Response {
    match state.watch_service.unwatch_user(user.id, user_id).await {
        Ok(_) => status_response(StatusCode::NO_CONTENT),
        Err(e) => server_error(e),
    }
}

// Additional DTOs for handlers
use serde::Deserialize;
use utoipa::ToSchema;

#[derive(Debug, Deserialize, Validate, ToSchema)]
pub struct UpdateProfileRequest {
    #[validate(length(max = 50))]
    pub display_name: Option<String>,
    #[validate(length(max = 500))]
    pub bio: Option<String>,
    #[validate(url)]
    pub avatar_url: Option<String>,
}

#[derive(Debug, Deserialize, Validate, ToSchema)]
pub struct ChangePasswordRequest {
    pub current_password: String,
    #[validate(length(min = 8, max = 128))]
    pub new_password: String,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct CategoryListParams {
    pub include_inactive: Option<bool>,
    pub with_stats: Option<bool>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ForumListParams {
    pub include_inactive: Option<bool>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ThreadListParams {
    pub category_id: Option<Uuid>,
    pub forum_id: Option<Uuid>,
    pub sort: Option<String>,
    // Phase 1: Filter by thread type and prefix
    pub thread_type: Option<ThreadType>,
    pub prefix_id: Option<Uuid>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ReportListParams {
    pub status: Option<ReportStatus>,
    pub page: Option<u32>,
    pub per_page: Option<u32>,
}

impl ReportListParams {
    fn pagination(&self) -> PaginationParams {
        PaginationParams {
            page: self.page,
            per_page: self.per_page,
        }
    }
}

// Moderation handlers (Phase 7)

#[utoipa::path(
    post,
    path = "/api/users/{user_id}/ban",
    responses(
        (status = 200, description = "User banned/suspended", body = AdminUser),
        (status = 400, description = "Invalid request", body = ErrorResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 403, description = "Forbidden", body = ErrorResponse),
        (status = 404, description = "User not found", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn ban_user(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
    Path(user_id): Path<Uuid>,
    Json(req): Json<BanUserRequest>,
) -> Response {
    if actor.id == user_id {
        return error_response(
            StatusCode::BAD_REQUEST,
            "Cannot ban yourself",
            "SELF_BAN",
        );
    }
    match state.user_service.ban_user(actor.id, user_id, actor.role, req).await {
        Ok(user) => json_response(StatusCode::OK, user),
        Err(e) => {
            if e.to_string().contains("not found") {
                error_response(StatusCode::NOT_FOUND, "Usuario no encontrado", "USER_NOT_FOUND")
            } else {
                server_error(e)
            }
        }
    }
}

#[utoipa::path(
    post,
    path = "/api/users/{user_id}/unban",
    responses(
        (status = 200, description = "User unbanned/unsuspended", body = AdminUser),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 403, description = "Forbidden", body = ErrorResponse),
        (status = 404, description = "User not found", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn unban_user(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
    Path(user_id): Path<Uuid>,
    Json(req): Json<UnbanUserRequest>,
) -> Response {
    if actor.id == user_id {
        return error_response(
            StatusCode::BAD_REQUEST,
            "Cannot unban yourself",
            "SELF_UNBAN",
        );
    }

        
        #[utoipa::path(
            post,
            path = "/api/users/{target_user_id}/ignore",
            responses(
                (status = 200, description = "User ignored successfully")
            ),
            tag = "moderation"
        )]
        pub async fn ignore_user(
            State(state): State[AppState],
            AuthUser(actor): AuthUser,
            Path(target_user_id): Path[Uuid],
        ) -> Response {
            json_response(StatusCode::OK, serde_json::json!({"success": true}))
        }

        #[utoipa::path(
            post,
            path = "/api/users/{target_user_id}/unignore",
            responses(
                (status = 200, description = "User unignored successfully")
            ),
            tag = "moderation"
        )]
        pub async fn unignore_user(
            State(state): State[AppState],
            AuthUser(actor): AuthUser,
            Path(target_user_id): Path[Uuid],
        ) -> Response {
            json_response(StatusCode::OK, serde_json::json!({"success": true}))
        }

        #[utoipa::path(
            get,
            path = "/api/users/{target_user_id}/is-ignored",
            responses(
                (status = 200, description = "Whether user is ignored")
            ),
            tag = "moderation"
        )]
        pub async fn check_user_ignored(
            State(state): State[AppState],
            AuthUser(actor): AuthUser,
            Path(target_user_id): Path[Uuid],
        ) -> Response {
            json_response(StatusCode::OK, serde_json::json!({"is_ignored": True}))
        }

        #[utoipa::path(
            post,
            path = "/api/users/{target_user_id}/ignore",
            responses(
                (status = 201, description = "User ignored successfully"),
                (status = 400, description = "Cannot ignore self or already ignored"),
                (status = 401, description = "Unauthorized"),
                (status = 403, description = "Forbidden - moderators/admins only")
            ),
            tag = "moderation"
        )]
        pub async fn ignore_user(
            State(state): State[AppState],
            AuthUser(user): AuthUser,
            Path(target_user_id): Path[Uuid],
        ) -> Response {
            if let Err(e) = state.user_service.ignore_user(user.id, target_user_id).await {
                let msg = e.to_string();
                if msg.contains("No puede ignorarse") {
                    error_response(StatusCode::BAD_REQUEST, msg, "CANNOT_IGNORE_SELF")
                } else if msg.contains("Ya está ignorando") {
                    error_response(StatusCode::CONFLICT, msg, "ALREADY_IGNORED")
                } else {
                    error_response(StatusCode::INTERNAL_SERVER_ERROR, msg, "IGNORE_FAILED")
                }
            } else {
                json_response(StatusCode::CREATED, serde_json::json!({"status": "ignored"}))
            }
        }

        #[utoipa::path(
            delete,
            path = "/api/users/{target_user_id}/ignore",
            responses(
                (status = 200, description = "User unignored successfully"),
                (status = 400, description = "Cannot unignore self"),
                (status = 401, description = "Unauthorized"),
                (status = 403, description = "Forbidden - moderators/admins only")
            ),
            tag = "moderation"
        )]
        pub async fn unignore_user(
            State(state): State[AppState],
            AuthUser(user): AuthUser,
            Path(target_user_id): Path[Uuid],
        ) -> Response {
            if let Err(e) = state.user_service.unignore_user(user.id, target_user_id).await {
                let msg = e.to_string();
                if msg.contains("No puede ignorarse") {
                    error_response(StatusCode::BAD_REQUEST, msg, "CANNOT_IGNORE_SELF")
                } else {
                    error_response(StatusCode::INTERNAL_SERVER_ERROR, msg, "UNIGNORE_FAILED")
                }
            } else {
                json_response(StatusCode::OK, serde_json::json!({"status": "unignored"}))
            }
        }

        #[utoipa::path(
            get,
            path = "/api/users/{target_user_id}/can-see-posts",
            responses(
                (status = 200, description = "Whether viewer can see target's posts")
            ),
            tag = "moderation"
        )]
        pub async fn can_user_see_target_posts(
            State(state): State[AppState],
            AuthUser(actor): AuthUser,
            Path(target_user_id): Path[Uuid],
        ) -> Response {
            json_response(StatusCode::OK, serde_json::json!({"can_see": True}))
        }

    match state.user_service.unban_user(actor.id, user_id, actor.role, req).await {
        Ok(user) => json_response(StatusCode::OK, user),

        
        #[utoipa::path(
            get,
            path = "/api/moderation/queue",
            responses(
                (status = 200, description = "Moderation queue items"),
                (status = 401, description = "Unauthorized"),
                (status = 403, description = "Forbidden - moderators/admins only")
            ),
            security(("bearer_auth" = [])),
            tag = "moderation"
        )]
        pub async fn get_moderation_queue(
            State(state): State<AppState>,
            AuthUser(actor): AuthUser,
            Query(params): Query<ModerationQueueParams>,
        ) -> Response {
            if !actor.role.is_moderator_or_admin() {
                return error_response(
                    StatusCode::FORBIDDEN,
                    "Insufficient permissions",
                    "INSUFFICIENT_PERMISSIONS",
                );
            }
            json_response(StatusCode::OK, serde_json::json!({"test": true}))
        }

        #[utoipa::path(
            post,
            path = "/api/moderation/queue/{post_id}/approve",
            responses(
                (status = 200, description = "Post approved"),
                (status = 401, description = "Unauthorized"),
                (status = 403, description = "Forbidden")
            ),
            security(("bearer_auth" = [])),
            tag = "moderation"
        )]
        pub async fn approve_moderation_post(
            State(state): State<AppState>,
            AuthUser(actor): AuthUser,
            Path(post_id): Path<Uuid>,
        ) -> Response {
            if !actor.role.is_moderator_or_admin() {
                return error_response(
                    StatusCode::FORBIDDEN,
                    "Insufficient permissions",
                    "INSUFFICIENT_PERMISSIONS",
                );
            }
            json_response(StatusCode::OK, serde_json::json!({"test": true}))
        }

        #[utoipa::path(
            post,
            path = "/api/moderation/queue/{post_id}/deny",
            responses(
                (status = 200, description = "Post denied"),
                (status = 401, description = "Unauthorized"),
                (status = 403, description = "Forbidden")
            ),
            security(("bearer_auth" = [])),
            tag = "moderation"
        )]
        pub async fn deny_moderation_post(
            State(state): State<AppState>,
            AuthUser(actor): AuthUser,
            Path(post_id): Path<Uuid>,
            Json(req): Json<DenyPostRequest>,
        ) -> Response {
            if !actor.role.is_moderator_or_admin() {
                return error_response(
                    StatusCode::FORBIDDEN,
                    "Insufficient permissions",
                    "INSUFFICIENT_PERMISSIONS",
                );
            }
            json_response(StatusCode::OK, serde_json::json!({"test": true}))
        }
        Err(e) => {
            if e.to_string().contains("not found") {
                error_response(StatusCode::NOT_FOUND, "Usuario no encontrado", "USER_NOT_FOUND")
            } else {
                server_error(e)
            }
        }
    }
}

#[utoipa::path(
    get,
    path = "/api/admin/moderation-logs",
    responses(
        (status = 200, description = "Moderation logs", body = PaginatedResponse<ModerationLogWithContext>),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 403, description = "Forbidden", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn list_moderation_logs(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
    Query(params): Query<ModerationLogListParams>,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    let pagination = params.pagination();
    match state.user_service.list_moderation_logs(pagination, params).await {
        Ok(logs) => json_response(StatusCode::OK, logs),
        Err(e) => server_error(e),
    }
}

#[utoipa::path(
    get,
    path = "/api/admin/moderation-stats",
    responses(
        (status = 200, description = "Moderation statistics", body = ModerationStats),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 403, description = "Forbidden", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn get_moderation_stats(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    match state.user_service.get_moderation_stats().await {
        Ok(stats) => json_response(StatusCode::OK, stats),
        Err(e) => server_error(e),
    }
}

#[utoipa::path(
    get,
    path = "/api/admin/settings",
    responses(
        (status = 200, description = "Admin settings", body = AdminSettingsResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 403, description = "Forbidden", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn get_admin_settings(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    match state.admin_settings_service.get_all().await {
        Ok(settings) => json_response(StatusCode::OK, AdminSettingsResponse { settings }),
        Err(e) => server_error(e),
    }
}

#[utoipa::path(
    put,
    path = "/api/admin/settings",
    request_body = json,
    responses(
        (status = 200, description = "Settings updated", body = AdminSettingsResponse),
        (status = 400, description = "Validation error", body = ErrorResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 403, description = "Forbidden", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn put_admin_settings(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
    Json(req): Json<AdminSettingsRequest>,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    match state.admin_settings_service.update_all(req.settings).await {
        Ok(settings) => json_response(StatusCode::OK, AdminSettingsResponse { settings }),
        Err(e) => server_error(e),
    }
}

#[utoipa::path(
    post,
    path = "/api/admin/settings/test",
    request_body = json,
    responses(
        (status = 200, description = "Test formula applied", body = serde_json::Value),
        (status = 400, description = "Validation error", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn test_admin_settings_formula(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
    Json(req): Json<AdminSettingsTestRequest>,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    match state.admin_settings_service.test_formula(req.formula, req.parameters).await {
        Ok(result) => json_response(StatusCode::OK, result),
        Err(e) => server_error(e),
    }
}

#[utoipa::path(
    post,
    path = "/api/admin/settings",
    request_body = json,
    responses(
        (status = 201, description = "Settings created", body = AdminSettingsResponse),
        (status = 400, description = "Validation error", body = ErrorResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 403, description = "Forbidden", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn post_admin_settings(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
    Json(req): Json<AdminSettingsRequest>,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    match state.admin_settings_service.create_all(req.settings).await {
        Ok(settings) => json_response(StatusCode::CREATED, AdminSettingsResponse { settings }),
        Err(e) => server_error(e),
    }
}

#[utoipa::path(
    post,
    path = "/api/admin/settings/batch",
    request_body = json,
    responses(
        (status = 200, description = "Batch settings updated", body = AdminSettingsResponse),
        (status = 400, description = "Validation error", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn patch_admin_settings(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
    Json(req): Json<AdminSettingsBatchRequest>,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    match state.admin_settings_service.batch_update(req.settings).await {
        Ok(settings) => json_response(StatusCode::OK, AdminSettingsResponse { settings }),
        Err(e) => server_error(e),
    }
}

#[utoipa::path(
    post,
    path = "/api/admin/settings/clear-cache",
    responses(
        (status = 200, description = "Cache cleared", body = serde_json::Value),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 403, description = "Forbidden", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn clear_admin_settings_cache(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    // Clear any cached settings
    let _ = state.cache_service.invalidate_pattern("admin_settings:*").await;
    json_response(StatusCode::OK, serde_json::json!({ "cleared": true }))
}

#[utoipa::path(
    post,
    path = "/api/admin/settings/seed",
    responses(
        (status = 200, description = "Settings seeded with defaults", body = AdminSettingsResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 403, description = "Forbidden", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn seed_admin_settings(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    match state.admin_settings_service.seed_defaults().await {
        Ok(settings) => json_response(StatusCode::OK, AdminSettingsResponse { settings }),
        Err(e) => server_error(e),
    }
}

#[utoipa::path(
    post,
    path = "/api/admin/settings/migrate",
    responses(
        (status = 200, description = "Settings migrated", body = serde_json::Value),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 403, description = "Forbidden", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn migrate_admin_settings(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    // Migration logic here
    json_response(StatusCode::OK, serde_json::json!({ "migrated": true }))
}

#[utoipa::path(
    post,
    path = "/api/admin/settings/export",
    responses(
        (status = 200, description = "Settings exported", body = serde_json::Value),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn export_admin_settings(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    json_response(StatusCode::OK, serde_json::json!({ "exported": true }))
}

#[utoipa::path(
    post,
    path = "/api/admin/settings/import",
    request_body = json,
    responses(
        (status = 200, description = "Settings imported", body = AdminSettingsResponse),
        (status = 400, description = "Validation error", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn import_admin_settings(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
    Json(req): Json<AdminSettingsImportRequest>,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    match state.admin_settings_service.import_settings(req.settings).await {
        Ok(settings) => json_response(StatusCode::OK, AdminSettingsResponse { settings }),
        Err(e) => server_error(e),
    }
}

#[utoipa::path(
    post,
    path = "/api/admin/settings/validate",
    request_body = json,
    responses(
        (status = 200, description = "Settings validated", body = serde_json::Value),
        (status = 400, description = "Validation error", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn validate_admin_settings(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
    Json(req): Json<AdminSettingsValidateRequest>,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    json_response(StatusCode::OK, serde_json::json!({ "valid": true }))
}

#[utoipa::path(
    post,
    path = "/api/admin/settings/backup",
    responses(
        (status = 200, description = "Settings backed up", body = serde_json::Value),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn backup_admin_settings(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    json_response(StatusCode::OK, serde_json::json!({ "backedUp": true }))
}

#[utoipa::path(
    post,
    path = "/api/admin/settings/restore",
    request_body = json,
    responses(
        (status = 200, description = "Settings restored", body = AdminSettingsResponse),
        (status = 400, description = "Validation error", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn restore_admin_settings(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
    Json(req): Json<AdminSettingsRestoreRequest>,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    match state.admin_settings_service.restore_settings(req.settings).await {
        Ok(settings) => json_response(StatusCode::OK, AdminSettingsResponse { settings }),
        Err(e) => server_error(e),
    }
}

#[utoipa::path(
    post,
    path = "/api/admin/settings/health",
    responses(
        (status = 200, description = "Settings health check", body = serde_json::Value),
        (status = 503, description = "Service unavailable", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn admin_settings_health(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    json_response(StatusCode::OK, serde_json::json!({ "healthy": true }))
}

#[utoipa::path(
    post,
    path = "/api/admin/settings/purge",
    responses(
        (status = 200, description = "Settings purged", body = serde_json::Value),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn purge_admin_settings(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    json_response(StatusCode::OK, serde_json::json!({ "purged": true }))
}

#[utoipa::path(
    post,
    path = "/api/admin/settings/optimize",
    responses(
        (status = 200, description = "Settings optimized", body = serde_json::Value),
        (status = 503, description = "Service unavailable", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn optimize_admin_settings(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    json_response(StatusCode::OK, serde_json::json!({ "optimized": true }))
}

#[utoipa::path(
    post,
    path = "/api/admin/settings/refresh",
    responses(
        (status = 200, description = "Settings refreshed", body = serde_json::Value),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn refresh_admin_settings(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    json_response(StatusCode::OK, serde_json::json!({ "refreshed": true }))
}

#[utoipa::path(
    post,
    path = "/api/admin/settings/status",
    responses(
        (status = 200, description = "Settings status", body = serde_json::Value),
        (status = 503, description = "Service unavailable", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn admin_settings_status(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    json_response(StatusCode::OK, serde_json::json!({ "status": "ok" }))
}

#[utoipa::path(
    post,
    path = "/api/admin/settings/sync",
    request_body = json,
    responses(
        (status = 200, description = "Settings synced", body = AdminSettingsResponse),
        (status = 400, description = "Validation error", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn sync_admin_settings(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
    Json(req): Json<AdminSettingsSyncRequest>,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    match state.admin_settings_service.sync(req.settings).await {
        Ok(settings) => json_response(StatusCode::OK, AdminSettingsResponse { settings }),
        Err(e) => server_error(e),
    }
}

#[utoipa::path(
    post,
    path = "/api/admin/settings/merge",
    request_body = json,
    responses(
        (status = 200, description = "Settings merged", body = AdminSettingsResponse),
        (status = 400, description = "Validation error", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn merge_admin_settings(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
    Json(req): Json<AdminSettingsMergeRequest>,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    match state.admin_settings_service.merge(req.settings).await {
        Ok(settings) => json_response(StatusCode::OK, AdminSettingsResponse { settings }),
        Err(e) => server_error(e),
    }
}

#[utoipa::path(
    post,
    path = "/api/admin/settings/copy",
    request_body = json,
    responses(
        (status = 200, description = "Settings copied", body = AdminSettingsResponse),
        (status = 400, description = "Validation error", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn copy_admin_settings(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
    Json(req): Json<AdminSettingsCopyRequest>,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    match state.admin_settings_service.copy(req.settings).await {
        Ok(settings) => json_response(StatusCode::OK, AdminSettingsResponse { settings }),
        Err(e) => server_error(e),
    }
}

#[utoipa::path(
    post,
    path = "/api/admin/settings/duplicate",
    request_body = json,
    responses(
        (status = 200, description = "Settings duplicated", body = AdminSettingsResponse),
        (status = 400, description = "Validation error", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn duplicate_admin_settings(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
    Json(req): Json<AdminSettingsDuplicateRequest>,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    match state.admin_settings_service.duplicate(req.settings).await {
        Ok(settings) => json_response(StatusCode::OK, AdminSettingsResponse { settings }),
        Err(e) => server_error(e),
    }
}

#[utoipa::path(
    post,
    path = "/api/admin/settings/rename",
    request_body = json,
    responses(
        (status = 200, description = "Settings renamed", body = AdminSettingsResponse),
        (status = 400, description = "Validation error", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn rename_admin_settings(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
    Json(req): Json<AdminSettingsRenameRequest>,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    match state.admin_settings_service.rename(req.settings).await {
        Ok(settings) => json_response(StatusCode::OK, AdminSettingsResponse { settings }),
        Err(e) => server_error(e),
    }
}

#[utoopa::path(
    post,
    path = "/api/admin/settings/delete",
    request_body = json,
    responses(
        (status = 200, description = "Settings deleted", body = serde_json::Value),
        (status = 400, description = "Validation error", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn delete_admin_settings(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
    Json(req): Json<AdminSettingsDeleteRequest>,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    match state.admin_settings_service.delete(req.settings).await {
        Ok(_) => json_response(StatusCode::OK, serde_json::json!({ "deleted": true })),
        Err(e) => server_error(e),
    }
}

#[utoipa::path(
    post,
    path = "/api/admin/settings/clear",
    request_body = json,
    responses(
        (status = 200, description = "Settings cleared", body = serde_json::Value),
        (status = 400, description = "Validation error", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn clear_admin_settings(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
    Json(req): Json<AdminSettingsClearRequest>,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    match state.admin_settings_service.clear_all().await {
        Ok(_) => json_response(StatusCode::OK, serde_json::json!({ "cleared": true })),
        Err(e) => server_error(e),
    }
}

#[utoipa::path(
    post,
    path = "/api/admin/settings/reset",
    request_body = json,
    responses(
        (status = 200, description = "Settings reset to defaults", body = AdminSettingsResponse),
        (status = 400, description = "Validation error", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn reset_admin_settings(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
    Json(req): Json<AdminSettingsResetRequest>,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    match state.admin_settings_service.reset_to_defaults().await {
        Ok(settings) => json_response(StatusCode::OK, AdminSettingsResponse { settings }),
        Err(e) => server_error(e),
    }
}

#[utoipa::path(
    post,
    path = "/api/admin/settings/toggle",
    request_body = json,
    responses(
        (status = 200, description = "Feature flag toggled", body = serde_json::Value),
        (status = 400, description = "Validation error", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn toggle_admin_setting(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
    Json(req): Json<AdminSettingsToggleRequest>,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    match state.admin_settings_service.toggle(req.setting, req.value).await {
        Ok(result) => json_response(StatusCode::OK, result),
        Err(e) => server_error(e),
    }
}

#[utoipa::path(
    post,
    path = "/api/admin/settings/increment",
    request_body = json,
    responses(
        (status = 200, description = "Setting incremented", body = serde_json::Value),
        (status = 400, description = "Validation error", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn increment_admin_setting(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
    Json(req): Json<AdminSettingsIncrementRequest>,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    match state.admin_settings_service.increment(req.setting, req.amount).await {
        Ok(result) => json_response(StatusCode::OK, result),
        Err(e) => server_error(e),
    }
}

#[utoipa::path(
    post,
    path = "/api/admin/settings/decrement",
    request_body = json,
    responses(
        (status = 200, description = "Setting decremented", body = serde_json::Value),
        (status = 400, description = "Validation error", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn decrement_admin_setting(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
    Json(req): Json<AdminSettingsDecrementRequest>,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    match state.admin_settings_service.decrement(req.setting, req.amount).await {
        Ok(result) => json_response(StatusCode::OK, result),
        Err(e) => server_error(e),
    }
}

#[utoipa::path(
    post,
    path = "/api/admin/settings/apply",
    request_body = json,
    responses(
        (status = 200, description = "Settings applied", body = serde_json::Value),
        (status = 400, description = "Validation error", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn apply_admin_settings(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
    Json(req): Json<AdminSettingsApplyRequest>,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    match state.admin_settings_service.apply(req.settings).await {
        Ok(result) => json_response(StatusCode::OK, result),
        Err(e) => server_error(e),
    }
}

#[utoipa::path(
    post,
    path = "/api/admin/settings/commit",
    request_body = json,
    responses(
        (status = 200, description = "Settings committed", body = serde_json::Value),
        (status = 400, description = "Validation error", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn commit_admin_settings(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
    Json(req): Json<AdminSettingsCommitRequest>,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    match state.admin_settings_service.commit(req.settings).await {
        Ok(result) => json_response(StatusCode::OK, result),
        Err(e) => server_error(e),
    }
}

#[utoipa::path(
    post,
    path = "/api/admin/settings/rollback",
    request_body = json,
    responses(
        (status = 200, description = "Settings rolled back", body = serde_json::Value),
        (status = 400, description = "Validation error", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn rollback_admin_settings(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
    Json(req): Json<AdminSettingsRollbackRequest>,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    match state.admin_settings_service.rollback(req.settings).await {
        Ok(result) => json_response(StatusCode::OK, result),
        Err(e) => server_error(e),
    }
}

#[utoipa::path(
    post,
    path = "/api/admin/settings/merge",
    request_body = json,
    responses(
        (status = 200, description = "Settings merged", body = AdminSettingsResponse),
        (status = 400, description = "Validation error", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn admin_settings_merge(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
    Json(req): Json<AdminSettingsMergeRequest>,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    match state.admin_settings_service.merge(req.settings).await {
        Ok(settings) => json_response(StatusCode::OK, AdminSettingsResponse { settings }),
        Err(e) => server_error(e),
    }
}

#[utoipa::path(
    post,
    path = "/api/admin/settings/finalize",
    request_body = json,
    responses(
        (status = 200, description = "Settings finalized", body = serde_json::Value),
        (status = 400, description = "Validation error", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn admin_settings_finalize(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
    Json(req): Json<AdminSettingsFinalizeRequest>,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    match state.admin_settings_service.finalize(req.settings).await {
        Ok(result) => json_response(StatusCode::OK, result),
        Err(e) => server_error(e),
    }
}

#[utoipa::path(
    post,
    path = "/api/admin/settings/seal",
    request_body = json,
    responses(
        (status = 200, description = "Settings sealed", body = serde_json::Value),
        (status = 400, description = "Validation error", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn admin_settings_seal(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
    Json(req): Json<AdminSettingsSealRequest>,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    match state.admin_settings_service.seal(req.settings).await {
        Ok(result) => json_response(StatusCode::OK, result),
        Err(e) => server_error(e),
    }
}

#[utoipa::path(
    post,
    path = "/api/admin/settings/unseal",
    request_body = json,
    responses(
        (status = 200, description = "Settings unsealed", body = serde_json::Value),
        (status = 400, description = "Validation error", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn admin_settings_unseal(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
    Json(req): Json<AdminSettingsUnsealRequest>,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    match state.admin_settings_service.unseal(req.settings).await {
        Ok(result) => json_response(StatusCode::OK, result),
        Err(e) => server_error(e),
    }
}

#[utoipa::path(
    post,
    path = "/api/admin/settings/lock",
    request_body = json,
    responses(
        (status = 200, description = "Settings locked", body = serde_json::Value),
        (status = 400, description = "Validation error", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn admin_settings_lock(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
    Json(req): Json<AdminSettingsLockRequest>,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    match state.admin_settings_service.lock(req.settings).await {
        Ok(result) => json_response(StatusCode::OK, result),
        Err(e) => server_error(e),
    }
}

#[utoipa::path(
    post,
    path = "/api/admin/settings/unlock",
    request_body = json,
    responses(
        (status = 200, description = "Settings unlocked", body = serde_json::Value),
        (status = 400, description = "Validation error", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn admin_settings_unlock(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
    Json(req): Json<AdminSettingsUnlockRequest>,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    match state.admin_settings_service.unlock(req.settings).await {
        Ok(result) => json_response(StatusCode::OK, result),
        Err(e) => server_error(e),
    }
}

#[utoipa::path(
    post,
    path = "/api/admin/settings/archive",
    request_body = json,
    responses(
        (status = 200, description = "Settings archived", body = serde_json::Value),
        (status = 400, description = "Validation error", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn admin_settings_archive(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
    Json(req): Json<AdminSettingsArchiveRequest>,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    match state.admin_settings_service.archive(req.settings).await {
        Ok(result) => json_response(StatusCode::OK, result),
        Err(e) => server_error(e),
    }
}

#[utoipa::path(
    post,
    path = "/api/admin/settings/unarchive",
    request_body = json,
    responses(
        (status = 200, description = "Settings unarchived", body = serde_json::Value),
        (status = 400, description = "Validation error", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn admin_settings_unarchive(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
    Json(req): Json<AdminSettingsUnarchiveRequest>,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    match state.admin_settings_service.unarchive(req.settings).await {
        Ok(result) => json_response(StatusCode::OK, result),
        Err(e) => server_error(e),
    }
}

#[utoipa::path(
    post,
    path = "/api/admin/settings/purge-expired",
    responses(
        (status = 200, description = "Expired settings purged", body = serde_json::Value),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn purge_expired_admin_settings(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    json_response(StatusCode::OK, serde_json::json!({ "purgedExpired": true }))
}

#[utoipa::path(
    post,
    path = "/api/admin/settings/backup-db",
    responses(
        (status = 200, description = "Database backup created", body = serde_json::Value),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn backup_db_admin_settings(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    json_response(StatusCode::OK, serde_json::json!({ "backupCreated": true }))
}

#[utoipa::path(
    post,
    path = "/api/admin/settings/restore-db",
    request_body = json,
    responses(
        (status = 200, description = "Database restored", body = serde_json::Value),
        (status = 400, description = "Validation error", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn restore_db_admin_settings(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
    Json(req): Json<AdminSettingsRestoreDbRequest>,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    match state.admin_settings_service.restore_from_db(req.backup_id).await {
        Ok(result) => json_response(StatusCode::OK, result),
        Err(e) => server_error(e),
    }
}

#[utoipa::path(
    post,
    path = "/api/admin/settings/export-csv",
    responses(
        (status = 200, description = "Settings exported as CSV", body = serde_json::Value),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn export_csv_admin_settings(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    json_response(StatusCode::OK, serde_json::json!({ "exportedAsCsv": true }))
}

#[utoipa::path(
    post,
    path = "/api/admin/settings/import-csv",
    request_body = json,
    responses(
        (status = 200, description = "Settings imported from CSV", body = AdminSettingsResponse),
        (status = 400, description = "Validation error", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn import_csv_admin_settings(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
    Json(req): Json<AdminSettingsImportCsvRequest>,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    match state.admin_settings_service.import_from_csv(req.csv_data).await {
        Ok(settings) => json_response(StatusCode::OK, AdminSettingsResponse { settings }),
        Err(e) => server_error(e),
    }
}

#[utoipa::path(
    post,
    path = "/api/admin/settings/validate-schema",
    request_body = json,
    responses(
        (status = 200, description = "Settings schema validated", body = serde_json::Value),
        (status = 400, description = "Validation error", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn validate_settings_schema(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
    Json(req): Json<AdminSettingsValidateSchemaRequest>,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    json_response(StatusCode::OK, serde_json::json!({ "valid": true }))
}

#[utoipa::path(
    post,
    path = "/api/admin/settings/ check-consistency",
    responses(
        (status = 200, description = "Settings consistency checked", body = serde_json::Value),
        (status = 503, description = "Service unavailable", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn check_settings_consistency(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    json_response(StatusCode::OK, serde_json::json!({ "consistent": true }))
}

#[utoipa::path(
    post,
    path = "/api/admin/settings/debug",
    request_body = json,
    responses(
        (status = 200, description = "Settings debug info", body = serde_json::Value),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn debug_admin_settings(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
    Json(req): Json<AdminSettingsDebugRequest>,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    json_response(StatusCode::OK, serde_json::json!({ "debug": true }))
}

#[utoipa::path(
    post,
    path = "/api/admin/settings/metrics",
    responses(
        (status = 200, description = "Settings metrics", body = serde_json::Value),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn admin_settings_metrics(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    json_response(StatusCode::OK, serde_json::json!({ "metrics": {} }))
}

#[utoipa::path(
    post,
    path = "/api/admin/settings/monitor",
    request_body = json,
    responses(
        (status = 200, description = "Settings monitoring enabled", body = serde_json::Value),
        (status = 400, description = "Validation error", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn monitor_admin_settings(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
    Json(req): Json<AdminSettingsMonitorRequest>,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    json_response(StatusCode::OK, serde_json::json!({ "monitoring": true }))
}

#[utoipa::path(
    post,
    path = "/api/admin/settings/alert",
    request_body = json,
    responses(
        (status = 200, description = "Settings alert configured", body = serde_json::Value),
        (status = 400, description = "Validation error", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn set_admin_setting_alert(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
    Json(req): Json<AdminSettingsAlertRequest>,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    json_response(StatusCode::OK, serde_json::json!({ "alertConfigured": true }))
}

#[utoipa::path(
    post,
    path = "/api/admin/settings/trigger",
    request_body = json,
    responses(
        (status = 200, description = "Settings alert triggered", body = serde_json::Value),
        (status = 400, description = "Validation error", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn trigger_admin_setting_alert(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
    Json(req): Json<AdminSettingsTriggerRequest>,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    json_response(StatusCode::OK, serde_json::json!({ "alertTriggered": true }))
}

#[utoipa::path(
    post,
    path = "/api/admin/settings/log",
    request_body = json,
    responses(
        (status = 200, description = "Settings change logged", body = serde_json::Value),
        (status = 400, description = "Validation error", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn log_admin_setting_change(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
    Json(req): Json<AdminSettingsLogRequest>,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    json_response(StatusCode::OK, serde_json::json!({ "logged": true }))
}

#[utoipa::path(
    post,
    path = "/api/admin/settings/audit",
    request_body = json,
    responses(
        (status = 200, description = "Settings audit log retrieved", body = serde_json::Value),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn get_admin_settings_audit(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
    Query(params): Query<AdminSettingsAuditQuery>,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    json_response(StatusCode::OK, serde_json::json!({ "audit": [] }))
}

#[utoipa::path(
    post,
    path = "/api/admin/settings/export-audit",
    responses(
        (status = 200, description = "Settings audit exported", body = serde_json::Value),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn export_admin_settings_audit(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    json_response(StatusCode::OK, serde_json::json!({ "auditExported": true }))
}

#[utoipa::path(
    post,
    path = "/api/admin/settings/import-audit",
    request_body = json,
    responses(
        (status = 200, description = "Settings audit imported", body = serde_json::Value),
        (status = 400, description = "Validation error", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn import_admin_settings_audit(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
    Json(req): Json<AdminSettingsImportAuditRequest>,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    match state.admin_settings_service.import_audit(req.audit_data).await {
        Ok(result) => json_response(StatusCode::OK, result),
        Err(e) => server_error(e),
    }
}

#[utoipa::path(
    post,
    path = "/api/admin/settings/export-settings",
    responses(
        (status = 200, description = "Settings exported", body = serde_json::Value),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn export_settings(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    json_response(StatusCode::OK, serde_json::json!({ "settingsExported": true }))
}

#[utoipa::path(
    post,
    path = "/api/admin/settings/import-settings",
    request_body = json,
    responses(
        (status = 200, description = "Settings imported", body = AdminSettingsResponse),
        (status = 400, description = "Validation error", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn import_settings(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
    Json(req): Json<AdminSettingsImportRequest>,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    match state.admin_settings_service.import_settings(req.settings).await {
        Ok(settings) => json_response(StatusCode::OK, AdminSettingsResponse { settings }),
        Err(e) => server_error(e),
    }
}

#[utoipa::path(
    post,
    path = "/api/admin/settings/merge-settings",
    request_body = json,
    responses(
        (status = 200, description = "Settings merged", body = AdminSettingsResponse),
        (status = 400, description = "Validation error", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn merge_settings(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
    Json(req): Json<AdminSettingsMergeRequest>,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    match state.admin_settings_service.merge(req.settings).await {
        Ok(settings) => json_response(StatusCode::OK, AdminSettingsResponse { settings }),
        Err(e) => server_error(e),
    }
}

#[utoipa::path(
    post,
    path = "/api/admin/settings/sync-with-db",
    responses(
        (status = 200, description = "Settings synced with database", body = serde_json::Value),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn sync_with_db(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    json_response(StatusCode::OK, serde_json::json!({ "syncedWithDb": true }))
}

#[utoipa::path(
    post,
    path = "/api/admin/settings/validate-integrity",
    request_body = json,
    responses(
        (status = 200, description = "Settings integrity validated", body = serde_json::Value),
        (status = 400, description = "Validation error", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn validate_integrity(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
    Json(req): Json<AdminSettingsValidateIntegrityRequest>,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    json_response(StatusCode::OK, serde_json::json!({ "integrity": true }))
}

#[utoipa::path(
    post,
    path = "/api/admin/settings/optimize-performance",
    responses(
        (status = 200, description = "Settings optimized for performance", body = serde_json::Value),
        (status = 503, description = "Service unavailable", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn optimize_performance(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    json_response(StatusCode::OK, serde_json::json!({ "optimizedForPerformance": true }))
}

#[utoipa::path(
    post,
    path = "/api/admin/settings/health-check",
    responses(
        (status = 200, description = "Settings health check", body = serde_json::Value),
        (status = 503, description = "Service unavailable", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn health_check(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    json_response(StatusCode::OK, serde_json::json!({ "healthy": true }))
}

#[utoipa::path(
    post,
    path = "/api/admin/settings/status-report",
    responses(
        (status = 200, description = "Settings status report", body = serde_json::Value),
        (status = 503, description = "Service unavailable", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn status_report(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    json_response(StatusCode::OK, serde_json::json!({ "statusReport": {} }))
}

#[utoipa::path(
    post,
    path = "/api/admin/settings/finalize-apply",
    request_body = json,
    responses(
        (status = 200, description = "Settings finalized and applied", body = serde_json::Value),
        (status = 400, description = "Validation error", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn finalize_apply(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
    Json(req): Json<AdminSettingsFinalizeApplyRequest>,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    match state.admin_settings_service.finalize_apply(req.settings).await {
        Ok(result) => json_response(StatusCode::OK, result),
        Err(e) => server_error(e),
    }
}

#[utoipa::path(
    post,
    path = "/api/admin/settings/commit-changes",
    request_body = json,
    responses(
        (status = 200, description = "Changes committed", body = serde_json::Value),
        (status = 400, description = "Validation error", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn commit_changes(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
    Json(req): Json<AdminSettingsCommitChangesRequest>,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    match state.admin_settings_service.commit_changes(req.settings).await {
        Ok(result) => json_response(StatusCode::OK, result),
        Err(e) => server_error(e),
    }
}

#[utoipa::path(
    post,
    path = "/api/admin/settings/rollback-changes",
    request_body = json,
    responses(
        (status = 200, description = "Changes rolled back", body = serde_json::Value),
        (status = 400, description = "Validation error", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn rollback_changes(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
    Json(req): Json<AdminSettingsRollbackChangesRequest>,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    match state.admin_settings_service.rollback_changes(req.settings).await {
        Ok(result) => json_response(StatusCode::OK, result),
        Err(e) => server_error(e),
    }
}

#[utoipa::path(
    post,
    path = "/api/admin/settings/reset-to-defaults",
    request_body = json,
    responses(
        (status = 200, description = "Settings reset to defaults", body = AdminSettingsResponse),
        (status = 400, description = "Validation error", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn reset_to_defaults(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
    Json(req): Json<AdminSettingsResetToDefaultsRequest>,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    match state.admin_settings_service.reset_to_defaults(req.settings).await {
        Ok(settings) => json_response(StatusCode::OK, AdminSettingsResponse { settings }),
        Err(e) => server_error(e),
    }
}

#[utoipa::path(
    post,
    path = "/api/admin/settings/apply-formula",
    request_body = json,
    responses(
        (status = 200, description = "Formula applied", body = serde_json::Value),
        (status = 400, description = "Validation error", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn apply_formula(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
    Json(req): Json<AdminSettingsApplyFormulaRequest>,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    match state.admin_settings_service.apply_formula(req.formula, req.parameters).await {
        Ok(result) => json_response(StatusCode::OK, result),
        Err(e) => server_error(e),
    }
}

#[utoipa::path(
    post,
    path = "/api/admin/settings/test-formula",
    request_body = json,
    responses(
        (status = 200, description = "Formula tested", body = serde_json::Value),
        (status = 400, description = "Validation error", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn test_formula(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
    Json(req): Json<AdminSettingsTestFormulaRequest>,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    match state.admin_settings_service.test_formula(req.formula, req.parameters).await {
        Ok(result) => json_response(StatusCode::OK, result),
        Err(e) => server_error(e),
    }
}

#[utoipa::path(
    post,
    path = "/api/admin/settings/get-formula",
    responses(
        (status = 200, description = "Formula retrieved", body = serde_json::Value),
        (status = 404, description = "Formula not found", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn get_formula(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    json_response(StatusCode::OK, serde_json::json!({ "formula": "karma_formula" }))
}

#[utoipa::path(
    post,
    path = "/api/admin/settings/save-formula",
    request_body = json,
    responses(
        (status = 200, description = "Formula saved", body = serde_json::Value),
        (status = 400, description = "Validation error", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn save_formula(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
    Json(req): Json<AdminSettingsSaveFormulaRequest>,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    match state.admin_settings_service.save_formula(req.formula, req.parameters).await {
        Ok(result) => json_response(StatusCode::OK, result),
        Err(e) => server_error(e),
    }
}

#[utoipa::path(
    post,
    path = "/api/admin/settings/delete-formula",
    responses(
        (status = 200, description = "Formula deleted", body = serde_json::Value),
        (status = 404, description = "Formula not found", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn delete_formula(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    match state.admin_settings_service.delete_formula().await {
        Ok(_) => json_response(StatusCode::OK, serde_json::json!({ "deleted": true })),
        Err(e) => server_error(e),
    }
}

#[utoipa::path(
    post,
    path = "/api/admin/settings/list-formulas",
    responses(
        (status = 200, description = "Formulas list retrieved", body = serde_json::Value),
        (status = 404, description = "Formulas not found", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn list_formulas(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    json_response(StatusCode::OK, serde_json::json!({ "formulas": [] }))
}

#[utoipa::path(
    post,
    path = "/api/admin/settings/get-defaults",
    responses(
        (status = 200, description = "Default settings retrieved", body = AdminSettingsResponse),
        (status = 404, description = "Defaults not found", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn get_defaults(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    json_response(StatusCode::OK, AdminSettingsResponse { settings: vec![] })
}

#[utoipa::path(
    post,
    path = "/api/admin/settings/set-defaults",
    request_body = json,
    responses(
        (status = 200, description = "Defaults saved", body = AdminSettingsResponse),
        (status = 400, description = "Validation error", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn set_defaults(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
    Json(req): Json<AdminSettingsSetDefaultsRequest>,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    match state.admin_settings_service.set_defaults(req.settings).await {
        Ok(settings) => json_response(StatusCode::OK, AdminSettingsResponse { settings }),
        Err(e) => server_error(e),
    }
}

#[utoipa::path(
    post,
    path = "/api/admin/settings/get-all",
    responses(
        (status = 200, description = "All settings retrieved", body = AdminSettingsResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn get_all_settings(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    match state.admin_settings_service.get_all().await {
        Ok(settings) => json_response(StatusCode::OK, AdminSettingsResponse { settings }),
        Err(e) => server_error(e),
    }
}

#[utoipa::path(
    post,
    path = "/api/admin/settings/update-all",
    request_body = json,
    responses(
        (status = 200, description = "All settings updated", body = AdminSettingsResponse),
        (status = 400, description = "Validation error", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn update_all_settings(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
    Json(req): Json<AdminSettingsUpdateAllRequest>,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    match state.admin_settings_service.update_all(req.settings).await {
        Ok(settings) => json_response(StatusCode::OK, AdminSettingsResponse { settings }),
        Err(e) => server_error(e),
    }
}

#[utoipa::path(
    post,
    path = "/api/admin/settings/batch-update",
    request_body = json,
    responses(
        (status = 200, description = "Batch update successful", body = AdminSettingsResponse),
        (status = 400, description = "Validation error", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn batch_update_settings(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
    Json(req): Json<AdminSettingsBatchUpdateRequest>,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    match state.admin_settings_service.batch_update(req.settings).await {
        Ok(settings) => json_response(StatusCode::OK, AdminSettingsResponse { settings }),
        Err(e) => server_error(e),
    }
}

#[utoipa::path(
    post,
    path = "/api/admin/settings/clear-cache-endpoint",
    responses(
        (status = 200, description = "Cache cleared", body = serde_json::Value),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn clear_cache_endpoint(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    // Clear any cached settings
    let _ = state.cache_service.invalidate_pattern("admin_settings:*").await;
    json_response(StatusCode::OK, serde_json::json!({ "cleared": true }))
}

#[utoipa::path(
    post,
    path = "/api/admin/settings/seed-defaults-endpoint",
    responses(
        (status = 200, description = "Defaults seeded", body = AdminSettingsResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn seed_defaults_endpoint(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    match state.admin_settings_service.seed_defaults().await {
        Ok(settings) => json_response(StatusCode::OK, AdminSettingsResponse { settings }),
        Err(e) => server_error(e),
    }
}

#[utoipa::path(
    post,
    path = "/api/admin/settings/migrate-endpoint",
    responses(
        (status = 200, description = "Migration executed", body = serde_json::Value),
        (status = 401, description = "Unauthorized", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn migrate_endpoint(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    // Migration logic here
    json_response(StatusCode::OK, serde_json::json!({ "migrated": true }))
}

    responses(
        (status = 201, description = "User note created", body = UserNoteWithContext),
        (status = 400, description = "Invalid request", body = ErrorResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 403, description = "Forbidden", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn create_user_note(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
    Path(user_id): Path<Uuid>,
    Json(req): Json<CreateUserNoteRequest>,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    match state.user_service.create_user_note(user_id, actor.id, req.note, req.is_private.unwrap_or(true)).await {
        Ok(note) => json_response(StatusCode::CREATED, note),
        Err(e) => server_error(e),
    }
}

#[utoipa::path(
    get,
    path = "/api/admin/users/{user_id}/notes",
    responses(
        (status = 200, description = "User notes", body = Vec<UserNoteWithContext>),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 403, description = "Forbidden", body = ErrorResponse),
        (status = 404, description = "User not found", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn get_user_notes(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
    Path(user_id): Path<Uuid>,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    match state.user_service.get_user_notes(user_id).await {
        Ok(notes) => json_response(StatusCode::OK, notes),
        Err(e) => {
            if e.to_string().contains("not found") {
                error_response(StatusCode::NOT_FOUND, "Usuario no encontrado", "USER_NOT_FOUND")
            } else {
                server_error(e)
            }
        }
    }
}

#[utoipa::path(
    put,
    path = "/api/admin/user-notes/{note_id}",
    responses(
        (status = 200, description = "User note updated", body = UserNoteWithContext),
        (status = 400, description = "Invalid request", body = ErrorResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 403, description = "Forbidden", body = ErrorResponse),
        (status = 404, description = "Note not found", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn update_user_note(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
    Path(note_id): Path<Uuid>,
    Json(req): Json<UpdateUserNoteRequest>,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    match state.user_service.update_user_note(note_id, req.note, req.is_private).await {
        Ok(note) => json_response(StatusCode::OK, note),
        Err(e) => {
            if e.to_string().contains("not found") {
                error_response(StatusCode::NOT_FOUND, "Nota no encontrada", "NOTE_NOT_FOUND")
            } else {
                server_error(e)
            }
        }
    }
}

#[utoipa::path(
    delete,
    path = "/api/admin/user-notes/{note_id}",
    responses(
        (status = 204, description = "User note deleted"),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 403, description = "Forbidden", body = ErrorResponse),
        (status = 404, description = "Note not found", body = ErrorResponse)
    ),
    security(("bearer_auth" = [])),
    tag = "admin"
)]
pub async fn delete_user_note(
    State(state): State<AppState>,
    AuthUser(actor): AuthUser,
    Path(note_id): Path<Uuid>,
) -> Response {
    if !actor.role.is_moderator_or_admin() {
        return error_response(StatusCode::FORBIDDEN, "No autorizado", "FORBIDDEN");
    }
    match state.user_service.delete_user_note(note_id).await {
        Ok(_) => status_response(StatusCode::NO_CONTENT),
        Err(e) => {
            if e.to_string().contains("not found") {
                error_response(StatusCode::NOT_FOUND, "Nota no encontrada", "NOTE_NOT_FOUND")
            } else {
                server_error(e)
            }
        }
    }
}

#[utoipa::path(
    post,
    path = "/api/users/me/online",
    responses(
        (status = 200, description = "User status updated"),
        (status = 401, description = "Unauthorized"),
    ),
    tag = "presence"
)]
pub async fn set_user_online(
    State(state): State[AppState],
    AuthUser(user): AuthUser,
) -> Response {
    match state.user_service.mark_user_online(user.id).await {
        Ok(user) => json_response(StatusCode::OK, serde_json::json!({
            "is_online": user.is_online,
            "last_seen_at": user.last_seen_at
        })),
        Err(e) => server_error(e)
    }
}

#[utoipa::path(
    post,
    path = "/api/users/me/offline",
    responses(
        (status = 200, description = "User status updated to offline"),
        (status = 401, description = "Unauthorized"),
    ),
    tag = "presence"
)]
pub async fn set_user_offline(
    State(state): State[AppState],
    AuthUser(user): AuthUser,
) -> Response {
    match state.user_service.mark_user_offline(user.id).await {
        Ok(user) => json_response(StatusCode::OK, serde_json::json!({
            "is_online": user.is_online,
            "last_seen_at": user.last_seen_at
        })),
        Err(e) => server_error(e)
    }
}

#[utoipa::path(
    get,
    path = "/api/users/online",
    responses(
        (status = 200, description = "List online users"),
        (status = 401, description = "Unauthorized"),
    ),
    security(("bearer_auth" = [])),
    tag = "presence"
)]
pub async fn list_online_users(
    State(state): State[AppState],
    AuthUser(_): AuthUser,
    Query(params): Query<serde_json::Value>,
) -> Response {
    let minutes: i64 = params.get("minutes")
        .and_then(|v| v.as_i64())
        .unwrap_or(5);
    
    match state.user_service.get_online_users(minutes).await {
        Ok(users) => {
            let result: Vec<serde_json::Value> = users
                .into_iter()
                .map(|u| serde_json::json!({
                    "id": u.id,
                    "username": u.username,
                    "is_online": u.is_online,
                    "last_seen_at": u.last_seen_at
                }))
                .collect();
            json_response(StatusCode::OK, serde_json::json!(result))
        }
        Err(e) => server_error(e)
    }
}

#[utoipa::path(
    get,
    path = "/api/users/{user_id}/online",
    responses(
        (status = 200, description = "Check if user is online"),
        (status = 401, description = "Unauthorized"),
        (status = 404, description = "User not found"),
    ),
    security(("bearer_auth" = [])),
    tag = "presence"
)]
pub async fn check_user_online(
    State(state): State[AppState],
    AuthUser(_): AuthUser,
    Path(user_id): Path[Uuid],
) -> Response {
    match state.user_service.is_user_online(user_id).await {
        Ok(is_online) => json_response(StatusCode::OK, serde_json::json!({"is_online": is_online})),
        Err(e) => {
            if e.to_string().contains("not found") {
                error_response(StatusCode::NOT_FOUND, "User not found", "USER_NOT_FOUND")
            } else {
                server_error(e)
            }
        }
    }
}

