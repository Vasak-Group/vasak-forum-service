use vasak_forum_service::domain::models::{
    CreateResourceCategoryRequest, UpdateResourceCategoryRequest,
    CreateResourceRequest, UpdateResourceRequest,
    ResourceVersionRequest, ResourceReviewRequest, ResourceTagRequest,
    ResourceListParams, ResourceCategoryListParams,
    ResourceCategory, Resource, ResourceWithDetails,
    ResourceVersion, ResourceReview, ResourceTag,
    UserRole, PaginationParams,
};
use uuid::Uuid;
use chrono::Utc;
use validator::Validate;

#[test]
fn test_create_resource_category_request_serialization() {
    let category_id = Uuid::new_v4();
    let request = CreateResourceCategoryRequest {
        name: "Test Category".to_string(),
        slug: "test-category".to_string(),
        description: Some("Description".to_string()),
        icon: Some("package".to_string()),
        color: Some("#10B981".to_string()),
        sort_order: Some(10),
        category_id,
    };

    let json = serde_json::to_value(&request).unwrap();
    assert_eq!(json["name"], "Test Category");
    assert_eq!(json["slug"], "test-category");
    assert_eq!(json["description"], "Description");
    assert_eq!(json["icon"], "package");
    assert_eq!(json["color"], "#10B981");
    assert_eq!(json["sort_order"], 10);
    assert_eq!(json["category_id"], category_id.to_string());
}

#[test]
fn test_create_resource_category_request_validation_valid() {
    let category_id = Uuid::new_v4();
    let request = CreateResourceCategoryRequest {
        name: "Valid Name".to_string(),
        slug: "valid-slug".to_string(),
        description: Some("Description".to_string()),
        icon: Some("icon".to_string()),
        color: Some("#123456".to_string()),
        sort_order: Some(0),
        category_id,
    };

    assert!(request.validate().is_ok());
}

#[test]
fn test_create_resource_category_request_validation_invalid_name() {
    let category_id = Uuid::new_v4();
    let request = CreateResourceCategoryRequest {
        name: "".to_string(), // Empty name should fail
        slug: "valid-slug".to_string(),
        description: None,
        icon: None,
        color: None,
        sort_order: None,
        category_id,
    };

    assert!(request.validate().is_err());
}

#[test]
fn test_create_resource_category_request_validation_invalid_slug() {
    let category_id = Uuid::new_v4();
    let request = CreateResourceCategoryRequest {
        name: "Valid Name".to_string(),
        slug: "".to_string(), // Empty slug should fail
        description: None,
        icon: None,
        color: None,
        sort_order: None,
        category_id,
    };

    assert!(request.validate().is_err());
}

#[test]
fn test_create_resource_category_request_validation_name_too_long() {
    let category_id = Uuid::new_v4();
    let request = CreateResourceCategoryRequest {
        name: "a".repeat(101), // Max 100 chars
        slug: "valid-slug".to_string(),
        description: None,
        icon: None,
        color: None,
        sort_order: None,
        category_id,
    };

    assert!(request.validate().is_err());
}

#[test]
fn test_create_resource_category_request_validation_slug_too_long() {
    let category_id = Uuid::new_v4();
    let request = CreateResourceCategoryRequest {
        name: "Valid Name".to_string(),
        slug: "a".repeat(101), // Max 100 chars
        description: None,
        icon: None,
        color: None,
        sort_order: None,
        category_id,
    };

    assert!(request.validate().is_err());
}

#[test]
fn test_create_resource_category_request_validation_description_too_long() {
    let category_id = Uuid::new_v4();
    let request = CreateResourceCategoryRequest {
        name: "Valid Name".to_string(),
        slug: "valid-slug".to_string(),
        description: Some("a".repeat(501)), // Max 500 chars
        icon: None,
        color: None,
        sort_order: None,
        category_id,
    };

    assert!(request.validate().is_err());
}

#[test]
fn test_update_resource_category_request_validation() {
    let request = UpdateResourceCategoryRequest {
        name: Some("New Name".to_string()),
        description: Some("New description".to_string()),
        icon: Some("new-icon".to_string()),
        color: Some("#FF0000".to_string()),
        sort_order: Some(20),
        is_active: Some(false),
    };

    assert!(request.validate().is_ok());
}

#[test]
fn test_update_resource_category_request_validation_partial() {
    // Partial update should be valid
    let request = UpdateResourceCategoryRequest {
        name: Some("New Name".to_string()),
        description: None,
        icon: None,
        color: None,
        sort_order: None,
        is_active: None,
    };

    assert!(request.validate().is_ok());
}

