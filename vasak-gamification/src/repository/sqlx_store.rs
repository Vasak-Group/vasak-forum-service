//! Minimal SQLx store for gamification.
//! Uses sqlx::query() function (not macros) to avoid DATABASE_URL requirement at compile time.
//! Types are resolved at runtime via Row.get() with explicit type annotations.

use crate::domain::UserGamificationProfile;
use crate::repository::UserGamificationProfileRepository;
use anyhow::Result;
use chrono::{DateTime, Utc};
use sqlx::Row;
use uuid::Uuid;

// Concrete SQLx store - uses sqlx::query() not macros, avoiding DATABASE_URL at compile time
#[derive(Clone)]
pub struct SqlxGamificationStore {
    pool: sqlx::PgPool,
}

impl SqlxGamificationStore {
    pub fn new(pool: sqlx::PgPool) -> Self {
        Self { pool }
    }
}

// Implement UserGamificationProfileRepository using sqlx::query()
impl UserGamificationProfileRepository for SqlxGamificationStore {
    async fn get(&self, user_id: Uuid) -> anyhow::Result<Option<UserGamificationProfile>> {
        let row = sqlx::query(
            "SELECT id as user_id, total_xp, karma, current_level, streak_days,
                   last_activity_at, last_login_at, updated_at
               FROM users
               WHERE id = $1",
        )
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(Into::into)?;

        Ok(row.map(|row| UserGamificationProfile {
            user_id: row.get::<uuid::Uuid>("user_id"),
            total_xp: row.get::<i64>("total_xp"),
            karma: row.get::<i64>("karma"),
            current_level: row.get::<i32>("current_level"),
            streak_days: row.get::<i32>("streak_days"),
            last_activity_at: row.get::<DateTime<Utc>>("last_activity_at"),
            last_login_at: row.get::<DateTime<Utc>>("last_login_at"),
            updated_at: row.get::<DateTime<Utc>>("updated_at"),
        }))
    }

