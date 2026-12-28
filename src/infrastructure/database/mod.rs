use crate::config::DatabaseConfig;
use crate::domain::models::{
    Notification, NotificationListParams, PaginatedResponse, PaginationParams, PollOption,
    PostReaction, ReactionType, SearchSuggestion, SearchSort, SortDirection, SuggestionType,
    ThreadReaction, ThreadWatch, UserWatch,
};
use sqlx::{postgres::PgPoolOptions, PgPool};
use std::time::Duration;
use uuid::Uuid;

pub async fn create_pool(config: &DatabaseConfig) -> anyhow::Result<PgPool> {
    let pool = PgPoolOptions::new()
        .max_connections(config.max_connections)
        .min_connections(config.min_connections)
        .acquire_timeout(Duration::from_secs(config.acquire_timeout))
        .idle_timeout(Duration::from_secs(config.idle_timeout))
        .max_lifetime(Duration::from_secs(config.max_lifetime))
        .connect(&config.url)
        .await?;

    sqlx::migrate!("./migrations").run(&pool).await?;

    Ok(pool)
}

pub mod repositories {
    use super::*;
    use crate::domain::models::*;
    use anyhow::{anyhow, Result};
    use chrono::{DateTime, Utc};
    use serde::{Deserialize, Serialize};
    use sqlx::Row;
    use uuid::Uuid;

    // Re-export domain types for use in repository implementations (also brings into module scope)
    pub use crate::domain::models::{
        Notification, NotificationListParams, PaginatedResponse, PaginationParams, PostReaction,
        ReactionType, ReportStatus, ReportTarget, ThreadPrefix, ThreadReaction, ThreadType,
        ThreadWatch, UserRole, UserWatch, VoteType,
        ModerationAction, ModerationLogWithContext, UserNoteWithContext, ModerationStats,
    };

    // Include resource repositories
    include!("repositories/resource_repository.rs");

    include!("repositories/conversation_repository.rs");
    include!("repositories/message_repository.rs");

    pub struct UserRepository {
        pool: PgPool,
    }

    impl UserRepository {
        pub fn new(pool: PgPool) -> Self {
            Self { pool }
        }

        pub async fn create(&self, user: &User) -> Result<User> {
            let row = sqlx::query(
                r#"
                INSERT INTO users (id, email, username, password_hash, display_name, role, is_email_verified, is_active, created_at, updated_at)
                VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
                RETURNING *
                "#,
            )
            .bind(user.id)
            .bind(&user.email)
            .bind(&user.username)
            .bind(&user.password_hash)
            .bind(&user.display_name)
            .bind(user.role as UserRole)
            .bind(user.is_email_verified)
            .bind(user.is_active)
            .bind(user.created_at)
            .bind(user.updated_at)
            .fetch_one(&self.pool)
            .await?;

            Ok(Self::row_to_user(&row))
        }

        pub async fn find_by_id(&self, id: Uuid) -> Result<Option<User>> {
            let row = sqlx::query("SELECT * FROM users WHERE id = $1")
                .bind(id)
                .fetch_optional(&self.pool)
                .await?;
            Ok(row.map(|r| Self::row_to_user(&r)))
        }

        pub async fn find_by_email(&self, email: &str) -> Result<Option<User>> {
            let row = sqlx::query("SELECT * FROM users WHERE email = $1")
                .bind(email)
                .fetch_optional(&self.pool)
                .await?;
            Ok(row.map(|r| Self::row_to_user(&r)))
        }

        pub async fn find_by_username(&self, username: &str) -> Result<Option<User>> {
            let row = sqlx::query("SELECT * FROM users WHERE username = $1")
                .bind(username)
                .fetch_optional(&self.pool)
                .await?;
            Ok(row.map(|r| Self::row_to_user(&r)))
        }

        pub async fn find_by_email_or_username(&self, identifier: &str) -> Result<Option<User>> {
            let row = sqlx::query("SELECT * FROM users WHERE email = $1 OR username = $1")
                .bind(identifier)
                .fetch_optional(&self.pool)
                .await?;
            Ok(row.map(|r| Self::row_to_user(&r)))
        }

        pub async fn search(&self, query: &str, limit: i64) -> Result<Vec<UserProfile>> {
            let rows = sqlx::query(
                r#"
                SELECT * FROM users
                WHERE search_vector @@ websearch_to_tsquery('spanish', $1)
                ORDER BY ts_rank_cd(search_vector, websearch_to_tsquery('spanish', $1)) DESC
                LIMIT $2
                "#,
            )
            .bind(query)
            .bind(limit)
            .fetch_all(&self.pool)
            .await?;
            Ok(rows
                .iter()
                .map(Self::row_to_user)
                .map(|u| u.into())
                .collect())
        }

        pub async fn list(
            &self,
            pagination: &PaginationParams,
            role: Option<UserRole>,
            is_active: Option<bool>,
        ) -> Result<PaginatedResponse<AdminUser>> {
            let total: i64 = sqlx::query_scalar(
                r#"
                SELECT COUNT(*) FROM users
                WHERE ($1::user_role IS NULL OR role = $1)
                AND ($2::boolean IS NULL OR is_active = $2)
                "#,
            )
            .bind(role)
            .bind(is_active)
            .fetch_one(&self.pool)
            .await?;

            let rows = sqlx::query(
                r#"
                SELECT * FROM users
                WHERE ($1::user_role IS NULL OR role = $1)
                AND ($2::boolean IS NULL OR is_active = $2)
                ORDER BY created_at DESC, id DESC
                LIMIT $3 OFFSET $4
                "#,
            )
            .bind(role)
            .bind(is_active)
            .bind(pagination.limit())
            .bind(pagination.offset())
            .fetch_all(&self.pool)
            .await?;

            let data = rows
                .iter()
                .map(Self::row_to_user)
                .map(AdminUser::from)
                .collect();
            Ok(PaginatedResponse::new(
                data,
                total,
                pagination.page(),
                pagination.per_page(),
            ))
        }

        pub async fn update_admin_fields(
            &self,
            id: Uuid,
            role: Option<UserRole>,
            is_active: Option<bool>,
        ) -> Result<Option<User>> {
            let row = sqlx::query(
                r#"
                UPDATE users
                SET role = COALESCE($1, role),
                    is_active = COALESCE($2, is_active),
                    updated_at = $3
                WHERE id = $4
                RETURNING *
                "#,
            )
            .bind(role)
            .bind(is_active)
            .bind(Utc::now())
            .bind(id)
            .fetch_optional(&self.pool)
            .await?;
            Ok(row.map(|row| Self::row_to_user(&row)))
        }

        pub async fn ban_user(
            &self,
            id: Uuid,
            reason: String,
            banned_until: Option<DateTime<Utc>>,
            banned_by: Option<Uuid>,
        ) -> Result<Option<User>> {
            let row = sqlx::query(
                r#"
                UPDATE users
                SET is_active = FALSE,
                    banned_until = $1,
                    ban_reason = $2,
                    banned_by = $3,
                    updated_at = $4
                WHERE id = $5
                RETURNING *
                "#,
            )
            .bind(banned_until)
            .bind(reason)
            .bind(banned_by)
            .bind(Utc::now())
            .bind(id)
            .fetch_optional(&self.pool)
            .await?;
            Ok(row.map(|row| Self::row_to_user(&row)))
        }

        pub async fn unban_user(
            &self,
            id: Uuid,
        ) -> Result<Option<User>> {
            let row = sqlx::query(
                r#"
                UPDATE users
                SET is_active = TRUE,
                    banned_until = NULL,
                    ban_reason = NULL,
                    banned_by = NULL,
                    updated_at = $1
                WHERE id = $2
                RETURNING *
                "#,
            )
            .bind(Utc::now())
            .bind(id)
            .fetch_optional(&self.pool)
            .await?;
            Ok(row.map(|row| Self::row_to_user(&row)))
        }

        pub async fn update_last_login(&self, id: Uuid) -> Result<()> {
            sqlx::query("UPDATE users SET last_login_at = $1, updated_at = $1 WHERE id = $2")
                .bind(Utc::now())
                .bind(id)
                .execute(&self.pool)
                .await?;
            Ok(())
        }

        pub async fn update_profile(
            &self,
            id: Uuid,
            display_name: Option<String>,
            bio: Option<String>,
            avatar_url: Option<String>,
        ) -> Result<User> {
            let row = sqlx::query(
                r#"
                UPDATE users 
                SET display_name = COALESCE($1, display_name),
                    bio = COALESCE($2, bio),
                    avatar_url = COALESCE($3, avatar_url),
                    updated_at = $4
                WHERE id = $5
                RETURNING *
                "#,
            )
            .bind(display_name)
            .bind(bio)
            .bind(avatar_url)
            .bind(Utc::now())
            .bind(id)
            .fetch_one(&self.pool)
            .await?;
            Ok(Self::row_to_user(&row))
        }

        pub async fn update_password(&self, id: Uuid, password_hash: &str) -> Result<()> {
            sqlx::query("UPDATE users SET password_hash = $1, updated_at = $2 WHERE id = $3")
                .bind(password_hash)
                .bind(Utc::now())
                .bind(id)
                .execute(&self.pool)
                .await?;
            Ok(())
        }

        pub async fn verify_email(&self, id: Uuid) -> Result<()> {
            sqlx::query("UPDATE users SET is_email_verified = true, updated_at = $1 WHERE id = $2")
                .bind(Utc::now())
                .bind(id)
                .execute(&self.pool)
                .await?;
            Ok(())
        }

        pub async fn get_gamification_profile(
            &self,
            id: Uuid,
        ) -> Result<Option<crate::domain::models::GamificationProfile>> {
            // Get base user data with gamification fields
            let user_row = sqlx::query(
                "SELECT id, total_xp, current_level, streak_days, last_activity_at, last_login_at FROM users WHERE id = $1"
            )
            .bind(id)
            .fetch_optional(&self.pool)
            .await?;

            let Some(user_row) = user_row else {
                return Ok(None);
            };

            let user_id: Uuid = user_row.get("id");
            let total_xp: i64 = user_row.get("total_xp");
            let current_level: i32 = user_row.get("current_level");
            let streak_days: i32 = user_row.get("streak_days");
            let last_activity_at: Option<DateTime<Utc>> = user_row.get("last_activity_at");
            let last_login_at: Option<DateTime<Utc>> = user_row.get("last_login_at");

            // Get gamification rank
            let gamification_rank = sqlx::query(
                r#"
                SELECT name, min_level, max_level, icon, color
                FROM gamification_ranks
                WHERE min_level <= $1
                ORDER BY min_level DESC
                LIMIT 1
                "#,
            )
            .bind(current_level)
            .fetch_optional(&self.pool)
            .await?
            .map(|row| crate::domain::models::GamificationRankInfo {
                name: row.get("name"),
                min_level: row.get("min_level"),
                max_level: row.get("max_level"),
                icon: row.get("icon"),
                color: row.get("color"),
            });

            // Get special ranks
            let special_ranks_rows = sqlx::query(
                r#"
                SELECT sr.name, sr.description, sr.icon, sr.color, usr.granted_at
                FROM user_special_ranks usr
                JOIN special_ranks sr ON usr.special_rank_id = sr.id
                WHERE usr.user_id = $1
                ORDER BY sr.sort_order
                "#,
            )
            .bind(user_id)
            .fetch_all(&self.pool)
            .await?;

            let special_ranks = special_ranks_rows
                .iter()
                .map(|row| crate::domain::models::SpecialRankInfo {
                    name: row.get("name"),
                    description: row.get("description"),
                    icon: row.get("icon"),
                    color: row.get("color"),
                    granted_at: row.get("granted_at"),
                })
                .collect();

            // Get recent achievements (up to 5)
            let achievement_rows = sqlx::query(
                r#"
                SELECT a.id, a.name, a.description, a.icon_url, ua.current_tier as tier, a.xp_reward, 
                       CASE 
                           WHEN ua.current_tier = 3 THEN ua.gold_unlocked_at
                           WHEN ua.current_tier = 2 THEN ua.silver_unlocked_at
                           WHEN ua.current_tier = 1 THEN ua.bronze_unlocked_at
                       END as unlocked_at
                FROM user_achievements ua
                JOIN achievements a ON ua.achievement_id = a.id
                WHERE ua.user_id = $1 AND ua.current_tier > 0
                ORDER BY unlocked_at DESC NULLS LAST, a.sort_order
                LIMIT 5
                "#,
            )
            .bind(user_id)
            .fetch_all(&self.pool)
            .await?;

            let recent_achievements = achievement_rows
                .iter()
                .filter_map(|row| {
                    let unlocked_at: Option<DateTime<Utc>> = row.get("unlocked_at");
                    unlocked_at.map(|unlocked_at| crate::domain::models::AchievementInfo {
                        id: row.get("id"),
                        name: row.get("name"),
                        description: row.get("description"),
                        icon_url: row.get("icon_url"),
                        tier: row.get("tier"),
                        xp_reward: row.get("xp_reward"),
                        unlocked_at,
                    })
                })
                .collect();

            // Calculate XP to next level using the same formula as vasak-gamification
            let xp_to_next_level = {
                let level = current_level as i64;
                let mut total = 0i64;
                for l in 1..=level {
                    let block = (l - 1) / 10;
                    let xp_per_level = 100 + block * 100;
                    total += xp_per_level;
                }
                let next_level_total = total + {
                    let block = level / 10;
                    100 + block * 100
                };
                (next_level_total - total_xp).max(0)
            };

            Ok(Some(crate::domain::models::GamificationProfile {
                user_id,
                total_xp,
                current_level,
                xp_to_next_level,
                streak_days,
                last_activity_at,
                last_login_at,
                gamification_rank,
                special_ranks,
                recent_achievements,
            }))
        }

        fn row_to_user(row: &sqlx::postgres::PgRow) -> User {
            User {
                id: row.get("id"),
                email: row.get("email"),
                username: row.get("username"),
                password_hash: row.get("password_hash"),
                display_name: row.get("display_name"),
                avatar_url: row.get("avatar_url"),
                bio: row.get("bio"),
                role: row.get("role"),
                is_email_verified: row.get("is_email_verified"),
                is_active: row.get("is_active"),
                last_login_at: row.get("last_login_at"),
                created_at: row.get("created_at"),
                updated_at: row.get("updated_at"),
                banned_until: row.get("banned_until"),
                ban_reason: row.get("ban_reason"),
                banned_by: row.get("banned_by"),
                total_xp: row.get("total_xp"),
                current_level: row.get("current_level"),
                streak_days: row.get("streak_days"),
                last_activity_at: row.get("last_activity_at"),
            }
        }

