use crate::application::handlers::{error_response, json_response, status_response, AppState};
use crate::domain::models::{
    CreateResourceCategoryRequest, CreateResourceRequest, ErrorResponse, PaginationParams,
    ResourceCategoryListParams, ResourceListParams, ResourceReviewRequest, ResourceTagRequest,
    ResourceVersionRequest, UpdateResourceCategoryRequest, UpdateResourceRequest,
};
use crate::presentation::extractors::AuthUser;
use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use uuid::Uuid;
use validator::Validate;

fn validation_error(e: validator::ValidationErrors) -> Response {
    (
        StatusCode::BAD_REQUEST,
        Json(ErrorResponse {
            error: "Validation failed".to_string(),
            code: "VALIDATION_ERROR".to_string(),
            details: Some(serde_json::to_value(e).unwrap_or_default()),
        }),
    )
        .into_response()
}

pub async fn list_resource_categories(
    State(state): State<AppState>,
    Query(params): Query<ResourceCategoryListParams>,
) -> Response {
    match state
        .resource_service
        .list_categories(params.include_inactive.unwrap_or(false))
        .await
    {
        Ok(categories) => json_response(StatusCode::OK, categories),
        Err(e) => error_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            e.to_string(),
            "INTERNAL_ERROR",
        ),
    }
}

pub async fn create_resource_category(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Json(req): Json<CreateResourceCategoryRequest>,
) -> Response {
    if let Err(e) = req.validate() {
        return validation_error(e);
    }

    match state
        .resource_service
        .create_category(req.category_id, req, user.id, user.role)
        .await
    {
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
            error_response(status, msg, code)
        }
    }
}

pub async fn get_resource_category(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Response {
    match state.resource_service.get_category(id).await {
        Ok(Some(category)) => json_response(StatusCode::OK, category),
        Ok(None) => error_response(
            StatusCode::NOT_FOUND,
            "Resource category not found",
            "NOT_FOUND",
        ),
        Err(e) => error_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            e.to_string(),
            "INTERNAL_ERROR",
        ),
    }
}

pub async fn update_resource_category(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateResourceCategoryRequest>,
) -> Response {
    if let Err(e) = req.validate() {
        return validation_error(e);
    }

    match state
        .resource_service
        .update_category(id, req, user.id, user.role)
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
                (StatusCode::BAD_REQUEST, "UPDATE_FAILED")
            };
            error_response(status, msg, code)
        }
    }
}

pub async fn delete_resource_category(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(id): Path<Uuid>,
) -> Response {
    match state
        .resource_service
        .delete_category(id, user.id, user.role)
        .await
    {
        Ok(_) => status_response(StatusCode::NO_CONTENT),
        Err(e) => {
            let msg = e.to_string();
            let (status, code) = if msg.contains("Insufficient") {
                (StatusCode::FORBIDDEN, "FORBIDDEN")
            } else {
                (StatusCode::NOT_FOUND, "NOT_FOUND")
            };
            error_response(status, msg, code)
        }
    }
}

pub async fn list_resources(
    State(state): State<AppState>,
    Query(pagination): Query<PaginationParams>,
    Query(params): Query<ResourceListParams>,
) -> Response {
    match state
        .resource_service
        .list(
            params.category_id,
            params.forum_id,
            &pagination,
            params.sort.as_deref(),
            params.search,
        )
        .await
    {
        Ok(response) => json_response(StatusCode::OK, response),
        Err(e) => error_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            e.to_string(),
            "INTERNAL_ERROR",
        ),
    }
}

pub async fn get_resource(State(state): State<AppState>, Path(id): Path<Uuid>) -> Response {
    match state.resource_service.get(id).await {
        Ok(Some(resource)) => json_response(StatusCode::OK, resource),
        Ok(None) => error_response(StatusCode::NOT_FOUND, "Resource not found", "NOT_FOUND"),
        Err(e) => error_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            e.to_string(),
            "INTERNAL_ERROR",
        ),
    }
}

pub async fn get_resource_by_slug(
    State(state): State<AppState>,
    Path((category_slug, resource_slug)): Path<(String, String)>,
) -> Response {
    match state
        .resource_service
        .get_by_slug(&category_slug, &resource_slug, true)
        .await
    {
        Ok(Some(resource)) => json_response(StatusCode::OK, resource),
        Ok(None) => error_response(StatusCode::NOT_FOUND, "Resource not found", "NOT_FOUND"),
        Err(e) => error_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            e.to_string(),
            "INTERNAL_ERROR",
        ),
    }
}

