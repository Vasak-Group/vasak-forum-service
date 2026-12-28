use crate::domain::models::*;
use crate::infrastructure::auth::AuthService;
use crate::infrastructure::cache::MemoryCache;
use crate::infrastructure::database::repositories::{
    CategoryRepository, ForumRepository, PostRepository, ReportRepository, ThreadPrefixRepository, ThreadRepository,
    UserRepository,
};
use crate::infrastructure::database::{
    NotificationRepository, ReactionRepository, WatchRepository,
};
use anyhow::{anyhow, Result};
use chrono::Utc;
use sqlx::PgPool;
use std::sync::Arc;
use uuid::Uuid;

use vasak_gamification::events::GamificationEvent;

pub struct UserService {
    user_repo: UserRepository,
    auth: Arc<AuthService>,
    cache: Arc<MemoryCache>,
    gamification: Option<Arc<dyn vasak_gamification::engine::GamificationEngine>>,
}

impl UserService {
    pub fn new(
        pool: PgPool,
        auth: Arc<AuthService>,
        cache: Arc<MemoryCache>,
        gamification: Option<Arc<dyn vasak_gamification::engine::GamificationEngine>>,
    ) -> Self {
        Self {
            user_repo: UserRepository::new(pool),
            auth,
            cache,
            gamification,
        }
    }

    async fn emit_gamification_event(&self, event: vasak_gamification::events::GamificationEvent) {
        if let Some(gamification) = &self.gamification {
            let _ = gamification.process_event(event).await;
        }
    }

    pub async fn register(&self, req: RegisterRequest) -> Result<AuthResponse> {
        // Check if email or username already exists
        if self.user_repo.find_by_email(&req.email).await?.is_some() {
            return Err(anyhow!("Email already registered"));
        }
        if self
            .user_repo
            .find_by_username(&req.username)
            .await?
            .is_some()
        {
            return Err(anyhow!("Username already taken"));
        }

        let password_hash = self.auth.hash_password(&req.password)?;
        let now = Utc::now();
        let user = User {
            id: Uuid::new_v4(),
            email: req.email,
            username: req.username,
            password_hash,
            display_name: req.display_name,
            avatar_url: None,
            bio: None,
            role: UserRole::User,
            is_email_verified: true, // shortcut: sin flujo de verificacion, se verifica al registrar; agregar envio de correo cuando exista SMTP
            is_active: true,
            last_login_at: None,
            created_at: now,
            updated_at: now,
            banned_until: None,
            ban_reason: None,
            banned_by: None,
            total_xp: 0,
            current_level: 1,
            streak_days: 0,
            last_activity_at: None,
        };

        let user = self.user_repo.create(&user).await?;
        let (access_token, refresh_token) = self.auth.generate_token_pair(&user)?;

        // Emit gamification event for registration
        self.emit_gamification_event(
            vasak_gamification::events::GamificationEvent::UserRegistered {
                user_id: user.id,
                timestamp: Utc::now(),
            },
        )
        .await;

        Ok(AuthResponse {
            access_token,
            refresh_token,
            token_type: "Bearer".to_string(),
            expires_in: self.auth.config.access_token_ttl_minutes * 60,
            user: user.into(),
        })
    }

    pub async fn login(&self, req: LoginRequest) -> Result<AuthResponse> {
        let user = self
            .user_repo
            .find_by_email_or_username(&req.email)
            .await?
            .ok_or_else(|| anyhow!("Invalid credentials"))?;

        if !user.is_active {
            return Err(anyhow!("Account is deactivated"));
        }

        if !self
            .auth
            .verify_password(&req.password, &user.password_hash)?
        {
            return Err(anyhow!("Invalid credentials"));
        }

        self.user_repo.update_last_login(user.id).await?;

        let (access_token, refresh_token) = self.auth.generate_token_pair(&user)?;

        // Emit gamification event for daily login
        self.emit_gamification_event(
            vasak_gamification::events::GamificationEvent::UserLoggedIn {
                user_id: user.id,
                timestamp: Utc::now(),
            },
        )
        .await;

        Ok(AuthResponse {
            access_token,
            refresh_token,
            token_type: "Bearer".to_string(),
            expires_in: self.auth.config.access_token_ttl_minutes * 60,
            user: user.into(),
        })
    }

    pub async fn refresh_token(&self, refresh_token: &str) -> Result<AuthResponse> {
        let claims = self.auth.validate_refresh_token(refresh_token)?;
        let user_id = Uuid::parse_str(&claims.sub)?;
        let user = self
            .user_repo
            .find_by_id(user_id)
            .await?
            .ok_or_else(|| anyhow!("User not found"))?;

        if !user.is_active {
            return Err(anyhow!("Account is deactivated"));
        }

        let (access_token, new_refresh_token) = self.auth.generate_token_pair(&user)?;

        Ok(AuthResponse {
            access_token,
            refresh_token: new_refresh_token,
            token_type: "Bearer".to_string(),
            expires_in: self.auth.config.access_token_ttl_minutes * 60,
            user: user.into(),
        })
    }

    pub async fn get_profile(&self, user_id: Uuid) -> Result<UserProfile> {
        let user = self
            .user_repo
            .find_by_id(user_id)
            .await?
            .ok_or_else(|| anyhow!("User not found"))?;
        Ok(user.into())
    }

    pub async fn get_gamification_profile(&self, user_id: Uuid) -> Result<GamificationProfile> {
        self.user_repo
            .get_gamification_profile(user_id)
            .await?
            .ok_or_else(|| anyhow!("User not found"))
    }

    // El extractor de autenticación usa esto: una cuenta desactivada pierde el
    // acceso aunque su JWT siga vigente.
    pub async fn get_active_profile(&self, user_id: Uuid) -> Result<UserProfile> {
        let user = self
            .user_repo
            .find_by_id(user_id)
            .await?
            .ok_or_else(|| anyhow!("User not found"))?;
        if !user.is_active {
            return Err(anyhow!("Account is deactivated"));
        }
        Ok(user.into())
    }

    pub async fn update_profile(
        &self,
        user_id: Uuid,
        display_name: Option<String>,
        bio: Option<String>,
        avatar_url: Option<String>,
    ) -> Result<UserProfile> {
        let user = self
            .user_repo
            .update_profile(user_id, display_name, bio, avatar_url)
            .await?;
        Ok(user.into())
    }

    pub async fn change_password(
        &self,
        user_id: Uuid,
        current_password: &str,
        new_password: &str,
    ) -> Result<()> {
        let user = self
            .user_repo
            .find_by_id(user_id)
            .await?
            .ok_or_else(|| anyhow!("User not found"))?;

        if !self
            .auth
            .verify_password(current_password, &user.password_hash)?
        {
            return Err(anyhow!("Current password is incorrect"));
        }

        let new_hash = self.auth.hash_password(new_password)?;
        self.user_repo.update_password(user_id, &new_hash).await?;
        Ok(())
    }

    pub async fn search_users(&self, query: &str, limit: i64) -> Result<Vec<UserProfile>> {
        self.user_repo.search(query, limit).await
    }