#[test]
fn test_create_resource_request_serialization() {
    let category_id = Uuid::new_v4();
    let request = CreateResourceRequest {
        title: "Test Resource".to_string(),
        slug: "test-resource".to_string(),
        description: "Description".to_string(),
        external_url: "https://example.com".to_string(),
        category_id,
        forum_id: None,
        thread_type: None,
        prefix_id: None,
        poll_options: None,
        poll_closes_at: None,
        poll_public_votes: None,
        tags: Some(vec!["tag1".to_string(), "tag2".to_string()]),
        version: Some("1.0.0".to_string()),
    };

    let json = serde_json::to_value(&request).unwrap();
    assert_eq!(json["title"], "Test Resource");
    assert_eq!(json["slug"], "test-resource");
    assert_eq!(json["external_url"], "https://example.com");
    assert_eq!(json["category_id"], category_id.to_string());
    assert_eq!(json["tags"], serde_json::json!(["tag1", "tag2"]));
    assert_eq!(json["version"], "1.0.0");
}

#[test]
fn test_create_resource_request_validation_valid() {
    let category_id = Uuid::new_v4();
    let request = CreateResourceRequest {
        title: "Valid Title".to_string(),
        slug: "valid-slug".to_string(),
        description: "Valid description".to_string(),
        external_url: "https://example.com".to_string(),
        category_id,
        forum_id: None,
        thread_type: None,
        prefix_id: None,
        poll_options: None,
        poll_closes_at: None,
        poll_public_votes: None,
        tags: None,
        version: None,
    };

    assert!(request.validate().is_ok());
}

#[test]
fn test_create_resource_request_validation_missing_external_url() {
    let category_id = Uuid::new_v4();
    let request = CreateResourceRequest {
        title: "Valid Title".to_string(),
        slug: "valid-slug".to_string(),
        description: "Valid description".to_string(),
        external_url: "".to_string(), // Empty should fail
        category_id,
        forum_id: None,
        thread_type: None,
        prefix_id: None,
        poll_options: None,
        poll_closes_at: None,
        poll_public_votes: None,
        tags: None,
        version: None,
    };

    assert!(request.validate().is_err());
}

#[test]
fn test_create_resource_request_validation_title_too_long() {
    let category_id = Uuid::new_v4();
    let request = CreateResourceRequest {
        title: "a".repeat(201), // Max 200 chars
        slug: "valid-slug".to_string(),
        description: "Description".to_string(),
        external_url: "https://example.com".to_string(),
        category_id,
        forum_id: None,
        thread_type: None,
        prefix_id: None,
        poll_options: None,
        poll_closes_at: None,
        poll_public_votes: None,
        tags: None,
        version: None,
    };

    assert!(request.validate().is_err());
}

#[test]
fn test_create_resource_request_validation_slug_too_long() {
    let category_id = Uuid::new_v4();
    let request = CreateResourceRequest {
        title: "Valid Title".to_string(),
        slug: "a".repeat(251), // Max 250 chars
        description: "Description".to_string(),
        external_url: "https://example.com".to_string(),
        category_id,
        forum_id: None,
        thread_type: None,
        prefix_id: None,
        poll_options: None,
        poll_closes_at: None,
        poll_public_votes: None,
        tags: None,
        version: None,
    };

    assert!(request.validate().is_err());
}

#[test]
fn test_create_resource_request_validation_description_too_long() {
    let category_id = Uuid::new_v4();
    let request = CreateResourceRequest {
        title: "Valid Title".to_string(),
        slug: "valid-slug".to_string(),
        description: "a".repeat(5001), // Max 5000 chars
        external_url: "https://example.com".to_string(),
        category_id,
        forum_id: None,
        thread_type: None,
        prefix_id: None,
        poll_options: None,
        poll_closes_at: None,
        poll_public_votes: None,
        tags: None,
        version: None,
    };

    assert!(request.validate().is_err());
}

#[test]
fn test_update_resource_request_validation() {
    let request = UpdateResourceRequest {
        title: Some("New Title".to_string()),
        description: Some("New description".to_string()),
        external_url: Some("https://newexample.com".to_string()),
        version: Some("2.0.0".to_string()),
        prefix_id: None,
        is_pinned: Some(true),
        is_locked: Some(false),
        is_featured: Some(true),
        is_active: Some(true),
        tags: Some(vec!["new-tag".to_string()]),
    };

    assert!(request.validate().is_ok());
}

#[test]
fn test_resource_version_request_validation() {
    let request = ResourceVersionRequest {
        version_string: "1.0.0".to_string(),
        changelog: Some("Initial release".to_string()),
        file_url: Some("https://example.com/file.zip".to_string()),
        file_size: Some(1024),
        is_default: Some(true),
    };

    assert!(request.validate().is_ok());
}