        // Moderation methods (Phase 7)
        pub async fn list_moderation_logs(
            &self,
            pagination: PaginationParams,
            params: ModerationLogListParams,
        ) -> Result<PaginatedResponse<ModerationLogWithContext>> {
            // Use a simpler approach with optional parameters
            let page = pagination.page.unwrap_or(1);
            let per_page = pagination.per_page.unwrap_or(20);
            let offset = (page - 1) * per_page;

            let rows = sqlx::query_as!(
                ModerationLogWithContext,
                r#"
                SELECT
                    ml.id,
                    ml.moderator_id,
                    u.username as moderator_username,
                    ml.target_user_id,
                    tu.username as target_username,
                    ml.target_thread_id,
                    t.title as target_thread_title,
                    ml.target_post_id,
                    CASE WHEN p.content IS NOT NULL AND length(p.content) > 100
                         THEN substr(p.content, 1, 100) || '...'
                         ELSE p.content
                    END as target_post_excerpt,
                    ml.action as "action: ModerationAction",
                    ml.reason,
                    ml.details,
                    ml.created_at
                FROM moderation_logs ml
                LEFT JOIN users u ON ml.moderator_id = u.id
                LEFT JOIN users tu ON ml.target_user_id = tu.id
                LEFT JOIN threads t ON ml.target_thread_id = t.id
                LEFT JOIN posts p ON ml.target_post_id = p.id
                WHERE (ml.moderator_id = $1 OR $1 IS NULL)
                  AND (ml.target_user_id = $2 OR $2 IS NULL)
                  AND (ml.action = $3 OR $3 IS NULL)
                  AND (ml.created_at >= $4 OR $4 IS NULL)
                  AND (ml.created_at <= $5 OR $5 IS NULL)
                ORDER BY ml.created_at DESC
                LIMIT $6 OFFSET $7
                "#,
                params.moderator_id,
                params.target_user_id,
                params.action as Option<ModerationAction>,
                params.date_from,
                params.date_to,
                per_page as i64,
                offset as i64
            )
            .fetch_all(&self.pool)
            .await?;

            // Get total count
            let total: i64 = sqlx::query_scalar!(
                r#"
                SELECT COUNT(*) FROM moderation_logs ml
                WHERE (ml.moderator_id = $1 OR $1 IS NULL)
                  AND (ml.target_user_id = $2 OR $2 IS NULL)
                  AND (ml.action = $3 OR $3 IS NULL)
                  AND (ml.created_at >= $4 OR $4 IS NULL)
                  AND (ml.created_at <= $5 OR $5 IS NULL)
                "#,
                params.moderator_id,
                params.target_user_id,
                params.action as Option<ModerationAction>,
                params.date_from,
                params.date_to
            )
            .fetch_one(&self.pool)
            .await?
            .unwrap_or(0);

            let total_pages = ((total as f64) / (per_page as f64)).ceil() as u32;

            Ok(PaginatedResponse {
                data: rows,
                total,
                page: page as u32,
                per_page: per_page as u32,
                total_pages,
            })
        }

        pub async fn get_moderation_stats(&self) -> Result<ModerationStats> {
            let row = sqlx::query(
                r#"
                SELECT
                    (SELECT COUNT(*) FROM moderation_logs WHERE action IN ('user_ban', 'user_suspend')) as total_bans,
                    (SELECT COUNT(*) FROM moderation_logs WHERE action = 'user_suspend') as total_suspensions,
                    (SELECT COUNT(*) FROM moderation_logs WHERE action = 'report_resolve') as total_reports_resolved,
                    (SELECT COUNT(*) FROM moderation_logs WHERE action = 'report_dismiss') as total_reports_pending,
                    (SELECT COUNT(*) FROM moderation_logs WHERE action IN ('thread_lock', 'thread_unlock')) as total_threads_locked,
                    (SELECT COUNT(*) FROM moderation_logs WHERE action = 'post_delete') as total_posts_deleted,
                    (SELECT COUNT(*) FROM moderation_logs WHERE created_at >= NOW() - INTERVAL '1 day') as actions_today,
                    (SELECT COUNT(*) FROM moderation_logs WHERE created_at >= NOW() - INTERVAL '7 day') as actions_this_week,
                    (SELECT COUNT(*) FROM moderation_logs WHERE created_at >= NOW() - INTERVAL '30 day') as actions_this_month
                "#,
            )
            .fetch_one(&self.pool)
            .await?;

            Ok(ModerationStats {
                total_bans: row.get::<i64, _>("total_bans") as u64,
                total_suspensions: row.get::<i64, _>("total_suspensions") as u64,
                total_reports_resolved: row.get::<i64, _>("total_reports_resolved") as u64,
                total_reports_pending: row.get::<i64, _>("total_reports_pending") as u64,
                total_threads_locked: row.get::<i64, _>("total_threads_locked") as u64,
                total_posts_deleted: row.get::<i64, _>("total_posts_deleted") as u64,
                actions_today: row.get::<i64, _>("actions_today") as u64,
                actions_this_week: row.get::<i64, _>("actions_this_week") as u64,
                actions_this_month: row.get::<i64, _>("actions_this_month") as u64,
            })
        }

        pub async fn create_user_note(
            &self,
            user_id: Uuid,
            moderator_id: Uuid,
            note: String,
            is_private: bool,
        ) -> Result<UserNoteWithContext> {
            let row = sqlx::query(
                r#"
                INSERT INTO user_notes (user_id, moderator_id, note, is_private)
                VALUES ($1, $2, $3, $4)
                RETURNING id, user_id, moderator_id, note, is_private, created_at, updated_at
                "#,
            )
            .bind(user_id)
            .bind(moderator_id)
            .bind(note)
            .bind(is_private)
            .fetch_one(&self.pool)
            .await?;

            let moderator: (String,) = sqlx::query_as("SELECT username FROM users WHERE id = $1")
                .bind(moderator_id)
                .fetch_one(&self.pool)
                .await?;
            let user: (String,) = sqlx::query_as("SELECT username FROM users WHERE id = $1")
                .bind(user_id)
                .fetch_one(&self.pool)
                .await?;

            Ok(UserNoteWithContext {
                id: row.get("id"),
                user_id: row.get("user_id"),
                username: user.0,
                moderator_id: row.get("moderator_id"),
                moderator_username: moderator.0,
                note: row.get("note"),
                is_private: row.get("is_private"),
                created_at: row.get("created_at"),
                updated_at: row.get("updated_at"),
            })
        }

        pub async fn get_user_notes(&self, user_id: Uuid) -> Result<Vec<UserNoteWithContext>> {
            let rows = sqlx::query(
                r#"
                SELECT un.*, u.username as moderator_username, usr.username as username
                FROM user_notes un
                JOIN users u ON un.moderator_id = u.id
                JOIN users usr ON un.user_id = usr.id
                WHERE un.user_id = $1
                ORDER BY un.created_at DESC
                "#,
            )
            .bind(user_id)
            .fetch_all(&self.pool)
            .await?;

            Ok(rows.into_iter().map(|row| UserNoteWithContext {
                id: row.get("id"),
                user_id: row.get("user_id"),
                username: row.get("username"),
                moderator_id: row.get("moderator_id"),
                moderator_username: row.get("moderator_username"),
                note: row.get("note"),
                is_private: row.get("is_private"),
                created_at: row.get("created_at"),
                updated_at: row.get("updated_at"),
            }).collect())
        }

        pub async fn update_user_note(
            &self,
            note_id: Uuid,
            note: Option<String>,
            is_private: Option<bool>,
        ) -> Result<UserNoteWithContext> {
            let row = sqlx::query(
                r#"
                UPDATE user_notes
                SET note = COALESCE($1, note),
                    is_private = COALESCE($2, is_private),
                    updated_at = $3
                WHERE id = $4
                RETURNING id, user_id, moderator_id, note, is_private, created_at, updated_at
                "#,
            )
            .bind(note)
            .bind(is_private)
            .bind(Utc::now())
            .bind(note_id)
            .fetch_optional(&self.pool)
            .await?
            .ok_or_else(|| anyhow!("Note not found"))?;

            let moderator: (String,) = sqlx::query_as("SELECT username FROM users WHERE id = $1")
                .bind(row.get::<Uuid, _>("moderator_id"))
                .fetch_one(&self.pool)
                .await?;
            let user: (String,) = sqlx::query_as("SELECT username FROM users WHERE id = $1")
                .bind(row.get::<Uuid, _>("user_id"))
                .fetch_one(&self.pool)
                .await?;

            Ok(UserNoteWithContext {
                id: row.get("id"),
                user_id: row.get("user_id"),
                username: user.0,
                moderator_id: row.get("moderator_id"),
                moderator_username: moderator.0,
                note: row.get("note"),
                is_private: row.get("is_private"),
                created_at: row.get("created_at"),
                updated_at: row.get("updated_at"),
            })
        }

        pub async fn delete_user_note(&self, note_id: Uuid) -> Result<()> {
            sqlx::query("DELETE FROM user_notes WHERE id = $1")
                .bind(note_id)
                .execute(&self.pool)
                .await?;
            Ok(())
        }
    }

    pub struct CategoryRepository {
        pool: PgPool,
    }

    impl CategoryRepository {
        pub fn new(pool: PgPool) -> Self {
            Self { pool }
        }