    pub async fn list_users(
        &self,
        actor_role: UserRole,
        pagination: &PaginationParams,
        role: Option<UserRole>,
        is_active: Option<bool>,
    ) -> Result<PaginatedResponse<AdminUser>> {
        if !actor_role.is_moderator_or_admin() {
            return Err(anyhow!("Insufficient permissions"));
        }
        self.user_repo.list(pagination, role, is_active).await
    }

    pub async fn update_user(
        &self,
        actor_id: Uuid,
        target_id: Uuid,
        actor_role: UserRole,
        req: UpdateUserRequest,
    ) -> Result<AdminUser> {
        authorize_admin_change(actor_id, target_id, actor_role, &req)?;
        let user = self
            .user_repo
            .update_admin_fields(target_id, req.role, req.is_active)
            .await?
            .ok_or_else(|| anyhow!("User not found"))?;
        Ok(user.into())
    }

    pub async fn ban_user(
        &self,
        actor_id: Uuid,
        target_id: Uuid,
        actor_role: UserRole,
        req: BanUserRequest,
    ) -> Result<AdminUser> {
        if !actor_role.is_moderator_or_admin() {
            return Err(anyhow!("Insufficient permissions"));
        }
        if actor_id == target_id {
            return Err(anyhow!("Cannot ban yourself"));
        }

        let duration = if req.permanent.unwrap_or(false) {
            None
        } else {
            req.duration_days.map(|days| Utc::now() + chrono::Duration::days(days as i64))
        };

        let user = self
            .user_repo
            .ban_user(target_id, req.reason, duration, Some(actor_id))
            .await?
            .ok_or_else(|| anyhow!("User not found"))?;

        // Log moderation action
        // TODO: Add moderation log entry

        Ok(user.into())
    }

    pub async fn unban_user(
        &self,
        actor_id: Uuid,
        target_id: Uuid,
        actor_role: UserRole,
        _req: UnbanUserRequest,
    ) -> Result<AdminUser> {
        if !actor_role.is_moderator_or_admin() {
            return Err(anyhow!("Insufficient permissions"));
        }
        if actor_id == target_id {
            return Err(anyhow!("Cannot unban yourself"));
        }

        let user = self
            .user_repo
            .unban_user(target_id)
            .await?
            .ok_or_else(|| anyhow!("User not found"))?;

        // Log moderation action
        // TODO: Add moderation log entry

        Ok(user.into())
    }

    // Moderation methods (Phase 7)
    pub async fn list_moderation_logs(
        &self,
        pagination: PaginationParams,
        params: ModerationLogListParams,
    ) -> Result<PaginatedResponse<ModerationLogWithContext>> {
        self.user_repo.list_moderation_logs(pagination, params).await
    }

    pub async fn get_moderation_stats(&self) -> Result<ModerationStats> {
        self.user_repo.get_moderation_stats().await
    }

    pub async fn create_user_note(
        &self,
        user_id: Uuid,
        moderator_id: Uuid,
        note: String,
        is_private: bool,
    ) -> Result<UserNoteWithContext> {
        self.user_repo.create_user_note(user_id, moderator_id, note, is_private).await
    }

    pub async fn get_user_notes(&self, user_id: Uuid) -> Result<Vec<UserNoteWithContext>> {
        self.user_repo.get_user_notes(user_id).await
    }

    pub async fn update_user_note(
        &self,
        note_id: Uuid,
        note: Option<String>,
        is_private: Option<bool>,
    ) -> Result<UserNoteWithContext> {
        self.user_repo.update_user_note(note_id, note, is_private).await
    }

    pub async fn delete_user_note(&self, note_id: Uuid) -> Result<()> {
        self.user_repo.delete_user_note(note_id).await
    }

    /// Ignore a user (block them)
    pub async fn ignore_user(&self, user_id: Uuid, target_user_id: Uuid) -> Result<()> {
        self.user_repo.ignore_user(user_id, target_user_id).await
    }

    /// Unignore/unblock a user
    pub async fn unignore_user(&self, user_id: Uuid, target_user_id: Uuid) -> Result<()> {
        self.user_repo.unignore_user(user_id, target_user_id).await
    }

    /// Check if a user is ignoring another user
    pub async fn is_user_ignored(&self, user_id: Uuid, target_user_id: Uuid) -> Result<bool> {
        self.user_repo.is_user_ignored(user_id, target_user_id).await
    }

    /// Get count of ignored users for a user
    pub async fn get_ignored_count(&self, user_id: Uuid) -> Result<i64> {
        self.user_repo.get_ignored_count(user_id).await
    }

    /// Check if viewer can see target user's posts
    pub async fn can_user_see_posts(&self, viewer_id: Uuid, target_user_id: Uuid) -> Result<bool> {
        self.user_repo.can_user_see_posts(viewer_id, target_user_id).await
    }
}

pub fn authorize_admin_change(
    actor_id: Uuid,
    target_id: Uuid,
    actor_role: UserRole,
    req: &UpdateUserRequest,
) -> Result<()> {
    if !actor_role.is_admin() {
        return Err(anyhow!("Insufficient permissions"));
    }
    if req.role.is_none() && req.is_active.is_none() {
        return Err(anyhow!("No fields to update"));
    }
    if actor_id == target_id && (req.role.is_some() || req.is_active.is_some()) {
        return Err(anyhow!("Insufficient permissions"));
    }
    Ok(())
}

pub struct CategoryService {
    category_repo: CategoryRepository,
    cache: Arc<MemoryCache>,
}

impl CategoryService {
    pub fn new(pool: PgPool, cache: Arc<MemoryCache>) -> Self {
        Self {
            category_repo: CategoryRepository::new(pool),
            cache,
        }
    }

    pub async fn create(
        &self,
        req: CreateCategoryRequest,
        _actor_id: Uuid,
        actor_role: UserRole,
    ) -> Result<Category> {
        if !matches!(actor_role, UserRole::Admin | UserRole::Moderator) {
            return Err(anyhow!("Insufficient permissions"));
        }

        if self.category_repo.find_by_slug(&req.slug).await?.is_some() {
            return Err(anyhow!("Slug already exists"));
        }

        let now = Utc::now();
        let category = Category {
            id: Uuid::new_v4(),
            name: req.name,
            slug: req.slug,
            description: req.description,
            icon: req.icon,
            color: req.color,
            sort_order: req.sort_order.unwrap_or(0),
            is_active: true,
            created_at: now,
            updated_at: now,
        };

        self.category_repo.create(&category).await
    }

    pub async fn list(&self, include_inactive: bool) -> Result<Vec<Category>> {
        self.category_repo.find_all(include_inactive).await
    }

    pub async fn list_with_stats(
        &self,
        include_inactive: bool,
    ) -> Result<Vec<crate::infrastructure::database::repositories::CategoryWithStats>> {
        self.category_repo.get_with_stats(include_inactive).await
    }