pub async fn track_resource_download(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Response {
    match state.resource_service.track_download(id).await {
        Ok(Some(resource)) => json_response(StatusCode::OK, resource),
        Ok(None) => error_response(StatusCode::NOT_FOUND, "Resource not found", "NOT_FOUND"),
        Err(e) => error_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            e.to_string(),
            "INTERNAL_ERROR",
        ),
    }
}

pub async fn create_resource(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Json(req): Json<CreateResourceRequest>,
) -> Response {
    if let Err(e) = req.validate() {
        return validation_error(e);
    }

    match state.resource_service.create(req, user.id).await {
        Ok(resource) => json_response(StatusCode::CREATED, resource),
        Err(e) => {
            let msg = e.to_string();
            let (status, code) = if msg.contains("already exists") || msg.contains("Slug already") {
                (StatusCode::CONFLICT, "SLUG_EXISTS")
            } else if msg.contains("not found") {
                (StatusCode::NOT_FOUND, "CATEGORY_NOT_FOUND")
            } else {
                (StatusCode::BAD_REQUEST, "CREATE_FAILED")
            };
            error_response(status, msg, code)
        }
    }
}

pub async fn update_resource(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateResourceRequest>,
) -> Response {
    if let Err(e) = req.validate() {
        return validation_error(e);
    }

    match state
        .resource_service
        .update(id, req, user.id, user.role)
        .await
    {
        Ok(resource) => json_response(StatusCode::OK, resource),
        Err(e) => {
            let msg = e.to_string();
            let (status, code) = if msg.contains("Insufficient") {
                (StatusCode::FORBIDDEN, "FORBIDDEN")
            } else if msg.contains("not found") {
                (StatusCode::NOT_FOUND, "NOT_FOUND")
            } else {
                (StatusCode::BAD_REQUEST, "UPDATE_FAILED")
            };
            error_response(status, msg, code)
        }
    }
}

pub async fn delete_resource(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(id): Path<Uuid>,
) -> Response {
    match state
        .resource_service
        .delete(id, user.id, user.role)
        .await
    {
        Ok(_) => status_response(StatusCode::NO_CONTENT),
        Err(e) => {
            let msg = e.to_string();
            let (status, code) = if msg.contains("Insufficient") {
                (StatusCode::FORBIDDEN, "FORBIDDEN")
            } else {
                (StatusCode::NOT_FOUND, "NOT_FOUND")
            };
            error_response(status, msg, code)
        }
    }
}

pub async fn list_resource_versions(
    State(state): State<AppState>,
    Path(resource_id): Path<Uuid>,
) -> Response {
    match state.resource_service.list_versions(resource_id).await {
        Ok(versions) => json_response(StatusCode::OK, versions),
        Err(e) => error_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            e.to_string(),
            "INTERNAL_ERROR",
        ),
    }
}

pub async fn create_resource_version(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(resource_id): Path<Uuid>,
    Json(req): Json<ResourceVersionRequest>,
) -> Response {
    if let Err(e) = req.validate() {
        return validation_error(e);
    }

    match state
        .resource_service
        .add_version(resource_id, req, user.id, user.role)
        .await
    {
        Ok(version) => json_response(StatusCode::CREATED, version),
        Err(e) => {
            let msg = e.to_string();
            let (status, code) = if msg.contains("Insufficient") {
                (StatusCode::FORBIDDEN, "FORBIDDEN")
            } else if msg.contains("not found") {
                (StatusCode::NOT_FOUND, "NOT_FOUND")
            } else {
                (StatusCode::BAD_REQUEST, "CREATE_FAILED")
            };
            error_response(status, msg, code)
        }
    }
}

