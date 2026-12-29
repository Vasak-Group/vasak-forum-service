use vasak_forum_service::{
    application::handlers::AppState,
    application::services::{ResourceService, UserService, CategoryService, ForumService, ThreadService, PostService, ReportService, ReactionService, NotificationService, WatchService},
    infrastructure::database::{create_pool, DatabaseConfig},
    infrastructure::auth::{AuthService, JwtConfig},
    domain::models::{User, Category, Forum, ResourceCategory, UserRole},
};
use axum::{
    body::Body,
    http::{Request, StatusCode},
    Router,
};
use serde_json::json;
use sqlx::PgPool;
use std::sync::Arc;
use uuid::Uuid;

pub struct TestContext {
    pub pool: PgPool,
    pub app: Router,
    pub auth_service: Arc<AuthService>,
    pub user_service: Arc<UserService>,
    pub category_service: Arc<CategoryService>,
    pub forum_service: Arc<ForumService>,
    pub resource_service: Arc<ResourceService>,
    pub thread_service: Arc<ThreadService>,
    pub post_service: Arc<PostService>,
    pub report_service: Arc<ReportService>,
    pub admin_token: String,
    pub user_token: String,
    pub admin_id: Uuid,
    pub user_id: Uuid,
    pub category_id: Uuid,
    pub forum_id: Uuid,
    pub resource_category_id: Uuid,
}

impl TestContext {
    pub async fn new() -> Self {
        // Use test database URL from env or default
        let database_url = std::env::var("TEST_DATABASE_URL")
            .unwrap_or_else(|_| "postgres://postgres:postgres@localhost:5432/vasak_forum_test".to_string());

        let config = DatabaseConfig {
            url: database_url.clone(),
            max_connections: 5,
            min_connections: 1,
            acquire_timeout: 30,
            idle_timeout: 600,
            max_lifetime: 1800,
        };

        let pool = create_pool(&config).await.expect("Failed to create pool");

        // Run migrations
        sqlx::migrate!("./migrations").run(&pool).await.expect("Failed to run migrations");

        let jwt_config = JwtConfig {
            secret: "test-secret-key-for-testing-only-32-chars-minimum-length".to_string(),
            access_token_ttl: 3600,
            refresh_token_ttl: 86400,
            issuer: "vasak-test".to_string(),
        };

        let auth_service = Arc::new(AuthService::new(jwt_config.clone()));
        let user_service = Arc::new(UserService::new(pool.clone(), auth_service.clone()));
        let category_service = Arc::new(CategoryService::new(pool.clone()));
        let forum_service = Arc::new(ForumService::new(pool.clone()));
        let thread_service = Arc::new(ThreadService::new(pool.clone()));
        let post_service = Arc::new(PostService::new(pool.clone()));
        let resource_service = Arc::new(ResourceService::new(pool.clone()));
        let report_service = Arc::new(ReportService::new(pool.clone()));

        // Create test users
        let admin_id = Uuid::new_v4();
        let user_id = Uuid::new_v4();

        // Create admin user
        let admin_user = User {
            id: admin_id,
            email: "admin@test.com".to_string(),
            username: "admin_test".to_string(),
            password_hash: "$argon2id$v=19$m=19456,t=2,p=1$test$test".to_string(),
            display_name: Some("Admin Test".to_string()),
            avatar_url: None,
            role: UserRole::Admin,
            is_email_verified: true,
            is_active: true,
            created_at: chrono::Utc::now(),
            updated_at: chrono::Utc::now(),
            last_login_at: None,
            email_verification_token: None,
            password_reset_token: None,
            password_reset_expires: None,
        };
        user_service.create(&admin_user).await.expect("Failed to create admin user");

        // Create regular user
        let user = User {
            id: user_id,
            email: "user@test.com".to_string(),
            username: "user_test".to_string(),
            password_hash: "$argon2id$v=19$m=19456,t=2,p=1$test$test".to_string(),
            display_name: Some("User Test".to_string()),
            avatar_url: None,
            role: UserRole::Member,
            is_email_verified: true,
            is_active: true,
            created_at: chrono::Utc::now(),
            updated_at: chrono::Utc::now(),
            last_login_at: None,
            email_verification_token: None,
            password_reset_token: None,
            password_reset_expires: None,
        };
        user_service.create(&user).await.expect("Failed to create user");

        // Generate tokens
        let admin_token = auth_service.create_access_token(admin_id, UserRole::Admin).unwrap();
        let user_token = auth_service.create_access_token(user_id, UserRole::Member).unwrap();

        // Create test category
        let category_id = Uuid::new_v4();
        let category = Category {
            id: category_id,
            name: "Test Category".to_string(),
            slug: "test-category".to_string(),
            description: Some("Test category description".to_string()),
            icon: Some("folder".to_string()),
            color: Some("#6366F1".to_string()),
            sort_order: 0,
            thread_count: 0,
            post_count: 0,
            is_active: true,
            created_at: chrono::Utc::now(),
            updated_at: chrono::Utc::now(),
        };
        category_service.create(&category).await.expect("Failed to create category");

        // Create test forum
        let forum_id = Uuid::new_v4();
        let forum = Forum {
            id: forum_id,
            category_id,
            name: "Test Forum".to_string(),
            slug: "test-forum".to_string(),
            description: Some("Test forum description".to_string()),
            icon: Some("message-square".to_string()),
            color: Some("#6366F1".to_string()),
            sort_order: 0,
            thread_count: 0,
            post_count: 0,
            is_active: true,
            created_at: chrono::Utc::now(),
            updated_at: chrono::Utc::now(),
        };
        forum_service.create(&forum).await.expect("Failed to create forum");

        // Create resource category (linked to forum category)
        let resource_category_id = Uuid::new_v4();
        let resource_category = ResourceCategory {
            id: resource_category_id,
            category_id,
            name: "Test Resources".to_string(),
            slug: "test-resources".to_string(),
            description: Some("Test resource category".to_string()),
            icon: Some("package".to_string()),
            color: Some("#10B981".to_string()),
            sort_order: 0,
            resource_count: 0,
            is_active: true,
            created_at: chrono::Utc::now(),
            updated_at: chrono::Utc::now(),
        };
        resource_service.category_repo.create(&resource_category).await.expect("Failed to create resource category");

        // Build app router
        let app_state = AppState {
            user_service: user_service.clone(),
            category_service: category_service.clone(),
            forum_service: forum_service.clone(),
            resource_service: resource_service.clone(),
            thread_service: thread_service.clone(),
            post_service: post_service.clone(),
            report_service: report_service.clone(),
            reaction_service: Arc::new(ReactionService::new(pool.clone(), None)),
            notification_service: Arc::new(NotificationService::new(pool.clone())),
            watch_service: Arc::new(WatchService::new(pool.clone())),
        };

        let app = vasak_forum_service::presentation::routes::create_router(app_state, auth_service.clone());

        Self {
            pool,
            app,
            auth_service,
            user_service,
            category_service,
            forum_service,
            resource_service,
            thread_service,
            post_service,
            report_service,
            admin_token,
            user_token,
            admin_id,
            user_id,
            category_id,
            forum_id,
            resource_category_id,
        }
    }

