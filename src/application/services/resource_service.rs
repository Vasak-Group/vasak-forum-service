use crate::domain::models::*;
use crate::infrastructure::cache::MemoryCache;
use crate::infrastructure::database::repositories::{
    ResourceCategoryRepository, ResourceRepository, ResourceReviewRepository,
    ResourceTagRepository, ResourceVersionRepository,
};
use anyhow::{anyhow, Result};
use chrono::Utc;
use sqlx::PgPool;
use std::sync::Arc;
use uuid::Uuid;

pub struct ResourceCategoryService {
    repo: ResourceCategoryRepository,
    _cache: Arc<MemoryCache>,
}

impl ResourceCategoryService {
    pub fn new(pool: PgPool, cache: Arc<MemoryCache>) -> Self {
        Self {
            repo: ResourceCategoryRepository::new(pool),
            _cache: cache,
        }
    }

    pub async fn create(
        &self,
        category_id: Uuid,
        req: CreateResourceCategoryRequest,
        _actor_id: Uuid,
        actor_role: UserRole,
    ) -> Result<ResourceCategory> {
        if !matches!(actor_role, UserRole::Admin | UserRole::Moderator) {
            return Err(anyhow!("Insufficient permissions"));
        }

        if self
            .repo
            .find_by_slug(category_id, &req.slug)
            .await?
            .is_some()
        {
            return Err(anyhow!("Slug already exists in this category"));
        }

        let now = Utc::now();
        let category = ResourceCategory {
            id: Uuid::new_v4(),
            category_id,
            name: req.name,
            slug: req.slug,
            description: req.description,
            icon: req.icon,
            color: req.color,
            sort_order: req.sort_order.unwrap_or(0),
            resource_count: 0,
            is_active: true,
            created_at: now,
            updated_at: now,
        };

        self.repo.create(&category).await
    }

    pub async fn list(
        &self,
        category_id: Uuid,
        include_inactive: bool,
    ) -> Result<Vec<ResourceCategory>> {
        self.repo
            .list_by_category(category_id, include_inactive)
            .await
    }

    pub async fn list_with_stats(
        &self,
        category_id: Uuid,
        include_inactive: bool,
    ) -> Result<Vec<ResourceCategoryWithStats>> {
        self.repo
            .list_by_category_with_stats(category_id, include_inactive)
            .await
    }

    pub async fn get(&self, id: Uuid) -> Result<Option<ResourceCategory>> {
        self.repo.find_by_id(id).await
    }

    pub async fn get_by_slug(
        &self,
        category_id: Uuid,
        slug: &str,
    ) -> Result<Option<ResourceCategory>> {
        self.repo.find_by_slug(category_id, slug).await
    }

    pub async fn update(
        &self,
        id: Uuid,
        req: UpdateResourceCategoryRequest,
        _actor_id: Uuid,
        actor_role: UserRole,
    ) -> Result<ResourceCategory> {
        if !matches!(actor_role, UserRole::Admin | UserRole::Moderator) {
            return Err(anyhow!("Insufficient permissions"));
        }
        self.repo.update(id, &req).await
    }

    pub async fn delete(&self, id: Uuid, _actor_id: Uuid, actor_role: UserRole) -> Result<()> {
        if !matches!(actor_role, UserRole::Admin) {
            return Err(anyhow!("Insufficient permissions"));
        }
        self.repo.delete(id).await
    }
}

pub struct ResourceService {
    resource_repo: ResourceRepository,
    category_repo: ResourceCategoryRepository,
    version_repo: ResourceVersionRepository,
    review_repo: ResourceReviewRepository,
    tag_repo: ResourceTagRepository,
}

impl ResourceService {
    pub fn new(pool: PgPool) -> Self {
        Self {
            resource_repo: ResourceRepository::new(pool.clone()),
            category_repo: ResourceCategoryRepository::new(pool.clone()),
            version_repo: ResourceVersionRepository::new(pool.clone()),
            review_repo: ResourceReviewRepository::new(pool.clone()),
            tag_repo: ResourceTagRepository::new(pool),
        }
    }

