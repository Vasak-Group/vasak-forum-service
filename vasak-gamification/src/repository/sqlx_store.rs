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