    pub async fn search_categories(&self, query: &str, limit: i64) -> Result<Vec<Category>> {
        self.category_repo.search(query, limit).await
    }

    pub async fn get(&self, id: Uuid) -> Result<Option<Category>> {
        self.category_repo.find_by_id(id).await
    }

    pub async fn get_by_slug(&self, slug: &str) -> Result<Option<Category>> {
        self.category_repo.find_by_slug(slug).await
    }

    pub async fn update(
        &self,
        id: Uuid,
        req: UpdateCategoryRequest,
        _actor_id: Uuid,
        actor_role: UserRole,
    ) -> Result<Category> {
        if !matches!(actor_role, UserRole::Admin | UserRole::Moderator) {
            return Err(anyhow!("Insufficient permissions"));
        }
        self.category_repo.update(id, &req).await
    }

    pub async fn delete(&self, id: Uuid, _actor_id: Uuid, actor_role: UserRole) -> Result<()> {
        if !matches!(actor_role, UserRole::Admin) {
            return Err(anyhow!("Insufficient permissions"));
        }
        self.category_repo.delete(id).await
    }
}

pub struct ForumService {
    forum_repo: ForumRepository,
    category_repo: CategoryRepository,
}

impl ForumService {
    pub fn new(pool: PgPool) -> Self {
        Self {
            forum_repo: ForumRepository::new(pool.clone()),
            category_repo: CategoryRepository::new(pool),
        }
    }

    pub async fn create(
        &self,
        category_id: Uuid,
        req: CreateForumRequest,
        actor_id: Uuid,
        actor_role: UserRole,
    ) -> Result<Forum> {
        if !matches!(actor_role, UserRole::Admin | UserRole::Moderator) {
            return Err(anyhow!("Insufficient permissions"));
        }

        let category = self.category_repo.find_by_id(category_id).await?
            .ok_or_else(|| anyhow!("Category not found"))?;

        if self.forum_repo.find_by_slug(category_id, &req.slug).await?.is_some() {
            return Err(anyhow!("Slug already exists in this category"));
        }

        let now = Utc::now();
        let forum = Forum {
            id: Uuid::new_v4(),
            category_id,
            name: req.name,
            slug: req.slug,
            description: req.description,
            icon: req.icon,
            color: req.color,
            sort_order: req.sort_order.unwrap_or(0),
            thread_count: 0,
            post_count: 0,
            last_post_at: None,
            last_post_id: None,
            is_active: true,
            created_at: now,
            updated_at: now,
        };

        self.forum_repo.create(&forum).await
    }

    pub async fn list_by_category(&self, category_id: Uuid, include_inactive: bool) -> Result<Vec<Forum>> {
        self.forum_repo.list_by_category(category_id, include_inactive).await
    }

    pub async fn get(&self, id: Uuid) -> Result<Option<Forum>> {
        self.forum_repo.find_by_id(id).await
    }

    pub async fn get_by_slug(&self, category_id: Uuid, slug: &str) -> Result<Option<Forum>> {
        self.forum_repo.find_by_slug(category_id, slug).await
    }

    pub async fn update(
        &self,
        id: Uuid,
        req: UpdateForumRequest,
        actor_id: Uuid,
        actor_role: UserRole,
    ) -> Result<Forum> {
        if !matches!(actor_role, UserRole::Admin | UserRole::Moderator) {
            return Err(anyhow!("Insufficient permissions"));
        }
        self.forum_repo.update(id, &req).await
    }

    pub async fn delete(&self, id: Uuid, actor_id: Uuid, actor_role: UserRole) -> Result<()> {
        if !matches!(actor_role, UserRole::Admin) {
            return Err(anyhow!("Insufficient permissions"));
        }
        self.forum_repo.delete(id).await
    }
}

pub struct ThreadPrefixService {
    prefix_repo: ThreadPrefixRepository,
}

impl ThreadPrefixService {
    pub fn new(pool: PgPool) -> Self {
        Self {
            prefix_repo: ThreadPrefixRepository::new(pool),
        }
    }

    pub async fn create(
        &self,
        req: CreateThreadPrefixRequest,
        category_id: Uuid,
    ) -> Result<ThreadPrefix> {
        let now = Utc::now();
        let prefix = ThreadPrefix {
            id: Uuid::new_v4(),
            category_id,
            name: req.name,
            slug: req.slug,
            color: req.color,
            is_required: req.is_required.unwrap_or(false),
            sort_order: req.sort_order.unwrap_or(0),
            created_at: now,
            updated_at: now,
        };
        self.prefix_repo.create(&prefix).await
    }

    pub async fn list_by_category(&self, category_id: Uuid) -> Result<Vec<ThreadPrefix>> {
        self.prefix_repo.list_by_category(category_id).await
    }

    pub async fn get(&self, id: Uuid) -> Result<Option<ThreadPrefix>> {
        self.prefix_repo.find_by_id(id).await
    }

    pub async fn update(&self, id: Uuid, req: ThreadPrefixUpdateRequest) -> Result<ThreadPrefix> {
        self.prefix_repo.update(id, &req).await
    }

    pub async fn delete(&self, id: Uuid) -> Result<()> {
        self.prefix_repo.delete(id).await
    }
}

pub struct ThreadService {
    thread_repo: ThreadRepository,
    category_repo: CategoryRepository,
    cache: Arc<MemoryCache>,
}

impl ThreadService {
    pub fn new(pool: PgPool, cache: Arc<MemoryCache>) -> Self {
        Self {
            thread_repo: ThreadRepository::new(pool.clone()),
            category_repo: CategoryRepository::new(pool),
            cache,
        }
    }

    pub async fn create(
        &self,
        req: CreateThreadRequest,
        author_id: Uuid,
    ) -> Result<ThreadWithDetails> {
        // Verify category exists and is active
        let category = self
            .category_repo
            .find_by_id(req.category_id)
            .await?
            .ok_or_else(|| anyhow!("Category not found"))?;

        if !category.is_active {
            return Err(anyhow!("Category is not active"));
        }

        // Verify prefix if provided
        if let Some(prefix_id) = req.prefix_id {
            // Could verify prefix belongs to category here
        }

        let base_slug = Self::generate_slug(&req.title);
        let slug = Self::ensure_unique_slug(&self.thread_repo, base_slug).await?;
        let now = Utc::now();

        // Build poll_options JSON if provided
        let poll_options = req.poll_options.map(|opts| {
            serde_json::json!({
                "options": opts,
                "votes": vec![0u64; opts.len()],
                "allow_multiple": false
            })
        });

        let thread = Thread {
            id: Uuid::new_v4(),
            category_id: req.category_id,
            forum_id: req.forum_id,
            author_id,
            title: req.title,
            slug,
            content: req.content,
            is_pinned: false,
            is_locked: false,
            view_count: 0,
            reply_count: 0,
            last_activity_at: now,
            created_at: now,
            updated_at: now,
            thread_type: req.thread_type.unwrap_or_default(),
            prefix_id: req.prefix_id,
            solution_post_id: None,
            poll_options,
            poll_closes_at: req.poll_closes_at,
            poll_public_votes: req.poll_public_votes.unwrap_or(false),
        };

        let created = self.thread_repo.create(&thread).await?;
        self.thread_repo
            .find_by_id(created.id)
            .await?
            .ok_or_else(|| anyhow!("Failed to fetch created thread"))
    }

