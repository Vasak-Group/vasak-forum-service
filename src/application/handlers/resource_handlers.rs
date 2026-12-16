use crate::application::handlers::AppState;
use crate::domain::models::{
    CreateResourceRequest, UpdateResourceRequest, CreateResourceCategoryRequest, UpdateResourceCategoryRequest,
    ResourceVersionRequest, ResourceReviewRequest, ResourceTagRequest, ResourceListParams, ResourceCategoryListParams,
    ResourceCategory, ResourceWithDetails, ResourceVersion, ResourceReview, ResourceTag,
    PaginatedResponse, PaginationParams, ErrorResponse, UserRole,
};
use anyhow::Result;
use validator::Validate;
use axum::{
    extract::{Path, Query, State},
    http::{header, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use std::sync::Arc;
use uuid::Uuid;
use crate::application::handlers::{json_response, error_response, not_found_response};
use crate::presentation::extractors::AuthUser;

pub async fn list_resource_categories(
    State(state): State<AppState>,
    Query(params): Query<ResourceCategoryListParams>,
) -> Result<Response, Response> {
    match state.resource_service.list_categories(params.include_inactive.unwrap_or(false))
        .await
    {
        Ok(categories) => Ok(json_response(StatusCode::OK, categories)),
        Err(e) => Ok(error_response(StatusCode::INTERNAL_SERVER_ERROR, e.to_string(), "INTERNAL_ERROR")),
    }
}

pub async fn create_resource_category(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Json(req): Json<CreateResourceCategoryRequest>,
) -> Result<Response, Response> {
    if let Err(e) = req.validate() {
        let response = axum::response::IntoResponse::into_response((
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse {
                error: "Validation failed".to_string(),
                code: "VALIDATION_ERROR".to_string(),
                details: Some(serde_json::to_value(e).unwrap()),
            }),
        ));
        return Ok(response);
    }

    match state.resource_service.create_category(req.category_id, req, user.id, user.role)
        .await
    {
        Ok(category) => Ok(json_response(StatusCode::CREATED, category)),
        Err(e) => {
            let msg = e.to_string();
            let (status, code) = if msg.contains("already exists") || msg.contains("Slug already") {
                (StatusCode::CONFLICT, "SLUG_EXISTS")
            } else if msg.contains("Insufficient") {
                (StatusCode::FORBIDDEN, "FORBIDDEN")
            } else {
                (StatusCode::BAD_REQUEST, "CREATE_FAILED")
            };
            Ok(error_response(status, msg, code))
        }
    }
}

pub async fn get_resource_category(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Response, Response> {
    match state.resource_service.get_category(id).await {
        Ok(Some(category)) => Ok(json_response(StatusCode::OK, category)),
        Ok(None) => Ok(error_response(StatusCode::NOT_FOUND, "Resource category not found", "NOT_FOUND")),
        Err(e) => Ok(error_response(StatusCode::INTERNAL_SERVER_ERROR, e.to_string(), "INTERNAL_ERROR")),
    }
}

pub async fn update_resource_category(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateResourceCategoryRequest>,
) -> Result<Response, Response> {
    if let Err(e) = req.validate() {
        let response = axum::response::IntoResponse::into_response((
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse {
                error: "Validation failed".to_string(),
                code: "VALIDATION_ERROR".to_string(),
                details: Some(serde_json::to_value(e).unwrap()),
            }),
        ));
        return Ok(response);
    }

    match state.resource_service.update_category(id, req, user.id, user.role).await {
        Ok(category) => Ok(json_response(StatusCode::OK, category)),
        Err(e) => {
            let msg = e.to_string();
            let (status, code) = if msg.contains("Insufficient") {
                (StatusCode::FORBIDDEN, "FORBIDDEN")
            } else {
                (StatusCode::NOT_FOUND, "NOT_FOUND")
            };
            Ok(error_response(status, msg, code))
        }
    }
}

pub async fn delete_resource_category(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Response, Response> {
    match state.resource_service.delete_category(id, user.id, user.role).await {
        Ok(_) => Ok(json_response(StatusCode::NO_CONTENT, ())),
        Err(e) => {
            let msg = e.to_string();
            let (status, code) = if msg.contains("Insufficient") {
                (StatusCode::FORBIDDEN, "FORBIDDEN")
            } else {
                (StatusCode::NOT_FOUND, "NOT_FOUND")
            };
            Ok(error_response(status, msg, code))
        }
    }
}

pub async fn list_resources(
    State(state): State<AppState>,
    Query(pagination): Query<PaginationParams>,
    Query(params): Query<ResourceListParams>,
) -> Result<Response, Response> {
    match state.resource_service.list(
            params.category_id,
            params.forum_id,
            &pagination,
            params.sort.as_deref(),
            params.search.clone(),
        )
        .await
    {
        Ok(response) => Ok(json_response(StatusCode::OK, response)),
        Err(e) => Ok(error_response(StatusCode::INTERNAL_SERVER_ERROR, e.to_string(), "INTERNAL_ERROR")),
    }
}

pub async fn get_resource(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Response, Response> {
    match state.resource_service.get(id).await {
        Ok(Some(resource)) => Ok(json_response(StatusCode::OK, resource)),
        Ok(None) => Ok(error_response(StatusCode::NOT_FOUND, "Resource not found", "NOT_FOUND")),
        Err(e) => Ok(error_response(StatusCode::INTERNAL_SERVER_ERROR, e.to_string(), "INTERNAL_ERROR")),
    }
}

pub async fn get_resource_by_slug(
    State(state): State<AppState>,
    Path((category_slug, resource_slug)): Path<(String, String)>,
) -> Result<Response, Response> {
    match state.resource_service.get_by_slug(&category_slug, &resource_slug).await {
        Ok(Some(resource)) => Ok(json_response(StatusCode::OK, resource)),
        Ok(None) => Ok(error_response(StatusCode::NOT_FOUND, "Resource not found", "NOT_FOUND")),
        Err(e) => Ok(error_response(StatusCode::INTERNAL_SERVER_ERROR, e.to_string(), "INTERNAL_ERROR")),
    }
}

pub async fn create_resource(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Json(req): Json<CreateResourceRequest>,
) -> Result<Response, Response> {
    if let Err(e) = req.validate() {
        let response = axum::response::IntoResponse::into_response((
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse {
                error: "Validation failed".to_string(),
                code: "VALIDATION_ERROR".to_string(),
                details: Some(serde_json::to_value(e).unwrap()),
            }),
        ));
        return Ok(response);
    }

    match state.resource_service.create(req, user.id).await {
        Ok(resource) => Ok(json_response(StatusCode::CREATED, resource)),
        Err(e) => {
            let msg = e.to_string();
            let (status, code) = if msg.contains("already exists") || msg.contains("Slug already") {
                (StatusCode::CONFLICT, "SLUG_EXISTS")
            } else {
                (StatusCode::BAD_REQUEST, "CREATE_FAILED")
            };
            Ok(error_response(status, msg, code))
        }
    }
}

pub async fn update_resource(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateResourceRequest>,
) -> Result<Response, Response> {
    if let Err(e) = req.validate() {
        let response = axum::response::IntoResponse::into_response((
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse {
                error: "Validation failed".to_string(),
                code: "VALIDATION_ERROR".to_string(),
                details: Some(serde_json::to_value(e).unwrap()),
            }),
        ));
        return Ok(response);
    }

    match state.resource_service.update(id, req, user.id, user.role).await {
        Ok(resource) => Ok(json_response(StatusCode::OK, resource)),
        Err(e) => {
            let msg = e.to_string();
            let (status, code) = if msg.contains("Insufficient") {
                (StatusCode::FORBIDDEN, "FORBIDDEN")
            } else {
                (StatusCode::NOT_FOUND, "NOT_FOUND")
            };
            Ok(error_response(status, msg, code))
        }
    }
}

pub async fn delete_resource(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Response, Response> {
    match state.resource_service.delete(id, user.id, user.role).await {
        Ok(_) => Ok(json_response(StatusCode::NO_CONTENT, ())),
        Err(e) => {
            let msg = e.to_string();
            let (status, code) = if msg.contains("Insufficient") {
                (StatusCode::FORBIDDEN, "FORBIDDEN")
            } else {
                (StatusCode::NOT_FOUND, "NOT_FOUND")
            };
            Ok(error_response(status, msg, code))
        }
    }
}

pub async fn list_resource_versions(
    State(state): State<AppState>,
    Path(resource_id): Path<Uuid>,
) -> Result<Response, Response> {
    Ok(json_response(StatusCode::OK, Vec::<ResourceVersion>::new()))
}

pub async fn create_resource_version(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(resource_id): Path<Uuid>,
    Json(req): Json<ResourceVersionRequest>,
) -> Result<Response, Response> {
    if let Err(e) = req.validate() {
        let response = axum::response::IntoResponse::into_response((
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse {
                error: "Validation failed".to_string(),
                code: "VALIDATION_ERROR".to_string(),
                details: Some(serde_json::to_value(e).unwrap()),
            }),
        ));
        return Ok(response);
    }
    Ok(json_response(StatusCode::OK, ()))
}

pub async fn update_resource_version(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path((resource_id, version_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<ResourceVersionRequest>,
) -> Result<Response, Response> {
    if let Err(e) = req.validate() {
        let response = axum::response::IntoResponse::into_response((
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse {
                error: "Validation failed".to_string(),
                code: "VALIDATION_ERROR".to_string(),
                details: Some(serde_json::to_value(e).unwrap()),
            }),
        ));
        return Ok(response);
    }
    Ok(json_response(StatusCode::OK, ()))
}

pub async fn delete_resource_version(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path((resource_id, version_id)): Path<(Uuid, Uuid)>,
) -> Result<Response, Response> {
    Ok(json_response(StatusCode::NO_CONTENT, ()))
}

pub async fn add_resource_tag(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(resource_id): Path<Uuid>,
    Json(req): Json<ResourceTagRequest>,
) -> Result<Response, Response> {
    if let Err(e) = req.validate() {
        let response = axum::response::IntoResponse::into_response((
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse {
                error: "Validation failed".to_string(),
                code: "VALIDATION_ERROR".to_string(),
                details: Some(serde_json::to_value(e).unwrap()),
            }),
        ));
        return Ok(response);
    }
    Ok(json_response(StatusCode::CREATED, ()))
}

pub async fn remove_resource_tag(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path((resource_id, tag_id)): Path<(Uuid, Uuid)>,
) -> Result<Response, Response> {
    Ok(json_response(StatusCode::NO_CONTENT, ()))
}

pub async fn add_resource_review(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(resource_id): Path<Uuid>,
    Json(req): Json<ResourceReviewRequest>,
) -> Result<Response, Response> {
    if let Err(e) = req.validate() {
        let response = axum::response::IntoResponse::into_response((
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse {
                error: "Validation failed".to_string(),
                code: "VALIDATION_ERROR".to_string(),
                details: Some(serde_json::to_value(e).unwrap()),
            }),
        ));
        return Ok(response);
    }
    Ok(json_response(StatusCode::CREATED, ()))
}

pub async fn update_resource_review(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path((resource_id, review_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<ResourceReviewRequest>,
) -> Result<Response, Response> {
    if let Err(e) = req.validate() {
        let response = axum::response::IntoResponse::into_response((
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse {
                error: "Validation failed".to_string(),
                code: "VALIDATION_ERROR".to_string(),
                details: Some(serde_json::to_value(e).unwrap()),
            }),
        ));
        return Ok(response);
    }
    Ok(json_response(StatusCode::OK, ()))
}

pub async fn delete_resource_review(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path((resource_id, review_id)): Path<(Uuid, Uuid)>,
) -> Result<Response, Response> {
    Ok(json_response(StatusCode::NO_CONTENT, ()))
}