    pub async fn cleanup(&self) {
        // Clean up test data
        sqlx::query("DELETE FROM resource_tags WHERE resource_id IN (SELECT id FROM resources WHERE author_id = $1)")
            .bind(self.user_id)
            .execute(&self.pool)
            .await.ok();
        sqlx::query("DELETE FROM resource_reviews WHERE resource_id IN (SELECT id FROM resources WHERE author_id = $1)")
            .bind(self.user_id)
            .execute(&self.pool)
            .await.ok();
        sqlx::query("DELETE FROM resource_versions WHERE resource_id IN (SELECT id FROM resources WHERE author_id = $1)")
            .bind(self.user_id)
            .execute(&self.pool)
            .await.ok();
        sqlx::query("DELETE FROM resources WHERE author_id = $1")
            .bind(self.user_id)
            .execute(&self.pool)
            .await.ok();
        sqlx::query("DELETE FROM resource_categories WHERE id = $1")
            .bind(self.resource_category_id)
            .execute(&self.pool)
            .await.ok();
        sqlx::query("DELETE FROM forums WHERE id = $1")
            .bind(self.forum_id)
            .execute(&self.pool)
            .await.ok();
        sqlx::query("DELETE FROM categories WHERE id = $1")
            .bind(self.category_id)
            .execute(&self.pool)
            .await.ok();
        sqlx::query("DELETE FROM users WHERE id IN ($1, $2)")
            .bind(self.admin_id)
            .bind(self.user_id)
            .execute(&self.pool)
            .await.ok();
    }

    pub fn admin_auth_header(&self) -> String {
        format!("Bearer {}", self.admin_token)
    }

    pub fn user_auth_header(&self) -> String {
        format!("Bearer {}", self.user_token)
    }

    pub async fn make_request(&self, method: &str, path: &str, token: Option<&str>, body: Option<serde_json::Value>) -> (StatusCode, serde_json::Value) {
        let mut req = Request::builder()
            .method(method)
            .uri(path)
            .header("Content-Type", "application/json");

        if let Some(t) = token {
            req = req.header("Authorization", t);
        }

        let req = if let Some(b) = body {
            req.body(Body::from(serde_json::to_string(&b).unwrap())).unwrap()
        } else {
            req.body(Body::empty()).unwrap()
        };

        let response = self.app.clone().oneshot(req).await.unwrap();
        let status = response.status();
        let body = axum::body::to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let json: serde_json::Value = serde_json::from_slice(&body).unwrap_or(json!({}));
        (status, json)
    }
}

pub fn create_test_resource_request(category_id: Uuid) -> serde_json::Value {
    json!({
        "title": "Test Resource",
        "slug": "test-resource",
        "description": "This is a test resource description",
        "external_url": "https://example.com/resource",
        "category_id": category_id.to_string(),
        "tags": ["test", "resource"],
        "version": "1.0.0"
    })
}

pub fn create_test_resource_category_request(category_id: Uuid) -> serde_json::Value {
    json!({
        "name": "New Resource Category",
        "slug": "new-resource-category",
        "description": "A new resource category",
        "icon": "package",
        "color": "#10B981",
        "sort_order": 10,
        "category_id": category_id.to_string()
    })
}