    // Category methods
    pub async fn create_category(
        &self,
        category_id: Uuid,
        req: CreateResourceCategoryRequest,
        _actor_id: Uuid,
        actor_role: UserRole,
    ) -> Result<ResourceCategory> {
        if !matches!(actor_role, UserRole::Admin | UserRole::Moderator) {
            return Err(anyhow!("Insufficient permissions"));
        }

        let slug = if req.slug.trim().is_empty() {
            slugify(&req.name)
        } else {
            slugify(&req.slug)
        };

        if self
            .category_repo
            .find_by_slug(category_id, &slug)
            .await?
            .is_some()
        {
            return Err(anyhow!("Slug already exists in this category"));
        }

        let now = Utc::now();
        let category = ResourceCategory {
            id: Uuid::new_v4(),
            category_id,
            name: req.name.trim().to_string(),
            slug,
            description: req.description,
            icon: req.icon,
            color: req.color,
            sort_order: req.sort_order.unwrap_or(0),
            resource_count: 0,
            is_active: true,
            created_at: now,
            updated_at: now,
        };

        self.category_repo.create(&category).await
    }

    pub async fn list_categories(&self, include_inactive: bool) -> Result<Vec<ResourceCategory>> {
        self.category_repo.list_all(include_inactive).await
    }

    pub async fn get_category(&self, id: Uuid) -> Result<Option<ResourceCategory>> {
        self.category_repo.find_by_id(id).await
    }

    pub async fn update_category(
        &self,
        id: Uuid,
        req: UpdateResourceCategoryRequest,
        _actor_id: Uuid,
        actor_role: UserRole,
    ) -> Result<ResourceCategory> {
        if !matches!(actor_role, UserRole::Admin | UserRole::Moderator) {
            return Err(anyhow!("Insufficient permissions"));
        }

        self.category_repo
            .find_by_id(id)
            .await?
            .ok_or_else(|| anyhow!("Resource category not found"))?;

        self.category_repo.update(id, &req).await
    }

    pub async fn delete_category(
        &self,
        id: Uuid,
        _actor_id: Uuid,
        actor_role: UserRole,
    ) -> Result<()> {
        if !matches!(actor_role, UserRole::Admin) {
            return Err(anyhow!("Insufficient permissions"));
        }
        self.category_repo.delete(id).await
    }

    // Resource methods
    pub async fn create(
        &self,
        req: CreateResourceRequest,
        author_id: Uuid,
    ) -> Result<ResourceWithDetails> {
        let category = self
            .category_repo
            .find_by_id(req.category_id)
            .await?
            .ok_or_else(|| anyhow!("Resource category not found"))?;

        let raw_slug = if req.slug.trim().is_empty() {
            slugify(&req.title)
        } else {
            slugify(&req.slug)
        };
        if raw_slug.is_empty() {
            return Err(anyhow!("Invalid resource slug"));
        }

        if self
            .resource_repo
            .find_by_slug(&category.slug, &raw_slug)
            .await?
            .is_some()
        {
            return Err(anyhow!("Slug already exists in this category"));
        }

        let now = Utc::now();
        let version_str = req
            .version
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);

        let resource = Resource {
            id: Uuid::new_v4(),
            category_id: req.category_id,
            author_id,
            title: req.title.trim().to_string(),
            slug: raw_slug,
            description: req.description.trim().to_string(),
            external_url: req.external_url.trim().to_string(),
            version: version_str.clone(),
            version_string: version_str.clone(),
            download_count: 0,
            view_count: 0,
            rating: 0.0,
            review_count: 0,
            is_featured: false,
            is_active: true,
            category_color: category.color.clone(),
            created_at: now,
            updated_at: now,
        };

        let created = self.resource_repo.create(&resource).await?;

        // Add tags if provided
        if let Some(tags) = req.tags {
            self.tag_repo
                .replace_for_resource(created.id, &tags)
                .await?;
        }