    pub async fn get(&self, id: Uuid, increment_view: bool) -> Result<Option<ThreadWithDetails>> {
        let thread = self.thread_repo.find_by_id(id).await?;
        if thread.is_some() && increment_view {
            self.thread_repo.increment_view_count(id).await?;
        }
        Ok(thread)
    }

    pub async fn get_by_slug(
        &self,
        category_slug: &str,
        thread_slug: &str,
        increment_view: bool,
    ) -> Result<Option<ThreadWithDetails>> {
        let thread = self
            .thread_repo
            .find_by_slug(category_slug, thread_slug)
            .await?;
        if let Some(ref t) = thread {
            if increment_view {
                self.thread_repo.increment_view_count(t.thread.id).await?;
            }
        }
        Ok(thread)
    }

    pub async fn list(
        &self,
        category_id: Option<Uuid>,
        forum_id: Option<Uuid>,
        pagination: &PaginationParams,
        sort: Option<&str>,
        thread_type: Option<ThreadType>,
        prefix_id: Option<Uuid>,
    ) -> Result<PaginatedResponse<ThreadWithDetails>> {
        self.thread_repo
            .list(category_id, forum_id, pagination, sort, thread_type, prefix_id)
            .await
    }

    pub async fn search(
        &self,
        query: &str,
        category_id: Option<Uuid>,
        author_id: Option<Uuid>,
        thread_type: Option<ThreadType>,
        prefix_id: Option<Uuid>,
        is_solved: Option<bool>,
        date_from: Option<chrono::DateTime<chrono::Utc>>,
        date_to: Option<chrono::DateTime<chrono::Utc>>,
        sort: Option<SearchSort>,
        sort_dir: Option<SortDirection>,
        pagination: &PaginationParams,
        search_in: Option<String>,
        author_username: Option<String>,
        tag: Option<String>,
        include_replies: Option<bool>,
    ) -> Result<PaginatedResponse<ThreadWithDetails>> {
        self.thread_repo
            .search(
                query,
                category_id,
                author_id,
                thread_type,
                prefix_id,
                is_solved,
                date_from,
                date_to,
                sort,
                sort_dir,
                pagination,
                search_in,
                author_username,
                tag,
                include_replies,
            )
            .await
    }

    pub async fn search_suggestions(&self, query: &str, limit: i64) -> Result<Vec<SearchSuggestion>> {
        self.thread_repo.search_suggestions(query, limit).await
    }

    pub async fn vote_poll(
        &self,
        thread_id: Uuid,
        user_id: Uuid,
        option_id: Uuid,
    ) -> Result<PollResults> {
        // Check if thread exists and is a poll
        let thread = self
            .thread_repo
            .find_by_id(thread_id)
            .await?
            .ok_or_else(|| anyhow!("Thread not found"))?;

        if thread.thread.thread_type != ThreadType::Poll {
            return Err(anyhow!("Thread is not a poll"));
        }

        // Check if poll is closed
        if let Some(closes_at) = thread.thread.poll_closes_at {
            if chrono::Utc::now() > closes_at {
                return Err(anyhow!("Poll is closed"));
            }
        }

        // Get poll options
        let poll_options = self.thread_repo.get_poll_options(thread_id).await?;

        // Vote
        self.thread_repo.vote_poll(thread_id, user_id, option_id).await?;

        // Get updated options with user vote status
        let updated_options = self.thread_repo.get_poll_options(thread_id).await?;
        
        // Check user's vote
        let user_vote = self.thread_repo.get_user_poll_vote(thread_id, user_id).await?;

        // Build results
        let total_votes: i64 = poll_options.iter().map(|o| o.vote_count).sum();
        let options = poll_options
            .into_iter()
            .map(|opt| {
                let percentage = if total_votes > 0 {
                    (opt.vote_count as f64 / total_votes as f64) * 100.0
                } else {
                    0.0
                };
                PollOptionResult {
                    text: opt.text,
                    votes: opt.vote_count as u64,
                    percentage,
                }
            })
            .collect();

        let user_vote = if let Some(voted_option_id) = user_vote {
            updated_options.iter().position(|o| o.id == voted_option_id)
        } else {
            None
        };

        Ok(PollResults {
            options,
            total_votes: total_votes as u64,
            user_vote,
        })
    }

    pub async fn get_poll_results(&self, thread_id: Uuid, user_id: Option<Uuid>) -> Result<PollResults> {
        let poll_options = self.thread_repo.get_poll_options(thread_id).await?;
        
        let total_votes: i64 = poll_options.iter().map(|o| o.vote_count).sum();
        let options = poll_options
            .into_iter()
            .map(|opt| {
                let percentage = if total_votes > 0 {
                    (opt.vote_count as f64 / total_votes as f64) * 100.0
                } else {
                    0.0
                };
                PollOptionResult {
                    text: opt.text,
                    votes: opt.vote_count as u64,
                    percentage,
                }
            })
            .collect();

        let user_vote = if let Some(user_id) = user_id {
            self.thread_repo.get_user_poll_vote(thread_id, user_id).await?
        } else {
            None
        };

        let user_vote = if let Some(voted_option_id) = user_vote {
            // Find the index of the voted option
            // This would need to be implemented based on the actual option IDs
            None // Simplified for now
        } else {
            None
        };

        Ok(PollResults {
            options,
            total_votes: total_votes as u64,
            user_vote,
        })
    }

    pub async fn update(
        &self,
        id: Uuid,
        req: UpdateThreadRequest,
        actor_id: Uuid,
        actor_role: UserRole,
    ) -> Result<ThreadWithDetails> {
        let thread = self
            .thread_repo
            .find_by_id(id)
            .await?
            .ok_or_else(|| anyhow!("Thread not found"))?;

        // Check permissions: author or moderator/admin
        if thread.thread.author_id != actor_id
            && !matches!(actor_role, UserRole::Admin | UserRole::Moderator)
        {
            return Err(anyhow!("Insufficient permissions"));
        }

        // Only moderators/admins can pin/lock
        if req.is_pinned.is_some() || req.is_locked.is_some() {
            if !matches!(actor_role, UserRole::Admin | UserRole::Moderator) {
                return Err(anyhow!("Insufficient permissions"));
            }
        }

        self.thread_repo.update(id, &req).await?;
        self.thread_repo
            .find_by_id(id)
            .await?
            .ok_or_else(|| anyhow!("Failed to fetch updated thread"))
    }

