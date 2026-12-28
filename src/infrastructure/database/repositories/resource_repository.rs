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
        let row = sqlx::query(
            r#"
            SELECT
                rc.id,
                rc.category_id,
                rc.name,
                rc.slug,
                rc.description,
                rc.icon,
                rc.color,
                rc.sort_order,
                COALESCE(r.cnt, 0)::bigint AS resource_count,
                rc.is_active,
                rc.created_at,
                rc.updated_at
            FROM resource_categories rc
            LEFT JOIN (
                SELECT category_id, COUNT(*)::bigint AS cnt
                FROM resources
                WHERE is_active = true
                GROUP BY category_id
            ) r ON rc.id = r.category_id
            WHERE rc.id = $1
            "#,
        )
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

    pub async fn list_all(&self, include_inactive: bool) -> Result<Vec<ResourceCategory>> {
        let rows = sqlx::query(
            r#"
            SELECT
                rc.id,
                rc.category_id,
                rc.name,
                rc.slug,
                rc.description,
                rc.icon,
                rc.color,
                rc.sort_order,
                COALESCE(r.cnt, 0)::bigint AS resource_count,
                rc.is_active,
                rc.created_at,
                rc.updated_at
            FROM resource_categories rc
            LEFT JOIN (
                SELECT category_id, COUNT(*)::bigint AS cnt
                FROM resources
                WHERE is_active = true
                GROUP BY category_id
            ) r ON rc.id = r.category_id
            WHERE ($1 OR rc.is_active = true)
            ORDER BY rc.sort_order, rc.name
            "#,
        )
        .bind(include_inactive)
        .fetch_all(&self.pool)
        .await?;

        Ok(rows.iter().map(Self::row_to_category).collect())
    }

    pub async fn list_by_category(&self, category_id: Uuid, include_inactive: bool) -> Result<Vec<ResourceCategory>> {
        let rows = sqlx::query(
            r#"
            SELECT
                rc.id,
                rc.category_id,
                rc.name,
                rc.slug,
                rc.description,
                rc.icon,
                rc.color,
                rc.sort_order,
                COALESCE(r.cnt, 0)::bigint AS resource_count,
                rc.is_active,
                rc.created_at,
                rc.updated_at
            FROM resource_categories rc
            LEFT JOIN (
                SELECT category_id, COUNT(*)::bigint AS cnt
                FROM resources
                WHERE is_active = true
                GROUP BY category_id
            ) r ON rc.id = r.category_id
            WHERE rc.category_id = $1 AND ($2 OR rc.is_active = true)
            ORDER BY rc.sort_order, rc.name
            "#,
        )
        .bind(category_id)
        .bind(include_inactive)
        .fetch_all(&self.pool)
        .await?;

        Ok(rows.iter().map(Self::row_to_category).collect())
    }

    pub async fn list_by_category_with_stats(&self, category_id: Uuid, include_inactive: bool) -> Result<Vec<crate::domain::models::ResourceCategoryWithStats>> {
        let rows = sqlx::query(
            r#"
            SELECT
                rc.id,
                rc.category_id,
                rc.name,
                rc.slug,
                rc.description,
                rc.icon,
                rc.color,
                rc.sort_order,
                COALESCE(r.resource_count, 0)::bigint AS resource_count,
                rc.is_active,
                rc.created_at,
                rc.updated_at
            FROM resource_categories rc
            LEFT JOIN (
                SELECT category_id, COUNT(*)::bigint AS resource_count
                FROM resources
                WHERE is_active = true
                GROUP BY category_id
            ) r ON rc.id = r.category_id
            WHERE rc.category_id = $1 AND ($2 OR rc.is_active = true)
            ORDER BY rc.sort_order, rc.name
            "#,
        )
        .bind(category_id)
        .bind(include_inactive)
        .fetch_all(&self.pool)
        .await?;

        Ok(rows.iter().map(Self::row_to_category_with_stats).collect())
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
            INSERT INTO resources (
                id, category_id, author_id, title, slug, description,
                external_url, version_string, download_count, view_count,
                rating, review_count, is_featured, is_active, created_at, updated_at
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, ($11::double precision)::numeric(3,2), $12, $13, $14, $15, $16)
            RETURNING
                id, category_id, author_id, title, slug, description,
                external_url,
                version_string AS version,
                version_string,
                download_count,
                view_count,
                rating::double precision AS rating,
                review_count,
                is_featured,
                is_active,
                created_at,
                updated_at
            "#,
        )
        .bind(resource.id)
        .bind(resource.category_id)
        .bind(resource.author_id)
        .bind(&resource.title)
        .bind(&resource.slug)
        .bind(&resource.description)
        .bind(&resource.external_url)
        .bind(resource.version_string.as_deref().or(resource.version.as_deref()))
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
                r.id,
                r.category_id,
                r.author_id,
                r.title,
                r.slug,
                r.description,
                r.external_url,
                r.version_string AS version,
                r.version_string,
                r.download_count,
                r.view_count,
                r.rating::double precision AS rating,
                r.review_count,
                r.is_featured,
                r.is_active,
                rc.color AS category_color,
                r.created_at,
                r.updated_at,
                rc.name AS category_name,
                rc.slug AS category_slug,
                u.username AS author_username,
                u.display_name AS author_display_name,
                u.avatar_url AS author_avatar_url,
                u.role AS author_role,
                r.updated_at AS last_activity_at
            FROM resources r
            JOIN resource_categories rc ON r.category_id = rc.id
            JOIN users u ON r.author_id = u.id
            WHERE r.id = $1
            "#,
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?;

        match row {
            Some(r) => {
                let mut details = Self::row_to_resource_with_details(&r);
                self.hydrate_details(&mut details).await?;
                Ok(Some(details))
            }
            None => Ok(None),
        }
    }

    pub async fn find_by_slug(&self, category_slug: &str, resource_slug: &str) -> Result<Option<ResourceWithDetails>> {
        let row = sqlx::query(
            r#"
            SELECT
                r.id,
                r.category_id,
                r.author_id,
                r.title,
                r.slug,
                r.description,
                r.external_url,
                r.version_string AS version,
                r.version_string,
                r.download_count,
                r.view_count,
                r.rating::double precision AS rating,
                r.review_count,
                r.is_featured,
                r.is_active,
                rc.color AS category_color,
                r.created_at,
                r.updated_at,
                rc.name AS category_name,
                rc.slug AS category_slug,
                u.username AS author_username,
                u.display_name AS author_display_name,
                u.avatar_url AS author_avatar_url,
                u.role AS author_role,
                r.updated_at AS last_activity_at
            FROM resources r
            JOIN resource_categories rc ON r.category_id = rc.id
            JOIN users u ON r.author_id = u.id
            WHERE rc.slug = $1 AND r.slug = $2 AND r.is_active = true
            LIMIT 1
            "#,
        )
        .bind(category_slug)
        .bind(resource_slug)
        .fetch_optional(&self.pool)
        .await?;

        match row {
            Some(r) => {
                let mut details = Self::row_to_resource_with_details(&r);
                self.hydrate_details(&mut details).await?;
                Ok(Some(details))
            }
            None => Ok(None),
        }
    }

    async fn hydrate_details(&self, details: &mut ResourceWithDetails) -> Result<()> {
        let rid = details.resource.id;
        let tag_repo = ResourceTagRepository::new(self.pool.clone());
        let version_repo = ResourceVersionRepository::new(self.pool.clone());
        let review_repo = ResourceReviewRepository::new(self.pool.clone());

        details.tags = tag_repo.list_by_resource(rid).await?;
        details.versions = version_repo.find_by_resource_id(rid).await?;
        details.reviews = review_repo.list_by_resource(rid).await?;
        Ok(())
    }

    pub async fn increment_view_count(&self, id: Uuid) -> Result<()> {
        sqlx::query("UPDATE resources SET view_count = view_count + 1 WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn increment_download_count(&self, id: Uuid) -> Result<Option<ResourceWithDetails>> {
        let updated = sqlx::query(
            "UPDATE resources SET download_count = download_count + 1 WHERE id = $1 RETURNING id"
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?;

        if updated.is_some() {
            self.find_by_id(id).await
        } else {
            Ok(None)
        }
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

        let search_pattern = search
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .map(|s| format!("%{}%", s));

        let order_by = match sort {
            Some("newest") => "r.is_featured DESC, r.created_at DESC",
            Some("oldest") => "r.created_at ASC",
            Some("updated") | Some("recently_updated") => "r.updated_at DESC",
            Some("most_downloads") | Some("downloads") => "r.download_count DESC, r.created_at DESC",
            Some("most_views") | Some("views") => "r.view_count DESC, r.created_at DESC",
            Some("top_rated") | Some("rating") => "r.rating DESC, r.review_count DESC, r.created_at DESC",
            Some("featured") => "r.is_featured DESC, r.rating DESC, r.created_at DESC",
            _ => "r.is_featured DESC, r.created_at DESC",
        };

        let total: i64 = sqlx::query_scalar(
            r#"
            SELECT COUNT(*)
            FROM resources r
            JOIN resource_categories rc ON r.category_id = rc.id
            WHERE r.is_active = true
              AND ($1::uuid IS NULL OR r.category_id = $1 OR rc.category_id = $1)
              AND ($2::text IS NULL OR r.title ILIKE $2 OR r.description ILIKE $2)
            "#,
        )
        .bind(category_id)
        .bind(search_pattern.as_deref())
        .fetch_one(&self.pool)
        .await?;

        let query = format!(
            r#"
            SELECT
                r.id,
                r.category_id,
                r.author_id,
                r.title,
                r.slug,
                r.description,
                r.external_url,
                r.version_string AS version,
                r.version_string,
                r.download_count,
                r.view_count,
                r.rating::double precision AS rating,
                r.review_count,
                r.is_featured,
                r.is_active,
                rc.color AS category_color,
                r.created_at,
                r.updated_at,
                rc.name AS category_name,
                rc.slug AS category_slug,
                u.username AS author_username,
                u.display_name AS author_display_name,
                u.avatar_url AS author_avatar_url,
                u.role AS author_role,
                r.updated_at AS last_activity_at
            FROM resources r
            JOIN resource_categories rc ON r.category_id = rc.id
            JOIN users u ON r.author_id = u.id
            WHERE r.is_active = true
              AND ($1::uuid IS NULL OR r.category_id = $1 OR rc.category_id = $1)
              AND ($2::text IS NULL OR r.title ILIKE $2 OR r.description ILIKE $2)
            ORDER BY {}
            LIMIT $3 OFFSET $4
            "#,
            order_by
        );

        let rows = sqlx::query(&query)
            .bind(category_id)
            .bind(search_pattern.as_deref())
            .bind(limit)
            .bind(offset)
            .fetch_all(&self.pool)
            .await?;

        let mut data: Vec<ResourceWithDetails> = rows
            .iter()
            .map(Self::row_to_resource_with_details)
            .collect();

        if !data.is_empty() {
            let ids: Vec<Uuid> = data.iter().map(|r| r.resource.id).collect();
            let tag_rows = sqlx::query(
                "SELECT id, resource_id, name, slug FROM resource_tags WHERE resource_id = ANY($1) ORDER BY name"
            )
            .bind(&ids)
            .fetch_all(&self.pool)
            .await?;

            let mut tags_map: std::collections::HashMap<Uuid, Vec<ResourceTag>> =
                std::collections::HashMap::new();
            for row in &tag_rows {
                let tag = ResourceTagRepository::row_to_tag(row);
                tags_map.entry(tag.resource_id).or_default().push(tag);
            }

            for item in &mut data {
                if let Some(tags) = tags_map.remove(&item.resource.id) {
                    item.tags = tags;
                }
            }
        }

        Ok(PaginatedResponse::new(data, total, page, per_page))
    }

    pub async fn update(&self, id: Uuid, req: &UpdateResourceRequest) -> Result<ResourceWithDetails> {
        sqlx::query(
            r#"
            UPDATE resources
            SET title = COALESCE($1, title),
                description = COALESCE($2, description),
                external_url = COALESCE($3, external_url),
                version_string = COALESCE($4, version_string),
                is_featured = COALESCE($5, is_featured),
                is_active = COALESCE($6, is_active),
                updated_at = $7
            WHERE id = $8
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
        .execute(&self.pool)
        .await?;

        self.find_by_id(id)
            .await?
            .ok_or_else(|| anyhow!("Resource not found"))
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
        _author_id: Option<Uuid>,
        _thread_type: Option<ThreadType>,
        _prefix_id: Option<Uuid>,
        _is_solved: Option<bool>,
        _date_from: Option<DateTime<Utc>>,
        _date_to: Option<DateTime<Utc>>,
        _sort: Option<SearchSort>,
        _sort_dir: Option<SortDirection>,
        pagination: &PaginationParams,
    ) -> Result<PaginatedResponse<ResourceWithDetails>> {
        self.list(category_id, pagination, Some("newest"), Some(query.to_string())).await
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
            version: row.try_get("version").ok().flatten(),
            version_string: row.try_get("version_string").ok().flatten(),
            download_count: row.get("download_count"),
            view_count: row.get("view_count"),
            rating: row.get("rating"),
            review_count: row.get("review_count"),
            is_featured: row.get("is_featured"),
            is_active: row.get("is_active"),
            category_color: row.try_get("category_color").ok().flatten(),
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
            last_activity_at: row.try_get("last_activity_at").ok().flatten(),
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
            INSERT INTO resource_versions (id, resource_id, version_string, changelog, file_url, file_size, is_default, created_at, updated_at)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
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
        .bind(version.updated_at)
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
            "SELECT * FROM resource_versions WHERE resource_id = $1 ORDER BY is_default DESC, created_at DESC"
        )
        .bind(resource_id)
        .fetch_all(&self.pool)
        .await?;

        Ok(rows.iter().map(Self::row_to_version).collect())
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
            WHERE id = $6
            RETURNING *
            "#,
        )
        .bind(&req.version_string)
        .bind(req.changelog.as_deref())
        .bind(req.file_url.as_deref())
        .bind(req.file_size)
        .bind(req.is_default)
        .bind(id)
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
            updated_at: row.try_get("updated_at").unwrap_or_else(|_| row.get("created_at")),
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
        sqlx::query(
            r#"
            INSERT INTO resource_reviews (id, resource_id, author_id, rating, title, content, is_approved, created_at, updated_at)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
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
        .execute(&self.pool)
        .await?;

        self.find_by_id(review.id)
            .await?
            .ok_or_else(|| anyhow!("Created review not found"))
    }

    pub async fn find_by_id(&self, id: Uuid) -> Result<Option<ResourceReview>> {
        let row = sqlx::query(
            r#"
            SELECT
                rr.*,
                u.username AS author_username,
                u.avatar_url AS author_avatar_url,
                u.display_name AS author_display_name
            FROM resource_reviews rr
            JOIN users u ON rr.author_id = u.id
            WHERE rr.id = $1
            "#,
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?;

        Ok(row.map(|r| Self::row_to_review(&r)))
    }

    pub async fn find_by_resource_and_author(&self, resource_id: Uuid, author_id: Uuid) -> Result<Option<ResourceReview>> {
        let row = sqlx::query(
            r#"
            SELECT
                rr.*,
                u.username AS author_username,
                u.avatar_url AS author_avatar_url,
                u.display_name AS author_display_name
            FROM resource_reviews rr
            JOIN users u ON rr.author_id = u.id
            WHERE rr.resource_id = $1 AND rr.author_id = $2
            "#,
        )
        .bind(resource_id)
        .bind(author_id)
        .fetch_optional(&self.pool)
        .await?;

        Ok(row.map(|r| Self::row_to_review(&r)))
    }

    pub async fn list_by_resource(&self, resource_id: Uuid) -> Result<Vec<ResourceReview>> {
        let rows = sqlx::query(
            r#"
            SELECT
                rr.*,
                u.username AS author_username,
                u.avatar_url AS author_avatar_url,
                u.display_name AS author_display_name
            FROM resource_reviews rr
            JOIN users u ON rr.author_id = u.id
            WHERE rr.resource_id = $1 AND rr.is_approved = true
            ORDER BY rr.created_at DESC
            "#,
        )
        .bind(resource_id)
        .fetch_all(&self.pool)
        .await?;

        Ok(rows.iter().map(Self::row_to_review).collect())
    }

    pub async fn update(&self, id: Uuid, req: &ResourceReviewRequest) -> Result<ResourceReview> {
        sqlx::query(
            r#"
            UPDATE resource_reviews
            SET rating = $1,
                title = $2,
                content = $3,
                updated_at = $4
            WHERE id = $5
            "#,
        )
        .bind(req.rating)
        .bind(&req.title)
        .bind(&req.content)
        .bind(chrono::Utc::now())
        .bind(id)
        .execute(&self.pool)
        .await?;

        self.find_by_id(id)
            .await?
            .ok_or_else(|| anyhow!("Review not found"))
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
            ON CONFLICT (resource_id, name) DO UPDATE SET slug = EXCLUDED.slug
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

    pub async fn find_by_id(&self, id: Uuid) -> Result<Option<ResourceTag>> {
        let row = sqlx::query("SELECT * FROM resource_tags WHERE id = $1")
            .bind(id)
            .fetch_optional(&self.pool)
            .await?;
        Ok(row.map(|r| Self::row_to_tag(&r)))
    }

    pub async fn list_by_resource(&self, resource_id: Uuid) -> Result<Vec<ResourceTag>> {
        let rows = sqlx::query(
            "SELECT * FROM resource_tags WHERE resource_id = $1 ORDER BY name"
        )
        .bind(resource_id)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows.iter().map(Self::row_to_tag).collect())
    }

    pub async fn replace_for_resource(&self, resource_id: Uuid, tags: &[String]) -> Result<()> {
        sqlx::query("DELETE FROM resource_tags WHERE resource_id = $1")
            .bind(resource_id)
            .execute(&self.pool)
            .await?;

        for raw_name in tags {
            let name = raw_name.trim();
            if name.is_empty() {
                continue;
            }
            let slug = name
                .to_lowercase()
                .chars()
                .map(|c| if c.is_alphanumeric() { c } else { '-' })
                .collect::<String>()
                .split('-')
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join("-");
            sqlx::query(
                r#"
                INSERT INTO resource_tags (id, resource_id, name, slug)
                VALUES ($1, $2, $3, $4)
                ON CONFLICT (resource_id, name) DO NOTHING
                "#,
            )
            .bind(Uuid::new_v4())
            .bind(resource_id)
            .bind(name)
            .bind(&slug)
            .execute(&self.pool)
            .await?;
        }
        Ok(())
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
