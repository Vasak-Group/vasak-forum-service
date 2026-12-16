pub struct ResourceCategoryRepository {
    pool: PgPool,
}

impl ResourceCategoryRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    pub async fn create(&self, category: &ResourceCategory) -> Result<ResourceCategory> {
        let row = sqlx::query(
            r#"
            INSERT INTO resource_categories (id, category_id, name, slug, description, icon, color, sort_order, is_active, created_at, updated_at)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
            RETURNING *
            "#,
        )
        .bind(category.id)
        .bind(category.category_id)
        .bind(&category.name)
        .bind(&category.slug)
        .bind(&category.description)
        .bind(&category.icon)
        .bind(&category.color)
        .bind(category.sort_order)
        .bind(category.is_active)
        .bind(category.created_at)
        .bind(category.updated_at)
        .fetch_one(&self.pool)
        .await?;

        Ok(Self::row_to_category(&row))
    }

    pub async fn find_by_id(&self, id: Uuid) -> Result<Option<ResourceCategory>> {
        let row = sqlx::query("SELECT * FROM resource_categories WHERE id = $1")
            .bind(id)
            .fetch_optional(&self.pool)
            .await?;

        Ok(row.map(|r| Self::row_to_category(&r)))
    }

    pub async fn find_by_slug(&self, category_id: Uuid, slug: &str) -> Result<Option<ResourceCategory>> {
        let row = sqlx::query(
            "SELECT * FROM resource_categories WHERE category_id = $1 AND slug = $2"
        )
        .bind(category_id)
        .bind(slug)
        .fetch_optional(&self.pool)
        .await?;

        Ok(row.map(|r| Self::row_to_category(&r)))
    }

    pub async fn list_by_category(&self, category_id: Uuid, include_inactive: bool) -> Result<Vec<ResourceCategory>> {
        let query = if include_inactive {
            "SELECT * FROM resource_categories WHERE category_id = $1 ORDER BY sort_order, name"
        } else {
            "SELECT * FROM resource_categories WHERE category_id = $1 AND is_active = true ORDER BY sort_order, name"
        };

        let rows = sqlx::query(query)
            .bind(category_id)
            .fetch_all(&self.pool)
            .await?;

        Ok(rows.iter().map(|r| Self::row_to_category(r)).collect())
    }

    pub async fn list_by_category_with_stats(&self, category_id: Uuid, include_inactive: bool) -> Result<Vec<crate::domain::models::ResourceCategoryWithStats>> {
        let query = if include_inactive {
            r#"
            SELECT 
                rc.*,
                COALESCE(r.resource_count, 0) as resource_count
            FROM resource_categories rc
            LEFT JOIN (
                SELECT category_id, COUNT(*) as resource_count
                FROM resources
                WHERE is_active = true
                GROUP BY category_id
            ) r ON rc.id = r.category_id
            WHERE rc.category_id = $1
            ORDER BY rc.sort_order, rc.name
            "#
        } else {
            r#"
            SELECT 
                rc.*,
                COALESCE(r.resource_count, 0) as resource_count
            FROM resource_categories rc
            LEFT JOIN (
                SELECT category_id, COUNT(*) as resource_count
                FROM resources
                WHERE is_active = true
                GROUP BY category_id
            ) r ON rc.id = r.category_id
            WHERE rc.category_id = $1 AND rc.is_active = true
            ORDER BY rc.sort_order, rc.name
            "#
        };

        let rows = sqlx::query(query)
            .bind(category_id)
            .fetch_all(&self.pool)
            .await?;

        Ok(rows.iter().map(|r| Self::row_to_category_with_stats(r)).collect())
    }

    pub async fn update(
        &self,
        id: Uuid,
        req: &crate::domain::models::UpdateResourceCategoryRequest,
    ) -> Result<ResourceCategory> {
        let row = sqlx::query(
            r#"
            UPDATE resource_categories 
            SET name = COALESCE($1, name),
                description = COALESCE($2, description),
                icon = COALESCE($3, icon),
                color = COALESCE($4, color),
                sort_order = COALESCE($5, sort_order),
                is_active = COALESCE($6, is_active),
                updated_at = $7
            WHERE id = $8
            RETURNING *
            "#,
        )
        .bind(req.name.as_deref())
        .bind(req.description.as_deref())
        .bind(req.icon.as_deref())
        .bind(req.color.as_deref())
        .bind(req.sort_order)
        .bind(req.is_active)
        .bind(chrono::Utc::now())
        .bind(id)
        .fetch_one(&self.pool)
        .await?;

        Ok(Self::row_to_category(&row))
    }

    pub async fn delete(&self, id: Uuid) -> Result<()> {
        sqlx::query("DELETE FROM resource_categories WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    fn row_to_category(row: &sqlx::postgres::PgRow) -> ResourceCategory {
        ResourceCategory {
            id: row.get("id"),
            category_id: row.get("category_id"),
            name: row.get("name"),
            slug: row.get("slug"),
            description: row.get("description"),
            icon: row.get("icon"),
            color: row.get("color"),
            sort_order: row.get("sort_order"),
            resource_count: row.get("resource_count"),
            is_active: row.get("is_active"),
            created_at: row.get("created_at"),
            updated_at: row.get("updated_at"),
        }
    }

    fn row_to_category_with_stats(row: &sqlx::postgres::PgRow) -> crate::domain::models::ResourceCategoryWithStats {
        crate::domain::models::ResourceCategoryWithStats {
            id: row.get("id"),
            category_id: row.get("category_id"),
            name: row.get("name"),
            slug: row.get("slug"),
            description: row.get("description"),
            icon: row.get("icon"),
            color: row.get("color"),
            sort_order: row.get("sort_order"),
            resource_count: row.get("resource_count"),
            is_active: row.get("is_active"),
            created_at: row.get("created_at"),
            updated_at: row.get("updated_at"),
        }
    }
}

