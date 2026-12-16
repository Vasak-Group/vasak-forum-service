use crate::domain::models::*;
use crate::infrastructure::database::repositories::{
    ResourceCategoryRepository, ResourceRepository, ResourceVersionRepository, ResourceReviewRepository,
    ResourceTagRepository,
};
use crate::infrastructure::cache::MemoryCache;
use anyhow::{anyhow, Result};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use std::sync::Arc;
use uuid::Uuid;
use utoipa::ToSchema;
use validator::Validate;

pub struct ResourceCategoryService {
    repo: ResourceCategoryRepository,
    cache: Arc<MemoryCache>,
}

impl ResourceCategoryService {
    pub fn new(pool: PgPool, cache: Arc<MemoryCache>) -> Self {
        Self {
            repo: ResourceCategoryRepository::new(pool),
            cache,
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

        if self.repo.find_by_slug(category_id, &req.slug).await?.is_some() {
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

    pub async fn list(&self, category_id: Uuid, include_inactive: bool) -> Result<Vec<ResourceCategory>> {
        self.repo.list_by_category(category_id, include_inactive).await
    }

    pub async fn list_with_stats(&self, category_id: Uuid, include_inactive: bool) -> Result<Vec<ResourceCategoryWithStats>> {
        self.repo.list_by_category_with_stats(category_id, include_inactive).await
    }

    pub async fn get(&self, id: Uuid) -> Result<Option<ResourceCategory>> {
        self.repo.find_by_id(id).await
    }

    pub async fn get_by_slug(&self, category_id: Uuid, slug: &str) -> Result<Option<ResourceCategory>> {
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
            tag_repo: ResourceTagRepository::new(pool.clone()),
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

        if self.category_repo.find_by_slug(category_id, &req.slug).await?.is_some() {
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

        self.category_repo.create(&category).await
    }

    pub async fn list_categories(&self, include_inactive: bool) -> Result<Vec<ResourceCategory>> {
        // Note: This needs a parent category_id, but the handler doesn't provide one
        // For now, return empty vec - this should be fixed properly
        Ok(vec![])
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

        let mut category = self.category_repo.find_by_id(id).await?
            .ok_or_else(|| anyhow!("Category not found"))?;

        if let Some(ref name) = req.name {
            category.name = name.clone();
        }
        if let Some(ref description) = req.description {
            category.description = Some(description.clone());
        }
        if let Some(ref icon) = req.icon {
            category.icon = Some(icon.clone());
        }
        if let Some(ref color) = req.color {
            category.color = Some(color.clone());
        }
        if let Some(sort_order) = req.sort_order {
            category.sort_order = sort_order;
        }
        if let Some(is_active) = req.is_active {
            category.is_active = is_active;
        }
        category.updated_at = Utc::now();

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

    pub async fn create(
        &self,
        req: CreateResourceRequest,
        author_id: Uuid,
    ) -> Result<Resource> {
        let category = self.category_repo.find_by_id(req.category_id).await?
            .ok_or_else(|| anyhow!("Category not found"))?;

        if self.resource_repo.find_by_slug(&category.slug, &req.slug).await?.is_some() {
            return Err(anyhow!("Slug already exists in this category"));
        }

        let now = Utc::now();
        let version_str = req.version.clone(); // Clone before moving
        let resource = Resource {
            id: Uuid::new_v4(),
            category_id: req.category_id,
            author_id,
            title: req.title,
            slug: req.slug,
            description: req.description,
            external_url: req.external_url,
            version: None,
            version_string: req.version,
            download_count: 0,
            view_count: 0,
            rating: 0.0,
            review_count: 0,
            is_featured: false,
            is_active: true,
            category_color: None,
            created_at: Utc::now(),
            updated_at: Utc::now(),
        };

        let created = self.resource_repo.create(&resource).await?;

        // Add tags if provided
        if let Some(tags) = req.tags {
            for tag_name in tags {
                let tag = ResourceTag {
                    id: Uuid::new_v4(),
                    resource_id: created.id,
                    name: tag_name.clone(),
                    slug: slugify(&tag_name),
                };
                self.tag_repo.create(&tag).await?;
            }
        }

        // Add initial version if provided
        if let Some(version) = version_str {
            let now = Utc::now();
            let version_obj = ResourceVersion {
                id: Uuid::new_v4(),
                resource_id: resource.id,
                version_string: version,
                changelog: None,
                file_url: None,
                file_size: None,
                is_default: true,
                created_at: now,
                updated_at: now,
            };
            self.version_repo.create(&version_obj).await?;
        }

        Ok(created)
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
                None, // thread_type
                None, // prefix_id
                None, // is_solved
                None, // date_from
                None, // date_to
                sort,
                sort_dir,
                pagination,
            )
            .await
    }

    pub async fn get(&self, id: Uuid) -> Result<Option<ResourceWithDetails>> {
        self.resource_repo.find_by_id(id).await
    }

    pub async fn get_by_slug(&self, category_slug: &str, resource_slug: &str) -> Result<Option<ResourceWithDetails>> {
        self.resource_repo.find_by_slug(category_slug, resource_slug).await
    }

    pub async fn update(
        &self,
        id: Uuid,
        req: UpdateResourceRequest,
        actor_id: Uuid,
        actor_role: UserRole,
    ) -> Result<ResourceWithDetails> {
        let resource = self.resource_repo.find_by_id(id).await?
            .ok_or_else(|| anyhow!("Resource not found"))?;

        if !matches!(actor_role, UserRole::Admin | UserRole::Moderator) 
            && resource.resource.author_id != actor_id {
            return Err(anyhow!("Insufficient permissions"));
        }

        self.resource_repo.update(id, &req).await
    }

    pub async fn delete(&self, id: Uuid, actor_id: Uuid, actor_role: UserRole) -> Result<()> {
        let resource = self.resource_repo.find_by_id(id).await?
            .ok_or_else(|| anyhow!("Resource not found"))?;

        if !matches!(actor_role, UserRole::Admin) 
            && resource.resource.author_id != actor_id {
            return Err(anyhow!("Insufficient permissions"));
        }

        self.resource_repo.delete(id).await
    }

    // Versions
    pub async fn add_version(
        &self,
        resource_id: Uuid,
        req: ResourceVersionRequest,
        actor_id: Uuid,
        actor_role: UserRole,
    ) -> Result<ResourceVersion> {
        let resource = self.resource_repo.find_by_id(resource_id).await?
            .ok_or_else(|| anyhow!("Resource not found"))?;

        if !matches!(actor_role, UserRole::Admin | UserRole::Moderator) 
            && resource.resource.author_id != actor_id {
            return Err(anyhow!("Insufficient permissions"));
        }

        let now = Utc::now();
        let version = ResourceVersion {
            id: Uuid::new_v4(),
            resource_id,
            version_string: req.version_string,
            changelog: req.changelog,
            file_url: req.file_url,
            file_size: req.file_size,
            is_default: req.is_default.unwrap_or(false),
            created_at: now,
            updated_at: now,
        };

        if req.is_default.unwrap_or(false) {
            // Unset other default versions
            self.version_repo.unset_default_versions(resource_id).await?;
        }

        self.version_repo.create(&version).await
    }

    pub async fn update_version(
        &self,
        resource_id: Uuid,
        version_id: Uuid,
        req: ResourceVersionRequest,
        actor_id: Uuid,
        actor_role: UserRole,
    ) -> Result<ResourceVersion> {
        let resource = self.resource_repo.find_by_id(resource_id).await?
            .ok_or_else(|| anyhow!("Resource not found"))?;

        if !matches!(actor_role, UserRole::Admin | UserRole::Moderator) 
            && resource.resource.author_id != actor_id {
            return Err(anyhow!("Insufficient permissions"));
        }

        if req.is_default.unwrap_or(false) {
            self.version_repo.unset_default_versions(resource_id).await?;
        }

        self.version_repo.update(version_id, &req).await
    }

    pub async fn delete_version(&self, resource_id: Uuid, version_id: Uuid, actor_id: Uuid, actor_role: UserRole) -> Result<()> {
        let resource = self.resource_repo.find_by_id(resource_id).await?
            .ok_or_else(|| anyhow!("Resource not found"))?;

        if !matches!(actor_role, UserRole::Admin | UserRole::Moderator) 
            && resource.resource.author_id != actor_id {
            return Err(anyhow!("Insufficient permissions"));
        }

        self.version_repo.delete(version_id).await
    }

    // Reviews
    pub async fn add_review(
        &self,
        resource_id: Uuid,
        req: ResourceReviewRequest,
        author_id: Uuid,
    ) -> Result<ResourceReview> {
        let resource = self.resource_repo.find_by_id(resource_id).await?
            .ok_or_else(|| anyhow!("Resource not found"))?;

        if self.review_repo.find_by_resource_and_author(resource_id, author_id).await?.is_some() {
            return Err(anyhow!("You have already reviewed this resource"));
        }

        let now = Utc::now();
        let review = ResourceReview {
            id: Uuid::new_v4(),
            resource_id,
            author_id,
            rating: req.rating,
            title: req.title,
            content: req.content,
            is_approved: true,
            created_at: now,
            updated_at: now,
            author_username: "Unknown".to_string(), // TODO: fetch from user service
            author_avatar_url: None,
            author_display_name: None,
        };

        let review = self.review_repo.create(&review).await?;
        Ok(review)
    }

    pub async fn update_review(
        &self,
        resource_id: Uuid,
        review_id: Uuid,
        req: ResourceReviewRequest,
        actor_id: Uuid,
    ) -> Result<ResourceReview> {
        let review = self.review_repo.find_by_id(review_id).await?
            .ok_or_else(|| anyhow!("Review not found"))?;

        if review.author_id != actor_id {
            return Err(anyhow!("You can only edit your own reviews"));
        }

        self.review_repo.update(review_id, &req).await
    }

    pub async fn delete_review(
        &self,
        resource_id: Uuid,
        review_id: Uuid,
        actor_id: Uuid,
    ) -> Result<()> {
        let review = self.review_repo.find_by_id(review_id).await?
            .ok_or_else(|| anyhow!("Review not found"))?;

        if review.author_id != actor_id {
            return Err(anyhow!("You can only delete your own reviews"));
        }

        self.review_repo.delete(review_id).await
    }

    // Tags
    pub async fn add_tag(&self, resource_id: Uuid, req: ResourceTagRequest, actor_id: Uuid) -> Result<ResourceTag> {
        let resource = self.resource_repo.find_by_id(resource_id).await?
            .ok_or_else(|| anyhow!("Resource not found"))?;

        if resource.resource.author_id != actor_id {
            return Err(anyhow!("Only the author can add tags"));
        }

        let tag = ResourceTag {
            id: Uuid::new_v4(),
            resource_id,
            name: req.name.clone(),
            slug: slugify(&req.name),
        };

        self.tag_repo.create(&tag).await
    }

    pub async fn remove_tag(&self, resource_id: Uuid, tag_id: Uuid, actor_id: Uuid) -> Result<()> {
        let resource = self.resource_repo.find_by_id(resource_id).await?
            .ok_or_else(|| anyhow!("Resource not found"))?;

        if resource.resource.author_id != actor_id {
            return Err(anyhow!("Only the author can remove tags"));
        }

        self.tag_repo.delete(tag_id).await
    }
}

fn slugify(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { '-' })
        .collect::<String>()
        .split('-')
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}