    async fn upsert(&self, profile: &UserGamificationProfile) -> anyhow::Result<()> {
        sqlx::query(
            "INSERT INTO users (id, total_xp, karma, current_level, streak_days,
                last_activity_at, last_login_at, updated_at)
               VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
               ON CONFLICT (id)
               DO UPDATE SET
                   total_xp = EXCLUDED.total_xp,
                   karma = EXCLUDED.karma,
                   current_level = EXCLUDED.current_level,
                   streak_days = EXCLUDED.streak_days,
                   last_activity_at = EXCLUDED.last_activity_at,
                   last_login_at = EXCLUDED.last_login_at,
                   updated_at = EXCLUDED.updated_at",
        )
        .bind(&profile.user_id)
        .bind(&profile.total_xp)
        .bind(&profile.karma)
        .bind(&profile.current_level)
        .bind(&profile.streak_days)
        .bind(&profile.last_activity_at)
        .bind(&profile.last_login_at)
        .bind(&profile.updated_at)
        .execute(&self.pool)
        .await
        .map_err(Into::into)?;
        Ok(())
    }

    async fn add_xp(&self, user_id: Uuid, amount: i64) -> anyhow::Result<UserGamificationProfile> {
        let row = sqlx::query(
            "UPDATE users
               SET total_xp = total_xp + $1, updated_at = NOW()
               WHERE id = $2
               RETURNING id as user_id, total_xp, karma, current_level, streak_days,
                   last_activity_at, last_login_at, updated_at",
        )
        .bind(amount)
        .bind(user_id)
        .fetch_one(&self.pool)
        .await
        .map_err(Into::into)?;

        Ok(UserGamificationProfile {
            user_id: row.get::<uuid::Uuid>("user_id"),
            total_xp: row.get::<i64>("total_xp"),
            karma: row.get::<i64>("karma"),
            current_level: row.get::<i32>("current_level"),
            streak_days: row.get::<i32>("streak_days"),
            last_activity_at: row.get::<DateTime<Utc>>("last_activity_at"),
            last_login_at: row.get::<DateTime<Utc>>("last_login_at"),
            updated_at: row.get::<DateTime<Utc>>("updated_at"),
        })
    }

    async fn set_level(&self, user_id: Uuid, level: i32) -> anyhow::Result<()> {
        sqlx::query(
            "UPDATE users SET current_level = $1, updated_at = NOW() WHERE id = $2",
        )
        .bind(level)
        .bind(user_id)
        .execute(&self.pool)
        .await
        .map_err(Into::into)?;
        Ok(())
    }

    async fn add_karma(&self, user_id: Uuid, amount: i64) -> anyhow::Result<UserGamificationProfile> {
        let row = sqlx::query(
            "UPDATE users SET karma = karma + $1, updated_at = NOW() WHERE id = $2 RETURNING id as user_id, total_xp, karma, current_level, streak_days, last_activity_at, last_login_at, updated_at",
        )
        .bind(amount)
        .bind(user_id)
        .fetch_one(&self.pool)
        .await
        .map_err(Into::into)?;

        Ok(UserGamificationProfile {
            user_id: row.get::<uuid::Uuid>("user_id"),
            total_xp: row.get::<i64>("total_xp"),
            karma: row.get::<i64>("karma"),
            current_level: row.get::<i32>("current_level"),
            streak_days: row.get::<i32>("streak_days"),
            last_activity_at: row.get::<DateTime<Utc>>("last_activity_at"),
            last_login_at: row.get::<DateTime<Utc>>("last_login_at"),
            updated_at: row.get::<DateTime<Utc>>("updated_at"),
        })
    }

    async fn update_streak(
        &self,
        user_id: Uuid,
        streak_days: i32,
        last_activity: DateTime<Utc>,
    ) -> anyhow::Result<()> {
        sqlx::query(
            "UPDATE users SET streak_days = $1, last_activity_at = $2, updated_at = NOW() WHERE id = $3",
        )
        .bind(streak_days)
        .bind(last_activity)
        .bind(user_id)
        .execute(&self.pool)
        .await
        .map_err(Into::into)?;
        Ok(())
    }

    async fn update_last_login(&self, user_id: Uuid, login_at: DateTime<Utc>) -> anyhow::Result<()> {
        sqlx::query(
            "UPDATE users SET last_login_at = $1, updated_at = NOW() WHERE id = $2",
        )
        .bind(login_at)
        .bind(user_id)
        .execute(&self.pool)
        .await
        .map_err(Into::into)?;
        Ok(())
    }
}