        // Add initial version if provided
        if let Some(version) = version_str {
            let version_obj = ResourceVersion {
                id: Uuid::new_v4(),
                resource_id: created.id,
                version_string: version,
                changelog: Some("Lanzamiento inicial".to_string()),
                file_url: Some(created.external_url.clone()),
                file_size: None,
                is_default: true,
                created_at: now,
                updated_at: now,
            };
            self.version_repo.create(&version_obj).await?;
        }

        self.resource_repo
            .find_by_id(created.id)
            .await?
            .ok_or_else(|| anyhow!("Created resource not found"))
    }

    pub async fn list(
        &self,
        category_id: Option<Uuid>,
        _forum_id: Option<Uuid>,
        pagination: &PaginationParams,
        sort: Option<&str>,
        search: Option<String>,
    ) -> Result<PaginatedResponse<ResourceWithDetails>> {
        self.resource_repo
            .list(category_id, pagination, sort, search)
            .await
    }

    pub async fn search(
        &self,
        query: &str,
        category_id: Option<Uuid>,
        author_id: Option<Uuid>,
        sort: Option<SearchSort>,
        sort_dir: Option<SortDirection>,
        pagination: &PaginationParams,
    ) -> Result<PaginatedResponse<ResourceWithDetails>> {
        self.resource_repo
            .search(
                query,
                category_id,
                author_id,
                None,
                None,
                None,
                None,
                None,
                sort,
                sort_dir,
                pagination,
            )
            .await
    }

    pub async fn get(&self, id: Uuid) -> Result<Option<ResourceWithDetails>> {
        self.resource_repo.find_by_id(id).await
    }

    pub async fn get_by_slug(
        &self,
        category_slug: &str,
        resource_slug: &str,
        increment_views: bool,
    ) -> Result<Option<ResourceWithDetails>> {
        let resource = self
            .resource_repo
            .find_by_slug(category_slug, resource_slug)
            .await?;

        if let Some(ref res) = resource {
            if increment_views {
                let _ = self.resource_repo.increment_view_count(res.resource.id).await;
                return self.resource_repo.find_by_id(res.resource.id).await;
            }
        }

        Ok(resource)
    }

    pub async fn track_download(&self, id: Uuid) -> Result<Option<ResourceWithDetails>> {
        self.resource_repo.increment_download_count(id).await
    }

    pub async fn update(
        &self,
        id: Uuid,
        req: UpdateResourceRequest,
        actor_id: Uuid,
        actor_role: UserRole,
    ) -> Result<ResourceWithDetails> {
        let resource = self
            .resource_repo
            .find_by_id(id)
            .await?
            .ok_or_else(|| anyhow!("Resource not found"))?;

        if !matches!(actor_role, UserRole::Admin | UserRole::Moderator)
            && resource.resource.author_id != actor_id
        {
            return Err(anyhow!("Insufficient permissions"));
        }

        // Only moderators/admins can toggle featured status
        let mut sanitized = req;
        if sanitized.is_featured.is_some()
            && !matches!(actor_role, UserRole::Admin | UserRole::Moderator)
        {
            sanitized.is_featured = None;
        }

        if let Some(ref tags) = sanitized.tags {
            self.tag_repo.replace_for_resource(id, tags).await?;
        }

        self.resource_repo.update(id, &sanitized).await
    }

    pub async fn delete(&self, id: Uuid, actor_id: Uuid, actor_role: UserRole) -> Result<()> {
        let resource = self
            .resource_repo
            .find_by_id(id)
            .await?
            .ok_or_else(|| anyhow!("Resource not found"))?;

        if !matches!(actor_role, UserRole::Admin | UserRole::Moderator)
            && resource.resource.author_id != actor_id
        {
            return Err(anyhow!("Insufficient permissions"));
        }

        self.resource_repo.delete(id).await
    }

    // Versions
    pub async fn list_versions(&self, resource_id: Uuid) -> Result<Vec<ResourceVersion>> {
        self.version_repo.find_by_resource_id(resource_id).await
    }

    pub async fn add_version(
        &self,
        resource_id: Uuid,
        req: ResourceVersionRequest,
        actor_id: Uuid,
        actor_role: UserRole,
    ) -> Result<ResourceVersion> {
        let resource = self
            .resource_repo
            .find_by_id(resource_id)
            .await?
            .ok_or_else(|| anyhow!("Resource not found"))?;

        if !matches!(actor_role, UserRole::Admin | UserRole::Moderator)
            && resource.resource.author_id != actor_id
        {
            return Err(anyhow!("Insufficient permissions"));
        }

        let is_default = req.is_default.unwrap_or(true);
        if is_default {
            self.version_repo.unset_default_versions(resource_id).await?;
        }

        let now = Utc::now();
        let version = ResourceVersion {
            id: Uuid::new_v4(),
            resource_id,
            version_string: req.version_string.trim().to_string(),
            changelog: req.changelog,
            file_url: req.file_url,
            file_size: req.file_size,
            is_default,
            created_at: now,
            updated_at: now,
        };

        let created = self.version_repo.create(&version).await?;

        // Keep resource's current version string in sync when adding default version
        if is_default {
            let update_req = UpdateResourceRequest {
                title: None,
                description: None,
                external_url: None,
                version: Some(created.version_string.clone()),
                prefix_id: None,
                is_pinned: None,
                is_locked: None,
                is_featured: None,
                is_active: None,
                tags: None,
            };
            let _ = self.resource_repo.update(resource_id, &update_req).await;
        }

        Ok(created)
    }

    pub async fn update_version(
        &self,
        resource_id: Uuid,
        version_id: Uuid,
        req: ResourceVersionRequest,
        actor_id: Uuid,
        actor_role: UserRole,
    ) -> Result<ResourceVersion> {
        let resource = self
            .resource_repo
            .find_by_id(resource_id)
            .await?
            .ok_or_else(|| anyhow!("Resource not found"))?;

        if !matches!(actor_role, UserRole::Admin | UserRole::Moderator)
            && resource.resource.author_id != actor_id
        {
            return Err(anyhow!("Insufficient permissions"));
        }

        let existing = self
            .version_repo
            .find_by_id(version_id)
            .await?
            .ok_or_else(|| anyhow!("Version not found"))?;
        if existing.resource_id != resource_id {
            return Err(anyhow!("Version not found"));
        }

        if req.is_default.unwrap_or(false) {
            self.version_repo.unset_default_versions(resource_id).await?;
        }

        self.version_repo.update(version_id, &req).await
    }

    pub async fn delete_version(
        &self,
        resource_id: Uuid,
        version_id: Uuid,
        actor_id: Uuid,
        actor_role: UserRole,
    ) -> Result<()> {
        let resource = self
            .resource_repo
            .find_by_id(resource_id)
            .await?
            .ok_or_else(|| anyhow!("Resource not found"))?;

        if !matches!(actor_role, UserRole::Admin | UserRole::Moderator)
            && resource.resource.author_id != actor_id
        {
            return Err(anyhow!("Insufficient permissions"));
        }

        let existing = self
            .version_repo
            .find_by_id(version_id)
            .await?
            .ok_or_else(|| anyhow!("Version not found"))?;
        if existing.resource_id != resource_id {
            return Err(anyhow!("Version not found"));
        }

        self.version_repo.delete(version_id).await
    }

    // Reviews
    pub async fn list_reviews(&self, resource_id: Uuid) -> Result<Vec<ResourceReview>> {
        self.review_repo.list_by_resource(resource_id).await
    }

    pub async fn add_review(
        &self,
        resource_id: Uuid,
        req: ResourceReviewRequest,
        author_id: Uuid,
    ) -> Result<ResourceReview> {
        let _resource = self
            .resource_repo
            .find_by_id(resource_id)
            .await?
            .ok_or_else(|| anyhow!("Resource not found"))?;

        if self
            .review_repo
            .find_by_resource_and_author(resource_id, author_id)
            .await?
            .is_some()
        {
            return Err(anyhow!("You have already reviewed this resource"));
        }

        let now = Utc::now();
        let review = ResourceReview {
            id: Uuid::new_v4(),
            resource_id,
            author_id,
            rating: req.rating,
            title: req.title.trim().to_string(),
            content: req.content.trim().to_string(),
            is_approved: true,
            created_at: now,
            updated_at: now,
            author_username: String::new(),
            author_avatar_url: None,
            author_display_name: None,
        };

        self.review_repo.create(&review).await
    }

    pub async fn update_review(
        &self,
        resource_id: Uuid,
        review_id: Uuid,
        req: ResourceReviewRequest,
        actor_id: Uuid,
        actor_role: UserRole,
    ) -> Result<ResourceReview> {
        let review = self
            .review_repo
            .find_by_id(review_id)
            .await?
            .ok_or_else(|| anyhow!("Review not found"))?;

        if review.resource_id != resource_id {
            return Err(anyhow!("Review not found"));
        }

        if review.author_id != actor_id
            && !matches!(actor_role, UserRole::Admin | UserRole::Moderator)
        {
            return Err(anyhow!("Insufficient permissions"));
        }

        self.review_repo.update(review_id, &req).await
    }

    pub async fn delete_review(
        &self,
        resource_id: Uuid,
        review_id: Uuid,
        actor_id: Uuid,
        actor_role: UserRole,
    ) -> Result<()> {
        let review = self
            .review_repo
            .find_by_id(review_id)
            .await?
            .ok_or_else(|| anyhow!("Review not found"))?;

        if review.resource_id != resource_id {
            return Err(anyhow!("Review not found"));
        }

        if review.author_id != actor_id
            && !matches!(actor_role, UserRole::Admin | UserRole::Moderator)
        {
            return Err(anyhow!("Insufficient permissions"));
        }

        self.review_repo.delete(review_id).await
    }

    // Tags
    pub async fn list_tags(&self, resource_id: Uuid) -> Result<Vec<ResourceTag>> {
        self.tag_repo.list_by_resource(resource_id).await
    }

    pub async fn add_tag(
        &self,
        resource_id: Uuid,
        req: ResourceTagRequest,
        actor_id: Uuid,
        actor_role: UserRole,
    ) -> Result<ResourceTag> {
        let resource = self
            .resource_repo
            .find_by_id(resource_id)
            .await?
            .ok_or_else(|| anyhow!("Resource not found"))?;

        if !matches!(actor_role, UserRole::Admin | UserRole::Moderator)
            && resource.resource.author_id != actor_id
        {
            return Err(anyhow!("Insufficient permissions"));
        }

        let name = req.name.trim().to_string();
        let tag = ResourceTag {
            id: Uuid::new_v4(),
            resource_id,
            slug: slugify(&name),
            name,
        };

        self.tag_repo.create(&tag).await
    }

    pub async fn remove_tag(
        &self,
        resource_id: Uuid,
        tag_id: Uuid,
        actor_id: Uuid,
        actor_role: UserRole,
    ) -> Result<()> {
        let resource = self
            .resource_repo
            .find_by_id(resource_id)
            .await?
            .ok_or_else(|| anyhow!("Resource not found"))?;

        if !matches!(actor_role, UserRole::Admin | UserRole::Moderator)
            && resource.resource.author_id != actor_id
        {
            return Err(anyhow!("Insufficient permissions"));
        }

        let tag = self
            .tag_repo
            .find_by_id(tag_id)
            .await?
            .ok_or_else(|| anyhow!("Tag not found"))?;
        if tag.resource_id != resource_id {
            return Err(anyhow!("Tag not found"));
        }

        self.tag_repo.delete(tag_id).await
    }
}

fn slugify(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'ä' | 'â' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            'ñ' => 'n',
            c if c.is_ascii_alphanumeric() => c,
            _ => '-',
        })
        .collect::<String>()
        .split('-')
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}