    /// Lock or unlock a thread
    /// - `locked: true` to lock, `locked: false` to unlock
    /// - Thread creators can lock/unlock their own threads
    /// - Moderators/admins can lock/unlock any thread
    pub async fn lock_unlock_thread(
        &self,
        id: Uuid,
        actor_id: Uuid,
        actor_role: UserRole,
        locked: bool,
    ) -> Result<ThreadWithDetails> {
        let thread = self
            .thread_repo
            .find_by_id(id)
            .await?
            .ok_or_else(|| anyhow!("Thread not found"))?;

        // Check permissions: author can lock/unlock own thread, admins/mods can do any
        let can_manage = thread.thread.author_id == actor_id
            || matches!(actor_role, UserRole::Admin | UserRole::Moderator);

        if !can_manage {
            return Err(anyhow!("Insufficient permissions"));
        }

        self.thread_repo
            .update_lock(id, locked)
            .await?;

        self.thread_repo
            .find_by_id(id)
            .await?
            .ok_or_else(|| anyhow!("Failed to fetch updated thread"))
    }

    /// Bookmark a thread for a user
    pub async fn bookmark_thread(&self, user_id: Uuid, thread_id: Uuid) -> Result<()> {
        self.thread_repo.bookmark_thread(user_id, thread_id).await
    }

    /// Unbookmark a thread for a user
    pub async fn unbookmark_thread(&self, user_id: Uuid, thread_id: Uuid) -> Result<()> {
        self.thread_repo.unbookmark_thread(user_id, thread_id).await
    }

    /// Check if a thread is bookmarked by a user
    pub async fn is_thread_bookmarked(&self, user_id: Uuid, thread_id: Uuid) -> Result<bool> {
        self.thread_repo.is_thread_bookmarked(user_id, thread_id).await
    }

    /// Get bookmarked threads for a user
    pub async fn get_bookmarked_threads(&self, user_id: Uuid, limit: i64) -> Result<Vec<ThreadWithDetails>> {
        self.thread_repo.get_bookmarked_threads(user_id, limit).await
    }

    pub async fn delete(&self, id: Uuid, actor_id: Uuid, actor_role: UserRole) -> Result<()> {
        let thread = self
            .thread_repo
            .find_by_id(id)
            .await?
            .ok_or_else(|| anyhow!("Thread not found"))?;

        if thread.thread.author_id != actor_id
            && !matches!(actor_role, UserRole::Admin | UserRole::Moderator)
        {
            return Err(anyhow!("Insufficient permissions"));
        }

        self.thread_repo.delete(id).await
    }

    fn generate_slug(title: &str) -> String {
        let base = title
            .to_lowercase()
            .chars()
            .map(|c| if c.is_alphanumeric() { c } else { '-' })
            .collect::<String>()
            .split('-')
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join("-");

        base
    }

    async fn ensure_unique_slug(repo: &ThreadRepository, base_slug: String) -> Result<String> {
        let mut slug = base_slug.clone();
        let mut counter = 1;
        
        while repo.find_by_slug_only(&slug).await?.is_some() {
            slug = format!("{}-{}", base_slug, counter);
            counter += 1;
        }
        
        Ok(slug)
    }
}

pub struct PostService {
    post_repo: PostRepository,
    thread_repo: ThreadRepository,
    cache: Arc<MemoryCache>,
}

impl PostService {
    pub fn new(pool: PgPool, cache: Arc<MemoryCache>) -> Self {
        Self {
            post_repo: PostRepository::new(pool.clone()),
            thread_repo: ThreadRepository::new(pool),
            cache,
        }
    }

    pub async fn create(
        &self,
        thread_id: Uuid,
        req: CreatePostRequest,
        author_id: Uuid,
    ) -> Result<PostWithAuthor> {
        let thread = self
            .thread_repo
            .find_by_id(thread_id)
            .await?
            .ok_or_else(|| anyhow!("Thread not found"))?;

        if thread.thread.is_locked {
            return Err(anyhow!("Thread is locked"));
        }

        let now = Utc::now();
        let post = Post {
            id: Uuid::new_v4(),
            thread_id,
            author_id,
            content: req.content,
            is_solution: false,
            created_at: now,
            updated_at: now,
            up_votes: 0,
            down_votes: 0,
        };

        let created = self.post_repo.create(&post).await?;
        self.post_repo
            .find_by_id(created.id, Some(author_id))
            .await?
            .ok_or_else(|| anyhow!("Failed to fetch created post"))
    }

    pub async fn list(
        &self,
        thread_id: Uuid,
        pagination: &PaginationParams,
        current_user_id: Option<Uuid>,
    ) -> Result<PaginatedResponse<PostWithAuthor>> {
        self.post_repo
            .list_by_thread(thread_id, pagination, current_user_id)
            .await
    }

    pub async fn update(
        &self,
        id: Uuid,
        req: UpdatePostRequest,
        actor_id: Uuid,
        actor_role: UserRole,
    ) -> Result<PostWithAuthor> {
        let post = self
            .post_repo
            .find_by_id(id, Some(actor_id))
            .await?
            .ok_or_else(|| anyhow!("Post not found"))?;

        if post.post.author_id != actor_id
            && !matches!(actor_role, UserRole::Admin | UserRole::Moderator)
        {
            return Err(anyhow!("Insufficient permissions"));
        }

        if let Some(content) = req.content {
            self.post_repo.update(id, &content).await?;
        }

        self.post_repo
            .find_by_id(id, Some(actor_id))
            .await?
            .ok_or_else(|| anyhow!("Failed to fetch updated post"))
    }

    pub async fn mark_solution(
        &self,
        id: Uuid,
        actor_id: Uuid,
        actor_role: UserRole,
    ) -> Result<PostWithAuthor> {
        let post = self
            .post_repo
            .find_by_id(id, Some(actor_id))
            .await?
            .ok_or_else(|| anyhow!("Post not found"))?;

        // Only thread author or moderator/admin can mark solution
        let thread = self
            .thread_repo
            .find_by_id(post.post.thread_id)
            .await?
            .ok_or_else(|| anyhow!("Thread not found"))?;

        if thread.thread.author_id != actor_id
            && !matches!(actor_role, UserRole::Admin | UserRole::Moderator)
        {
            return Err(anyhow!("Insufficient permissions"));
        }

        self.post_repo
            .mark_solution(id, post.post.thread_id, true)
            .await?;
        self.post_repo
            .find_by_id(id, Some(actor_id))
            .await?
            .ok_or_else(|| anyhow!("Failed to fetch updated post"))
    }

    pub async fn unmark_solution(
        &self,
        id: Uuid,
        actor_id: Uuid,
        actor_role: UserRole,
    ) -> Result<PostWithAuthor> {
        let post = self
            .post_repo
            .find_by_id(id, Some(actor_id))
            .await?
            .ok_or_else(|| anyhow!("Post not found"))?;

        let thread = self
            .thread_repo
            .find_by_id(post.post.thread_id)
            .await?
            .ok_or_else(|| anyhow!("Thread not found"))?;

        if thread.thread.author_id != actor_id
            && !matches!(actor_role, UserRole::Admin | UserRole::Moderator)
        {
            return Err(anyhow!("Insufficient permissions"));
        }

        self.post_repo
            .mark_solution(id, post.post.thread_id, false)
            .await?;
        self.post_repo
            .find_by_id(id, Some(actor_id))
            .await?
            .ok_or_else(|| anyhow!("Failed to fetch updated post"))
    }