// Implement AchievementRepository using sqlx::query()
impl crate::repository::AchievementRepository for SqlxGamificationStore {
    async fn get(&self, id: i32) -> anyhow::Result<Option<crate::domain::Achievement>> {
        let row = sqlx::query(
            "SELECT id, slug, name, description, icon_url, is_secret,
                   trigger_type, trigger_value, tier_config, xp_reward, sort_order
               FROM achievements
               WHERE id = $1",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(Into::into)?;

        Ok(row.map(|row| crate::domain::Achievement {
            id: row.get::<i32>("id"),
            slug: row.get::<String>("slug"),
            name: row.get::<String>("name"),
            description: row.get::<String>("description"),
            icon_url: row.get::<String>("icon_url"),
            is_secret: row.get::<bool>("is_secret"),
            trigger_type: row.get::<String>("trigger_type"),
            trigger_value: row.get::<String>("trigger_value"),
            tier_config: row.get::<String>("tier_config"),
            xp_reward: row.get::<i32>("xp_reward"),
            sort_order: row.get::<i32>("sort_order"),
        }))
    }

    async fn get_all(&self) -> anyhow::Result<Vec<crate::domain::Achievement>> {
        let rows = sqlx::query(
            "SELECT id, slug, name, description, icon_url, is_secret,
                   trigger_type, trigger_value, tier_config, xp_reward, sort_order
               FROM achievements
               ORDER BY sort_order",
        )
        .fetch(&self.pool)
        .await
        .map_err(Into::into)?;

        Ok(rows
            .into_iter()
            .map(|row| crate::domain::Achievement {
                id: row.get::<i32>("id"),
                slug: row.get::<String>("slug"),
                name: row.get::<String>("name"),
                description: row.get::<String>("description"),
                icon_url: row.get::<String>("icon_url"),
                is_secret: row.get::<bool>("is_secret"),
                trigger_type: row.get::<String>("trigger_type"),
                trigger_value: row.get::<String>("trigger_value"),
                tier_config: row.get::<String>("tier_config"),
                xp_reward: row.get::<i32>("xp_reward"),
                sort_order: row.get::<i32>("sort_order"),
            })
            .collect())
    }

    async fn insert(&self, slug: &str, name: &str, description: &str, icon_url: &str, is_secret: bool, trigger_type: &str, trigger_value: &str, tier_config: &str, xp_reward: i32, sort_order: i32) -> anyhow::Result<crate::domain::Achievement> {
        let row = sqlx::query(
            "INSERT INTO achievements (slug, name, description, icon_url, is_secret,
                trigger_type, trigger_value, tier_config, xp_reward, sort_order)
               VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
               RETURNING id, slug, name, description, icon_url, is_secret,
                   trigger_type, trigger_value, tier_config, xp_reward, sort_order",
        )
        .bind(slug)
        .bind(name)
        .bind(description)
        .bind(icon_url)
        .bind(is_secret)
        .bind(trigger_type)
        .bind(trigger_value)
        .bind(tier_config)
        .bind(xp_reward)
        .bind(sort_order)
        .fetch_one(&self.pool)
        .await
        .map_err(Into::into)?;

        Ok(crate::domain::Achievement {
            id: row.get::<i32>("id"),
            slug: row.get::<String>("slug"),
            name: row.get::<String>("name"),
            description: row.get::<String>("description"),
            icon_url: row.get::<String>("icon_url"),
            is_secret: row.get::<bool>("is_secret"),
            trigger_type: row.get::<String>("trigger_type"),
            trigger_value: row.get::<String>("trigger_value"),
            tier_config: row.get::<String>("tier_config"),
            xp_reward: row.get::<i32>("xp_reward"),
            sort_order: row.get::<i32>("sort_order"),
        })
    }
}

// Implement GamificationConfigRepository using sqlx::query()
impl crate::repository::GamificationConfigRepository for SqlxGamificationStore {
    async fn get(&self) -> anyhow::Result<Option<crate::domain::GamificationConfig>> {
        let row = sqlx::query(
            "SELECT id, config_name, config_value, config_type, updated_at
                 FROM gamification_config
                 LIMIT 1",
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(Into::into)?;

        Ok(row.map(|row| crate::domain::GamificationConfig {
            id: row.get::<i32>("id"),
            config_name: row.get::<String>("config_name"),
            config_value: row.get::<String>("config_value"),
            config_type: row.get::<String>("config_type"),
            updated_at: row.get::<DateTime<Utc>>("updated_at"),
        }))
    }

    async fn update(&self, config_name: &str, config_value: &str) -> anyhow::Result<()> {
        sqlx::query(
            "UPDATE gamification_config SET config_value = $1, updated_at = NOW() WHERE config_name = $2",
        )
        .bind(config_value)
        .bind(config_name)
        .execute(&self.pool)
        .await
        .map_err(Into::into)?;
        Ok(())
    }
}

// Implement GamificationRankRepository using sqlx::query()
impl crate::repository::GamificationRankRepository for SqlxGamificationStore {
    async fn get(&self, tier: i32) -> anyhow::Result<Option<crate::domain::GamificationRank>> {
        let row = sqlx::query(
            "SELECT id, name, min_level, max_level, icon, color, sort_order
                 FROM gamification_ranks
                 WHERE id = $1",
        )
        .bind(tier)
        .fetch_optional(&self.pool)
        .await
        .map_err(Into::into)?;

        Ok(row.map(|row| crate::domain::GamificationRank {
            id: row.get::<i32>("id"),
            name: row.get::<String>("name"),
            min_level: row.get::<i32>("min_level"),
            max_level: row.get::<i32>("max_level"),
            icon: row.get::<String>("icon"),
            color: row.get::<String>("color"),
            sort_order: row.get::<i32>("sort_order"),
        }))
    }