        pub async fn create(&self, category: &Category) -> Result<Category> {
            let row = sqlx::query(
                r#"
                INSERT INTO categories (id, name, slug, description, icon, color, sort_order, is_active, created_at, updated_at)
                VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
                RETURNING *
                "#,
            )
            .bind(category.id)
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

        pub async fn find_all(&self, include_inactive: bool) -> Result<Vec<Category>> {
            let query = if include_inactive {
                "SELECT * FROM categories ORDER BY sort_order, name"
            } else {
                "SELECT * FROM categories WHERE is_active = true ORDER BY sort_order, name"
            };
            let rows = sqlx::query(query).fetch_all(&self.pool).await?;
            Ok(rows.iter().map(Self::row_to_category).collect())
        }

        pub async fn find_by_id(&self, id: Uuid) -> Result<Option<Category>> {
            let row = sqlx::query("SELECT * FROM categories WHERE id = $1")
                .bind(id)
                .fetch_optional(&self.pool)
                .await?;
            Ok(row.map(|r| Self::row_to_category(&r)))
        }

        pub async fn find_by_slug(&self, slug: &str) -> Result<Option<Category>> {
            let row = sqlx::query("SELECT * FROM categories WHERE slug = $1")
                .bind(slug)
                .fetch_optional(&self.pool)
                .await?;
            Ok(row.map(|r| Self::row_to_category(&r)))
        }

        pub async fn update(
            &self,
            id: Uuid,
            req: &crate::domain::models::UpdateCategoryRequest,
        ) -> Result<Category> {
            let row = sqlx::query(
                r#"
                UPDATE categories 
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
            .bind(&req.name)
            .bind(&req.description)
            .bind(&req.icon)
            .bind(&req.color)
            .bind(req.sort_order)
            .bind(req.is_active)
            .bind(Utc::now())
            .bind(id)
            .fetch_one(&self.pool)
            .await?;
            Ok(Self::row_to_category(&row))
        }

        pub async fn delete(&self, id: Uuid) -> Result<()> {
            sqlx::query("DELETE FROM categories WHERE id = $1")
                .bind(id)
                .execute(&self.pool)
                .await?;
            Ok(())
        }

        pub async fn get_with_stats(
            &self,
            include_inactive: bool,
        ) -> Result<Vec<CategoryWithStats>> {
            let rows = sqlx::query(
                r#"
                SELECT 
                    c.*,
                    COUNT(DISTINCT t.id) as thread_count,
                    COUNT(DISTINCT p.id) as post_count,
                    (
                        SELECT jsonb_build_object(
                            'id', t2.id,
                            'title', t2.title,
                            'slug', t2.slug,
                            'author_username', u.username,
                            'reply_count', t2.reply_count,
                            'last_activity_at', t2.last_activity_at
                        )
                        FROM threads t2
                        JOIN users u ON t2.author_id = u.id
                        WHERE t2.category_id = c.id
                        ORDER BY t2.last_activity_at DESC
                        LIMIT 1
                    ) as last_thread,
                    (
                        SELECT jsonb_agg(jsonb_build_object(
                            'id', f.id,
                            'category_id', f.category_id,
                            'name', f.name,
                            'slug', f.slug,
                            'description', f.description,
                            'icon', f.icon,
                            'color', f.color,
                            'sort_order', f.sort_order,
                            'thread_count', f.thread_count,
                            'post_count', f.post_count,
                            'last_post_at', f.last_post_at,
                            'is_active', f.is_active
                        ) ORDER BY f.sort_order, f.name)
                        FROM forums f
                        WHERE f.category_id = c.id
                          AND ($1 OR f.is_active = true)
                    ) as forums
                FROM categories c
                LEFT JOIN threads t ON c.id = t.category_id
                LEFT JOIN posts p ON t.id = p.thread_id
                WHERE $1 OR c.is_active = true
                GROUP BY c.id
                ORDER BY c.sort_order, c.name
                "#,
            )
            .bind(include_inactive)
            .fetch_all(&self.pool)
            .await?;
            Ok(rows.iter().map(Self::row_to_category_with_stats).collect())
        }

        fn row_to_category(row: &sqlx::postgres::PgRow) -> Category {
            Category {
                id: row.get("id"),
                name: row.get("name"),
                slug: row.get("slug"),
                description: row.get("description"),
                icon: row.get("icon"),
                color: row.get("color"),
                sort_order: row.get("sort_order"),
                is_active: row.get("is_active"),
                created_at: row.get("created_at"),
                updated_at: row.get("updated_at"),
            }
        }

        fn row_to_category_with_stats(row: &sqlx::postgres::PgRow) -> CategoryWithStats {
            let last_thread: Option<serde_json::Value> = row.get("last_thread");
            let forums: Option<serde_json::Value> = row.get("forums");
            CategoryWithStats {
                id: row.get("id"),
                name: row.get("name"),
                slug: row.get("slug"),
                description: row.get("description"),
                icon: row.get("icon"),
                color: row.get("color"),
                sort_order: row.get("sort_order"),
                is_active: row.get("is_active"),
                thread_count: row.get("thread_count"),
                post_count: row.get("post_count"),
                last_thread: last_thread.and_then(|v| serde_json::from_value(v).ok()),
                forums: forums.and_then(|v| serde_json::from_value(v).ok()),
            }
        }

        pub async fn search(&self, query: &str, limit: i64) -> Result<Vec<Category>> {
            let rows = sqlx::query(
                r#"
                SELECT * FROM categories
                WHERE search_vector @@ websearch_to_tsquery('spanish', $1)
                AND is_active = true
                ORDER BY ts_rank_cd(search_vector, websearch_to_tsquery('spanish', $1)) DESC
                LIMIT $2
                "#,
            )
            .bind(query)
            .bind(limit)
            .fetch_all(&self.pool)
            .await?;
            Ok(rows.iter().map(Self::row_to_category).collect())
        }
    }

    pub struct ForumRepository {
        pool: PgPool,
    }

    impl ForumRepository {
        pub fn new(pool: PgPool) -> Self {
            Self { pool }
        }

        pub async fn create(&self, forum: &Forum) -> Result<Forum> {
            let row = sqlx::query(
                r#"
                INSERT INTO forums (id, category_id, name, slug, description, icon, color, sort_order, is_active, created_at, updated_at)
                VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
                RETURNING *
                "#,
            )
            .bind(forum.id)
            .bind(forum.category_id)
            .bind(&forum.name)
            .bind(&forum.slug)
            .bind(&forum.description)
            .bind(&forum.icon)
            .bind(&forum.color)
            .bind(forum.sort_order)
            .bind(forum.is_active)
            .bind(forum.created_at)
            .bind(forum.updated_at)
            .fetch_one(&self.pool)
            .await?;
            Ok(Self::row_to_forum(&row))
        }

        pub async fn list_by_category(&self, category_id: Uuid, include_inactive: bool) -> Result<Vec<Forum>> {
            let query = if include_inactive {
                "SELECT * FROM forums WHERE category_id = $1 ORDER BY sort_order, name"
            } else {
                "SELECT * FROM forums WHERE category_id = $1 AND is_active = true ORDER BY sort_order, name"
            };
            let rows = sqlx::query(query)
                .bind(category_id)
                .fetch_all(&self.pool)
                .await?;
            Ok(rows.iter().map(Self::row_to_forum).collect())
        }

        pub async fn find_by_id(&self, id: Uuid) -> Result<Option<Forum>> {
            let row = sqlx::query("SELECT * FROM forums WHERE id = $1")
                .bind(id)
                .fetch_optional(&self.pool)
                .await?;
            Ok(row.map(|r| Self::row_to_forum(&r)))
        }

        pub async fn find_by_slug(&self, category_id: Uuid, slug: &str) -> Result<Option<Forum>> {
            let row = sqlx::query("SELECT * FROM forums WHERE category_id = $1 AND slug = $2")
                .bind(category_id)
                .bind(slug)
                .fetch_optional(&self.pool)
                .await?;
            Ok(row.map(|r| Self::row_to_forum(&r)))
        }

        pub async fn update(
            &self,
            id: Uuid,
            req: &crate::domain::models::UpdateForumRequest,
        ) -> Result<Forum> {
            let row = sqlx::query(
                r#"
                UPDATE forums 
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
            .bind(&req.name)
            .bind(&req.description)
            .bind(&req.icon)
            .bind(&req.color)
            .bind(req.sort_order)
            .bind(req.is_active)
            .bind(Utc::now())
            .bind(id)
            .fetch_one(&self.pool)
            .await?;
            Ok(Self::row_to_forum(&row))
        }

        pub async fn delete(&self, id: Uuid) -> Result<()> {
            sqlx::query("DELETE FROM forums WHERE id = $1")
                .bind(id)
                .execute(&self.pool)
                .await?;
            Ok(())
        }

        fn row_to_forum(row: &sqlx::postgres::PgRow) -> Forum {
            Forum {
                id: row.get("id"),
                category_id: row.get("category_id"),
                name: row.get("name"),
                slug: row.get("slug"),
                description: row.get("description"),
                icon: row.get("icon"),
                color: row.get("color"),
                sort_order: row.get("sort_order"),
                thread_count: row.get("thread_count"),
                post_count: row.get("post_count"),
                last_post_at: row.get("last_post_at"),
                last_post_id: row.get("last_post_id"),
                is_active: row.get("is_active"),
                created_at: row.get("created_at"),
                updated_at: row.get("updated_at"),
            }
        }
    }

    pub struct ThreadPrefixRepository {
        pool: PgPool,
    }

    impl ThreadPrefixRepository {
        pub fn new(pool: PgPool) -> Self {
            Self { pool }
        }

        pub async fn create(&self, prefix: &ThreadPrefix) -> Result<ThreadPrefix> {
            let row = sqlx::query(
                r#"
                INSERT INTO thread_prefixes (id, category_id, name, slug, color, is_required, sort_order, created_at, updated_at)
                VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
                RETURNING *
                "#,
            )
            .bind(prefix.id)
            .bind(prefix.category_id)
            .bind(&prefix.name)
            .bind(&prefix.slug)
            .bind(&prefix.color)
            .bind(prefix.is_required)
            .bind(prefix.sort_order)
            .bind(prefix.created_at)
            .bind(prefix.updated_at)
            .fetch_one(&self.pool)
            .await?;
            Ok(Self::row_to_prefix(&row))
        }

        pub async fn list_by_category(&self, category_id: Uuid) -> Result<Vec<ThreadPrefix>> {
            let rows = sqlx::query(
                "SELECT * FROM thread_prefixes WHERE category_id = $1 ORDER BY sort_order, name",
            )
            .bind(category_id)
            .fetch_all(&self.pool)
            .await?;
            Ok(rows.iter().map(Self::row_to_prefix).collect())
        }

        pub async fn find_by_id(&self, id: Uuid) -> Result<Option<ThreadPrefix>> {
            let row = sqlx::query("SELECT * FROM thread_prefixes WHERE id = $1")
                .bind(id)
                .fetch_optional(&self.pool)
                .await?;
            Ok(row.map(|r| Self::row_to_prefix(&r)))
        }

        pub async fn find_by_slug(
            &self,
            category_id: Uuid,
            slug: &str,
        ) -> Result<Option<ThreadPrefix>> {
            let row =
                sqlx::query("SELECT * FROM thread_prefixes WHERE category_id = $1 AND slug = $2")
                    .bind(category_id)
                    .bind(slug)
                    .fetch_optional(&self.pool)
                    .await?;
            Ok(row.map(|r| Self::row_to_prefix(&r)))
        }

        pub async fn update(
            &self,
            id: Uuid,
            req: &crate::domain::models::ThreadPrefixUpdateRequest,
        ) -> Result<ThreadPrefix> {
            let row = sqlx::query(
                r#"
                UPDATE thread_prefixes
                SET name = COALESCE($1, name),
                    color = COALESCE($2, color),
                    is_required = COALESCE($3, is_required),
                    sort_order = COALESCE($4, sort_order),
                    updated_at = $5
                WHERE id = $6
                RETURNING *
                "#,
            )
            .bind(&req.name)
            .bind(&req.color)
            .bind(req.is_required)
            .bind(req.sort_order)
            .bind(Utc::now())
            .bind(id)
            .fetch_one(&self.pool)
            .await?;
            Ok(Self::row_to_prefix(&row))
        }

        pub async fn delete(&self, id: Uuid) -> Result<()> {
            sqlx::query("DELETE FROM thread_prefixes WHERE id = $1")
                .bind(id)
                .execute(&self.pool)
                .await?;
            Ok(())
        }

        fn row_to_prefix(row: &sqlx::postgres::PgRow) -> ThreadPrefix {
            ThreadPrefix {
                id: row.get("id"),
                category_id: row.get("category_id"),
                name: row.get("name"),
                slug: row.get("slug"),
                color: row.get("color"),
                is_required: row.get("is_required"),
                sort_order: row.get("sort_order"),
                created_at: row.get("created_at"),
                updated_at: row.get("updated_at"),
            }
        }
    }

    #[derive(Debug, Serialize)]
    pub struct CategoryWithStats {
        pub id: Uuid,
        pub name: String,
        pub slug: String,
        pub description: Option<String>,
        pub icon: Option<String>,
        pub color: Option<String>,
        pub sort_order: i32,
        pub is_active: bool,
        pub thread_count: i64,
        pub post_count: i64,
        pub last_thread: Option<ThreadSummary>,
        pub forums: Option<Vec<ForumResponse>>,
    }

    #[derive(Debug, Serialize, Deserialize)]
    pub struct ThreadSummary {
        pub id: Uuid,
        pub title: String,
        pub slug: String,
        pub author_username: String,
        pub reply_count: i64,
        pub last_activity_at: DateTime<Utc>,
    }

    pub struct ThreadRepository {
        pool: PgPool,
    }

    impl ThreadRepository {
        pub fn new(pool: PgPool) -> Self {
            Self { pool }
        }

        pub async fn create(&self, thread: &Thread) -> Result<Thread> {
            let row = sqlx::query(
                r#"
                INSERT INTO threads (id, category_id, forum_id, author_id, title, slug, content, is_pinned, is_locked, view_count, reply_count, last_activity_at, created_at, updated_at, thread_type, prefix_id, solution_post_id, poll_options, poll_closes_at, poll_public_votes)
                VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18, $19, $20)
                RETURNING *
                "#,
            )
            .bind(thread.id)
            .bind(thread.category_id)
            .bind(thread.forum_id)
            .bind(thread.author_id)
            .bind(&thread.title)
            .bind(&thread.slug)
            .bind(&thread.content)
            .bind(thread.is_pinned)
            .bind(thread.is_locked)
            .bind(thread.view_count)
            .bind(thread.reply_count)
            .bind(thread.last_activity_at)
            .bind(thread.created_at)
            .bind(thread.updated_at)
            .bind(thread.thread_type)
            .bind(thread.prefix_id)
            .bind(thread.solution_post_id)
            .bind(&thread.poll_options)
            .bind(thread.poll_closes_at)
            .bind(thread.poll_public_votes)
            .fetch_one(&self.pool)
            .await?;
            Ok(Self::row_to_thread(&row))
        }

        pub async fn find_by_id(&self, id: Uuid) -> Result<Option<ThreadWithDetails>> {
            let row = sqlx::query(
                r#"
                SELECT 
                    t.*,
                    c.name as category_name,
                    c.slug as category_slug,
                    u.username as author_username,
                    u.display_name as author_display_name,
                    u.avatar_url as author_avatar_url,
                    tp.name as prefix_name,
                    tp.slug as prefix_slug,
                    tp.color as prefix_color
                FROM threads t
                JOIN categories c ON t.category_id = c.id
                JOIN users u ON t.author_id = u.id
                LEFT JOIN thread_prefixes tp ON t.prefix_id = tp.id
                WHERE t.id = $1
                "#,
            )
            .bind(id)
            .fetch_optional(&self.pool)
            .await?;
            Ok(row.map(|r| Self::row_to_thread_with_details(&r)))
        }

        pub async fn find_by_slug(
            &self,
            category_slug: &str,
            thread_slug: &str,
        ) -> Result<Option<ThreadWithDetails>> {
            let row = sqlx::query(
                r#"
                SELECT 
                    t.*,
                    c.name as category_name,
                    c.slug as category_slug,
                    u.username as author_username,
                    u.display_name as author_display_name,
                    u.avatar_url as author_avatar_url,
                    tp.name as prefix_name,
                    tp.slug as prefix_slug,
                    tp.color as prefix_color
                FROM threads t
                JOIN categories c ON t.category_id = c.id
                JOIN users u ON t.author_id = u.id
                LEFT JOIN thread_prefixes tp ON t.prefix_id = tp.id
                WHERE c.slug = $1 AND t.slug = $2
                "#,
            )
            .bind(category_slug)
            .bind(thread_slug)
            .fetch_optional(&self.pool)
            .await?;
            Ok(row.map(|r| Self::row_to_thread_with_details(&r)))
        }

        pub async fn find_by_slug_only(&self, slug: &str) -> Result<Option<Thread>> {
            let row = sqlx::query(
                r#"
                SELECT * FROM threads WHERE slug = $1
                "#,
            )
            .bind(slug)
            .fetch_optional(&self.pool)
            .await?;
            Ok(row.map(|r| Self::row_to_thread(&r)))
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
            let page = pagination.page();
            let per_page = pagination.per_page();
            let offset = pagination.offset();
            let limit = pagination.limit();

            let mut where_conditions = Vec::new();
            if let Some(cat_id) = category_id {
                where_conditions.push(format!("t.category_id = '{}'", cat_id));
            }
            if let Some(fid) = forum_id {
                where_conditions.push(format!("t.forum_id = '{}'", fid));
            }
            if let Some(tt) = thread_type {
                where_conditions.push(format!("t.thread_type = '{}'", tt.to_str()));
            }
            if let Some(pid) = prefix_id {
                where_conditions.push(format!("t.prefix_id = '{}'", pid));
            }

            let where_clause = if where_conditions.is_empty() {
                "".to_string()
            } else {
                format!("WHERE {}", where_conditions.join(" AND "))
            };

            let order_by = match sort {
                Some("newest") => "t.last_activity_at DESC",
                Some("oldest") => "t.created_at ASC",
                Some("most_replies") => "t.reply_count DESC",
                Some("most_views") => "t.view_count DESC",
                _ => "t.is_pinned DESC, t.last_activity_at DESC",
            };

            let count_query = format!("SELECT COUNT(*) FROM threads t {}", where_clause);
            let total: i64 = sqlx::query_scalar(&count_query)
                .fetch_one(&self.pool)
                .await?;

            let query = format!(
                r#"
                SELECT 
                    t.*,
                    c.name as category_name,
                    c.slug as category_slug,
                    u.username as author_username,
                    u.display_name as author_display_name,
                    u.avatar_url as author_avatar_url,
                    tp.name as prefix_name,
                    tp.slug as prefix_slug,
                    tp.color as prefix_color
                FROM threads t
                JOIN categories c ON t.category_id = c.id
                JOIN users u ON t.author_id = u.id
                LEFT JOIN thread_prefixes tp ON t.prefix_id = tp.id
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

            let data = rows.iter().map(Self::row_to_thread_with_details).collect();
            Ok(PaginatedResponse::new(data, total, page, per_page))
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
            sort: Option<crate::domain::models::SearchSort>,
            sort_dir: Option<crate::domain::models::SortDirection>,
            pagination: &PaginationParams,
            search_in: Option<String>,
            author_username: Option<String>,
            tag: Option<String>,
            include_replies: Option<bool>,
        ) -> Result<PaginatedResponse<ThreadWithDetails>> {
            let page = pagination.page();
            let per_page = pagination.per_page();
            let offset = pagination.offset();
            let limit = pagination.limit();

            let ts_query = "websearch_to_tsquery('spanish', $1)".to_string();

            let mut where_conditions = vec![format!("t.search_vector @@ {}", ts_query)];
            let mut param_index = 2;

            if let Some(_cat_id) = category_id {
                where_conditions.push(format!("t.category_id = ${}", param_index));
                param_index += 1;
            }

            if let Some(_auth_id) = author_id {
                where_conditions.push(format!("t.author_id = ${}", param_index));
                param_index += 1;
            }

            if let Some(_type) = thread_type {
                where_conditions.push(format!("t.thread_type = ${}", param_index));
                param_index += 1;
            }

            if let Some(_prefix) = prefix_id {
                where_conditions.push(format!("t.prefix_id = ${}", param_index));
                param_index += 1;
            }

            if let Some(_solved) = is_solved {
                where_conditions.push(format!("t.solution_post_id IS {} NULL", if is_solved.unwrap() { "NOT" } else { "" }));
            }

            if let Some(_from) = date_from {
                where_conditions.push(format!("t.created_at >= ${}", param_index));
                param_index += 1;
            }

            if let Some(_to) = date_to {
                where_conditions.push(format!("t.created_at <= ${}", param_index));
                param_index += 1;
            }

            if let Some(_search_in) = search_in {
                match _search_in.as_str() {
                    "title" => where_conditions.push(format!("t.title @@ {}", param_index)),
                    "content" => where_conditions.push(format!("t.content @@ {}", param_index)),
                    "both" => where_conditions.push(format("(t.title || ' ' || t.content) @@ {}", param_index)),
                    _ => {}
                }
                param_index += 1;
            }

            if let Some(_tag) = tag {
                where_conditions.push(format!("t.tags @> ARRAY[$${}]]::text[]", param_index));
                param_index += 1;
            }

            if let Some(_author_username) = author_username {
                where_conditions.push(format!("u.username = ${}", param_index));
                param_index += 1;
            }

            let where_clause = if where_conditions.is_empty() {
                "".to_string()
            } else {
                format!("WHERE {}", where_conditions.join(" AND "))
            };

            let count_query = format!("SELECT COUNT(*) FROM threads t {}", where_clause);
            let mut count_builder = sqlx::query_scalar(&count_query).bind(query);
            if let Some(cat_id) = category_id {
                count_builder = count_builder.bind(cat_id);
            }
            if let Some(auth_id) = author_id {
                count_builder = count_builder.bind(auth_id);
            }
            if let Some(t_type) = thread_type {
                count_builder = count_builder.bind(t_type as ThreadType);
            }
            if let Some(p_id) = prefix_id {
                count_builder = count_builder.bind(p_id);
            }
            if let Some(solved) = is_solved {
                count_builder = count_builder.bind(solved);
            }
            if let Some(from) = date_from {
                count_builder = count_builder.bind(from);
            }
            if let Some(to) = date_to {
                count_builder = count_builder.bind(to);
            }
            let total: i64 = count_builder.fetch_one(&self.pool).await?;

            // Determine ORDER BY clause
            let sort_field = match sort.unwrap_or(crate::domain::models::SearchSort::Relevance) {
                crate::domain::models::SearchSort::Relevance => "rank".to_string(),
                crate::domain::models::SearchSort::CreatedAt => "t.created_at".to_string(),
                crate::domain::models::SearchSort::LastActivityAt => "t.last_activity_at".to_string(),
                crate::domain::models::SearchSort::ViewCount => "t.view_count".to_string(),
                crate::domain::models::SearchSort::ReplyCount => "t.reply_count".to_string(),
                crate::domain::models::SearchSort::VoteCount => "(t.up_votes - t.down_votes)".to_string(),
            };
            let sort_direction = match sort_dir.unwrap_or(crate::domain::models::SortDirection::Desc) {
                crate::domain::models::SortDirection::Asc => "ASC",
                crate::domain::models::SortDirection::Desc => "DESC",
            };

            let search_query = format!(
                r#"
                SELECT 
                    t.*,
                    c.name as category_name,
                    c.slug as category_slug,
                    u.username as author_username,
                    u.display_name as author_display_name,
                    u.avatar_url as author_avatar_url,
                    tp.name as prefix_name,
                    tp.slug as prefix_slug,
                    tp.color as prefix_color,
                    ts_rank_cd(t.search_vector, {}) as rank
                FROM threads t
                JOIN categories c ON t.category_id = c.id
                JOIN users u ON t.author_id = u.id
                LEFT JOIN thread_prefixes tp ON t.prefix_id = tp.id
                {}
                ORDER BY {} {} NULLS LAST, t.is_pinned DESC, t.last_activity_at DESC
                LIMIT ${} OFFSET ${}
                "#,
                ts_query,
                where_clause,
                sort_field,
                sort_direction,
                param_index,
                param_index + 1
            );

            let mut query_builder = sqlx::query(&search_query).bind(query);
            if let Some(cat_id) = category_id {
                query_builder = query_builder.bind(cat_id);
            }
            if let Some(auth_id) = author_id {
                query_builder = query_builder.bind(auth_id);
            }
            if let Some(t_type) = thread_type {
                query_builder = query_builder.bind(t_type as ThreadType);
            }
            if let Some(p_id) = prefix_id {
                query_builder = query_builder.bind(p_id);
            }
            if let Some(solved) = is_solved {
                query_builder = query_builder.bind(solved);
            }
            if let Some(from) = date_from {
                query_builder = query_builder.bind(from);
            }
            if let Some(to) = date_to {
                query_builder = query_builder.bind(to);
            }
            if let Some(_search_in) = search_in {
                // search_in is used in WHERE clause, not as a direct bind
            }
            if let Some(_tag) = tag {
                // tag is used in WHERE clause, not as a direct bind
            }
            if let Some(_author_username) = author_username {
                // author_username is used in WHERE clause, not as a direct bind
            }
            query_builder = query_builder.bind(limit).bind(offset);

            let rows = query_builder.fetch_all(&self.pool).await?;

            let data = rows.iter().map(Self::row_to_thread_with_details).collect();
            Ok(PaginatedResponse::new(data, total, page, per_page))
        }

        // Search suggestions for autocomplete
        pub async fn search_suggestions(&self, query: &str, limit: i64) -> Result<Vec<SearchSuggestion>> {
            // Get query suggestions from thread titles
            let title_suggestions = sqlx::query(
                r#"
                SELECT DISTINCT
                    title as text,
                    'query' as suggestion_type,
                    COUNT(*) as count
                FROM threads
                WHERE title ILIKE $1
                GROUP BY title
                ORDER BY count DESC, title
                LIMIT $2
                "#,
            )
            .bind(format!("%{}%", query))
            .bind(limit)
            .fetch_all(&self.pool)
            .await?
            .into_iter()
            .map(|row| SearchSuggestion {
                text: row.get("text"),
                suggestion_type: SuggestionType::Query,
                count: Some(row.get("count")),
            })
            .collect::<Vec<_>>();

            // Get tag/prefix suggestions
            let prefix_suggestions = sqlx::query(
                r#"
                SELECT DISTINCT
                    tp.name as text,
                    'tag' as suggestion_type,
                    COUNT(t.id) as count
                FROM thread_prefixes tp
                JOIN threads t ON tp.id = t.prefix_id
                WHERE tp.name ILIKE $1
                GROUP BY tp.name
                ORDER BY count DESC, tp.name
                LIMIT $2
                "#,
            )
            .bind(format!("%{}%", query))
            .bind(limit)
            .fetch_all(&self.pool)
            .await?
            .into_iter()
            .map(|row| SearchSuggestion {
                text: row.get("text"),
                suggestion_type: SuggestionType::Tag,
                count: Some(row.get("count")),
            })
            .collect::<Vec<_>>();

            // Get author suggestions
            let author_suggestions = sqlx::query(
                r#"
                SELECT DISTINCT
                    u.username as text,
                    'author' as suggestion_type,
                    COUNT(t.id) as count
                FROM users u
                JOIN threads t ON u.id = t.author_id
                WHERE u.username ILIKE $1
                GROUP BY u.username
                ORDER BY count DESC, u.username
                LIMIT $2
                "#,
            )
            .bind(format!("%{}%", query))
            .bind(limit)
            .fetch_all(&self.pool)
            .await?
            .into_iter()
            .map(|row| SearchSuggestion {
                text: row.get("text"),
                suggestion_type: SuggestionType::Author,
                count: Some(row.get("count")),
            })
            .collect::<Vec<_>>();

            // Get category suggestions
            let category_suggestions = sqlx::query(
                r#"
                SELECT DISTINCT
                    c.name as text,
                    'category' as suggestion_type,
                    COUNT(t.id) as count
                FROM categories c
                JOIN threads t ON c.id = t.category_id
                WHERE c.name ILIKE $1
                GROUP BY c.name
                ORDER BY count DESC, c.name
                LIMIT $2
                "#,
            )
            .bind(format!("%{}%", query))
            .bind(limit)
            .fetch_all(&self.pool)
            .await?
            .into_iter()
            .map(|row| SearchSuggestion {
                text: row.get("text"),
                suggestion_type: SuggestionType::Category,
                count: Some(row.get("count")),
            })
            .collect::<Vec<_>>();

            let mut all_suggestions = Vec::new();
            all_suggestions.extend(title_suggestions);
            all_suggestions.extend(prefix_suggestions);
            all_suggestions.extend(author_suggestions);
            all_suggestions.extend(category_suggestions);

            // Sort by count descending and limit
            all_suggestions.sort_by(|a, b| {
                b.count.unwrap_or(0).cmp(&a.count.unwrap_or(0))
            });
            all_suggestions.truncate(limit as usize);

            Ok(all_suggestions)
        }

        pub async fn increment_view_count(&self, id: Uuid) -> Result<()> {
            sqlx::query("UPDATE threads SET view_count = view_count + 1 WHERE id = $1")
                .bind(id)
                .execute(&self.pool)
                .await?;
            Ok(())
        }

        // Poll voting methods
        pub async fn get_poll_options(&self, thread_id: Uuid) -> Result<Vec<PollOption>> {
            let rows = sqlx::query(
                r#"
                SELECT id, thread_id, text, vote_count
                FROM poll_options
                WHERE thread_id = $1
                ORDER BY created_at
                "#,
            )
            .bind(thread_id)
            .fetch_all(&self.pool)
            .await?;

            Ok(rows
                .into_iter()
                .map(|row| PollOption {
                    id: row.get("id"),
                    text: row.get("text"),
                    vote_count: row.get("vote_count"),
                    voted: false, // Will be set by service layer
                })
                .collect())
        }

        pub async fn vote_poll(&self, thread_id: Uuid, user_id: Uuid, option_id: Uuid) -> Result<()> {
            let mut tx = self.pool.begin().await?;

            // Check if user already voted on this thread's poll
            let existing: Option<Uuid> = sqlx::query_scalar(
                r#"
                SELECT pv.poll_option_id
                FROM poll_votes pv
                JOIN poll_options po ON pv.poll_option_id = po.id
                WHERE po.thread_id = $1 AND pv.user_id = $2
                "#,
            )
            .bind(thread_id)
            .bind(user_id)
            .fetch_optional(&mut *tx)
            .await?;

            if let Some(existing_option_id) = existing {
                if existing_option_id == option_id {
                    // User is removing their vote
                    sqlx::query(
                        "DELETE FROM poll_votes WHERE poll_option_id = $1 AND user_id = $2"
                    )
                    .bind(option_id)
                    .bind(user_id)
                    .execute(&mut *tx)
                    .await?;

                    sqlx::query(
                        "UPDATE poll_options SET vote_count = vote_count - 1 WHERE id = $1"
                    )
                    .bind(option_id)
                    .execute(&mut *tx)
                    .await?;
                } else {
                    // User is changing their vote
                    sqlx::query(
                        "DELETE FROM poll_votes WHERE poll_option_id = $1 AND user_id = $2"
                    )
                    .bind(existing_option_id)
                    .bind(user_id)
                    .execute(&mut *tx)
                    .await?;

                    sqlx::query(
                        "UPDATE poll_options SET vote_count = vote_count - 1 WHERE id = $1"
                    )
                    .bind(existing_option_id)
                    .execute(&mut *tx)
                    .await?;

                    sqlx::query(
                        "INSERT INTO poll_votes (poll_option_id, user_id, thread_id) VALUES ($1, $2, $3)"
                    )
                    .bind(option_id)
                    .bind(user_id)
                    .bind(thread_id)
                    .execute(&mut *tx)
                    .await?;

                    sqlx::query(
                        "UPDATE poll_options SET vote_count = vote_count + 1 WHERE id = $1"
                    )
                    .bind(option_id)
                    .execute(&mut *tx)
                    .await?;
                }
            } else {
                // New vote
                sqlx::query(
                    "INSERT INTO poll_votes (poll_option_id, user_id, thread_id) VALUES ($1, $2, $3)"
                )
                .bind(option_id)
                .bind(user_id)
                .bind(thread_id)
                .execute(&mut *tx)
                .await?;

                sqlx::query(
                    "UPDATE poll_options SET vote_count = vote_count + 1 WHERE id = $1"
                )
                .bind(option_id)
                .execute(&mut *tx)
                .await?;
            }



            // Grant XP to thread author for new vote
            let xp_to_grant = vote_type.xp_weight();
            let post_author_id = sqlx::query_as::<_, crate::domain::models::Uuid>(
                "SELECT author_id FROM threads WHERE id = $1"
            )
            .bind(thread_id)
            .fetch_optional(&*tx)
            .await??;

            let _ = sqlx::query(
                "UPDATE users SET total_xp = total_xp + $1, updated_at = NOW() WHERE id = $2"
            )
            .bind(xp_to_grant)
            .bind(post_author_id)
            .execute(&mut *tx)
            .await?;

            // Record XP transaction
            let _ = sqlx::query(
                "INSERT INTO xp_transactions (id, user_id, xp_source_type, multiplier_applied, created_at) VALUES (gen_random_uuid(), $1, 'poll_vote', 1.0, NOW())"
            )
            .bind(post_author_id)
            .execute(&mut *tx)
            .await?;            tx.commit().await?;
            Ok(())
        }

        pub async fn get_user_poll_vote(&self, thread_id: Uuid, user_id: Uuid) -> Result<Option<Uuid>> {
            let option_id: Option<Uuid> = sqlx::query_scalar(
                r#"
                SELECT pv.poll_option_id
                FROM poll_votes pv
                JOIN poll_options po ON pv.poll_option_id = po.id
                WHERE po.thread_id = $1 AND pv.user_id = $2
                "#,
            )
            .bind(thread_id)
            .bind(user_id)
            .fetch_optional(&self.pool)
            .await?;

            Ok(option_id)
        }

        pub async fn update(&self, id: Uuid, req: &UpdateThreadRequest) -> Result<Thread> {
            let row = sqlx::query(
                r#"
                UPDATE threads 
                SET title = COALESCE($1, title),
                    content = COALESCE($2, content),
                    is_pinned = COALESCE($3, is_pinned),
                    is_locked = COALESCE($4, is_locked),
                    thread_type = COALESCE($5, thread_type),
                    prefix_id = COALESCE($6, prefix_id),
                    updated_at = $7
                WHERE id = $8
                RETURNING *
                "#,
            )
            .bind(&req.title)
            .bind(&req.content)
            .bind(req.is_pinned)
            .bind(req.is_locked)
            .bind(req.thread_type)
            .bind(req.prefix_id)
            .bind(Utc::now())
            .bind(id)
            .fetch_one(&self.pool)
            .await?;
            Ok(Self::row_to_thread(&row))
        }

        pub async fn delete(&self, id: Uuid) -> Result<()> {
            sqlx::query("DELETE FROM threads WHERE id = $1")
                .bind(id)
                .execute(&self.pool)
                .await?;
            Ok(())
        }

        fn row_to_thread(row: &sqlx::postgres::PgRow) -> Thread {
            Thread {
                id: row.get("id"),
                category_id: row.get("category_id"),
                forum_id: row.get("forum_id"),
                author_id: row.get("author_id"),
                title: row.get("title"),
                slug: row.get("slug"),
                content: row.get("content"),
                is_pinned: row.get("is_pinned"),
                is_locked: row.get("is_locked"),
                view_count: row.get("view_count"),
                reply_count: row.get("reply_count"),
                last_activity_at: row.get("last_activity_at"),
                created_at: row.get("created_at"),
                updated_at: row.get("updated_at"),
                thread_type: row.get("thread_type"),
                prefix_id: row.get("prefix_id"),
                solution_post_id: row.get("solution_post_id"),
                poll_options: row.get("poll_options"),
                poll_closes_at: row.get("poll_closes_at"),
                poll_public_votes: row.get("poll_public_votes"),
            }
        }

        /// Bookmark a thread for a user
        pub async fn bookmark_thread(&self, user_id: Uuid, thread_id: Uuid) -> Result<()> {
            // Check if already bookmarked
            let already_exists = sqlx::query_scalar::<_, i64>(
                r#"
                SELECT COUNT(*) FROM thread_bookmarks WHERE user_id = $1 AND thread_id = $2
                "#,
            )
            .bind(user_id)
            .bind(thread_id)
            .fetch_one(&self.pool)
            .await?;

            if already_exists > 0 {
                return Err(anyhow!("Thread already bookmarked"));
            }

            sqlx::query(
                r#"
                INSERT INTO thread_bookmarks (id, user_id, thread_id, created_at)
                VALUES (gen_random_uuid(), $1, $2, NOW())
                "#,
            )
            .bind(user_id)
            .bind(thread_id)
            .execute(&self.pool)
            .await?;

            Ok(())
        }

        /// Unbookmark a thread for a user
        pub async fn unbookmark_thread(&self, user_id: Uuid, thread_id: Uuid) -> Result<()> {
            let result = sqlx::query(
                r#"
                DELETE FROM thread_bookmarks WHERE user_id = $1 AND thread_id = $2
                "#,
            )
            .bind(user_id)
            .bind(thread_id)
            .execute(&self.pool)
            .await?;

            Ok(())
        }

        /// Check if a thread is bookmarked by a user
        pub async fn is_thread_bookmarked(&self, user_id: Uuid, thread_id: Uuid) -> Result<bool> {
            let count = sqlx::query_scalar::<_, i64>(
                r#"
                SELECT COUNT(*) FROM thread_bookmarks WHERE user_id = $1 AND thread_id = $2
                "#,
            )
            .bind(user_id)
            .bind(thread_id)
            .fetch_one(&self.pool)
            .await?;

            Ok(count > 0)
        }

        /// Get bookmarked threads for a user
        pub async fn get_bookmarked_threads(&self, user_id: Uuid, limit: i64) -> Result<Vec<ThreadWithDetails>> {
            let rows = sqlx::query_as(
                r#"
                SELECT t.*, 
                       CASE WHEN ui.user_id IS NOT NULL THEN TRUE ELSE FALSE END as is_bookmarked
                FROM threads t
                LEFT JOIN thread_bookmarks ui ON t.id = ui.thread_id AND ui.user_id = $1
                WHERE t.id != $1
                ORDER BY ui.created_at DESC
                LIMIT $2
                "#,
            )
            .bind(user_id)
            .bind(limit)
            .fetch_all(&self.pool)
            .await?;

            Ok(rows
                .into_iter()
                .map(|(thread, is_bookmarked)| thread)
                .collect())
        }

        /// Update only the is_locked field for a thread
        pub async fn update_lock(&self, id: Uuid, locked: bool) -> Result<()> {
            sqlx::query(
                r#"
                UPDATE threads
                SET is_locked = $1, updated_at = NOW()
                WHERE id = $2
                "#,
            )
            .bind(locked)
            .bind(id)
            .execute(&self.pool)
            .await?;
            Ok(())
        }

        /// Create a new conversation between two users
        pub async fn create_conversation(&self, user_id: Uuid, other_user_id: Uuid) -> Result<Conversation> {
            // Prevent creating conversation with self
            if user_id == other_user_id {
                return Err(anyhow!("Cannot create conversation with yourself"));
            }

            // Check if conversation already exists
            let existing = sqlx::query_scalar::<_, i64>(
                r#"
                SELECT COUNT(*) FROM conversation_participants 
                WHERE conversation_id IN (
                    SELECT conversation_id FROM conversation_participants 
                    WHERE user_id = $1 AND user_id = $2
                )
                AND user_id IN ($1, $2)
                GROUP BY conversation_id
                HAVING COUNT(DISTINCT user_id) = 2
                "#,
            )
            .bind(user_id)
            .bind(other_user_id)
            .fetch_one(&self.pool)
            .await?;

            if existing > 0 {
                // Get the existing conversation ID
                let conv_id = sqlx::query_scalar::<_, Uuid>(
                    r#"
                    SELECT conversation_id FROM conversation_participants 
                    WHERE user_id = $1 AND conversation_id IN (
                        SELECT conversation_id FROM conversation_participants WHERE user_id = $2
                    )
                    LIMIT 1
                    "#,
                )
                .bind(user_id)
                .bind(other_user_id)
                .fetch_one(&self.pool)
                .await?;

                // Get conversation details
                let conversation = self.find_conversation_by_id(conv_id).await?;
                return Ok(conversation);
            }

            // Create a new conversation
            let conversation_id = Uuid::new_v4();
            let now = Utc::now();

            // Create the conversation
            let conv = sqlx::query(
                r#"
                INSERT INTO conversations (id, subject, is_active, created_at, updated_at)
                VALUES ($1, NULL, TRUE, $2, $2)
                RETURNING *
                "#,
            )
            .bind(&conversation_id)
            .bind(&now)
            .fetch_one(&self.pool)
            .await?;

            // Add participants
            sqlx::query(
                r#"
                INSERT INTO conversation_participants (id, conversation_id, user_id, role, is_muted, created_at)
                VALUES (gen_random_uuid(), $1, $2, 'user', FALSE, NOW()),
                       (gen_random_uuid(), $1, $3, 'user', FALSE, NOW())
                "#,
            )
            .bind(&conversation_id)
            .bind(user_id)
            .bind(other_user_id)
            .execute(&self.pool)
            .await?;

            Ok(Self::row_to_conversation(&conv))
        }

        /// Find conversation by ID
        pub async fn find_conversation_by_id(&self, conversation_id: Uuid) -> Result<Option<Conversation>> {
            let row = sqlx::query_as(
                r#"
                SELECT * FROM conversations WHERE id = $1
                "#,
            )
            .bind(conversation_id)
            .fetch_optional(&self.pool)
            .await?;

            Ok(row)
        }

        /// Get conversations for a user
        pub async fn get_conversations(&self, user_id: Uuid, limit: i64) -> Result<Vec<ConversationWithParticipants>> {
            let rows = sqlx::query_as(
                r#"
                SELECT c.*, 
                       ui.role as user_role,
                       ui.is_muted as user_is_muted,
                       u.username as other_username,
                       u.avatar_url as other_avatar_url
                FROM conversations c
                JOIN conversation_participants ui ON c.id = ui.conversation_id AND ui.user_id = $1
                JOIN conversation_participants uip ON c.id = uip.conversation_id AND uip.user_id != $1
                JOIN users u ON uip.user_id = u.id
                WHERE c.is_active = TRUE
                ORDER BY c.last_message_at DESC, c.updated_at DESC
                LIMIT $2
                "#,
            )
            .bind(user_id)
            .bind(limit)
            .fetch_all(&self.pool)
            .await?;

            Ok(rows)
        }

        /// Add participant to conversation
        pub async fn add_participant(&self, conversation_id: Uuid, user_id: Uuid, role: UserRole) -> Result<()> {
            let result = sqlx::query(
                r#"
                INSERT INTO conversation_participants (id, conversation_id, user_id, role, is_muted, created_at)
                VALUES (gen_random_uuid(), $1, $2, $3, FALSE, NOW())
                ON CONFLICT DO NOTHING
                "#,
            )
            .bind(conversation_id)
            .bind(user_id)
            .bind(role as UserRole)
            .execute(&self.pool)
            .await?;

            Ok(())
        }

        /// Remove participant from conversation
        pub async fn remove_participant(&self, conversation_id: Uuid, user_id: Uuid) -> Result<()> {
            let result = sqlx::query(
                r#"
                DELETE FROM conversation_participants WHERE conversation_id = $1 AND user_id = $2
                "#,
            )
            .bind(conversation_id)
            .bind(user_id)
            .execute(&self.pool)
            .await?;

            Ok(())
        }

        /// Create a new message in a conversation
        pub async fn create_message(&self, conversation_id: Uuid, sender_id: Uuid, recipient_id: Uuid, content: &str) -> Result<Message> {
            let message_id = Uuid::new_v4();
            let now = Utc::now();

            let message = sqlx::query_as(
                r#"
                INSERT INTO messages (id, conversation_id, sender_id, recipient_id, content, is_read, created_at, updated_at)
                VALUES ($1, $2, $3, $4, $5, FALSE, $6, $6)
                RETURNING *
                "#,
            )
            .bind(&message_id)
            .bind(&conversation_id)
            .bind(&sender_id)
            .bind(&recipient_id)
            .bind(content)
            .bind(&now)
            .fetch_one(&self.pool)
            .await?;

            // Update conversation last_message_at
            sqlx::query(
                r#"
                UPDATE conversations SET last_message_at = $1, updated_at = $1 WHERE id = $2
                "#,
            )
            .bind(&now)
            .bind(&conversation_id)
            .execute(&self.pool)
            .await?;

            Ok(message)
        }

        /// Get unread messages count for a user
        pub async fn get_unread_messages_count(&self, user_id: Uuid, conversation_id: Uuid) -> Result<i64> {
            let count = sqlx::query_scalar(
                r#"
                SELECT COUNT(*) FROM messages WHERE conversation_id = $1 AND recipient_id = $2 AND is_read = FALSE
                "#,
            )
            .bind(conversation_id)
            .bind(user_id)
            .fetch_one(&self.pool)
            .await?;

            Ok(count)
        }

        /// Get messages for a conversation
        pub async fn get_messages(&self, conversation_id: Uuid, user_id: Uuid, limit: i64) -> Result<Vec<MessageWithSender>> {
            let rows = sqlx::query_as(
                r#"
                SELECT m.*, u.username as sender_username, u.avatar_url as sender_avatar_url
                FROM messages m
                JOIN users u ON m.sender_id = u.id
                WHERE m.conversation_id = $1
                AND (m.sender_id = $2 OR m.recipient_id = $2)
                ORDER BY m.created_at DESC
                LIMIT $3
                "#,
            )
            .bind(conversation_id)
            .bind(user_id)
            .bind(limit)
            .fetch_all(&self.pool)
            .await?;

            Ok(rows)
        }

        /// Mark message as read
        pub async fn mark_message_as_read(&self, message_id: Uuid, user_id: Uuid) -> Result<()> {
            let result = sqlx::query(
                r#"
                UPDATE messages SET is_read = TRUE WHERE id = $1 AND recipient_id = $2
                "#,
            )
            .bind(message_id)
            .bind(user_id)
            .execute(&self.pool)
            .await?;

            Ok(())
        }

        fn row_to_thread_with_details(row: &sqlx::postgres::PgRow) -> ThreadWithDetails {(row: &sqlx::postgres::PgRow) -> ThreadWithDetails {
            ThreadWithDetails {
                thread: Self::row_to_thread(row),
                category_name: row.get("category_name"),
                category_slug: row.get("category_slug"),
                author_username: row.get("author_username"),
                author_display_name: row.get("author_display_name"),
                author_avatar_url: row.get("author_avatar_url"),
                prefix_name: row.get("prefix_name"),
                prefix_slug: row.get("prefix_slug"),
                prefix_color: row.get("prefix_color"),
                // Phase 2: Reaction info
                user_reaction: row.try_get("user_reaction").ok().and_then(|v: Option<String>| v.and_then(|s| s.parse().ok())),
                reaction_counts: row.try_get("reaction_counts").ok().and_then(|v: Option<serde_json::Value>| v),
            }
        }
    }

    pub struct PostRepository {
        pool: PgPool,
    }

    impl PostRepository {
        pub fn new(pool: PgPool) -> Self {
            Self { pool }
        }

        pub async fn create(&self, post: &Post) -> Result<Post> {
            let mut tx = self.pool.begin().await?;

            let row = sqlx::query(
                r#"
                INSERT INTO posts (id, thread_id, author_id, content, is_solution, created_at, updated_at, up_votes, down_votes)
                VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
                RETURNING *
                "#,
            )
            .bind(post.id)
            .bind(post.thread_id)
            .bind(post.author_id)
            .bind(&post.content)
            .bind(post.is_solution)
            .bind(post.created_at)
            .bind(post.updated_at)
            .bind(post.up_votes)
            .bind(post.down_votes)
            .fetch_one(&mut *tx)
            .await?;

            sqlx::query(
                "UPDATE threads SET reply_count = reply_count + 1, last_activity_at = $1 WHERE id = $2"
            )
            .bind(Utc::now())
            .bind(post.thread_id)
            .execute(&mut *tx)
            .await?;

            tx.commit().await?;
            Ok(Self::row_to_post(&row))
        }

        pub async fn find_by_id(
            &self,
            id: Uuid,
            current_user_id: Option<Uuid>,
        ) -> Result<Option<PostWithAuthor>> {
            let row = sqlx::query(
                r#"
                SELECT 
                    p.*,
                    u.username as author_username,
                    u.display_name as author_display_name,
                    u.avatar_url as author_avatar_url,
                    u.role as author_role,
                    pv.vote_type as user_vote
                FROM posts p
                JOIN users u ON p.author_id = u.id
                LEFT JOIN post_votes pv ON pv.post_id = p.id AND pv.user_id = $2
                WHERE p.id = $1
                "#,
            )
            .bind(id)
            .bind(current_user_id)
            .fetch_optional(&self.pool)
            .await?;
            Ok(row.map(|r| Self::row_to_post_with_author(&r)))
        }

        pub async fn list_by_thread(
            &self,
            thread_id: Uuid,
            pagination: &PaginationParams,
            current_user_id: Option<Uuid>,
        ) -> Result<PaginatedResponse<PostWithAuthor>> {
            let page = pagination.page();
            let per_page = pagination.per_page();
            let offset = pagination.offset();
            let limit = pagination.limit();

            let total: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM posts WHERE thread_id = $1")
                .bind(thread_id)
                .fetch_one(&self.pool)
                .await?;

            let rows = sqlx::query(
                r#"
                SELECT 
                    p.*,
                    u.username as author_username,
                    u.display_name as author_display_name,
                    u.avatar_url as author_avatar_url,
                    u.role as author_role,
                    pv.vote_type as user_vote
                FROM posts p
                JOIN users u ON p.author_id = u.id
                LEFT JOIN post_votes pv ON pv.post_id = p.id AND pv.user_id = $2
                WHERE p.thread_id = $1
                ORDER BY p.created_at ASC
                LIMIT $3 OFFSET $4
                "#,
            )
            .bind(thread_id)
            .bind(current_user_id)
            .bind(limit)
            .bind(offset)
            .fetch_all(&self.pool)
            .await?;

            let data = rows.iter().map(Self::row_to_post_with_author).collect();
            Ok(PaginatedResponse::new(data, total, page, per_page))
        }

        pub async fn update(&self, id: Uuid, content: &str) -> Result<Post> {
            let row = sqlx::query(
                "UPDATE posts SET content = $1, updated_at = $2 WHERE id = $3 RETURNING *",
            )
            .bind(content)
            .bind(Utc::now())
            .bind(id)
            .fetch_one(&self.pool)
            .await?;
            Ok(Self::row_to_post(&row))
        }

        pub async fn mark_solution(
            &self,
            id: Uuid,
            thread_id: Uuid,
            is_solution: bool,
        ) -> Result<()> {
            let mut tx = self.pool.begin().await?;

            sqlx::query("UPDATE posts SET is_solution = false WHERE thread_id = $1")
                .bind(thread_id)
                .execute(&mut *tx)
                .await?;

            sqlx::query("UPDATE posts SET is_solution = $1, updated_at = $2 WHERE id = $3")
                .bind(is_solution)
                .bind(Utc::now())
                .bind(id)
                .execute(&mut *tx)
                .await?;

            tx.commit().await?;
            Ok(())
        }

        pub async fn delete(&self, id: Uuid, thread_id: Uuid) -> Result<()> {
            let mut tx = self.pool.begin().await?;

            sqlx::query("DELETE FROM posts WHERE id = $1")
                .bind(id)
                .execute(&mut *tx)
                .await?;

            sqlx::query("UPDATE threads SET reply_count = reply_count - 1 WHERE id = $1")
                .bind(thread_id)
                .execute(&mut *tx)
                .await?;

            tx.commit().await?;
            Ok(())
        }

        // Vote on a post (up/down)
        pub async fn vote_post(
            &self,
            post_id: Uuid,
            user_id: Uuid,
            vote_type: VoteType,
        ) -> Result<()> {
            let mut tx = self.pool.begin().await?;

            // Check if user already voted
            let existing: Option<VoteType> = sqlx::query_scalar(
                "SELECT vote_type FROM post_votes WHERE post_id = $1 AND user_id = $2",
            )
            .bind(post_id)
            .bind(user_id)
            .fetch_optional(&mut *tx)
            .await?;

            match (existing, vote_type) {
                (Some(existing_vote), new_vote) if existing_vote == new_vote => {
                    // Remove vote (toggle off)
                    sqlx::query("DELETE FROM post_votes WHERE post_id = $1 AND user_id = $2")
                        .bind(post_id)
                        .bind(user_id)
                        .execute(&mut *tx)
                        .await?;
                    // Decrement count
                    match new_vote {
                        VoteType::Up => {
                            sqlx::query("UPDATE posts SET up_votes = up_votes - 1 WHERE id = $1")
                                .bind(post_id)
                                .execute(&mut *tx)
                                .await?;
                        }
                        VoteType::Down => {
                            sqlx::query(
                                "UPDATE posts SET down_votes = down_votes - 1 WHERE id = $1",
                            )
                            .bind(post_id)
                            .execute(&mut *tx)
                            .await?;
                        }
                    }
                }
                (Some(existing_vote), new_vote) if existing_vote != new_vote => {
                    // Change vote
                    sqlx::query(
                        "UPDATE post_votes SET vote_type = $1 WHERE post_id = $2 AND user_id = $3",
                    )
                    .bind(vote_type)
                    .bind(post_id)
                    .bind(user_id)
                    .execute(&mut *tx)
                    .await?;
                    // Decrement old, increment new
                    match existing_vote {
                        VoteType::Up => {
                            sqlx::query("UPDATE posts SET up_votes = up_votes - 1 WHERE id = $1")
                                .bind(post_id)
                                .execute(&mut *tx)
                                .await?;
                        }
                        VoteType::Down => {
                            sqlx::query(
                                "UPDATE posts SET down_votes = down_votes - 1 WHERE id = $1",
                            )
                            .bind(post_id)
                            .execute(&mut *tx)
                            .await?;
                        }
                    }
                    match vote_type {
                        VoteType::Up => {
                            sqlx::query("UPDATE posts SET up_votes = up_votes + 1 WHERE id = $1")
                                .bind(post_id)
                                .execute(&mut *tx)
                                .await?;
                        }
                        VoteType::Down => {
                            sqlx::query(
                                "UPDATE posts SET down_votes = down_votes + 1 WHERE id = $1",
                            )
                            .bind(post_id)
                            .execute(&mut *tx)
                            .await?;
                        }
                    }
                }
                (None, new_vote) => {
                    // New vote
                    sqlx::query(
                        "INSERT INTO post_votes (id, post_id, user_id, vote_type) VALUES ($1, $2, $3, $4)"
                    )
                    .bind(Uuid::new_v4())
                    .bind(post_id)
                    .bind(user_id)
                    .bind(vote_type)
                    .execute(&mut *tx)
                    .await?;
                    // Increment count
                    match vote_type {
                        VoteType::Up => {
                            sqlx::query("UPDATE posts SET up_votes = up_votes + 1 WHERE id = $1")
                                .bind(post_id)
                                .execute(&mut *tx)
                                .await?;
                        }
                        VoteType::Down => {
                            sqlx::query(
                                "UPDATE posts SET down_votes = down_votes + 1 WHERE id = $1",
                            )
                            .bind(post_id)
                            .execute(&mut *tx)
                            .await?;
                        }
                    }
                }
                _ => unreachable!(),
            }

            tx.commit().await?;
            Ok(())
        }

        fn row_to_post(row: &sqlx::postgres::PgRow) -> Post {
            Post {
                id: row.get("id"),
                thread_id: row.get("thread_id"),
                author_id: row.get("author_id"),
                content: row.get("content"),
                is_solution: row.get("is_solution"),
                created_at: row.get("created_at"),
                updated_at: row.get("updated_at"),
                up_votes: row.get("up_votes"),
                down_votes: row.get("down_votes"),
            }
        }

        fn row_to_post_with_author(row: &sqlx::postgres::PgRow) -> PostWithAuthor {
            PostWithAuthor {
                post: Self::row_to_post(row),
                author_username: row.get("author_username"),
                author_display_name: row.get("author_display_name"),
                author_avatar_url: row.get("author_avatar_url"),
                author_role: row.get("author_role"),
                user_vote: row.try_get("user_vote").ok().flatten(),
                user_reaction: row.try_get("user_reaction").ok().and_then(|v: Option<String>| v.and_then(|s| s.parse().ok())),
                reaction_counts: row.try_get("reaction_counts").ok().and_then(|v: Option<serde_json::Value>| v),
            }
        }
    }

    pub struct ReportRepository {
        pool: PgPool,
    }

    impl ReportRepository {
        pub fn new(pool: PgPool) -> Self {
            Self { pool }
        }

        pub async fn create(&self, report: &Report) -> Result<Option<Report>> {
            let row = sqlx::query(
                r#"
                INSERT INTO reports (
                    id, reporter_id, target_type, thread_id, post_id, reason, status, created_at, updated_at
                )
                VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
                ON CONFLICT DO NOTHING
                RETURNING *
                "#,
            )
            .bind(report.id)
            .bind(report.reporter_id)
            .bind(report.target_type)
            .bind(report.thread_id)
            .bind(report.post_id)
            .bind(&report.reason)
            .bind(report.status)
            .bind(report.created_at)
            .bind(report.updated_at)
            .fetch_optional(&self.pool)
            .await?;
            Ok(row.map(|row| Self::row_to_report(&row)))
        }

        pub async fn find_with_context(&self, id: Uuid) -> Result<Option<ReportWithContext>> {
            let row = sqlx::query(
                r#"
                SELECT
                    r.*,
                    u.username AS reporter_username,
                    t.title AS thread_title,
                    t.slug AS thread_slug,
                    c.slug AS category_slug,
                    LEFT(p.content, 200) AS post_excerpt
                FROM reports r
                JOIN users u ON r.reporter_id = u.id
                JOIN threads t ON r.thread_id = t.id
                JOIN categories c ON t.category_id = c.id
                LEFT JOIN posts p ON r.post_id = p.id
                WHERE r.id = $1
                "#,
            )
            .bind(id)
            .fetch_optional(&self.pool)
            .await?;
            Ok(row.map(|row| Self::row_to_report_with_context(&row)))
        }

        pub async fn list(
            &self,
            status: Option<ReportStatus>,
            pagination: &PaginationParams,
        ) -> Result<PaginatedResponse<ReportWithContext>> {
            let total: i64 = sqlx::query_scalar(
                r#"
                SELECT COUNT(*) FROM reports
                WHERE ($1::report_status IS NULL OR status = $1)
                "#,
            )
            .bind(status)
            .fetch_one(&self.pool)
            .await?;

            let rows = sqlx::query(
                r#"
                SELECT
                    r.*,
                    u.username AS reporter_username,
                    t.title AS thread_title,
                    t.slug AS thread_slug,
                    c.slug AS category_slug,
                    LEFT(p.content, 200) AS post_excerpt
                FROM reports r
                JOIN users u ON r.reporter_id = u.id
                JOIN threads t ON r.thread_id = t.id
                JOIN categories c ON t.category_id = c.id
                LEFT JOIN posts p ON r.post_id = p.id
                WHERE ($1::report_status IS NULL OR r.status = $1)
                ORDER BY r.created_at DESC, r.id DESC
                LIMIT $2 OFFSET $3
                "#,
            )
            .bind(status)
            .bind(pagination.limit())
            .bind(pagination.offset())
            .fetch_all(&self.pool)
            .await?;

            let data = rows.iter().map(Self::row_to_report_with_context).collect();
            Ok(PaginatedResponse::new(
                data,
                total,
                pagination.page(),
                pagination.per_page(),
            ))
        }

        pub async fn resolve(
            &self,
            id: Uuid,
            resolved_by: Uuid,
            resolution_note: Option<&str>,
        ) -> Result<Option<ReportWithContext>> {
            let row = sqlx::query(
                r#"
                UPDATE reports
                SET status = 'resolved',
                    resolved_by = $1,
                    resolution_note = $2,
                    resolved_at = NOW(),
                    updated_at = NOW()
                WHERE id = $3 AND status = 'pending'
                RETURNING id
                "#,
            )
            .bind(resolved_by)
            .bind(resolution_note)
            .bind(id)
            .fetch_optional(&self.pool)
            .await?;

            if row.is_none() {
                // Puede no existir o estar ya resuelto: no se pisa la resolución anterior.
                let status: Option<ReportStatus> =
                    sqlx::query_scalar("SELECT status FROM reports WHERE id = $1")
                        .bind(id)
                        .fetch_optional(&self.pool)
                        .await?;
                return match status {
                    None => Ok(None),
                    Some(_) => Err(anyhow!("Report already resolved")),
                };
            }
            self.find_with_context(id).await
        }

        fn row_to_report(row: &sqlx::postgres::PgRow) -> Report {
            Report {
                id: row.get("id"),
                reporter_id: row.get("reporter_id"),
                target_type: row.get("target_type"),
                thread_id: row.get("thread_id"),
                post_id: row.get("post_id"),
                reason: row.get("reason"),
                status: row.get("status"),
                resolved_by: row.get("resolved_by"),
                resolution_note: row.get("resolution_note"),
                resolved_at: row.get("resolved_at"),
                created_at: row.get("created_at"),
                updated_at: row.get("updated_at"),
            }
        }

        fn row_to_report_with_context(row: &sqlx::postgres::PgRow) -> ReportWithContext {
            ReportWithContext {
                report: Self::row_to_report(row),
                reporter_username: row.get("reporter_username"),
                thread_title: row.get("thread_title"),
                thread_slug: row.get("thread_slug"),
                category_slug: row.get("category_slug"),
                post_excerpt: row.get("post_excerpt"),
            }
        }
    }
}

pub struct ReactionRepository {
    pub pool: PgPool,
}

impl ReactionRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    // Post reactions
    pub async fn add_post_reaction(
        &self,
        post_id: Uuid,
        user_id: Uuid,
        reaction_type: ReactionType,
    ) -> anyhow::Result<()> {
        // Check if this is a new reaction or updating existing
        let existing = sqlx::query_scalar::<_, i64>(
            "SELECT COUNT(*) FROM post_reactions WHERE post_id = $1 AND user_id = $2",
        )
        .bind(post_id)
        .bind(user_id)
        .fetch_one(&self.pool)
        .await?;

        // Insert the reaction
        sqlx::query(
            r#"
            INSERT INTO post_reactions (post_id, user_id, reaction_type)
            VALUES ($1, $2, $3)
            ON CONFLICT (post_id, user_id, reaction_type) DO NOTHING
            "#,
        )
        .bind(post_id)
        .bind(user_id)
        .bind(reaction_type)
        .execute(&self.pool)
        .await?;

        // Only grant XP if this is a new reaction (not updating existing)
        if existing == 0 {
            // Get the post to find the author
            let post = sqlx::query_as::<_, crate::domain::models::Post>(
                "SELECT * FROM posts WHERE id = $1"
            )
            .bind(post_id)
            .fetch_optional(&self.pool)
            .await??;

            // Grant XP to the post author based on reaction type
            let xp_to_grant = reaction_type.xp_weight();
            
            // Use the gamification service to grant XP
            // We need to find the user_service or use direct DB update
            // For now, grant XP directly via XP transactions
            let _ = sqlx::query(
                r#"
                INSERT INTO xp_transactions (id, user_id, xp_source_type, multiplier_applied, created_at)
                VALUES (gen_random_uuid(), $1, 'reaction', 1.0, NOW())
            "#,
            )
            .bind(post.author_id)
            .execute(&self.pool);

            // Update user's total XP
            let _ = sqlx::query(
                r#"
                UPDATE users 
                SET total_xp = total_xp + $1, updated_at = NOW()
                WHERE id = $2
            "#,
            )
            .bind(xp_to_grant)
            .bind(post.author_id)
            .execute(&self.pool);
        }

        Ok(())
    }

    pub async fn remove_post_reaction(
        &self,
        post_id: Uuid,
        user_id: Uuid,
        reaction_type: ReactionType,
    ) -> anyhow::Result<()> {
        sqlx::query(
            "DELETE FROM post_reactions WHERE post_id = $1 AND user_id = $2 AND reaction_type = $3",
        )
        .bind(post_id)
        .bind(user_id)
        .bind(reaction_type)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn get_post_reactions(&self, post_id: Uuid) -> anyhow::Result<Vec<PostReaction>> {
        let rows =
            sqlx::query("SELECT * FROM post_reactions WHERE post_id = $1 ORDER BY created_at")
                .bind(post_id)
                .fetch_all(&self.pool)
                .await?;
        Ok(rows.iter().map(Self::row_to_post_reaction).collect())
    }

    pub async fn get_post_reaction_counts(
        &self,
        post_id: Uuid,
    ) -> anyhow::Result<serde_json::Value> {
        let rows = sqlx::query(
            r#"
            SELECT reaction_type, COUNT(*) as count
            FROM post_reactions
            WHERE post_id = $1
            GROUP BY reaction_type
            "#,
        )
        .bind(post_id)
        .fetch_all(&self.pool)
        .await?;

        let mut map = serde_json::Map::new();
        for row in rows {
            use sqlx::Row;
            let reaction_type: ReactionType = row.get("reaction_type");
            let count: i64 = row.get("count");
            map.insert(
                reaction_type.to_string(),
                serde_json::Value::Number(serde_json::Number::from(count)),
            );
        }
        Ok(serde_json::Value::Object(map))
    }

    pub async fn get_user_post_reaction(
        &self,
        post_id: Uuid,
        user_id: Uuid,
    ) -> anyhow::Result<Option<ReactionType>> {
        let reaction_type: Option<String> = sqlx::query_scalar(
            "SELECT reaction_type FROM post_reactions WHERE post_id = $1 AND user_id = $2",
        )
        .bind(post_id)
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await?;
        Ok(reaction_type.and_then(|s| s.parse().ok()))
    }

    pub async fn get_user_thread_reaction(
        &self,
        thread_id: Uuid,
        user_id: Uuid,
    ) -> anyhow::Result<Option<ReactionType>> {
        let reaction_type: Option<String> = sqlx::query_scalar(
            "SELECT reaction_type FROM thread_reactions WHERE thread_id = $1 AND user_id = $2",
        )
        .bind(thread_id)
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await?;
Ok(reaction_type.and_then(|s| s.parse().ok()))
    }

    /// Check if a user has reacted to a post with a specific type
    pub async fn user_post_reaction_exists(
        &self,
        post_id: Uuid,
        user_id: Uuid,
        reaction_type: ReactionType,
    ) -> anyhow::Result<bool> {
        let count = sqlx::query_scalar(
            r#"
            SELECT COUNT(*) FROM post_reactions
            WHERE post_id = $1 AND user_id = $2 AND reaction_type = $3
            "#,
        )
        .bind(post_id)
        .bind(user_id)
        .bind(reaction_type)
        .fetch_one(&self.pool)
        .await?;

        Ok(count > 0)
    }

    /// Check if a user has reacted to a thread with a specific type
    pub async fn user_thread_reaction_exists(
        &self,
        thread_id: Uuid,
        user_id: Uuid,
        reaction_type: ReactionType,
    ) -> anyhow::Result<bool> {
        let count = sqlx::query_scalar(
            r#"
            SELECT COUNT(*) FROM thread_reactions
            WHERE thread_id = $1 AND user_id = $2 AND reaction_type = $3
            "#,
        )
        .bind(thread_id)
        .bind(user_id)
        .bind(reaction_type)
        .fetch_one(&self.pool)
        .await?;

        Ok(count > 0)
    }

    /// Get post reaction counts filtered by specific reaction type
    pub async fn get_post_reaction_counts_by_type(
        &self,
        post_id: Uuid,
        reaction_type: ReactionType,
    ) -> anyhow::Result<i64> {
        let count = sqlx::query_scalar(
            r#"
            SELECT COUNT(*) FROM post_reactions
            WHERE post_id = $1 AND reaction_type = $2
            "#,
        )
        .bind(post_id)
        .bind(reaction_type)
        .fetch_one(&self.pool)
        .await?;

        Ok(count)
    }

    /// Get thread reaction counts filtered by specific reaction type
    pub async fn get_thread_reaction_counts_by_type(
        &self,
        thread_id: Uuid,
        reaction_type: ReactionType,
    ) -> anyhow::Result<i64> {
        let count = sqlx::query_scalar(
            r#"
            SELECT COUNT(*) FROM thread_reactions
            WHERE thread_id = $1 AND reaction_type = $2
            "#,
        )
        .bind(thread_id)
        .bind(reaction_type)
        .fetch_one(&self.pool)
        .await?;

        Ok(count)
    }

    // Thread reactions
    pub async fn add_thread_reaction(
        &self,
        thread_id: Uuid,
        user_id: Uuid,
        reaction_type: ReactionType,
    ) -> anyhow::Result<()> {
        // Check if this is a new reaction or updating existing
        let existing = sqlx::query_scalar::<_, i64>(
            "SELECT COUNT(*) FROM thread_reactions WHERE thread_id = $1 AND user_id = $2",
        )
        .bind(thread_id)
        .bind(user_id)
        .fetch_one(&self.pool)
        .await?;

        // Insert the reaction
        sqlx::query(
            r#"
            INSERT INTO thread_reactions (thread_id, user_id, reaction_type)
            VALUES ($1, $2, $3)
            ON CONFLICT (thread_id, user_id, reaction_type) DO NOTHING
            "#,
        )
        .bind(thread_id)
        .bind(user_id)
        .bind(reaction_type)
        .execute(&self.pool)
        .await?;

        // Only grant XP if this is a new reaction (not updating existing)
        if existing == 0 {
            // Get the thread to find the author
            let thread = sqlx::query_as::<_, crate::domain::models::Thread>(
                "SELECT * FROM threads WHERE id = $1"
            )
            .bind(thread_id)
            .fetch_optional(&self.pool)
            .await??;

            // Grant XP to the thread author based on reaction type
            let xp_to_grant = reaction_type.xp_weight();
            
            // Update user's total XP
            let _ = sqlx::query(
                r#"
                UPDATE users 
                SET total_xp = total_xp + $1, updated_at = NOW()
                WHERE id = $2
            "#,
            )
            .bind(xp_to_grant)
            .bind(thread.author_id)
            .execute(&self.pool);
        }

        Ok(())
    }

    pub async fn remove_thread_reaction(
        &self,
        thread_id: Uuid,
        user_id: Uuid,
        reaction_type: ReactionType,
    ) -> anyhow::Result<()> {
        sqlx::query(
            "DELETE FROM thread_reactions WHERE thread_id = $1 AND user_id = $2 AND reaction_type = $3"
        )
        .bind(thread_id)
        .bind(user_id)
        .bind(reaction_type)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn get_thread_reaction_counts(
        &self,
        thread_id: Uuid,
    ) -> anyhow::Result<serde_json::Value> {
        let rows = sqlx::query(
            r#"
            SELECT reaction_type, COUNT(*) as count
            FROM thread_reactions
            WHERE thread_id = $1
            GROUP BY reaction_type
            "#,
        )
        .bind(thread_id)
        .fetch_all(&self.pool)
        .await?;

        let mut map = serde_json::Map::new();
        for row in rows {
            use sqlx::Row;
            let reaction_type: ReactionType = row.get("reaction_type");
            let count: i64 = row.get("count");
            map.insert(
                reaction_type.to_string(),
                serde_json::Value::Number(serde_json::Number::from(count)),
            );
        }
        Ok(serde_json::Value::Object(map))
    }

    fn row_to_post_reaction(row: &sqlx::postgres::PgRow) -> PostReaction {
        use sqlx::Row;
        PostReaction {
            id: row.get("id"),
            post_id: row.get("post_id"),
            user_id: row.get("user_id"),
            reaction_type: row.get("reaction_type"),
            created_at: row.get("created_at"),
        }
    }
}

pub struct NotificationRepository {
    pool: PgPool,
}

impl NotificationRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    pub async fn create(&self, notification: &Notification) -> anyhow::Result<Notification> {
        let row = sqlx::query(
            r#"
            INSERT INTO notifications (id, user_id, notification_type, title, message, data, created_at)
            VALUES ($1, $2, $3, $4, $5, $6, $7)
            RETURNING *
            "#,
        )
        .bind(notification.id)
        .bind(notification.user_id)
        .bind(&notification.notification_type)
        .bind(&notification.title)
        .bind(&notification.message)
        .bind(&notification.data)
        .bind(notification.created_at)
        .fetch_one(&self.pool)
        .await?;
        Ok(Self::row_to_notification(&row))
    }

    pub async fn list(
        &self,
        user_id: Uuid,
        pagination: &PaginationParams,
        unread_only: bool,
    ) -> anyhow::Result<PaginatedResponse<Notification>> {
        let where_clause = if unread_only {
            "WHERE user_id = $1 AND read_at IS NULL"
        } else {
            "WHERE user_id = $1"
        };

        let total: i64 = sqlx::query_scalar(&format!(
            "SELECT COUNT(*) FROM notifications {}",
            where_clause
        ))
        .bind(user_id)
        .fetch_one(&self.pool)
        .await?;

        let query = format!(
            r#"
            SELECT * FROM notifications
            {}
            ORDER BY created_at DESC
            LIMIT $2 OFFSET $3
            "#,
            where_clause
        );

        let rows = sqlx::query(&query)
            .bind(user_id)
            .bind(pagination.limit())
            .bind(pagination.offset())
            .fetch_all(&self.pool)
            .await?;

        let data = rows.iter().map(Self::row_to_notification).collect();
        Ok(PaginatedResponse::new(
            data,
            total,
            pagination.page(),
            pagination.per_page(),
        ))
    }

    pub async fn get_unread_count(&self, user_id: Uuid) -> anyhow::Result<i64> {
        let count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM notifications WHERE user_id = $1 AND read_at IS NULL",
        )
        .bind(user_id)
        .fetch_one(&self.pool)
        .await?;
        Ok(count)
    }

    pub async fn mark_as_read(&self, notification_id: Uuid, user_id: Uuid) -> anyhow::Result<()> {
        sqlx::query(
            "UPDATE notifications SET read_at = NOW() WHERE id = $1 AND user_id = $2 AND read_at IS NULL"
        )
        .bind(notification_id)
        .bind(user_id)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn mark_multiple_as_read(
        &self,
        notification_ids: &[Uuid],
        user_id: Uuid,
    ) -> anyhow::Result<()> {
        sqlx::query(
            "UPDATE notifications SET read_at = NOW() WHERE id = ANY($1) AND user_id = $2 AND read_at IS NULL"
        )
        .bind(notification_ids)
        .bind(user_id)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    fn row_to_notification(row: &sqlx::postgres::PgRow) -> Notification {
        use sqlx::Row;
        Notification {
            id: row.get("id"),
            user_id: row.get("user_id"),
            notification_type: row.get("notification_type"),
            title: row.get("title"),
            message: row.get("message"),
            data: row.get("data"),
            read_at: row.get("read_at"),
            created_at: row.get("created_at"),
        }
    }
}

pub struct WatchRepository {
    pool: PgPool,
}

impl WatchRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    // Thread watches
    pub async fn watch_thread(
        &self,
        thread_id: Uuid,
        user_id: Uuid,
    ) -> anyhow::Result<ThreadWatch> {
        use uuid::Uuid;
        let row = sqlx::query(
            r#"
            INSERT INTO thread_watches (id, thread_id, user_id, created_at)
            VALUES ($1, $2, $3, $4)
            ON CONFLICT (thread_id, user_id) DO NOTHING
            RETURNING *
            "#,
        )
        .bind(Uuid::new_v4())
        .bind(thread_id)
        .bind(user_id)
        .bind(chrono::Utc::now())
        .fetch_optional(&self.pool)
        .await?;
        Ok(row
            .map(|r| Self::row_to_thread_watch(&r))
            .unwrap_or_else(|| ThreadWatch {
                id: Uuid::new_v4(),
                thread_id,
                user_id,
                created_at: chrono::Utc::now(),
            }))
    }

    pub async fn unwatch_thread(&self, thread_id: Uuid, user_id: Uuid) -> anyhow::Result<()> {
        sqlx::query("DELETE FROM thread_watches WHERE thread_id = $1 AND user_id = $2")
            .bind(thread_id)
            .bind(user_id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn is_watching_thread(&self, thread_id: Uuid, user_id: Uuid) -> anyhow::Result<bool> {
        let exists: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM thread_watches WHERE thread_id = $1 AND user_id = $2)",
        )
        .bind(thread_id)
        .bind(user_id)
        .fetch_one(&self.pool)
        .await?;
        Ok(exists)
    }

    pub async fn get_thread_watchers(&self, thread_id: Uuid) -> anyhow::Result<Vec<Uuid>> {
        use sqlx::Row;
        let rows = sqlx::query("SELECT user_id FROM thread_watches WHERE thread_id = $1")
            .bind(thread_id)
            .fetch_all(&self.pool)
            .await?;
        Ok(rows.iter().map(|r| r.get("user_id")).collect())
    }

    pub async fn get_user_thread_watches(&self, user_id: Uuid) -> anyhow::Result<Vec<ThreadWatch>> {
        let rows =
            sqlx::query("SELECT * FROM thread_watches WHERE user_id = $1 ORDER BY created_at DESC")
                .bind(user_id)
                .fetch_all(&self.pool)
                .await?;
        Ok(rows.iter().map(Self::row_to_thread_watch).collect())
    }

    // User watches
    pub async fn watch_user(
        &self,
        watcher_id: Uuid,
        watched_id: Uuid,
    ) -> anyhow::Result<UserWatch> {
        use uuid::Uuid;
        let row = sqlx::query(
            r#"
            INSERT INTO user_watches (id, watcher_id, watched_id, created_at)
            VALUES ($1, $2, $3, $4)
            ON CONFLICT (watcher_id, watched_id) DO NOTHING
            RETURNING *
            "#,
        )
        .bind(Uuid::new_v4())
        .bind(watcher_id)
        .bind(watched_id)
        .bind(chrono::Utc::now())
        .fetch_optional(&self.pool)
        .await?;
        Ok(row
            .map(|r| Self::row_to_user_watch(&r))
            .unwrap_or_else(|| UserWatch {
                id: Uuid::new_v4(),
                watcher_id,
                watched_id,
                created_at: chrono::Utc::now(),
            }))
    }

    pub async fn unwatch_user(&self, watcher_id: Uuid, watched_id: Uuid) -> anyhow::Result<()> {
        sqlx::query("DELETE FROM user_watches WHERE watcher_id = $1 AND watched_id = $2")
            .bind(watcher_id)
            .bind(watched_id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn is_watching_user(
        &self,
        watcher_id: Uuid,
        watched_id: Uuid,
    ) -> anyhow::Result<bool> {
        let exists: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM user_watches WHERE watcher_id = $1 AND watched_id = $2)",
        )
        .bind(watcher_id)
        .bind(watched_id)
        .fetch_one(&self.pool)
        .await?;
        Ok(exists)
    }

    fn row_to_thread_watch(row: &sqlx::postgres::PgRow) -> ThreadWatch {
        use sqlx::Row;
        ThreadWatch {
            id: row.get("id"),
            thread_id: row.get("thread_id"),
            user_id: row.get("user_id"),
            created_at: row.get("created_at"),
        }
    }

    fn row_to_user_watch(row: &sqlx::postgres::PgRow) -> UserWatch {
        use sqlx::Row;
        UserWatch {
            id: row.get("id"),
            watcher_id: row.get("watcher_id"),
            watched_id: row.get("watched_id"),
            created_at: row.get("created_at"),
        }
    }
}

// Re-export all repository types from the repositories module
pub use self::repositories::CategoryRepository;
pub use self::repositories::ForumRepository;
pub use self::repositories::PostRepository;
pub use self::repositories::ReportRepository;
pub use self::repositories::ThreadPrefixRepository;
pub use self::repositories::ThreadRepository;
pub use self::repositories::UserRepository;

// Top-level repositories are already public and accessible directly

        /// Grant warnings to a user, advancing their warning level
        /// Levels: active -> warning -> muted -> banned
        /// When warning_count reaches threshold, user advances to next level
        pub async fn grant_warning(
            &self,
            id: Uuid,
            reason: String,
            granted_by: Uuid,
            warning_thresholds: &[String],
        ) -> Result<Option<User>> {
            // Get current user
            let mut user = self.find_by_id(id).await??;

            // Increment warning count
            user.warning_count = user.warning_count + 1;

            // Determine new warning level based on thresholds
            let mut new_level = user.warning_level.clone();
            if user.warning_count > 0 && user.warning_level == "active" {
                new_level = "warning".to_string();
            }
            // Check if we should advance further based on thresholds
            for (i, threshold) in warning_thresholds.iter().enumerate() {
                // Parse threshold (e.g., "3" means after 3 warnings)
                if let Ok(threshold_count) = threshold.parse::<i32>() {
                    if user.warning_count >= threshold_count && i > 0 {
                        // Advance to next level
                        match i {
                            1 => new_level = "warning".to_string(),
                            2 => new_level = "muted".to_string(),
                            3 => new_level = "banned".to_string(),
                            _ => {}
                        }
                    }
                }
            }

            // Set expiration for muted/banned
            let mut banned_until: Option<DateTime<Utc>> = None;
            let mut is_active = true;
            match new_level.as_str() {
                "muted" => {
                    // Muted for 7 days by default, configurable
                    banned_until = Some(Utc::now() + chrono::Duration::days(7));
                }
                "banned" => {
                    // Permanent ban unless specified otherwise
                    // banned_until could be set from admin action
                    is_active = false;
                }
                _ => {}
            }

            // Update user warning fields
            let row = sqlx::query(
                r#"
                UPDATE users
                SET warning_count = $1,
                    warning_level = $2,
                    banned_until = $3,
                    is_active = $4,
                    warnings_last_granted_at = $5,
                    updated_at = $6
                WHERE id = $7
                RETURNING *
                "#,
            )
            .bind(user.warning_count)
            .bind(&new_level)
            .bind(banned_until)
            .bind(is_active)
            .bind(Utc::now())
            .bind(id)
            .fetch_optional(&self.pool)
            .await?;

            // Log the warning in user_warnings table
            let warning_id = Uuid::new_v4();
            sqlx::query(
                r#"
                INSERT INTO user_warnings (id, user_id, level, reason, granted_by, granted_at, is_active)
                VALUES ($1, $2, $3, $4, $5, $6, TRUE)
                "#,
            )
            .bind(&warning_id)
            .bind(id)
            .bind(&new_level)
            .bind(&reason)
            .bind(granted_by)
            .bind(Utc::now())
            .execute(&self.pool)
            .await?;

            Ok(row.map(|r| Self::row_to_user(&r)))
        }

        /// Get active warnings for a user
        pub async fn get_active_warnings(&self, user_id: Uuid) -> Result<Vec<(User, DateTime<Utc>)>> {
            let rows = sqlx::query_as(
                r#"
                SELECT u.*, w.granted_at
                FROM users u
                JOIN user_warnings w ON u.id = w.user_id
                WHERE w.is_active = TRUE AND u.id = $1 AND (w.expires_at IS NULL OR w.expires_at > NOW())
                ORDER BY w.granted_at DESC
                "#,
            )
            .bind(user_id)
            .fetch_all(&self.pool)
            .await?;

            Ok(rows
                .into_iter()
                .map(|(user, granted_at)| (user, granted_at))
                .collect())
        }

        /// Reduce warning count (for good behavior/redemption)
        pub async fn reduce_warning(&self, id: Uuid) -> Result<Option<User>> {
            let mut user = self.find_by_id(id).await??;

            if user.warning_count > 0 {
                user.warning_count = user.warning_count - 1;

                // If warning_count drops below threshold, downgrade level
                if user.warning_count == 0 && user.warning_level != "active" {
                    user.warning_level = "active".to_string();
                } else if user.warning_count > 0 && user.warning_level == "muted" && user.warning_count <= 3 {
                    // Can unmute after some warnings removed
                    user.warning_level = "warning".to_string();
                    user.banned_until = None;
                    user.is_active = true;
                }
            }

            let row = sqlx::query(
                r#"
                UPDATE users
                SET warning_count = $1,
                    warning_level = $2,
                    banned_until = $3,
                    is_active = $4,
                    updated_at = $5
                WHERE id = $6
                RETURNING *
                "#,
            )
            .bind(user.warning_count)
            .bind(&user.warning_level)
            .bind(user.banned_until)
            .bind(user.is_active)
            .bind(Utc::now())
            .bind(id)
            .fetch_optional(&self.pool)
            .await?;

            // Also update the most recent warning as inactive if appropriate
            // (simplified: just mark oldest active warning as potentially expirable)
            let _ = sqlx::query(
                r#"
                UPDATE user_warnings
                SET is_active = FALSE
                WHERE user_id = $1 AND is_active = TRUE
                ORDER BY granted_at ASC
                LIMIT 1
                "#,
            )
            .bind(id)
            .execute(&self.pool)
            .await?;

            Ok(row.map(|r| Self::row_to_user(&r)))
        }

        /// Check if user can post (not under moderation/warning restrictions)
        pub async fn can_user_post(&self, user_id: Uuid) -> Result<bool> {

        /// Mark user as online (called when user becomes active)
        pub async fn mark_user_online(&self, user_id: Uuid) -> Result<Option<User>> {
            let now = Utc::now();
            let row = sqlx::query(
                r#"
                UPDATE users
                SET is_online = TRUE,
                    last_seen_at = $1,
                    updated_at = $2
                WHERE id = $3
                RETURNING *
                "#,
            )
            .bind(now)
            .bind(now)
            .bind(user_id)
            .fetch_optional(&self.pool)
            .await?;
            Ok(row.map(|r| Self::row_to_user(&r)))
        }

        /// Mark user as offline (called when user becomes inactive)
        pub async fn mark_user_offline(&self, user_id: Uuid) -> Result<Option<User>> {
            let now = Utc::now();
            let row = sqlx::query(
                r#"
                UPDATE users
                SET is_online = FALSE,
                    last_seen_at = $1,
                    updated_at = $2
                WHERE id = $3
                RETURNING *
                "#,
            )
            .bind(now)
            .bind(now)
            .bind(user_id)
            .fetch_optional(&self.pool)
            .await?;
            Ok(row.map(|r| Self::row_to_user(&r)))
        }

        /// Get users currently online (active within the last N minutes)
        pub async fn get_online_users(&self, minutes: i64) -> Result<Vec<User>> {
            let threshold = Utc::now() - chrono::Duration::minutes(minutes);
            let rows = sqlx::query_as(
                r#"
                SELECT u.* FROM users u
                WHERE u.is_online = TRUE AND u.last_seen_at > $1
                ORDER BY u.last_seen_at DESC
                "#,
            )
            .bind(threshold)
            .fetch_all(&self.pool)
            .await?;
            Ok(rows)
        }

        /// Get users recently active (within last N minutes, including offline)
        pub async fn get_recently_active_users(&self, minutes: i64) -> Result<Vec<User>> {
            let threshold = Utc::now() - chrono::Duration::minutes(minutes);
            let rows = sqlx::query_as(
                r#"
                SELECT u.* FROM users u
                WHERE u.last_seen_at > $1
                ORDER BY u.last_seen_at DESC
                LIMIT 10
                "#,
            )
            .bind(threshold)
            .fetch_all(&self.pool)
            .await?;
            Ok(rows)
        }

        /// Check if a specific user is online
        pub async fn is_user_online(&self, user_id: Uuid) -> Result<bool> {
            let user = self.find_by_id(user_id).await??;
            Ok(user.is_online)
        }

        /// Get count of currently online users
        pub async fn get_online_users_count(&self) -> Result<i64> {
            let count = sqlx::query_scalar(
                r#"
                SELECT COUNT(*) FROM users WHERE is_online = TRUE
                "#,
            )
            .fetch_one(&self.pool)
            .await?;
            Ok(count)
        }

            let user = self.find_by_id(user_id).await??;

            // Users with warning_level 'banned' cannot post
            // Users with warning_level 'muted' until banned_until date cannot post
            let can_post = match user.warning_level.as_str() {
                "banned" => false,
                "muted" => user.banned_until.map_or(true, |until| until < Utc::now()),
                "warning" => true,
                "active" => true,
                _ => true,
            };

            Ok(can_post)
        }

        /// Check if a user's post should go to moderation queue
        pub async fn should_post_go_to_moderation(&self, user_id: Uuid) -> Result<bool> {
            let user = self.find_by_id(user_id).await??;

            // Check karma threshold from admin_settings (default: 1)
            let min_karma: i64 = 1;
            let karma_threshold = user.karma >= min_karma;

            // Check warning level
            let mut warning_restriction = true;
            match user.warning_level.as_str() {
                "banned" => warning_restriction = false,
                "muted" => warning_restriction = false,
                "warning" => warning_restriction = true,
                "active" => warning_restriction = true,
                _ => warning_restriction = true,
            }

            // User goes to moderation if karma is below threshold OR under warning restriction
            let goes_to_moderation = !karma_threshold || !warning_restriction;

            Ok(goes_to_moderation)
        }

        /// Get moderation queue items (posts pending review)
        pub async fn get_moderation_queue(&self, limit: i64) -> Result<Vec<(Post, User)>> {
            let rows = sqlx::query_as(
                r#"
                SELECT p.*, u.* FROM posts p
                JOIN users u ON p.author_id = u.id
                WHERE p.is_approved = FALSE
                ORDER BY p.created_at DESC
                LIMIT $1
                "#,
            )
            .bind(limit)
            .fetch_all(&self.pool)
            .await?;

            Ok(rows
                .into_iter()
                .map(|(post, user)| (post, user))
                .collect())
        }

        /// Approve a post (mark as approved)
        pub async fn approve_post(&self, post_id: Uuid, approved_by: Uuid) -> Result<Option<Post>> {
            let row = sqlx::query(
                r#"
                UPDATE posts
                SET is_approved = TRUE, approved_at = $1, approved_by = $2, updated_at = $3
                WHERE id = $4
                RETURNING *
                "#,
            )
            .bind(Utc::now())
            .bind(approved_by)
            .bind(Utc::now())
            .bind(post_id)
            .fetch_optional(&self.pool)
            .await?;

            Ok(row.map(|r| Self::row_to_post(&r)))
        }

        /// Deny/reject a post
        pub async fn deny_post(&self, post_id: Uuid, denied_by: Uuid, reason: String) -> Result<Option<Post>> {
            let row = sqlx::query(
                r#"
                UPDATE posts
                SET is_approved = FALSE, updated_at = $1
                WHERE id = $2
                RETURNING *
                "#,
            )
            .bind(Utc::now())
            .bind(post_id)
            .fetch_optional(&self.pool)
            .await?;

            Ok(row.map(|r| Self::row_to_post(&r)))
        }

        /// Check if a user is ignoring another user
        pub async fn is_user_ignored(&self, user_id: Uuid, target_user_id: Uuid) -> Result<bool> {
            let count = sqlx::query_scalar::<_, i64>(
                r#"
                SELECT COUNT(*) FROM user_ignores WHERE user_id = $1 AND ignored_user_id = $2 AND is_active = TRUE
                "#,
            )
            .bind(user_id)
            .bind(target_user_id)
            .fetch_one(&self.pool)
            .await?;

            Ok(count > 0)
        }

        /// Get list of users that a user has ignored
        pub async fn get_ignored_users(&self, user_id: Uuid, limit: i64) -> Result<Vec<User>> {
            let rows = sqlx::query_as(
                r#"
                SELECT u.*, 
                       CASE WHEN ui.user_id IS NOT NULL THEN TRUE ELSE FALSE END as is_ignored
                FROM users u
                LEFT JOIN user_ignores ui ON u.id = ui.ignored_user_id AND ui.user_id = $1 AND ui.is_active = TRUE
                WHERE u.id != $1
                ORDER BY ui.created_at DESC
                LIMIT $2
                "#,
            )
            .bind(user_id)
            .bind(limit)
            .fetch_all(&self.pool)
            .await?;

            Ok(rows
                .into_iter()
                .map(|(user, is_ignored)| {
                    // We need to transform - let me just return users and the flag
                    user
                })
                .collect())
        }

        /// Ignore a user
        pub async fn ignore_user(&self, user_id: Uuid, target_user_id: Uuid) -> Result<()> {
            // Prevent self-ignore
            let user = self.find_by_id(user_id).await??;
            if user.id == target_user_id {
                return Err(anyhow!("No puede ignorarse a sí mismo"));
            }

            // Check if already ignored
            let already_exists = sqlx::query_scalar::<_, i64>(
                r#"
                SELECT COUNT(*) FROM user_ignores WHERE user_id = $1 AND ignored_user_id = $2
                "#,
            )
            .bind(user_id)
            .bind(target_user_id)
            .fetch_one(&self.pool)
            .await?;

            if already_exists > 0 {
                return Err(anyhow!("Ya está ignorando a este usuario"));
            }

            let ignore_id = Uuid::new_v4();
            sqlx::query(
                r#"
                INSERT INTO user_ignores (id, user_id, ignored_user_id, is_active, created_at)
                VALUES ($1, $2, $3, TRUE, NOW())
                "#,
            )
            .bind(&ignore_id)
            .bind(user_id)
            .bind(target_user_id)
            .execute(&self.pool)
            .await?;

            Ok(())
        }

        /// Unignore/unblock a user
        pub async fn unignore_user(&self, user_id: Uuid, target_user_id: Uuid) -> Result<()> {
            let result = sqlx::query(
                r#"
                UPDATE user_ignores
                SET is_active = FALSE, updated_at = NOW()
                WHERE user_id = $1 AND ignored_user_id = $2
                "#,
            )
            .bind(user_id)
            .bind(target_user_id)
            .execute(&self.pool)
            .await?;

            Ok(())
        }

        /// Get count of ignored users
        pub async fn get_ignored_count(&self, user_id: Uuid) -> Result<i64> {
            let count = sqlx::query_scalar(
                r#"
                SELECT COUNT(*) FROM user_ignores WHERE user_id = $1 AND is_active = TRUE
                "#,
            )
            .bind(user_id)
            .fetch_one(&self.pool)
            .await?;

            Ok(count)
        }

        /// Check if user can see another user's posts
        pub async fn can_user_see_posts(&self, viewer_id: Uuid, target_user_id: Uuid) -> Result<bool> {
            // Users can always see posts of non-ignored users
            // Banned/muted users have separate restrictions
            let is_ignored = self.is_user_ignored(viewer_id, target_user_id).await?;

            if is_ignored {
                Ok(false)
            } else {
                // Also check warning/ban status
                let target_user = self.find_by_id(target_user_id).await??;
                Ok(target_user.warning_level != "banned" || target_user.is_active)
            }
        }

        /// Mark a post as read by a user
        pub async fn mark_post_read(&self, user_id: Uuid, post_id: Uuid) -> Result<()> {
            let existing = sqlx::query_scalar::<_, i64>(
                "SELECT COUNT(*) FROM post_reads WHERE user_id = $1 AND post_id = $2"
            )
            .bind(user_id)
            .bind(post_id)
            .fetch_one(&self.pool)
            .await?;

            if existing == 0 {
                let read_id = uuid::Uuid::new_v4();
                sqlx::query(
                    "INSERT INTO post_reads (id, user_id, post_id, read_at) VALUES ($1, $2, $3, NOW())"
                )
                .bind(&read_id)
                .bind(user_id)
                .bind(post_id)
                .execute(&self.pool)
                .await?;

                // Grant XP if configured
                let mark_read_on_view: String = "true".into();
                if mark_read_on_view == "true" {
                    let xp_to_grant: i64 = 1;
                    let _ = sqlx::query(
                        "UPDATE users SET total_xp = total_xp + $1, updated_at = NOW() WHERE id = $2"
                    )
                    .bind(xp_to_grant)
                    .bind(user_id)
                    .execute(&self.pool)
                    .await?;

                    let _ = sqlx::query(
                        "INSERT INTO xp_transactions (id, user_id, xp_source_type, multiplier_applied, created_at) VALUES (gen_random_uuid(), $1, 'mark_read', 1.0, NOW())"
                    )
                    .bind(user_id)
                    .execute(&self.pool)
                    .await?;
                }
            }

            Ok(())
        }

        /// Check if a post has been read by a user
        pub async fn is_post_read(&self, user_id: Uuid, post_id: Uuid) -> Result<bool> {
            let count = sqlx::query_scalar::<_, i64>(
                "SELECT COUNT(*) FROM post_reads WHERE user_id = $1 AND post_id = $2"
            )
            .bind(user_id)
            .bind(post_id)
            .fetch_one(&self.pool)
            .await?;

            Ok(count > 0)
        }

        /// Get count of unread posts for a user in a thread
        pub async fn get_unread_post_count(&self, user_id: Uuid, thread_id: Uuid) -> Result<i64> {
            let unread = sqlx::query_scalar(
                "SELECT COUNT(*) FROM posts p JOIN post_reads pr ON p.id = pr.post_id WHERE p.thread_id = $1 AND pr.user_id = $2 AND pr.read_at IS NULL"
            )
            .bind(thread_id)
            .bind(user_id)
            .fetch_one(&self.pool)
            .await?;

            Ok(unread)
        }

        /// Get recently read posts by a user
        pub async fn get_recently_read_posts(&self, user_id: Uuid, limit: i64) -> Result<Vec<(Post, chrono::DateTime<Utc>)>> {
            let rows = sqlx::query_as(
                "SELECT p.*, pr.read_at FROM posts p JOIN post_reads pr ON p.id = pr.post_id WHERE pr.user_id = $1 AND pr.read_at IS NOT NULL ORDER BY pr.read_at DESC LIMIT $2"
            )
            .bind(user_id)
            .bind(limit)
            .fetch_all(&self.pool)
            .await?;

            Ok(rows)
        }