    pub async fn delete(&self, id: Uuid, actor_id: Uuid, actor_role: UserRole) -> Result<()> {
        let post = self
            .post_repo
            .find_by_id(id, Some(actor_id))
            .await?
            .ok_or_else(|| anyhow!("Post not found"))?;

        if post.post.author_id != actor_id
            && !matches!(actor_role, UserRole::Admin | UserRole::Moderator)
        {
            return Err(anyhow!("Insufficient permissions"));
        }

        self.post_repo.delete(id, post.post.thread_id).await
    }

    /// Mark user as online
    pub async fn mark_user_online(&self, user_id: Uuid) -> Result<Option<User>> {
        self.user_repo.mark_user_online(user_id).await
    }

    /// Mark user as offline
    pub async fn mark_user_offline(&self, user_id: Uuid) -> Result<Option<User>> {
        self.user_repo.mark_user_offline(user_id).await
    }

    /// Get users currently online (active within the last N minutes)
    pub async fn get_online_users(&self, minutes: i64) -> Result<Vec<User>> {
        self.user_repo.get_online_users(minutes).await
    }

    /// Check if a specific user is online
    pub async fn is_user_online(&self, user_id: Uuid) -> Result<bool> {
        self.user_repo.is_user_online(user_id).await
    }

    /// Get count of currently online users
    pub async fn get_online_users_count(&self) -> Result<i64> {
        self.user_repo.get_online_users_count().await
    }

    /// Create a new conversation between two users
    pub async fn create_conversation(&self, user_id: Uuid, other_user_id: Uuid) -> Result<Conversation> {
        self.user_repo.create_conversation(user_id, other_user_id).await
    }

    /// Get conversations for a user
    pub async fn get_conversations(&self, user_id: Uuid, limit: i64) -> Result<Vec<ConversationWithParticipants>> {
        self.user_repo.get_conversations(user_id, limit).await
    }

    /// Add participant to conversation
    pub async fn add_participant(&self, conversation_id: Uuid, user_id: Uuid, role: UserRole) -> Result<()> {
        self.user_repo.add_participant(conversation_id, user_id, role).await
    }

    /// Remove participant from conversation
    pub async fn remove_participant(&self, conversation_id: Uuid, user_id: Uuid) -> Result<()> {
        self.user_repo.remove_participant(conversation_id, user_id).await
    }

    /// Create a new message in a conversation
    pub async fn create_message(&self, conversation_id: Uuid, sender_id: Uuid, recipient_id: Uuid, content: &str) -> Result<Message> {
        self.user_repo.create_message(conversation_id, sender_id, recipient_id, content).await
    }

    /// Get unread messages count for a user
    pub async fn get_unread_messages_count(&self, user_id: Uuid, conversation_id: Uuid) -> Result<i64> {
        self.user_repo.get_unread_messages_count(user_id, conversation_id).await
    }

    /// Get messages for a conversation
    pub async fn get_messages(&self, conversation_id: Uuid, user_id: Uuid, limit: i64) -> Result<Vec<MessageWithSender>> {
        self.user_repo.get_messages(conversation_id, user_id, limit).await
    }

    /// Mark message as read
    pub async fn mark_message_as_read(&self, message_id: Uuid, user_id: Uuid) -> Result<()> {
        self.user_repo.mark_message_as_read(message_id, user_id).await
    }
}

pub struct ReportService {
    report_repo: ReportRepository,
    thread_repo: ThreadRepository,
    post_repo: PostRepository,
}

impl ReportService {
    pub fn new(pool: PgPool) -> Self {
        Self {
            report_repo: ReportRepository::new(pool.clone()),
            thread_repo: ThreadRepository::new(pool.clone()),
            post_repo: PostRepository::new(pool),
        }
    }

    pub async fn create(&self, reporter_id: Uuid, req: CreateReportRequest) -> Result<Report> {
        let reason = req.reason.trim().to_string();
        if reason.is_empty() {
            return Err(anyhow!("Reason is required"));
        }

        let (thread_id, post_id) = match req.target_type {
            ReportTarget::Thread => {
                self.thread_repo
                    .find_by_id(req.target_id)
                    .await?
                    .ok_or_else(|| anyhow!("Thread not found"))?;
                (req.target_id, None)
            }
            ReportTarget::Post => {
                let post = self
                    .post_repo
                    .find_by_id(req.target_id, Some(reporter_id))
                    .await?
                    .ok_or_else(|| anyhow!("Post not found"))?;
                (post.post.thread_id, Some(req.target_id))
            }
        };

        let now = Utc::now();
        let report = Report {
            id: Uuid::new_v4(),
            reporter_id,
            target_type: req.target_type,
            thread_id,
            post_id,
            reason,
            status: ReportStatus::Pending,
            resolved_by: None,
            resolution_note: None,
            resolved_at: None,
            created_at: now,
            updated_at: now,
        };

        self.report_repo
            .create(&report)
            .await?
            .ok_or_else(|| anyhow!("Report already exists"))
    }

    pub async fn list(
        &self,
        actor_role: UserRole,
        status: Option<ReportStatus>,
        pagination: &PaginationParams,
    ) -> Result<PaginatedResponse<ReportWithContext>> {
        if !actor_role.is_moderator_or_admin() {
            return Err(anyhow!("Insufficient permissions"));
        }
        self.report_repo.list(status, pagination).await
    }

    pub async fn resolve(
        &self,
        id: Uuid,
        actor_id: Uuid,
        actor_role: UserRole,
        req: ResolveReportRequest,
    ) -> Result<ReportWithContext> {
        if !actor_role.is_moderator_or_admin() {
            return Err(anyhow!("Insufficient permissions"));
        }

        let note = req
            .resolution_note
            .as_deref()
            .map(str::trim)
            .filter(|note| !note.is_empty());

        self.report_repo
            .resolve(id, actor_id, note)
            .await?
            .ok_or_else(|| anyhow!("Report not found"))
    }
}

pub struct ReactionService {
    reaction_repo: ReactionRepository,
    post_repo: PostRepository,
    thread_repo: ThreadRepository,
    gamification: Option<Arc<dyn vasak_gamification::engine::GamificationEngine>>,
}

impl ReactionService {
    pub fn new(
        pool: PgPool,
        gamification: Option<Arc<dyn vasak_gamification::engine::GamificationEngine>>,
    ) -> Self {
        Self {
            reaction_repo: ReactionRepository::new(pool.clone()),
            post_repo: PostRepository::new(pool.clone()),
            thread_repo: ThreadRepository::new(pool),
            gamification,
        }
    }

    async fn emit_gamification_event(&self, event: vasak_gamification::events::GamificationEvent) {
        if let Some(gamification) = &self.gamification {
            let _ = gamification.process_event(event).await;
        }
    }