#[test]
fn test_resource_version_request_validation_empty_version() {
    let request = ResourceVersionRequest {
        version_string: "".to_string(),
        changelog: None,
        file_url: None,
        file_size: None,
        is_default: None,
    };

    assert!(request.validate().is_err());
}

#[test]
fn test_resource_version_request_validation_version_too_long() {
    let request = ResourceVersionRequest {
        version_string: "a".repeat(51), // Max 50 chars
        changelog: None,
        file_url: None,
        file_size: None,
        is_default: None,
    };

    assert!(request.validate().is_err());
}

#[test]
fn test_resource_version_request_validation_changelog_too_long() {
    let request = ResourceVersionRequest {
        version_string: "1.0.0".to_string(),
        changelog: Some("a".repeat(2001)), // Max 2000 chars
        file_url: None,
        file_size: None,
        is_default: None,
    };

    assert!(request.validate().is_err());
}

#[test]
fn test_resource_review_request_validation() {
    let request = ResourceReviewRequest {
        rating: 5,
        title: "Great resource!".to_string(),
        content: "This resource helped me a lot.".to_string(),
    };

    assert!(request.validate().is_ok());
}

#[test]
fn test_resource_review_request_validation_rating_bounds() {
    // Rating must be 1-5
    let request = ResourceReviewRequest {
        rating: 0,
        title: "Title".to_string(),
        content: "Content".to_string(),
    };
    assert!(request.validate().is_err());

    let request = ResourceReviewRequest {
        rating: 6,
        title: "Title".to_string(),
        content: "Content".to_string(),
    };
    assert!(request.validate().is_err());
}

#[test]
fn test_resource_review_request_validation_title_bounds() {
    let request = ResourceReviewRequest {
        rating: 5,
        title: "".to_string(), // Min 1 char
        content: "Content".to_string(),
    };
    assert!(request.validate().is_err());

    let request = ResourceReviewRequest {
        rating: 5,
        title: "a".repeat(101), // Max 100 chars
        content: "Content".to_string(),
    };
    assert!(request.validate().is_err());
}

#[test]
fn test_resource_review_request_validation_content_bounds() {
    let request = ResourceReviewRequest {
        rating: 5,
        title: "Title".to_string(),
        content: "".to_string(), // Min 1 char
    };
    assert!(request.validate().is_err());

    let request = ResourceReviewRequest {
        rating: 5,
        title: "Title".to_string(),
        content: "a".repeat(2001), // Max 2000 chars
    };
    assert!(request.validate().is_err());
}

#[test]
fn test_resource_tag_request_validation() {
    let request = ResourceTagRequest {
        name: "test-tag".to_string(),
    };

    assert!(request.validate().is_ok());
}

#[test]
fn test_resource_tag_request_validation_bounds() {
    let request = ResourceTagRequest {
        name: "".to_string(), // Min 1 char
    };
    assert!(request.validate().is_err());

    let request = ResourceTagRequest {
        name: "a".repeat(51), // Max 50 chars
    };
    assert!(request.validate().is_err());
}

#[test]
fn test_resource_list_params_defaults() {
    let params = ResourceListParams::default();
    assert_eq!(params.category_id, None);
    assert_eq!(params.page, None);
    assert_eq!(params.per_page, None);
    assert_eq!(params.sort, None);
    assert_eq!(params.search, None);
}

#[test]
fn test_resource_category_list_params_defaults() {
    let params = ResourceCategoryListParams::default();
    assert_eq!(params.include_inactive, None);
}

#[test]
fn test_pagination_params_defaults() {
    let params = PaginationParams::default();
    assert_eq!(params.page(), 1);
    assert_eq!(params.per_page(), 20);
    assert_eq!(params.offset(), 0);
}

#[test]
fn test_pagination_params_custom() {
    let params = PaginationParams {
        page: Some(3),
        per_page: Some(50),
        ..Default::default()
    };
    assert_eq!(params.page(), 3);
    assert_eq!(params.per_page(), 50);
    assert_eq!(params.offset(), 100); // (3-1) * 50 = 100
}

#[test]
fn test_pagination_params_clamp() {
    let params = PaginationParams {
        page: Some(0), // Should clamp to 1
        per_page: Some(200), // Should clamp to 100
        ..Default::default()
    };
    assert_eq!(params.page(), 1);
    assert_eq!(params.per_page(), 100);
}

#[test]
fn test_resource_category_serialization() {
    let now = Utc::now();
    let category = ResourceCategory {
        id: Uuid::new_v4(),
        category_id: Uuid::new_v4(),
        name: "Test Category".to_string(),
        slug: "test-category".to_string(),
        description: Some("Description".to_string()),
        icon: Some("package".to_string()),
        color: Some("#10B981".to_string()),
        sort_order: 10,
        resource_count: 5,
        is_active: true,
        created_at: now,
        updated_at: now,
    };

    let json = serde_json::to_value(&category).unwrap();
    assert_eq!(json["name"], "Test Category");
    assert_eq!(json["slug"], "test-category");
    assert_eq!(json["resource_count"], 5);
    assert_eq!(json["is_active"], true);
}

