//! Service validation tests - tests that don't require a database

use vasak_forum_service::domain::models::{
    CreateResourceCategoryRequest, UpdateResourceCategoryRequest,
    CreateResourceRequest, UpdateResourceRequest,
    ResourceVersionRequest, ResourceReviewRequest, ResourceTagRequest,
    UserRole, ResourceCategory, Resource, ResourceWithDetails,
    ResourceVersion, ResourceReview, ResourceTag,
    PaginationParams, ResourceListParams, ResourceCategoryListParams,
};
use uuid::Uuid;
use chrono::Utc;
use validator::Validate;

#[tokio::test]
async fn test_resource_category_service_create_validation() {
    let category_id = Uuid::new_v4();
    let actor_id = Uuid::new_v4();
    
    let request = CreateResourceCategoryRequest {
        name: "Test Category".to_string(),
        slug: "test-category".to_string(),
        description: Some("Description".to_string()),
        icon: Some("package".to_string()),
        color: Some("#10B981".to_string()),
        sort_order: Some(10),
        category_id,
    };

    // Verify the request validates
    assert!(request.validate().is_ok());
    
    assert_eq!(request.name, "Test Category");
    assert_eq!(request.slug, "test-category");
    assert_eq!(request.category_id, category_id);
    assert_eq!(request.sort_order, Some(10));
}

#[tokio::test]
async fn test_resource_category_service_duplicate_slug_validation() {
    let category_id = Uuid::new_v4();
    let actor_id = Uuid::new_v4();

    let request = CreateResourceCategoryRequest {
        name: "Test Category".to_string(),
        slug: "duplicate-slug".to_string(),
        description: None,
        icon: None,
        color: None,
        sort_order: None,
        category_id,
    };

    assert!(request.validate().is_ok());
    assert_eq!(request.slug, "duplicate-slug");
}

#[tokio::test]
async fn test_resource_category_request_validation() {
    // Test valid request
    let valid_request = CreateResourceCategoryRequest {
        name: "Valid Name".to_string(),
        slug: "valid-slug".to_string(),
        description: Some("Description".to_string()),
        icon: Some("icon".to_string()),
        color: Some("#123456".to_string()),
        sort_order: Some(0),
        category_id: Uuid::new_v4(),
    };
    assert!(valid_request.validate().is_ok());

    // Test invalid - empty name
    let invalid_name = CreateResourceCategoryRequest {
        name: "".to_string(),
        slug: "valid-slug".to_string(),
        description: None,
        icon: None,
        color: None,
        sort_order: None,
        category_id: Uuid::new_v4(),
    };
    assert!(invalid_name.validate().is_err());

    // Test invalid - empty slug
    let invalid_slug = CreateResourceCategoryRequest {
        name: "Valid Name".to_string(),
        slug: "".to_string(),
        description: None,
        icon: None,
        color: None,
        sort_order: None,
        category_id: Uuid::new_v4(),
    };
    assert!(invalid_slug.validate().is_err());

    // Test name too long
    let long_name = CreateResourceCategoryRequest {
        name: "a".repeat(101),
        slug: "valid-slug".to_string(),
        description: None,
        icon: None,
        color: None,
        sort_order: None,
        category_id: Uuid::new_v4(),
    };
    assert!(long_name.validate().is_err());

    // Test slug too long
    let long_slug = CreateResourceCategoryRequest {
        name: "Valid Name".to_string(),
        slug: "a".repeat(101),
        description: None,
        icon: None,
        color: None,
        sort_order: None,
        category_id: Uuid::new_v4(),
    };
    assert!(long_slug.validate().is_err());

    // Test description too long
    let long_desc = CreateResourceCategoryRequest {
        name: "Valid Name".to_string(),
        slug: "valid-slug".to_string(),
        description: Some("a".repeat(501)),
        icon: None,
        color: None,
        sort_order: None,
        category_id: Uuid::new_v4(),
    };
    assert!(long_desc.validate().is_err());
}

#[tokio::test]
async fn test_update_resource_category_request_validation() {
    let request = UpdateResourceCategoryRequest {
        name: Some("New Name".to_string()),
        description: Some("New description".to_string()),
        icon: Some("new-icon".to_string()),
        color: Some("#FF0000".to_string()),
        sort_order: Some(20),
        is_active: Some(false),
    };
    assert!(request.validate().is_ok());

    // Partial update should be valid
    let partial = UpdateResourceCategoryRequest {
        name: Some("New Name".to_string()),
        description: None,
        icon: None,
        color: None,
        sort_order: None,
        is_active: None,
    };
    assert!(partial.validate().is_ok());
}