    pub async fn add_post_reaction(
        &self,
        post_id: Uuid,
        user_id: Uuid,
        reaction_type: ReactionType,
    ) -> Result<ReactionCountsResponse> {
        // Check if user already has this reaction
        let existing = self
            .reaction_repo
            .get_user_post_reaction(post_id, user_id)
            .await?;

        if existing == Some(reaction_type) {
            // Toggle off - remove reaction
            self.reaction_repo
                .remove_post_reaction(post_id, user_id, reaction_type)
                .await?;
        } else if existing.is_some() {
            // Change reaction type
            self.reaction_repo
                .remove_post_reaction(post_id, user_id, existing.unwrap())
                .await?;
            self.reaction_repo
                .add_post_reaction(post_id, user_id, reaction_type)
                .await?;
        } else {
            // New reaction
            self.reaction_repo
                .add_post_reaction(post_id, user_id, reaction_type)
                .await?;
        }

        // Get updated counts
        let counts = self.reaction_repo.get_post_reaction_counts(post_id).await?;
        let user_reaction = self
            .reaction_repo
            .get_user_post_reaction(post_id, user_id)
            .await?;

        // Emit gamification event for reaction received (only for new reactions, not toggles)
        // For simplicity, we emit on add only
        if counts
            .get("like")
            .unwrap_or(&serde_json::Value::Null)
            .as_i64()
            .unwrap_or(0)
            > 0
        {
            // Could emit ReactionReceived event here
        }

        Ok(ReactionCountsResponse {
            counts: counts
                .as_object()
                .unwrap()
                .iter()
                .map(|(k, v)| (k.clone(), v.as_i64().unwrap_or(0)))
                .collect(),
            user_reaction,
        })
    }

    pub async fn add_thread_reaction(
        &self,
        thread_id: Uuid,
        user_id: Uuid,
        reaction_type: ReactionType,
    ) -> Result<ReactionCountsResponse> {
        let existing = self
            .reaction_repo
            .get_user_thread_reaction(thread_id, user_id)
            .await?;

        if existing == Some(reaction_type) {
            self.reaction_repo
                .remove_thread_reaction(thread_id, user_id, reaction_type)
                .await?;
        } else if existing.is_some() {
            self.reaction_repo
                .remove_thread_reaction(thread_id, user_id, existing.unwrap())
                .await?;
            self.reaction_repo
                .add_thread_reaction(thread_id, user_id, reaction_type)
                .await?;
        } else {
            self.reaction_repo
                .add_thread_reaction(thread_id, user_id, reaction_type)
                .await?;
        }

        let counts = self
            .reaction_repo
            .get_thread_reaction_counts(thread_id)
            .await?;
        let user_reaction = self
            .reaction_repo
            .get_user_thread_reaction(thread_id, user_id)
            .await?;

        Ok(ReactionCountsResponse {
            counts: counts
                .as_object()
                .unwrap()
                .iter()
                .map(|(k, v)| (k.clone(), v.as_i64().unwrap_or(0)))
                .collect(),
            user_reaction,
        })
    }

    /// Check if user has reacted to a post with specific type
    pub async fn user_post_reaction_exists(
        &self,
        post_id: Uuid,
        user_id: Uuid,
        reaction_type: ReactionType,
    ) -> Result<bool> {
        self.reaction_repo
            .user_post_reaction_exists(post_id, user_id, reaction_type)
            .await
    }

    /// Check if user has reacted to a thread with specific type
    pub async fn user_thread_reaction_exists(
        &self,
        thread_id: Uuid,
        user_id: Uuid,
        reaction_type: ReactionType,
    ) -> Result<bool> {
        self.reaction_repo
            .user_thread_reaction_exists(thread_id, user_id, reaction_type)
            .await
    }

    /// Get post reaction counts filtered by type
    pub async fn get_post_reaction_counts_by_type(
        &self,
        post_id: Uuid,
        reaction_type: ReactionType,
    ) -> Result<i64> {
        self.reaction_repo
            .get_post_reaction_counts_by_type(post_id, reaction_type)
            .await
    }

    /// Get thread reaction counts filtered by type
    pub async fn get_thread_reaction_counts_by_type(
        &self,
        thread_id: Uuid,
        reaction_type: ReactionType,
    ) -> Result<i64> {
        self.reaction_repo
            .get_thread_reaction_counts_by_type(thread_id, reaction_type)
            .await
    }

    /// Get posts in a thread sorted by reaction count
    pub async fn get_thread_posts_by_reaction_count(
        &self,
        thread_id: Uuid,
        limit: i64,
    ) -> Result<Vec<(Post, i64)>> {
        self.thread_repo
            .get_thread_posts_by_reaction_count(thread_id, limit)
            .await
    }

    pub struct NotificationService {
    notification_repo: NotificationRepository,
}

impl NotificationService {
    pub fn new(pool: PgPool) -> Self {
        Self {
            notification_repo: NotificationRepository::new(pool),
        }
    }

    pub async fn create(&self, notification: Notification) -> Result<Notification> {
        self.notification_repo.create(&notification).await
    }

    pub async fn list(
        &self,
        user_id: Uuid,
        pagination: &PaginationParams,
        unread_only: bool,
    ) -> Result<PaginatedResponse<Notification>> {
        self.notification_repo
            .list(user_id, pagination, unread_only)
            .await
    }

    pub async fn get_unread_count(&self, user_id: Uuid) -> Result<i64> {
        self.notification_repo.get_unread_count(user_id).await
    }

    pub async fn mark_as_read(&self, notification_id: Uuid, user_id: Uuid) -> Result<()> {
        self.notification_repo
            .mark_as_read(notification_id, user_id)
            .await
    }

    pub async fn mark_multiple_as_read(
        &self,
        notification_ids: &[Uuid],
        user_id: Uuid,
    ) -> Result<()> {
        self.notification_repo
            .mark_multiple_as_read(notification_ids, user_id)
            .await
    }

    pub async fn get_unread_count_summary(
        &self,
        user_id: Uuid,
    ) -> Result<NotificationsSummaryResponse> {
        let unread_count = self.get_unread_count(user_id).await?;
        let notifications = self
            .list(
                user_id,
                &PaginationParams {
                    page: Some(1),
                    per_page: Some(10),
                },
                true,
            )
            .await?;
        Ok(NotificationsSummaryResponse {
            unread_count,
            notifications: notifications
                .data
                .into_iter()
                .map(|n| NotificationResponse {
                    id: n.id,
                    notification_type: n.notification_type,
                    title: n.title,
                    message: n.message,
                    data: n.data,
                    read_at: n.read_at,
                    created_at: n.created_at,
                })
                .collect(),
        })
    }

    // Helper to create notification for mention
    pub async fn notify_mention(
        &self,
        mentioned_user_id: Uuid,
        actor_id: Uuid,
        actor_username: &str,
        thread_id: Uuid,
        thread_title: &str,
        post_id: Option<Uuid>,
    ) -> Result<()> {
        let notification = Notification {
            id: Uuid::new_v4(),
            user_id: mentioned_user_id,
            notification_type: "mention".to_string(),
            title: format!("{} te mencionó", actor_username),
            message: Some(format!(
                "{} te mencionó en \"{}\"",
                actor_username, thread_title
            )),
            data: Some(serde_json::json!({
                "actor_id": actor_id,
                "thread_id": thread_id,
                "thread_title": thread_title,
                "post_id": post_id,
            })),
            read_at: None,
            created_at: Utc::now(),
        };
        self.create(notification).await?;
        Ok(())
    }