#[test]
fn test_resource_serialization() {
    let now = Utc::now();
    let resource = Resource {
        id: Uuid::new_v4(),
        category_id: Uuid::new_v4(),
        author_id: Uuid::new_v4(),
        title: "Test Resource".to_string(),
        slug: "test-resource".to_string(),
        description: "Description".to_string(),
        external_url: "https://example.com".to_string(),
        version: Some("1.0.0".to_string()),
        version_string: Some("1.0.0".to_string()),
        download_count: 100,
        view_count: 500,
        rating: 4.5,
        review_count: 10,
        is_featured: true,
        is_active: true,
        category_color: Some("#10B981".to_string()),
        created_at: now,
        updated_at: now,
    };

    let json = serde_json::to_value(&resource).unwrap();
    assert_eq!(json["title"], "Test Resource");
    assert_eq!(json["external_url"], "https://example.com");
    assert_eq!(json["download_count"], 100);
    assert_eq!(json["rating"], 4.5);
    assert_eq!(json["is_featured"], true);
}

#[test]
fn test_resource_version_serialization() {
    let now = Utc::now();
    let version = ResourceVersion {
        id: Uuid::new_v4(),
        resource_id: Uuid::new_v4(),
        version_string: "1.0.0".to_string(),
        changelog: Some("Initial release".to_string()),
        file_url: Some("https://example.com/v1.0.0.zip".to_string()),
        file_size: Some(1024000),
        is_default: true,
        created_at: now,
        updated_at: now,
    };

    let json = serde_json::to_value(&version).unwrap();
    assert_eq!(json["version_string"], "1.0.0");
    assert_eq!(json["changelog"], "Initial release");
    assert_eq!(json["file_size"], 1024000);
    assert_eq!(json["is_default"], true);
}

#[test]
fn test_resource_review_serialization() {
    let now = Utc::now();
    let review = ResourceReview {
        id: Uuid::new_v4(),
        resource_id: Uuid::new_v4(),
        author_id: Uuid::new_v4(),
        rating: 5,
        title: "Excellent!".to_string(),
        content: "Great resource".to_string(),
        is_approved: true,
        created_at: now,
        updated_at: now,
        author_username: "testuser".to_string(),
        author_avatar_url: Some("https://example.com/avatar.png".to_string()),
        author_display_name: Some("Test User".to_string()),
    };

    let json = serde_json::to_value(&review).unwrap();
    assert_eq!(json["rating"], 5);
    assert_eq!(json["title"], "Excellent!");
    assert_eq!(json["is_approved"], true);
    assert_eq!(json["author_username"], "testuser");
}

#[test]
fn test_resource_tag_serialization() {
    let tag = ResourceTag {
        id: Uuid::new_v4(),
        resource_id: Uuid::new_v4(),
        name: "test-tag".to_string(),
        slug: "test-tag".to_string(),
    };

    let json = serde_json::to_value(&tag).unwrap();
    assert_eq!(json["name"], "test-tag");
    assert_eq!(json["slug"], "test-tag");
}

#[test]
fn test_resource_with_details_structure() {
    let now = Utc::now();
    let resource = Resource {
        id: Uuid::new_v4(),
        category_id: Uuid::new_v4(),
        author_id: Uuid::new_v4(),
        title: "Test".to_string(),
        slug: "test".to_string(),
        description: "Desc".to_string(),
        external_url: "https://example.com".to_string(),
        version: None,
        version_string: None,
        download_count: 0,
        view_count: 0,
        rating: 0.0,
        review_count: 0,
        is_featured: false,
        is_active: true,
        category_color: None,
        created_at: now,
        updated_at: now,
    };

    let with_details = ResourceWithDetails {
        resource,
        category_name: "Category".to_string(),
        category_slug: "category".to_string(),
        author_username: "author".to_string(),
        author_display_name: Some("Author Name".to_string()),
        author_avatar_url: Some("https://example.com/avatar.png".to_string()),
        author_role: UserRole::User,
        last_activity_at: Some(now),
        tags: vec![],
        versions: vec![],
        reviews: vec![],
    };

    let json = serde_json::to_value(&with_details).unwrap();
    assert_eq!(json["title"], "Test");
    assert_eq!(json["category_name"], "Category");
    assert_eq!(json["author_username"], "author");
    assert_eq!(json["author_role"], "user");
    assert!(json["tags"].is_array());
    assert!(json["versions"].is_array());
    assert!(json["reviews"].is_array());
}
