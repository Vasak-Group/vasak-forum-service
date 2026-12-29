//! SQLx implementation of all gamification repositories.

use crate::domain::{
    Achievement, AchievementTier, GamificationConfig, GamificationRank, SpecialRank,
    UserAchievement, UserBooster, UserGamificationProfile, XpModifier, XpTransaction,
};
use crate::repository::{
    AchievementRepository, GamificationConfigRepository, GamificationRankRepository,
    SpecialRankRepository, UserAchievementRepository, UserBoosterRepository,
    UserGamificationProfileRepository, XpModifierRepository, XpTransactionRepository,
};
use anyhow::Result;
use chrono::{DateTime, Utc};
use sqlx::PgPool;
use uuid::Uuid;

/// Concrete SQLx store implementing all repository traits
#[derive(Clone)]
pub struct SqlxGamificationStore {
    pool: PgPool,
}

impl SqlxGamificationStore {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait::async_trait]
impl UserGamificationProfileRepository for SqlxGamificationStore {
    async fn get(&self, user_id: Uuid) -> Result<Option<UserGamificationProfile>> {
        sqlx::query_as!(
            UserGamificationProfile,
            r#"
            SELECT id as user_id, total_xp, karma, current_level, streak_days,
                   last_activity_at, last_login_at, updated_at
            FROM users
            WHERE id = $1
            "#,
            user_id
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(Into::into)
    }

    async fn upsert(&self, profile: &UserGamificationProfile) -> Result<()> {
        sqlx::query!(
            r#"
            INSERT INTO users (id, total_xp, karma, current_level, streak_days,
                               last_activity_at, last_login_at, updated_at)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
            ON CONFLICT (id) DO UPDATE SET
                total_xp = EXCLUDED.total_xp,
                karma = EXCLUDED.karma,
                current_level = EXCLUDED.current_level,
                streak_days = EXCLUDED.streak_days,
                last_activity_at = EXCLUDED.last_activity_at,
                last_login_at = EXCLUDED.last_login_at,
                updated_at = EXCLUDED.updated_at
            "#,
            profile.user_id,
            profile.total_xp,
            profile.karma,
            profile.current_level as i32,
            profile.streak_days as i32,
            profile.last_activity_at,
            profile.last_login_at,
            profile.updated_at
        )
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn add_xp(&self, user_id: Uuid, amount: i64) -> Result<UserGamificationProfile> {
        sqlx::query!(
            r#"
            UPDATE users
            SET total_xp = total_xp + $2, updated_at = NOW()
            WHERE id = $1
            RETURNING id as user_id, total_xp, karma, current_level, streak_days,
                      last_activity_at, last_login_at, updated_at
            "#,
            user_id,
            amount
        )
        .fetch_one(&self.pool)
        .await
        .map(|r| UserGamificationProfile {
            user_id: r.user_id,
            total_xp: r.total_xp,
            karma: r.karma,
            current_level: r.current_level,
            streak_days: r.streak_days,
            last_activity_at: r.last_activity_at,
            last_login_at: r.last_login_at,
            updated_at: r.updated_at,
        })
        .map_err(Into::into)
    }

    async fn set_level(&self, user_id: Uuid, level: i32) -> Result<()> {
        sqlx::query!(
            "UPDATE users SET current_level = $2, updated_at = NOW() WHERE id = $1",
            user_id,
            level as i32
        )
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn add_karma(&self, user_id: Uuid, amount: i64) -> Result<UserGamificationProfile> {
        sqlx::query!(
            r#"
            UPDATE users
            SET karma = karma + $2, updated_at = NOW()
            WHERE id = $1
            RETURNING id as user_id, total_xp, karma, current_level, streak_days,
                      last_activity_at, last_login_at, updated_at
            "#,
            user_id,
            amount
        )
        .fetch_one(&self.pool)
        .await
        .map(|r| UserGamificationProfile {
            user_id: r.user_id,
            total_xp: r.total_xp,
            karma: r.karma,
            current_level: r.current_level,
            streak_days: r.streak_days,
            last_activity_at: r.last_activity_at,
            last_login_at: r.last_login_at,
            updated_at: r.updated_at,
        })
        .map_err(Into::into)
    }

    async fn update_streak(
        &self,
        user_id: Uuid,
        streak_days: i32,
        last_activity: DateTime<Utc>,
    ) -> Result<()> {
        sqlx::query!(
            "UPDATE users SET streak_days = $2, last_activity_at = $3, updated_at = NOW() WHERE id = $1",
            user_id, streak_days as i32, last_activity
        )
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn update_last_login(&self, user_id: Uuid, login_at: DateTime<Utc>) -> Result<()> {
        sqlx::query!(
            "UPDATE users SET last_login_at = $2, updated_at = NOW() WHERE id = $1",
            user_id,
            login_at
        )
        .execute(&self.pool)
        .await?;
        Ok(())
    }
}

#[async_trait::async_trait]
impl XpTransactionRepository for SqlxGamificationStore {
    async fn insert(&self, tx: &XpTransaction) -> Result<()> {
        sqlx::query!(
            r#"
            INSERT INTO xp_transactions (id, user_id, amount, source_type, activity_type,
                                         reference_id, reason, created_by, multiplier_applied, created_at)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
            "#,
            tx.id, tx.user_id, tx.amount,
            tx.source_type.to_str(),
            tx.activity_type.map(|a| a.to_str()),
            tx.reference_id, tx.reason, tx.created_by,
            tx.multiplier_applied, tx.created_at
        )
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn insert_batch(&self, txs: &[XpTransaction]) -> Result<()> {
        let mut tx = self.pool.begin().await?;
        for t in txs {
            sqlx::query!(
                r#"
                INSERT INTO xp_transactions (id, user_id, amount, source_type, activity_type,
                                             reference_id, reason, created_by, multiplier_applied, created_at)
                VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
                "#,
                t.id, t.user_id, t.amount,
                t.source_type.to_str(),
                t.activity_type.map(|a| a.to_str()),
                t.reference_id, t.reason, t.created_by,
                t.multiplier_applied, t.created_at
            )
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    async fn get_by_user(
        &self,
        user_id: Uuid,
        limit: i64,
        offset: i64,
    ) -> Result<Vec<XpTransaction>> {
        sqlx::query_as!(
            XpTransaction,
            r#"
            SELECT id, user_id, amount, source_type as "source_type: _",
                   activity_type as "activity_type: _", reference_id, reason,
                   created_by, multiplier_applied, created_at
            FROM xp_transactions
            WHERE id = $1
            ORDER BY created_at DESC
            LIMIT $2 OFFSET $3
            "#,
            user_id,
            limit as i64,
            offset as i64
        )
        .fetch_all(&self.pool)
        .await
        .map_err(Into::into)
    }

    async fn get_total_xp(&self, user_id: Uuid) -> Result<i64> {
        let total: Option<i64> = sqlx::query_scalar!(
            "SELECT COALESCE(SUM(amount), 0)::bigint FROM xp_transactions WHERE user_id = $1",
            user_id
        )
        .fetch_one(&self.pool)
        .await?;
        Ok(total.unwrap_or(0))
    }

    async fn get_by_admin(
        &self,
        admin_id: Uuid,
        limit: i64,
        offset: i64,
    ) -> Result<Vec<XpTransaction>> {
        sqlx::query_as!(
            XpTransaction,
            r#"
            SELECT id, user_id, amount, source_type as "source_type: _",
                   activity_type as "activity_type: _", reference_id, reason,
                   created_by, multiplier_applied, created_at
            FROM xp_transactions
            WHERE created_by = $1
            ORDER BY created_at DESC
            LIMIT $2 OFFSET $3
            "#,
            admin_id,
            limit as i64,
            offset as i64
        )
        .fetch_all(&self.pool)
        .await
        .map_err(Into::into)
    }

    async fn get_by_source(
        &self,
        source_type: crate::domain::XpSourceType,
        limit: i64,
        offset: i64,
    ) -> Result<Vec<XpTransaction>> {
        sqlx::query_as!(
            XpTransaction,
            r#"
            SELECT id, user_id, amount, source_type as "source_type: _",
                   activity_type as "activity_type: _", reference_id, reason,
                   created_by, multiplier_applied, created_at
            FROM xp_transactions
            WHERE source_type = $1
            ORDER BY created_at DESC
            LIMIT $2 OFFSET $3
            "#,
            source_type.to_str(),
            limit,
            offset
        )
        .fetch_all(&self.pool)
        .await
        .map_err(Into::into)
    }
}

#[async_trait::async_trait]
impl AchievementRepository for SqlxGamificationStore {
    async fn get_all(&self) -> Result<Vec<Achievement>> {
        sqlx::query_as!(
            Achievement,
            r#"
            SELECT id, slug, name, description, icon_url, is_secret,
                   trigger_type as "trigger_type: _", trigger_value,
                   tier_config, xp_reward, sort_order, created_at, updated_at
            FROM achievements
            ORDER BY sort_order
            "#
        )
        .fetch_all(&self.pool)
        .await
        .map_err(Into::into)
    }

    async fn get_by_id(&self, id: Uuid) -> Result<Option<Achievement>> {
        sqlx::query_as!(
            Achievement,
            r#"
            SELECT id, slug, name, description, icon_url, is_secret,
                   trigger_type as "trigger_type: _", trigger_value,
                   tier_config, xp_reward, sort_order, created_at, updated_at
            FROM achievements
            WHERE id = $1
            "#,
            id
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(Into::into)
    }

    async fn get_by_slug(&self, slug: &str) -> Result<Option<Achievement>> {
        sqlx::query_as!(
            Achievement,
            r#"
            SELECT id, slug, name, description, icon_url, is_secret,
                   trigger_type as "trigger_type: _", trigger_value,
                   tier_config, xp_reward, sort_order, created_at, updated_at
            FROM achievements
            WHERE slug = $1
            "#,
            slug
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(Into::into)
    }

    async fn create(&self, a: &Achievement) -> Result<()> {
        sqlx::query!(
            r#"
            INSERT INTO achievements (id, slug, name, description, icon_url, is_secret,
                                      trigger_type, trigger_value, tier_config, xp_reward, sort_order)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
            "#,
            a.id, a.slug, a.name, a.description, a.icon_url, a.is_secret,
            a.trigger_type.to_str(), a.trigger_value, a.tier_config,
            a.xp_reward, a.sort_order
        )
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn update(&self, a: &Achievement) -> Result<()> {
        sqlx::query!(
            r#"
            UPDATE achievements
            SET name = $2, description = $3, icon_url = $4, is_secret = $5,
                trigger_type = $6, trigger_value = $7, tier_config = $8,
                xp_reward = $9, sort_order = $10, updated_at = NOW()
            WHERE id = $1
            "#,
            a.id,
            a.name,
            a.description,
            a.icon_url,
            a.is_secret,
            a.trigger_type.to_str(),
            a.trigger_value,
            a.tier_config,
            a.xp_reward,
            a.sort_order
        )
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn delete(&self, id: Uuid) -> Result<()> {
        sqlx::query!("DELETE FROM achievements WHERE id = $1", id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    async fn get_visible(&self) -> Result<Vec<Achievement>> {
        sqlx::query_as!(
            Achievement,
            r#"
            SELECT id, slug, name, description, icon_url, is_secret,
                   trigger_type as "trigger_type: _", trigger_value,
                   tier_config, xp_reward, sort_order, created_at, updated_at
            FROM achievements
            WHERE is_secret = FALSE
            ORDER BY sort_order
            "#
        )
        .fetch_all(&self.pool)
        .await
        .map_err(Into::into)
    }
}

#[async_trait::async_trait]
impl UserAchievementRepository for SqlxGamificationStore {
    async fn get_user_progress(&self, user_id: Uuid) -> Result<Vec<UserAchievement>> {
        sqlx::query_as!(
            UserAchievement,
            r#"
            SELECT user_id, achievement_id, current_tier as "current_tier: _",
                   progress, bronze_unlocked_at, silver_unlocked_at,
                   gold_unlocked_at, updated_at
            FROM user_achievements
            WHERE user_id = $1
            "#,
            user_id
        )
        .fetch_all(&self.pool)
        .await
        .map_err(Into::into)
    }

    async fn get_progress(
        &self,
        user_id: Uuid,
        achievement_id: Uuid,
    ) -> Result<Option<UserAchievement>> {
        sqlx::query_as!(
            UserAchievement,
            r#"
            SELECT user_id, achievement_id, current_tier as "current_tier: _",
                   progress, bronze_unlocked_at, silver_unlocked_at,
                   gold_unlocked_at, updated_at
            FROM user_achievements
            WHERE user_id = $1 AND achievement_id = $2
            "#,
            user_id,
            achievement_id
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(Into::into)
    }

    async fn upsert_progress(&self, progress: &UserAchievement) -> Result<()> {
        sqlx::query!(
            r#"
            INSERT INTO user_achievements (user_id, achievement_id, current_tier, progress,
                                           bronze_unlocked_at, silver_unlocked_at,
                                           gold_unlocked_at, updated_at)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
            ON CONFLICT (user_id, achievement_id) DO UPDATE SET
                current_tier = EXCLUDED.current_tier,
                progress = EXCLUDED.progress,
                bronze_unlocked_at = EXCLUDED.bronze_unlocked_at,
                silver_unlocked_at = EXCLUDED.silver_unlocked_at,
                gold_unlocked_at = EXCLUDED.gold_unlocked_at,
                updated_at = EXCLUDED.updated_at
            "#,
            progress.user_id,
            progress.achievement_id,
            progress.current_tier as i32,
            progress.progress,
            progress.bronze_unlocked_at,
            progress.silver_unlocked_at,
            progress.gold_unlocked_at,
            progress.updated_at
        )
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn unlock_tier(
        &self,
        user_id: Uuid,
        achievement_id: Uuid,
        tier: AchievementTier,
        unlocked_at: DateTime<Utc>,
    ) -> Result<()> {
        match tier {
            AchievementTier::Bronze => {
                sqlx::query!(
                    r#"
                    UPDATE user_achievements
                    SET current_tier = GREATEST(current_tier, $3),
                        bronze_unlocked_at = $4, updated_at = NOW()
                    WHERE user_id = $1 AND achievement_id = $2
                    "#,
                    user_id,
                    achievement_id,
                    tier as i32,
                    unlocked_at
                )
                .execute(&self.pool)
                .await?;
            }
            AchievementTier::Silver => {
                sqlx::query!(
                    r#"
                    UPDATE user_achievements
                    SET current_tier = GREATEST(current_tier, $3),
                        silver_unlocked_at = $4, updated_at = NOW()
                    WHERE user_id = $1 AND achievement_id = $2
                    "#,
                    user_id,
                    achievement_id,
                    tier as i32,
                    unlocked_at
                )
                .execute(&self.pool)
                .await?;
            }
            AchievementTier::Gold => {
                sqlx::query!(
                    r#"
                    UPDATE user_achievements
                    SET current_tier = GREATEST(current_tier, $3),
                        gold_unlocked_at = $4, updated_at = NOW()
                    WHERE user_id = $1 AND achievement_id = $2
                    "#,
                    user_id,
                    achievement_id,
                    tier as i32,
                    unlocked_at
                )
                .execute(&self.pool)
                .await?;
            }
            AchievementTier::None => return Ok(()),
        }
        Ok(())
    }
}

#[async_trait::async_trait]
impl XpModifierRepository for SqlxGamificationStore {
    async fn get_all(&self) -> Result<Vec<XpModifier>> {
        sqlx::query_as!(
            XpModifier,
            r#"
            SELECT id, name, multiplier, target_type as "target_type: _",
                   target_id, activity_types as "activity_types: _",
                   starts_at, ends_at, is_consumable, max_uses,
                   created_at, updated_at
            FROM xp_modifiers
            ORDER BY created_at
            "#
        )
        .fetch_all(&self.pool)
        .await
        .map_err(Into::into)
    }

    async fn get_active(&self, at: DateTime<Utc>) -> Result<Vec<XpModifier>> {
        sqlx::query_as!(
            XpModifier,
            r#"
            SELECT id, name, multiplier, target_type as "target_type: _",
                   target_id, activity_types as "activity_types: _",
                   starts_at, ends_at, is_consumable, max_uses,
                   created_at, updated_at
            FROM xp_modifiers
            WHERE starts_at <= $1 AND (ends_at IS NULL OR ends_at > $1)
            ORDER BY created_at
            "#,
            at
        )
        .fetch_all(&self.pool)
        .await
        .map_err(Into::into)
    }

    async fn get_active_for_user(
        &self,
        user_id: Uuid,
        at: DateTime<Utc>,
    ) -> Result<Vec<XpModifier>> {
        sqlx::query_as!(
            XpModifier,
            r#"
            SELECT id, name, multiplier, target_type as "target_type: _",
                   target_id, activity_types as "activity_types: _",
                   starts_at, ends_at, is_consumable, max_uses,
                   created_at, updated_at
            FROM xp_modifiers
            WHERE starts_at <= $2 AND (ends_at IS NULL OR ends_at > $2)
            AND (target_type = 'global'
                 OR (target_type = 'user' AND target_id = $1))
            ORDER BY created_at
            "#,
            user_id,
            at
        )
        .fetch_all(&self.pool)
        .await
        .map_err(Into::into)
    }

    async fn get_by_id(&self, id: Uuid) -> Result<Option<XpModifier>> {
        sqlx::query_as!(
            XpModifier,
            r#"
            SELECT id, name, multiplier, target_type as "target_type: _",
                   target_id, activity_types as "activity_types: _",
                   starts_at, ends_at, is_consumable, max_uses,
                   created_at, updated_at
            FROM xp_modifiers
            WHERE id = $1
            "#,
            id
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(Into::into)
    }

    async fn create(&self, m: &XpModifier) -> Result<()> {
        let activity_types: Vec<String> = m
            .activity_types
            .as_ref()
            .map(|v| v.iter().map(|a| a.to_str().to_string()).collect())
            .unwrap_or_default();
        sqlx::query!(
            r#"
            INSERT INTO xp_modifiers (id, name, multiplier, target_type, target_id,
                                      activity_types, starts_at, ends_at,
                                      is_consumable, max_uses)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
            "#,
            m.id,
            m.name,
            m.multiplier,
            m.target_type.to_str(),
            m.target_id,
            &activity_types,
            m.starts_at,
            m.ends_at,
            m.is_consumable,
            m.max_uses
        )
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn update(&self, m: &XpModifier) -> Result<()> {
        let activity_types: Vec<String> = m
            .activity_types
            .as_ref()
            .map(|v| v.iter().map(|a| a.to_str().to_string()).collect())
            .unwrap_or_default();
        sqlx::query!(
            r#"
            UPDATE xp_modifiers
            SET name = $2, multiplier = $3, target_type = $4, target_id = $5,
                activity_types = $6, starts_at = $7, ends_at = $8,
                is_consumable = $9, max_uses = $10, updated_at = NOW()
            WHERE id = $1
            "#,
            m.id,
            m.name,
            m.multiplier,
            m.target_type.to_str(),
            m.target_id,
            &activity_types,
            m.starts_at,
            m.ends_at,
            m.is_consumable,
            m.max_uses
        )
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn delete(&self, id: Uuid) -> Result<()> {
        sqlx::query!("DELETE FROM xp_modifiers WHERE id = $1", id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }
}

#[async_trait::async_trait]
impl UserBoosterRepository for SqlxGamificationStore {
    async fn get_active(&self, user_id: Uuid, at: DateTime<Utc>) -> Result<Vec<UserBooster>> {
        sqlx::query_as!(
            UserBooster,
            r#"
            SELECT user_id, modifier_id, activated_at, expires_at, uses_remaining
            FROM user_boosters
            WHERE user_id = $1 AND expires_at > $2
            "#,
            user_id,
            at
        )
        .fetch_all(&self.pool)
        .await
        .map_err(Into::into)
    }

    async fn activate(&self, booster: &UserBooster) -> Result<()> {
        sqlx::query!(
            r#"
            INSERT INTO user_boosters (user_id, modifier_id, activated_at, expires_at, uses_remaining)
            VALUES ($1, $2, $3, $4, $5)
            ON CONFLICT (user_id, modifier_id) DO UPDATE SET
                activated_at = EXCLUDED.activated_at,
                expires_at = EXCLUDED.expires_at,
                uses_remaining = EXCLUDED.uses_remaining
            "#,
            booster.user_id, booster.modifier_id, booster.activated_at,
            booster.expires_at, booster.uses_remaining as i32
        )
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn consume_use(&self, user_id: Uuid, modifier_id: Uuid) -> Result<()> {
        sqlx::query!(
            "UPDATE user_boosters SET uses_remaining = uses_remaining - 1 WHERE user_id = $1 AND modifier_id = $2",
            user_id, modifier_id
        )
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn cleanup_expired(&self, at: DateTime<Utc>) -> Result<u64> {
        let result = sqlx::query!("DELETE FROM user_boosters WHERE expires_at <= $1", at)
            .execute(&self.pool)
            .await?;
        // sqlx::query! executes a query and returns (), so we need to use a different approach
        // Count affected rows using a separate query
        let count: i64 = sqlx::query_scalar!(
            "SELECT COUNT(*) FROM user_boosters WHERE expires_at <= $1",
            at
        )
        .fetch_one(&self.pool)
        .await?;
        Ok(count as u64)
    }
}

#[async_trait::async_trait]
impl GamificationRankRepository for SqlxGamificationStore {
    async fn get_all(&self) -> Result<Vec<GamificationRank>> {
        sqlx::query_as!(
            GamificationRank,
            r#"
            SELECT id, name, min_level, max_level, icon, color, sort_order,
                   created_at, updated_at
            FROM gamification_ranks
            ORDER BY sort_order
            "#
        )
        .fetch_all(&self.pool)
        .await
        .map_err(Into::into)
    }

    async fn get_by_id(&self, id: Uuid) -> Result<Option<GamificationRank>> {
        sqlx::query_as!(
            GamificationRank,
            r#"
            SELECT id, name, min_level, max_level, icon, color, sort_order,
                   created_at, updated_at
            FROM gamification_ranks
            WHERE id = $1
            "#,
            id
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(Into::into)
    }

    async fn get_for_level(&self, level: i32) -> Result<Option<GamificationRank>> {
        sqlx::query_as!(
            GamificationRank,
            r#"
            SELECT id, name, min_level, max_level, icon, color, sort_order,
                   created_at, updated_at
            FROM gamification_ranks
            WHERE min_level <= $1 AND (max_level IS NULL OR max_level >= $1)
            ORDER BY min_level DESC
            LIMIT 1
            "#,
            level as i32
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(Into::into)
    }

    async fn create(&self, r: &GamificationRank) -> Result<()> {
        sqlx::query!(
            r#"
            INSERT INTO gamification_ranks (id, name, min_level, max_level, icon, color, sort_order)
            VALUES ($1, $2, $3, $4, $5, $6, $7)
            "#,
            r.id,
            r.name,
            r.min_level as i32,
            r.max_level.map(|v| v as i32),
            r.icon,
            r.color,
            r.sort_order
        )
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn update(&self, r: &GamificationRank) -> Result<()> {
        sqlx::query!(
            r#"
            UPDATE gamification_ranks
            SET name = $2, min_level = $3, max_level = $4, icon = $5,
                color = $6, sort_order = $7, updated_at = NOW()
            WHERE id = $1
            "#,
            r.id,
            r.name,
            r.min_level as i32,
            r.max_level.map(|v| v as i32),
            r.icon,
            r.color,
            r.sort_order
        )
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn delete(&self, id: Uuid) -> Result<()> {
        sqlx::query!("DELETE FROM gamification_ranks WHERE id = $1", id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }
}

#[async_trait::async_trait]
impl SpecialRankRepository for SqlxGamificationStore {
    async fn get_all(&self) -> Result<Vec<SpecialRank>> {
        sqlx::query_as!(
            SpecialRank,
            r#"
            SELECT id, name, description, icon, color, sort_order
            FROM special_ranks
            ORDER BY sort_order
            "#
        )
        .fetch_all(&self.pool)
        .await
        .map_err(Into::into)
    }

    async fn get_by_id(&self, id: Uuid) -> Result<Option<SpecialRank>> {
        sqlx::query_as!(
            SpecialRank,
            r#"
            SELECT id, name, description, icon, color, sort_order
            FROM special_ranks
            WHERE id = $1
            "#,
            id
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(Into::into)
    }

    async fn create(&self, r: &SpecialRank) -> Result<()> {
        sqlx::query!(
            r#"
            INSERT INTO special_ranks (id, name, description, icon, color, sort_order)
            VALUES ($1, $2, $3, $4, $5, $6)
            "#,
            r.id,
            r.name,
            r.description,
            r.icon,
            r.color,
            r.sort_order
        )
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn update(&self, r: &SpecialRank) -> Result<()> {
        sqlx::query!(
            r#"
            UPDATE special_ranks
            SET name = $2, description = $3, icon = $4, color = $5,
                sort_order = $6, updated_at = NOW()
            WHERE id = $1
            "#,
            r.id,
            r.name,
            r.description,
            r.icon,
            r.color,
            r.sort_order
        )
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn delete(&self, id: Uuid) -> Result<()> {
        sqlx::query!("DELETE FROM special_ranks WHERE id = $1", id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    async fn assign_to_user(&self, user_id: Uuid, rank_id: Uuid, granted_by: Uuid) -> Result<()> {
        sqlx::query!(
            r#"
            INSERT INTO user_special_ranks (user_id, special_rank_id, granted_by)
            VALUES ($1, $2, $3)
            ON CONFLICT (user_id, special_rank_id) DO NOTHING
            "#,
            user_id,
            rank_id,
            granted_by
        )
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn remove_from_user(&self, user_id: Uuid, rank_id: Uuid) -> Result<()> {
        sqlx::query!(
            "DELETE FROM user_special_ranks WHERE user_id = $1 AND special_rank_id = $2",
            user_id,
            rank_id
        )
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn get_user_ranks(&self, user_id: Uuid) -> Result<Vec<SpecialRank>> {
        sqlx::query_as!(
            SpecialRank,
            r#"
            SELECT sr.id, sr.name, sr.description, sr.icon, sr.color, sr.sort_order
            FROM special_ranks sr
            JOIN user_special_ranks usr ON sr.id = usr.special_rank_id
            WHERE usr.user_id = $1
            ORDER BY sr.sort_order
            "#,
            user_id
        )
        .fetch_all(&self.pool)
        .await
        .map_err(Into::into)
    }
}

#[async_trait::async_trait]
impl GamificationConfigRepository for SqlxGamificationStore {
    async fn get(&self) -> Result<GamificationConfig> {
        // For now, return default config. In production, load from a config table.
        Ok(GamificationConfig::default())
    }

    async fn update(&self, _config: &GamificationConfig) -> Result<()> {
        // TODO: persist to config table
        Ok(())
    }
}