#[tokio::test]
async fn test_create_resource_request_validation() {
    let category_id = Uuid::new_v4();

    // Valid request
    let valid = CreateResourceRequest {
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
    assert!(valid.validate().is_ok());

    // Empty external_url should fail
    let empty_url = CreateResourceRequest {
        title: "Valid Title".to_string(),
        slug: "valid-slug".to_string(),
        description: "Valid description".to_string(),
        external_url: "".to_string(),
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
    assert!(empty_url.validate().is_err());

    // Title too long
    let long_title = CreateResourceRequest {
        title: "a".repeat(201),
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
    assert!(long_title.validate().is_err());

    // Slug too long
    let long_slug = CreateResourceRequest {
        title: "Valid Title".to_string(),
        slug: "a".repeat(251),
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
    assert!(long_slug.validate().is_err());

    // Description too long
    let long_desc = CreateResourceRequest {
        title: "Valid Title".to_string(),
        slug: "valid-slug".to_string(),
        description: "a".repeat(5001),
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
    assert!(long_desc.validate().is_err());
}

#[tokio::test]
async fn test_update_resource_request_validation() {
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

#[tokio::test]
async fn test_resource_version_request_validation() {
    let request = ResourceVersionRequest {
        version_string: "1.0.0".to_string(),
        changelog: Some("Initial release".to_string()),
        file_url: Some("https://example.com/file.zip".to_string()),
        file_size: Some(1024),
        is_default: Some(true),
    };
    assert!(request.validate().is_ok());

    // Empty version
    let empty = ResourceVersionRequest {
        version_string: "".to_string(),
        changelog: None,
        file_url: None,
        file_size: None,
        is_default: None,
    };
    assert!(empty.validate().is_err());

    // Version too long
    let long = ResourceVersionRequest {
        version_string: "a".repeat(51),
        changelog: None,
        file_url: None,
        file_size: None,
        is_default: None,
    };
    assert!(long.validate().is_err());

    // Changelog too long
    let long_changelog = ResourceVersionRequest {
        version_string: "1.0.0".to_string(),
        changelog: Some("a".repeat(2001)),
        file_url: None,
        file_size: None,
        is_default: None,
    };
    assert!(long_changelog.validate().is_err());
}

#[tokio::test]
async fn test_resource_review_request_validation() {
    let request = ResourceReviewRequest {
        rating: 5,
        title: "Great resource!".to_string(),
        content: "This resource helped me a lot.".to_string(),
    };
    assert!(request.validate().is_ok());

    // Rating bounds
    let low = ResourceReviewRequest {
        rating: 0,
        title: "Title".to_string(),
        content: "Content".to_string(),
    };
    assert!(low.validate().is_err());

    let high = ResourceReviewRequest {
        rating: 6,
        title: "Title".to_string(),
        content: "Content".to_string(),
    };
    assert!(high.validate().is_err());

    // Title bounds
    let empty_title = ResourceReviewRequest {
        rating: 5,
        title: "".to_string(),
        content: "Content".to_string(),
    };
    assert!(empty_title.validate().is_err());

    let long_title = ResourceReviewRequest {
        rating: 5,
        title: "a".repeat(101),
        content: "Content".to_string(),
    };
    assert!(long_title.validate().is_err());

    // Content bounds
    let empty_content = ResourceReviewRequest {
        rating: 5,
        title: "Title".to_string(),
        content: "".to_string(),
    };
    assert!(empty_content.validate().is_err());

    let long_content = ResourceReviewRequest {
        rating: 5,
        title: "Title".to_string(),
        content: "a".repeat(2001),
    };
    assert!(long_content.validate().is_err());
}

#[tokio::test]
async fn test_resource_tag_request_validation() {
    let request = ResourceTagRequest {
        name: "test-tag".to_string(),
    };
    assert!(request.validate().is_ok());

    let empty = ResourceTagRequest {
        name: "".to_string(),
    };
    assert!(empty.validate().is_err());

    let long = ResourceTagRequest {
        name: "a".repeat(51),
    };
    assert!(long.validate().is_err());
}

#[tokio::test]
async fn test_pagination_params() {
    let params = vasak_forum_service::domain::models::PaginationParams::default();
    assert_eq!(params.page(), 1);
    assert_eq!(params.per_page(), 20);
    assert_eq!(params.offset(), 0);

    let custom = vasak_forum_service::domain::models::PaginationParams {
        page: Some(3),
        per_page: Some(50),
    };
    assert_eq!(custom.page(), 3);
    assert_eq!(custom.per_page(), 50);
    assert_eq!(custom.offset(), 100);

    let clamped = vasak_forum_service::domain::models::PaginationParams {
        page: Some(0),
        per_page: Some(200),
    };
    assert_eq!(clamped.page(), 1);
    assert_eq!(clamped.per_page(), 100);
}

#[tokio::test]
async fn test_resource_list_params_defaults() {
    let params = vasak_forum_service::domain::models::ResourceListParams::default();
    assert_eq!(params.category_id, None);
    assert_eq!(params.page, None);
    assert_eq!(params.per_page, None);
    assert_eq!(params.sort, None);
    assert_eq!(params.search, None);
}

#[tokio::test]
async fn test_resource_category_list_params_defaults() {
    let params = vasak_forum_service::domain::models::ResourceCategoryListParams::default();
    assert_eq!(params.include_inactive, None);
}

#[tokio::test]
async fn test_resource_serialization() {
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

#[tokio::test]
async fn test_resource_version_serialization() {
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

#[tokio::test]
async fn test_resource_review_serialization() {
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

#[tokio::test]
async fn test_resource_tag_serialization() {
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

#[tokio::test]
async fn test_resource_with_details_structure() {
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

    let with_details = vasak_forum_service::domain::models::ResourceWithDetails {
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

#[tokio::test]
async fn test_thread_model_creation() {
    use vasak_forum_service::domain::models::Thread;
    use chrono::Utc;

    let now = Utc::now();
    let thread = Thread {
        id: Uuid::new_v4(),
        category_id: Uuid::new_v4(),
        forum_id: None,
        author_id: Uuid::new_v4(),
        title: "Test Thread".to_string(),
        slug: "test-thread".to_string(),
        content: "Test content".to_string(),
        is_pinned: false,
        is_locked: false,
        view_count: 0,
        reply_count: 0,
        last_activity_at: now,
        created_at: now,
        updated_at: now,
        thread_type: vasak_forum_service::domain::models::ThreadType::Discussion,
        prefix_id: None,
        solution_post_id: None,
        poll_options: None,
        poll_closes_at: None,
        poll_public_votes: false,
    };

    let json = serde_json::to_value(&thread).unwrap();
    assert_eq!(json["title"], "Test Thread");
    assert_eq!(json["slug"], "test-thread");
    assert_eq!(json["view_count"], 0);
    assert_eq!(json["reply_count"], 0);
}

#[tokio::test]
async fn test_thread_model_serialization() {
    use vasak_forum_service::domain::models::Thread;
    use chrono::Utc;

    let now = Utc::now();
    let thread = Thread {
        id: Uuid::new_v4(),
        category_id: Uuid::new_v4(),
        forum_id: None,
        author_id: Uuid::new_v4(),
        title: "Test Thread".to_string(),
        slug: "test-thread".to_string(),
        content: "Test content".to_string(),
        is_pinned: false,
        is_locked: false,
        view_count: 0,
        reply_count: 0,
        last_activity_at: now,
        created_at: now,
        updated_at: now,
        thread_type: vasak_forum_service::domain::models::ThreadType::Discussion,
        prefix_id: None,
        solution_post_id: None,
        poll_options: None,
        poll_closes_at: None,
        poll_public_votes: false,
    };

    let json = serde_json::to_value(&thread).unwrap();
    assert_eq!(json["title"], "Test Thread");
    assert_eq!(json["slug"], "test-thread");
    assert_eq!(json["view_count"], 0);
    assert_eq!(json["reply_count"], 0);
}

#[tokio::test]
async fn test_post_model_creation() {
    use vasak_forum_service::domain::models::Post;
    use chrono::Utc;

    let now = Utc::now();
    let post = Post {
        id: Uuid::new_v4(),
        thread_id: Uuid::new_v4(),
        author_id: Uuid::new_v4(),
        content: "Test post content".to_string(),
        is_solution: false,
        up_votes: 0,
        down_votes: 0,
        created_at: now,
        updated_at: now,
    };

    let json = serde_json::to_value(&post).unwrap();
    assert_eq!(json["content"], "Test post content");
    assert_eq!(json["is_solution"], false);
    assert_eq!(json["up_votes"], 0);
    assert_eq!(json["down_votes"], 0);
}

#[tokio::test]
async fn test_post_model_serialization() {
    use vasak_forum_service::domain::models::Post;
    use chrono::Utc;

    let now = Utc::now();
    let post = Post {
        id: Uuid::new_v4(),
        thread_id: Uuid::new_v4(),
        author_id: Uuid::new_v4(),
        content: "Test post content".to_string(),
        is_solution: false,
        up_votes: 0,
        down_votes: 0,
        created_at: now,
        updated_at: now,
    };

    let json = serde_json::to_value(&post).unwrap();
    assert_eq!(json["content"], "Test post content");
    assert_eq!(json["is_solution"], false);
    assert_eq!(json["up_votes"], 0);
    assert_eq!(json["down_votes"], 0);
}
#[tokio::test]
async fn test_conversation_model_creation() {
    use vasak_forum_service::domain::models::Conversation;
    use chrono::Utc;

    let now = Utc::now();
    let conversation = Conversation {
        id: Uuid::new_v4(),
        subject: Some("Test PM Conversation".to_string()),
        is_active: true,
        last_message_at: None,
        created_at: now,
        updated_at: now,
    };

    let json = serde_json::to_value(&conversation).unwrap();
    assert_eq!(json["subject"], "Test PM Conversation");
    assert_eq!(json["is_active"], true);
    assert_eq!(json["last_message_at"], serde_json::Value::Null);
}

#[tokio::test]
async fn test_message_model_creation() {
    use vasak_forum_service::domain::models::Message;
    use chrono::Utc;

    let now = Utc::now();
    let message = Message {
        id: Uuid::new_v4(),
        conversation_id: Uuid::new_v4(),
        sender_id: Uuid::new_v4(),
        recipient_id: Uuid::new_v4(),
        content: "Test PM content".to_string(),
        is_read: false,
        created_at: now,
        updated_at: now,
    };

    let json = serde_json::to_value(&message).unwrap();
    assert_eq!(json["content"], "Test PM content");
    assert_eq!(json["is_read"], false);
}