    async fn get_all(&self) -> anyhow::Result<Vec<crate::domain::GamificationRank>> {
        let rows = sqlx::query(
            "SELECT id, name, min_level, max_level, icon, color, sort_order
                 FROM gamification_ranks
                 ORDER BY sort_order",
        )
        .fetch(&self.pool)
        .await
        .map_err(Into::into)?;

        Ok(rows
            .into_iter()
            .map(|row| crate::domain::GamificationRank {
                id: row.get::<i32>("id"),
                name: row.get::<String>("name"),
                min_level: row.get::<i32>("min_level"),
                max_level: row.get::<i32>("max_level"),
                icon: row.get::<String>("icon"),
                color: row.get::<String>("color"),
                sort_order: row.get::<i32>("sort_order"),
            })
            .collect())
    }

    async fn insert(&self, name: &str, min_level: i32, max_level: i32, icon: &str, color: &str, sort_order: i32) -> anyhow::Result<crate::domain::GamificationRank> {
        let row = sqlx::query(
            "INSERT INTO gamification_ranks (name, min_level, max_level, icon, color, sort_order)
               VALUES ($1, $2, $3, $4, $5, $6)
               RETURNING id, name, min_level, max_level, icon, color, sort_order",
        )
        .bind(name)
        .bind(min_level)
        .bind(max_level)
        .bind(icon)
        .bind(color)
        .bind(sort_order)
        .fetch_one(&self.pool)
        .await
        .map_err(Into::into)?;

        Ok(crate::domain::GamificationRank {
            id: row.get::<i32>("id"),
            name: row.get::<String>("name"),
            min_level: row.get::<i32>("min_level"),
            max_level: row.get::<i32>("max_level"),
            icon: row.get::<String>("icon"),
            color: row.get::<String>("color"),
            sort_order: row.get::<i32>("sort_order"),
        })
    }
}

// Implement SpecialRankRepository using sqlx::query()
impl crate::repository::SpecialRankRepository for SqlxGamificationStore {
    async fn get(&self, id: i32) -> anyhow::Result<Option<crate::domain::SpecialRank>> {
        let row = sqlx::query(
            "SELECT id, name, description, icon, color, sort_order
                 FROM special_ranks
                 WHERE id = $1",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(Into::into)?;

        Ok(row.map(|row| crate::domain::SpecialRank {
            id: row.get::<i32>("id"),
            name: row.get::<String>("name"),
            description: row.get::<String>("description"),
            icon: row.get::<String>("icon"),
            color: row.get::<String>("color"),
            sort_order: row.get::<i32>("sort_order"),
        }))
    }

    async fn get_all(&self) -> anyhow::Result<Vec<crate::domain::SpecialRank>> {
        let rows = sqlx::query(
            "SELECT id, name, description, icon, color, sort_order
                 FROM special_ranks
                 ORDER BY sort_order",
        )
        .fetch(&self.pool)
        .await
        .map_err(Into::into)?;

        Ok(rows
            .into_iter()
            .map(|row| crate::domain::SpecialRank {
                id: row.get::<i32>("id"),
                name: row.get::<String>("name"),
                description: row.get::<String>("description"),
                icon: row.get::<String>("icon"),
                color: row.get::<String>("color"),
                sort_order: row.get::<i32>("sort_order"),
            })
            .collect())
    }

    async fn insert(&self, name: &str, description: &str, icon: &str, color: &str, sort_order: i32, trigger_type: &str, trigger_value: &str, tier_config: &str, xp_reward: i32, sort_order2: i32) -> anyhow::Result<crate::domain::SpecialRank> {
        let row = sqlx::query(
            "INSERT INTO special_ranks (name, description, icon, color, sort_order,
                trigger_type, trigger_value, tier_config, xp_reward, sort_order)
               VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
               RETURNING id, name, description, icon, color, sort_order",
        )
        .bind(name)
        .bind(description)
        .bind(icon)
        .bind(color)
        .bind(sort_order)
        .bind(trigger_type)
        .bind(trigger_value)
        .bind(tier_config)
        .bind(xp_reward)
        .bind(sort_order2)
        .fetch_one(&self.pool)
        .await
        .map_err(Into::into)?;

        Ok(crate::domain::SpecialRank {
            id: row.get::<i32>("id"),
            name: row.get::<String>("name"),
            description: row.get::<String>("description"),
            icon: row.get::<String>("icon"),
            color: row.get::<String>("color"),
            sort_order: row.get::<i32>("sort_order"),
        })
    }
}

// Implement UserAchievementRepository using sqlx::query()
impl crate::repository::UserAchievementRepository for SqlxGamificationStore {
    async fn get(&self, user_id: Uuid, achievement_id: i32) -> anyhow::Result<Option<crate::domain::UserAchievement>> {
        let row = sqlx::query(
            "SELECT user_id, achievement_id, current_tier as \"current_tier: _\", granted_by, granted_at
                 FROM user_achievements
                 WHERE user_id = $1 AND achievement_id = $2",
        )
        .bind(user_id)
        .bind(achievement_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(Into::into)?;

        Ok(row.map(|row| crate::domain::UserAchievement {
            user_id: row.get::<uuid::Uuid>("user_id"),
            achievement_id: row.get::<i32>("achievement_id"),
            current_tier: row.get::<i32>("current_tier"),
            granted_by: row.get::<uuid::Uuid>("granted_by"),
            granted_at: row.get::<DateTime<Utc>>("granted_at"),
        }))
    }

    async fn grant(&self, user_id: Uuid, achievement_id: i32, granted_by: Uuid) -> anyhow::Result<crate::domain::UserAchievement> {
        let row = sqlx::query(
            "INSERT INTO user_achievements (user_id, achievement_id, granted_by, granted_at)
               VALUES ($1, $2, $3, NOW())
               RETURNING user_id, achievement_id, current_tier as \"current_tier: _\", granted_by, granted_at",
        )
        .bind(user_id)
        .bind(achievement_id)
        .bind(granted_by)
        .fetch_one(&self.pool)
        .await
        .map_err(Into::into)?;

        Ok(crate::domain::UserAchievement {
            user_id: row.get::<uuid::Uuid>("user_id"),
            achievement_id: row.get::<i32>("achievement_id"),
            current_tier: row.get::<i32>("current_tier"),
            granted_by: row.get::<uuid::Uuid>("granted_by"),
            granted_at: row.get::<DateTime<Utc>>("granted_at"),
        })
    }

    async fn update_progress(&self, user_id: Uuid, achievement_id: i32, progress: i32) -> anyhow::Result<()> {
        sqlx::query(
            "UPDATE user_achievements SET current_tier = $1 WHERE user_id = $2 AND achievement_id = $3",
        )
        .bind(progress)
        .bind(user_id)
        .bind(achievement_id)
        .execute(&self.pool)
        .await
        .map_err(Into::into)?;
        Ok(())
    }
}

// Implement UserBoosterRepository using sqlx::query()
impl crate::repository::UserBoosterRepository for SqlxGamificationStore {
    async fn get(&self, user_id: Uuid, booster_id: i32) -> anyhow::Result<Option<crate::domain::UserBooster>> {
        let row = sqlx::query(
            "SELECT user_id, modifier_id, activated_at, expires_at, uses_remaining
                 FROM user_boosters
                 WHERE user_id = $1 AND modifier_id = $2",
        )
        .bind(user_id)
        .bind(booster_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(Into::into)?;

        Ok(row.map(|row| crate::domain::UserBooster {
            user_id: row.get::<uuid::Uuid>("user_id"),
            modifier_id: row.get::<i32>("modifier_id"),
            activated_at: row.get::<DateTime<Utc>>("activated_at"),
            expires_at: row.get::<DateTime<Utc>>("expires_at"),
            uses_remaining: row.get::<i32>("uses_remaining"),
        }))
    }

    async fn activate(&self, user_id: Uuid, modifier_id: i32) -> anyhow::Result<crate::domain::UserBooster> {
        let row = sqlx::query(
            "INSERT INTO user_boosters (user_id, modifier_id, activated_at, expires_at, uses_remaining)
               VALUES ($1, $2, NOW(), NOW() + interval '1 day', 3)
               RETURNING user_id, modifier_id, activated_at, expires_at, uses_remaining",
        )
        .bind(user_id)
        .bind(modifier_id)
        .fetch_one(&self.pool)
        .await
        .map_err(Into::into)?;

        Ok(crate::domain::UserBooster {
            user_id: row.get::<uuid::Uuid>("user_id"),
            modifier_id: row.get::<i32>("modifier_id"),
            activated_at: row.get::<DateTime<Utc>>("activated_at"),
            expires_at: row.get::<DateTime<Utc>>("expires_at"),
            uses_remaining: row.get::<i32>("uses_remaining"),
        })
    }

    async fn decrement_uses(&self, user_id: Uuid, modifier_id: i32) -> anyhow::Result<()> {
        sqlx::query(
            "UPDATE user_boosters SET uses_remaining = uses_remaining - 1 WHERE user_id = $1 AND modifier_id = $2 AND uses_remaining > 0",
        )
        .bind(user_id)
        .bind(modifier_id)
        .execute(&self.pool)
        .await
        .map_err(Into::into)?;
        Ok(())
    }

    async fn expire(&self) -> anyhow::Result<()> {
        sqlx::query(
            "DELETE FROM user_boosters WHERE expires_at < NOW()",
        )
        .execute(&self.pool)
        .await
        .map_err(Into::into)?;
        Ok(())
    }
}

// Implement XpModifierRepository using sqlx::query()
impl crate::repository::XpModifierRepository for SqlxGamificationStore {
    async fn get(&self, id: i32) -> anyhow::Result<Option<crate::domain::XpModifier>> {
        let row = sqlx::query(
            "SELECT id, name, multiplier, target_type as \"target_type: _\", activity_types, starts_at, ends_at, max_uses
                 FROM xp_modifiers
                 WHERE id = $1",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(Into::into)?;

        Ok(row.map(|row| crate::domain::XpModifier {
            id: row.get::<i32>("id"),
            name: row.get::<String>("name"),
            multiplier: row.get::<f64>("multiplier"),
            target_type: row.get::<String>("target_type"),
            activity_types: row.get::<String>("activity_types"),
            starts_at: row.get::<DateTime<Utc>>("starts_at"),
            ends_at: row.get::<DateTime<Utc>>("ends_at"),
            max_uses: row.get::<i32>("max_uses"),
        }))
    }

    async fn get_all(&self) -> anyhow::Result<Vec<crate::domain::XpModifier>> {
        let rows = sqlx::query(
            "SELECT id, name, multiplier, target_type as \"target_type: _\", activity_types, starts_at, ends_at, max_uses
                 FROM xp_modifiers",
        )
        .fetch(&self.pool)
        .await
        .map_err(Into::into)?;

        Ok(rows
            .into_iter()
            .map(|row| crate::domain::XpModifier {
                id: row.get::<i32>("id"),
                name: row.get::<String>("name"),
                multiplier: row.get::<f64>("multiplier"),
                target_type: row.get::<String>("target_type"),
                activity_types: row.get::<String>("activity_types"),
                starts_at: row.get::<DateTime<Utc>>("starts_at"),
                ends_at: row.get::<DateTime<Utc>>("ends_at"),
                max_uses: row.get::<i32>("max_uses"),
            })
            .collect())
    }

    async fn insert(&self, name: &str, multiplier: f64, target_type: &str, activity_types: &str, starts_at: &str, ends_at: &str, max_uses: i32) -> anyhow::Result<crate::domain::XpModifier> {
        let row = sqlx::query(
            "INSERT INTO xp_modifiers (name, multiplier, target_type, activity_types,
                starts_at, ends_at, max_uses)
               VALUES ($1, $2, $3, $4, $5, $6, $7)
               RETURNING id, name, multiplier, target_type, activity_types,
                   starts_at, ends_at, max_uses",
        )
        .bind(name)
        .bind(multiplier)
        .bind(target_type)
        .bind(activity_types)
        .bind(starts_at)
        .bind(ends_at)
        .bind(max_uses)
        .fetch_one(&self.pool)
        .await
        .map_err(Into::into)?;

        Ok(crate::domain::XpModifier {
            id: row.get::<i32>("id"),
            name: row.get::<String>("name"),
            multiplier: row.get::<f64>("multiplier"),
            target_type: row.get::<String>("target_type"),
            activity_types: row.get::<String>("activity_types"),
            starts_at: row.get::<DateTime<Utc>>("starts_at"),
            ends_at: row.get::<DateTime<Utc>>("ends_at"),
            max_uses: row.get::<i32>("max_uses"),
        })
    }
}

// Implement XpTransactionRepository using sqlx::query()
impl crate::repository::XpTransactionRepository for SqlxGamificationStore {
    async fn insert(&self, user_id: Uuid, amount: i64, source_type: &str, activity_type: &str, reference_id: Option<uuid::Uuid>, reason: &str, created_by: Uuid, multiplier_applied: Option<f64>, created_at: DateTime<Utc>) -> anyhow::Result<crate::domain::XpTransaction> {
        let row = sqlx::query(
            "INSERT INTO xp_transactions (user_id, amount, source_type, activity_type,
                reference_id, reason, created_by, multiplier_applied, created_at)
               VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
               RETURNING id, user_id, amount, source_type as \"source_type: _\", activity_type, reference_id, reason, created_by, multiplier_applied, created_at",
        )
        .bind(user_id)
        .bind(amount)
        .bind(source_type)
        .bind(activity_type)
        .bind(reference_id)
        .bind(reason)
        .bind(created_by)
        .bind(multiplier_applied)
        .bind(created_at)
        .fetch_one(&self.pool)
        .await
        .map_err(Into::into)?;