pub async fn update_resource_version(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path((resource_id, version_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<ResourceVersionRequest>,
) -> Response {
    if let Err(e) = req.validate() {
        return validation_error(e);
    }

    match state
        .resource_service
        .update_version(resource_id, version_id, req, user.id, user.role)
        .await
    {
        Ok(version) => json_response(StatusCode::OK, version),
        Err(e) => {
            let msg = e.to_string();
            let (status, code) = if msg.contains("Insufficient") {
                (StatusCode::FORBIDDEN, "FORBIDDEN")
            } else if msg.contains("not found") {
                (StatusCode::NOT_FOUND, "NOT_FOUND")
            } else {
                (StatusCode::BAD_REQUEST, "UPDATE_FAILED")
            };
            error_response(status, msg, code)
        }
    }
}

pub async fn delete_resource_version(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path((resource_id, version_id)): Path<(Uuid, Uuid)>,
) -> Response {
    match state
        .resource_service
        .delete_version(resource_id, version_id, user.id, user.role)
        .await
    {
        Ok(_) => status_response(StatusCode::NO_CONTENT),
        Err(e) => {
            let msg = e.to_string();
            let (status, code) = if msg.contains("Insufficient") {
                (StatusCode::FORBIDDEN, "FORBIDDEN")
            } else {
                (StatusCode::NOT_FOUND, "NOT_FOUND")
            };
            error_response(status, msg, code)
        }
    }
}

pub async fn list_resource_tags(
    State(state): State<AppState>,
    Path(resource_id): Path<Uuid>,
) -> Response {
    match state.resource_service.list_tags(resource_id).await {
        Ok(tags) => json_response(StatusCode::OK, tags),
        Err(e) => error_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            e.to_string(),
            "INTERNAL_ERROR",
        ),
    }
}

pub async fn add_resource_tag(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(resource_id): Path<Uuid>,
    Json(req): Json<ResourceTagRequest>,
) -> Response {
    if let Err(e) = req.validate() {
        return validation_error(e);
    }

    match state
        .resource_service
        .add_tag(resource_id, req, user.id, user.role)
        .await
    {
        Ok(tag) => json_response(StatusCode::CREATED, tag),
        Err(e) => {
            let msg = e.to_string();
            let (status, code) = if msg.contains("Insufficient") {
                (StatusCode::FORBIDDEN, "FORBIDDEN")
            } else if msg.contains("not found") {
                (StatusCode::NOT_FOUND, "NOT_FOUND")
            } else {
                (StatusCode::BAD_REQUEST, "CREATE_FAILED")
            };
            error_response(status, msg, code)
        }
    }
}

pub async fn remove_resource_tag(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path((resource_id, tag_id)): Path<(Uuid, Uuid)>,
) -> Response {
    match state
        .resource_service
        .remove_tag(resource_id, tag_id, user.id, user.role)
        .await
    {
        Ok(_) => status_response(StatusCode::NO_CONTENT),
        Err(e) => {
            let msg = e.to_string();
            let (status, code) = if msg.contains("Insufficient") {
                (StatusCode::FORBIDDEN, "FORBIDDEN")
            } else {
                (StatusCode::NOT_FOUND, "NOT_FOUND")
            };
            error_response(status, msg, code)
        }
    }
}

pub async fn list_resource_reviews(
    State(state): State<AppState>,
    Path(resource_id): Path<Uuid>,
) -> Response {
    match state.resource_service.list_reviews(resource_id).await {
        Ok(reviews) => json_response(StatusCode::OK, reviews),
        Err(e) => error_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            e.to_string(),
            "INTERNAL_ERROR",
        ),
    }
}

pub async fn add_resource_review(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(resource_id): Path<Uuid>,
    Json(req): Json<ResourceReviewRequest>,
) -> Response {
    if let Err(e) = req.validate() {
        return validation_error(e);
    }

    match state
        .resource_service
        .add_review(resource_id, req, user.id)
        .await
    {
        Ok(review) => json_response(StatusCode::CREATED, review),
        Err(e) => {
            let msg = e.to_string();
            let (status, code) = if msg.contains("already reviewed") {
                (StatusCode::CONFLICT, "REVIEW_EXISTS")
            } else if msg.contains("not found") {
                (StatusCode::NOT_FOUND, "NOT_FOUND")
            } else {
                (StatusCode::BAD_REQUEST, "CREATE_FAILED")
            };
            error_response(status, msg, code)
        }
    }
}

pub async fn update_resource_review(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path((resource_id, review_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<ResourceReviewRequest>,
) -> Response {
    if let Err(e) = req.validate() {
        return validation_error(e);
    }

    match state
        .resource_service
        .update_review(resource_id, review_id, req, user.id, user.role)
        .await
    {
        Ok(review) => json_response(StatusCode::OK, review),
        Err(e) => {
            let msg = e.to_string();
            let (status, code) = if msg.contains("Insufficient") {
                (StatusCode::FORBIDDEN, "FORBIDDEN")
            } else if msg.contains("not found") {
                (StatusCode::NOT_FOUND, "NOT_FOUND")
            } else {
                (StatusCode::BAD_REQUEST, "UPDATE_FAILED")
            };
            error_response(status, msg, code)
        }
    }
}

pub async fn delete_resource_review(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path((resource_id, review_id)): Path<(Uuid, Uuid)>,
) -> Response {
    match state
        .resource_service
        .delete_review(resource_id, review_id, user.id, user.role)
        .await
    {
        Ok(_) => status_response(StatusCode::NO_CONTENT),
        Err(e) => {
            let msg = e.to_string();
            let (status, code) = if msg.contains("Insufficient") {
                (StatusCode::FORBIDDEN, "FORBIDDEN")
            } else {
                (StatusCode::NOT_FOUND, "NOT_FOUND")
            };
            error_response(status, msg, code)
        }
    }
}