    // Helper for reaction notification
    pub async fn notify_reaction(
        &self,
        target_user_id: Uuid,
        actor_id: Uuid,
        actor_username: &str,
        reaction_type: ReactionType,
        content_type: &str, // "post" or "thread"
        content_id: Uuid,
        thread_id: Uuid,
        thread_title: &str,
    ) -> Result<()> {
        let notification = Notification {
            id: Uuid::new_v4(),
            user_id: target_user_id,
            notification_type: "reaction".to_string(),
            title: format!("{} reaccionó a tu {}", actor_username, content_type),
            message: Some(format!(
                "{} reaccionó con {} a tu {}",
                actor_username,
                reaction_type.to_str(),
                content_type
            )),
            data: Some(serde_json::json!({
                "actor_id": actor_id,
                "reaction_type": reaction_type.to_str(),
                "content_type": content_type,
                "content_id": content_id,
                "thread_id": thread_id,
                "thread_title": thread_title,
            })),
            read_at: None,
            created_at: Utc::now(),
        };
        self.create(notification).await?;
        Ok(())
    }

    // Helper for reply notification
    pub async fn notify_reply(
        &self,
        target_user_id: Uuid,
        actor_id: Uuid,
        actor_username: &str,
        thread_id: Uuid,
        thread_title: &str,
        post_id: Uuid,
    ) -> Result<()> {
        let notification = Notification {
            id: Uuid::new_v4(),
            user_id: target_user_id,
            notification_type: "reply".to_string(),
            title: format!("{} respondió en \"{}\"", actor_username, thread_title),
            message: Some(format!(
                "{} respondió en \"{}\"",
                actor_username, thread_title
            )),
            data: Some(serde_json::json!({
                "actor_id": actor_id,
                "thread_id": thread_id,
                "thread_title": thread_title,
                "post_id": post_id,
            })),
            read_at: None,
            created_at: Utc::now(),
        };
        self.create(notification).await?;
        Ok(())
    }

    // Helper for solution notification
    pub async fn notify_solution(
        &self,
        target_user_id: Uuid,
        actor_id: Uuid,
        actor_username: &str,
        thread_id: Uuid,
        thread_title: &str,
        post_id: Uuid,
    ) -> Result<()> {
        let notification = Notification {
            id: Uuid::new_v4(),
            user_id: target_user_id,
            notification_type: "solution".to_string(),
            title: "Tu respuesta fue marcada como solución".to_string(),
            message: Some(format!(
                "{} marcó tu respuesta como solución en \"{}\"",
                actor_username, thread_title
            )),
            data: Some(serde_json::json!({
                "actor_id": actor_id,
                "thread_id": thread_id,
                "thread_title": thread_title,
                "post_id": post_id,
            })),
            read_at: None,
            created_at: Utc::now(),
        };
        self.create(notification).await?;
        Ok(())
    }
}

pub struct WatchService {
    watch_repo: WatchRepository,
}

impl WatchService {
    pub fn new(pool: PgPool) -> Self {
        Self {
            watch_repo: WatchRepository::new(pool),
        }
    }

    pub async fn watch_thread(&self, thread_id: Uuid, user_id: Uuid) -> Result<ThreadWatch> {
        self.watch_repo.watch_thread(thread_id, user_id).await
    }

    pub async fn unwatch_thread(&self, thread_id: Uuid, user_id: Uuid) -> Result<()> {
        self.watch_repo.unwatch_thread(thread_id, user_id).await
    }

    pub async fn is_watching_thread(&self, thread_id: Uuid, user_id: Uuid) -> Result<bool> {
        self.watch_repo.is_watching_thread(thread_id, user_id).await
    }

    pub async fn get_thread_watchers(&self, thread_id: Uuid) -> Result<Vec<Uuid>> {
        self.watch_repo.get_thread_watchers(thread_id).await
    }

    pub async fn get_user_thread_watches(&self, user_id: Uuid) -> Result<Vec<ThreadWatch>> {
        self.watch_repo.get_user_thread_watches(user_id).await
    }

    pub async fn watch_user(&self, watcher_id: Uuid, watched_id: Uuid) -> Result<UserWatch> {
        self.watch_repo.watch_user(watcher_id, watched_id).await
    }

    pub async fn unwatch_user(&self, watcher_id: Uuid, watched_id: Uuid) -> Result<()> {
        self.watch_repo.unwatch_user(watcher_id, watched_id).await
    }

    pub async fn is_watching_user(&self, watcher_id: Uuid, watched_id: Uuid) -> Result<bool> {
        self.watch_repo
            .is_watching_user(watcher_id, watched_id)
            .await
    }
}
mod tests {
    use super::*;

    fn request(role: Option<UserRole>, is_active: Option<bool>) -> UpdateUserRequest {
        UpdateUserRequest { role, is_active }
    }

    #[test]
    fn un_admin_puede_cambiar_el_rol_de_otro_usuario() {
        let actor = Uuid::new_v4();
        let target = Uuid::new_v4();
        assert!(authorize_admin_change(
            actor,
            target,
            UserRole::Admin,
            &request(Some(UserRole::Moderator), None)
        )
        .is_ok());
    }

    #[test]
    fn un_admin_puede_desactivar_a_otro_usuario() {
        let actor = Uuid::new_v4();
        let target = Uuid::new_v4();
        assert!(authorize_admin_change(
            actor,
            target,
            UserRole::Admin,
            &request(None, Some(false))
        )
        .is_ok());
    }

    #[test]
    fn un_no_admin_no_puede_cambiar_usuarios() {
        for role in [UserRole::User, UserRole::Moderator] {
            let actor = Uuid::new_v4();
            let target = Uuid::new_v4();
            let result =
                authorize_admin_change(actor, target, role, &request(Some(UserRole::Admin), None));
            assert!(result.is_err());
        }
    }

    #[test]
    fn una_peticion_vacia_se_rechaza() {
        let actor = Uuid::new_v4();
        let target = Uuid::new_v4();
        assert!(
            authorize_admin_change(actor, target, UserRole::Admin, &request(None, None)).is_err()
        );
    }

    #[test]
    fn un_admin_no_puede_cambiar_su_propio_rol_ni_estado() {
        let actor = Uuid::new_v4();
        for req in [
            request(Some(UserRole::User), None),
            request(None, Some(false)),
            request(Some(UserRole::User), Some(false)),
        ] {
            assert!(authorize_admin_change(actor, actor, UserRole::Admin, &req).is_err());
        }
    }
}

pub mod resource_service;
pub use resource_service::ResourceService;
pub use resource_service::ResourceCategoryService;