        Ok(crate::domain::XpTransaction {
            id: row.get::<i32>("id"),
            user_id: row.get::<uuid::Uuid>("user_id"),
            amount: row.get::<i64>("amount"),
            source_type: row.get::<String>("source_type"),
            activity_type: row.get::<String>("activity_type"),
            reference_id: row.get::<Option<uuid::Uuid>>("reference_id"),
            reason: row.get::<String>("reason"),
            created_by: row.get::<uuid::Uuid>("created_by"),
            multiplier_applied: row.get::<Option<f64>>("multiplier_applied"),
            created_at: row.get::<DateTime<Utc>>("created_at"),
        })
    }

    async fn list_by_user(&self, user_id: Uuid) -> anyhow::Result<Vec<crate::domain::XpTransaction>> {
        let rows = sqlx::query(
            "SELECT id, user_id, amount, source_type as \"source_type: _\", activity_type, reference_id, reason, created_by, multiplier_applied, created_at
                 FROM xp_transactions
                 WHERE user_id = $1
                 ORDER BY created_at DESC",
        )
        .bind(user_id)
        .fetch(&self.pool)
        .await
        .map_err(Into::into)?;

        Ok(rows
            .into_iter()
            .map(|row| crate::domain::XpTransaction {
                id: row.get::<i32>("id"),
                user_id: row.get::<uuid::Uuid>("user_id"),
                amount: row.get::<i64>("amount"),
                source_type: row.get::<String>("source_type"),
                activity_type: row.get::<String>("activity_type"),
                reference_id: row.get::<Option<uuid::Uuid>>("reference_id"),
                reason: row.get::<String>("reason"),
                created_by: row.get::<uuid::Uuid>("created_by"),
                multiplier_applied: row.get::<Option<f64>>("multiplier_applied"),
                created_at: row.get::<DateTime<Utc>>("created_at"),
            })
            .collect())
    }

    async fn get_total_xp(&self, user_id: Uuid) -> anyhow::Result<i64> {
        let row = sqlx::query(
            "SELECT COALESCE(SUM(amount), 0) FROM xp_transactions WHERE user_id = $1",
        )
        .bind(user_id)
        .fetch_one(&self.pool)
        .await
        .map_err(Into::into)?;

        Ok(row.get::<i64>("coalesce"))
    }
}