pub struct ResourceRepository {
    pool: PgPool,
}

impl ResourceRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    pub async fn create(&self, resource: &Resource) -> Result<Resource> {
        let row = sqlx::query(
            r#"
            INSERT INTO resources (id, category_id, author_id, title, slug, description, external_url, version, version_string, download_count, view_count, rating, review_count, is_featured, is_active, created_at, updated_at)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17)
            RETURNING *
            "#,
        )
        .bind(resource.id)
        .bind(resource.category_id)
        .bind(resource.author_id)
        .bind(&resource.title)
        .bind(&resource.slug)
        .bind(&resource.description)
        .bind(&resource.external_url)
        .bind(&resource.version)
        .bind(&resource.version_string)
        .bind(resource.download_count)
        .bind(resource.view_count)
        .bind(resource.rating)
        .bind(resource.review_count)
        .bind(resource.is_featured)
        .bind(resource.is_active)
        .bind(resource.created_at)
        .bind(resource.updated_at)
        .fetch_one(&self.pool)
        .await?;

        Ok(Self::row_to_resource(&row))
    }

    pub async fn find_by_id(&self, id: Uuid) -> Result<Option<ResourceWithDetails>> {
        let row = sqlx::query(
            r#"
            SELECT 
                r.*,
                c.name as category_name,
                c.slug as category_slug,
                u.username as author_username,
                u.display_name as author_display_name,
                u.avatar_url as author_avatar_url,
                u.role as author_role
            FROM resources r
            JOIN resource_categories rc ON r.category_id = rc.id
            JOIN categories c ON rc.category_id = c.id
            JOIN users u ON r.author_id = u.id
            WHERE r.id = $1
            "#,
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?;

        Ok(row.map(|r| Self::row_to_resource_with_details(&r)))
    }

    pub async fn find_by_slug(&self, category_slug: &str, resource_slug: &str) -> Result<Option<ResourceWithDetails>> {
        let row = sqlx::query(
            r#"
            SELECT 
                r.*,
                c.name as category_name,
                c.slug as category_slug,
                u.username as author_username,
                u.display_name as author_display_name,
                u.avatar_url as author_avatar_url,
                u.role as author_role
            FROM resources r
            JOIN resource_categories rc ON r.category_id = rc.id
            JOIN categories c ON rc.category_id = c.id
            JOIN users u ON r.author_id = u.id
            WHERE c.slug = $1 AND r.slug = $2
            "#,
        )
        .bind(category_slug)
        .bind(resource_slug)
        .fetch_optional(&self.pool)
        .await?;

        Ok(row.map(|r| Self::row_to_resource_with_details(&r)))
    }

    pub async fn list(
        &self,
        category_id: Option<Uuid>,
        pagination: &PaginationParams,
        sort: Option<&str>,
        search: Option<String>,
    ) -> Result<PaginatedResponse<ResourceWithDetails>> {
        let page = pagination.page();
        let per_page = pagination.per_page();
        let offset = pagination.offset();
        let limit = pagination.limit();

        let mut where_conditions = Vec::new();

        if let Some(cat_id) = category_id {
            where_conditions.push(format!("r.category_id = '{}'", cat_id));
        }
        where_conditions.push("r.is_active = true".to_string());

        if let Some(s) = search {
            let escaped = s.replace("'", "''");
            where_conditions.push(format!("(r.title ILIKE '%{}%' OR r.description ILIKE '%{}%')", escaped, escaped));
        }

        let where_clause = if where_conditions.is_empty() {
            "".to_string()
        } else {
            format!("WHERE {}", where_conditions.join(" AND "))
        };

        let order_by = match sort {
            Some("newest") => "r.created_at DESC",
            Some("oldest") => "r.created_at ASC",
            Some("most_downloads") => "r.download_count DESC",
            Some("most_views") => "r.view_count DESC",
            Some("top_rated") => "r.rating DESC",
            _ => "r.created_at DESC",
        };

        let count_query = format!("SELECT COUNT(*) FROM resources r {}", where_clause);
        let total: i64 = sqlx::query_scalar(&count_query)
            .fetch_one(&self.pool)
            .await?;

        let query = format!(
            r#"
            SELECT 
                r.*,
                c.name as category_name,
                c.slug as category_slug,
                u.username as author_username,
                u.display_name as author_display_name,
                u.avatar_url as author_avatar_url,
                u.role as author_role
            FROM resources r
            JOIN resource_categories rc ON r.category_id = rc.id
            JOIN categories c ON rc.category_id = c.id
            JOIN users u ON r.author_id = u.id
            {}
            ORDER BY {}
            LIMIT $1 OFFSET $2
            "#,
            where_clause, order_by
        );

        let rows = sqlx::query(&query)
            .bind(limit)
            .bind(offset)
            .fetch_all(&self.pool)
            .await?;

        let data = rows.iter().map(|r| Self::row_to_resource_with_details(r)).collect();
        let page = pagination.page();
        let per_page = pagination.per_page();
        let total_pages = ((total as f64) / (per_page as f64)).ceil() as u64;

        Ok(PaginatedResponse::new(data, total, page, per_page))
    }

    pub async fn update(&self, id: Uuid, req: &UpdateResourceRequest) -> Result<ResourceWithDetails> {
        let row = sqlx::query(
            r#"
            UPDATE resources 
            SET title = COALESCE($1, title),
                description = COALESCE($2, description),
                external_url = COALESCE($3, external_url),
                version = COALESCE($4, version),
                is_featured = COALESCE($5, is_featured),
                is_active = COALESCE($6, is_active),
                updated_at = $7
            WHERE id = $8
            RETURNING *
            "#,
        )
        .bind(req.title.as_deref())
        .bind(req.description.as_deref())
        .bind(req.external_url.as_deref())
        .bind(req.version.as_deref())
        .bind(req.is_featured)
        .bind(req.is_active)
        .bind(chrono::Utc::now())
        .bind(id)
        .fetch_one(&self.pool)
        .await?;

        Ok(Self::row_to_resource_with_details(&row))
    }

    pub async fn delete(&self, id: Uuid) -> Result<()> {
        sqlx::query("DELETE FROM resources WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn search(
        &self,
        query: &str,
        category_id: Option<Uuid>,
        author_id: Option<Uuid>,
        thread_type: Option<ThreadType>,
        prefix_id: Option<Uuid>,
        is_solved: Option<bool>,
        date_from: Option<DateTime<Utc>>,
        date_to: Option<DateTime<Utc>>,
        sort: Option<SearchSort>,
        sort_dir: Option<SortDirection>,
        pagination: &PaginationParams,
    ) -> Result<PaginatedResponse<ResourceWithDetails>> {
        // Implementation would go here
        Ok(PaginatedResponse::new(vec![], 0, 1, 20))
    }

    fn row_to_resource(row: &sqlx::postgres::PgRow) -> Resource {
        Resource {
            id: row.get("id"),
            category_id: row.get("category_id"),
            author_id: row.get("author_id"),
            title: row.get("title"),
            slug: row.get("slug"),
            description: row.get("description"),
            external_url: row.get("external_url"),
            version: row.try_get("version").ok(),
            version_string: row.try_get("version_string").ok(),
            download_count: row.get("download_count"),
            view_count: row.get("view_count"),
            rating: row.get("rating"),
            review_count: row.get("review_count"),
            is_featured: row.get("is_featured"),
            is_active: row.get("is_active"),
            category_color: row.try_get("category_color").ok(),
            created_at: row.get("created_at"),
            updated_at: row.get("updated_at"),
        }
    }

    fn row_to_resource_with_details(row: &sqlx::postgres::PgRow) -> ResourceWithDetails {
        let resource = Self::row_to_resource(row);
        ResourceWithDetails {
            resource,
            category_name: row.get("category_name"),
            category_slug: row.get("category_slug"),
            author_username: row.get("author_username"),
            author_display_name: row.get("author_display_name"),
            author_avatar_url: row.get("author_avatar_url"),
            author_role: row.get("author_role"),
            last_activity_at: row.try_get("last_activity_at").ok(),
            tags: vec![],
            versions: vec![],
            reviews: vec![],
        }
    }
}

pub struct ResourceVersionRepository {
    pool: PgPool,
}

impl ResourceVersionRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    pub async fn create(&self, version: &ResourceVersion) -> Result<ResourceVersion> {
        let row = sqlx::query(
            r#"
            INSERT INTO resource_versions (id, resource_id, version_string, changelog, file_url, file_size, is_default, created_at)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
            RETURNING *
            "#,
        )
        .bind(version.id)
        .bind(version.resource_id)
        .bind(&version.version_string)
        .bind(&version.changelog)
        .bind(&version.file_url)
        .bind(version.file_size)
        .bind(version.is_default)
        .bind(version.created_at)
        .fetch_one(&self.pool)
        .await?;

        Ok(Self::row_to_version(&row))
    }

    pub async fn find_by_id(&self, id: Uuid) -> Result<Option<ResourceVersion>> {
        let row = sqlx::query("SELECT * FROM resource_versions WHERE id = $1")
            .bind(id)
            .fetch_optional(&self.pool)
            .await?;

        Ok(row.map(|r| Self::row_to_version(&r)))
    }

    pub async fn find_by_resource_id(&self, resource_id: Uuid) -> Result<Vec<ResourceVersion>> {
        let rows = sqlx::query(
            "SELECT * FROM resource_versions WHERE resource_id = $1 ORDER BY created_at DESC"
        )
        .bind(resource_id)
        .fetch_all(&self.pool)
        .await?;

        Ok(rows.iter().map(|r| Self::row_to_version(r)).collect())
    }

    pub async fn update(&self, id: Uuid, req: &ResourceVersionRequest) -> Result<ResourceVersion> {
        let row = sqlx::query(
            r#"
            UPDATE resource_versions 
            SET version_string = COALESCE($1, version_string),
                changelog = COALESCE($2, changelog),
                file_url = COALESCE($3, file_url),
                file_size = COALESCE($4, file_size),
                is_default = COALESCE($5, is_default),
                updated_at = NOW()
            WHERE id = $1
            RETURNING *
            "#,
        )
        .bind(&req.version_string)
        .bind(req.changelog.as_deref())
        .bind(req.file_url.as_deref())
        .bind(req.file_size)
        .bind(req.is_default)
        .fetch_one(&self.pool)
        .await?;

        Ok(Self::row_to_version(&row))
    }

    pub async fn delete(&self, id: Uuid) -> Result<()> {
        sqlx::query("DELETE FROM resource_versions WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn unset_default_versions(&self, resource_id: Uuid) -> Result<()> {
        sqlx::query(
            "UPDATE resource_versions SET is_default = false WHERE resource_id = $1"
        )
        .bind(resource_id)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    fn row_to_version(row: &sqlx::postgres::PgRow) -> ResourceVersion {
        ResourceVersion {
            id: row.get("id"),
            resource_id: row.get("resource_id"),
            version_string: row.get("version_string"),
            changelog: row.get("changelog"),
            file_url: row.get("file_url"),
            file_size: row.get("file_size"),
            is_default: row.get("is_default"),
            created_at: row.get("created_at"),
            updated_at: row.get("updated_at"),
        }
    }
}

pub struct ResourceReviewRepository {
    pool: PgPool,
}

impl ResourceReviewRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    pub async fn create(&self, review: &ResourceReview) -> Result<ResourceReview> {
        let row = sqlx::query(
            r#"
            INSERT INTO resource_reviews (id, resource_id, author_id, rating, title, content, is_approved, created_at, updated_at)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
            RETURNING *
            "#,
        )
        .bind(review.id)
        .bind(review.resource_id)
        .bind(review.author_id)
        .bind(review.rating)
        .bind(&review.title)
        .bind(&review.content)
        .bind(review.is_approved)
        .bind(review.created_at)
        .bind(review.updated_at)
        .fetch_one(&self.pool)
        .await?;

        Ok(Self::row_to_review(&row))
    }

    pub async fn find_by_id(&self, id: Uuid) -> Result<Option<ResourceReview>> {
        let row = sqlx::query("SELECT * FROM resource_reviews WHERE id = $1")
            .bind(id)
            .fetch_optional(&self.pool)
            .await?;

        Ok(row.map(|r| Self::row_to_review(&r)))
    }

    pub async fn find_by_resource_and_author(&self, resource_id: Uuid, author_id: Uuid) -> Result<Option<ResourceReview>> {
        let row = sqlx::query(
            "SELECT * FROM resource_reviews WHERE resource_id = $1 AND author_id = $2"
        )
        .bind(resource_id)
        .bind(author_id)
        .fetch_optional(&self.pool)
        .await?;

        Ok(row.map(|r| Self::row_to_review(&r)))
    }

    pub async fn list_by_resource(&self, resource_id: Uuid) -> Result<Vec<ResourceReview>> {
        let rows = sqlx::query(
            "SELECT * FROM resource_reviews WHERE resource_id = $1 AND is_approved = true ORDER BY created_at DESC"
        )
        .bind(resource_id)
        .fetch_all(&self.pool)
        .await?;

        Ok(rows.iter().map(|r| Self::row_to_review(r)).collect())
    }

    pub async fn update(&self, id: Uuid, req: &ResourceReviewRequest) -> Result<ResourceReview> {
        let row = sqlx::query(
            r#"
            UPDATE resource_reviews 
            SET rating = COALESCE($1, rating),
                title = COALESCE($2, title),
                content = COALESCE($2, content),
                updated_at = $3
            WHERE id = $4
            RETURNING *
            "#,
        )
        .bind(req.rating)
        .bind(&req.title)
        .bind(&req.content)
        .bind(chrono::Utc::now())
        .bind(id)
        .fetch_one(&self.pool)
        .await?;

        Ok(Self::row_to_review(&row))
    }

    pub async fn delete(&self, id: Uuid) -> Result<()> {
        sqlx::query("DELETE FROM resource_reviews WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    fn row_to_review(row: &sqlx::postgres::PgRow) -> ResourceReview {
        ResourceReview {
            id: row.get("id"),
            resource_id: row.get("resource_id"),
            author_id: row.get("author_id"),
            rating: row.get("rating"),
            title: row.get("title"),
            content: row.get("content"),
            is_approved: row.get("is_approved"),
            created_at: row.get("created_at"),
            updated_at: row.get("updated_at"),
            author_username: row.get("author_username"),
            author_avatar_url: row.get("author_avatar_url"),
            author_display_name: row.get("author_display_name"),
        }
    }
}

pub struct ResourceTagRepository {
    pool: PgPool,
}

impl ResourceTagRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    pub async fn create(&self, tag: &ResourceTag) -> Result<ResourceTag> {
        let row = sqlx::query(
            r#"
            INSERT INTO resource_tags (id, resource_id, name, slug)
            VALUES ($1, $2, $3, $4)
            RETURNING *
            "#,
        )
        .bind(tag.id)
        .bind(tag.resource_id)
        .bind(&tag.name)
        .bind(&tag.slug)
        .fetch_one(&self.pool)
        .await?;

        Ok(Self::row_to_tag(&row))
    }

    pub async fn delete(&self, id: Uuid) -> Result<()> {
        sqlx::query("DELETE FROM resource_tags WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    fn row_to_tag(row: &sqlx::postgres::PgRow) -> ResourceTag {
        ResourceTag {
            id: row.get("id"),
            resource_id: row.get("resource_id"),
            name: row.get("name"),
            slug: row.get("slug"),
        }
    }
}