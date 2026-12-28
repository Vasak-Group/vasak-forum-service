//! Repository traits for the gamification module.
//! These define the data access interface - implementations can use SQLx, mock, etc.

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::domain::{
    Achievement, ActivityResult, GamificationConfig, GamificationRank, SpecialRank,
    UnlockedAchievement, UserAchievement, UserBooster, UserGamificationProfile, XpModifier,
    XpTransaction,
};

/// Repository for user gamification profile (cached in users table)
#[async_trait]
pub trait UserGamificationProfileRepository: Send + Sync {
    async fn get(&self, user_id: Uuid) -> anyhow::Result<Option<UserGamificationProfile>>;
    async fn upsert(&self, profile: &UserGamificationProfile) -> anyhow::Result<()>;
    async fn add_xp(&self, user_id: Uuid, amount: i64) -> anyhow::Result<UserGamificationProfile>;
    async fn set_level(&self, user_id: Uuid, level: i32) -> anyhow::Result<()>;
    async fn add_karma(&self, user_id: Uuid, amount: i64) -> anyhow::Result<UserGamificationProfile>;
    async fn update_streak(
        &self,
        user_id: Uuid,
        streak_days: i32,
        last_activity: DateTime<Utc>,
    ) -> anyhow::Result<()>;
    async fn update_last_login(&self, user_id: Uuid, login_at: DateTime<Utc>)
        -> anyhow::Result<()>;
}

/// Repository for immutable XP transaction ledger
#[async_trait]
pub trait XpTransactionRepository: Send + Sync {
    async fn insert(&self, tx: &XpTransaction) -> anyhow::Result<()>;
    async fn insert_batch(&self, txs: &[XpTransaction]) -> anyhow::Result<()>;
    async fn get_by_user(
        &self,
        user_id: Uuid,
        limit: i64,
        offset: i64,
    ) -> anyhow::Result<Vec<XpTransaction>>;
    async fn get_total_xp(&self, user_id: Uuid) -> anyhow::Result<i64>;
    async fn get_by_admin(
        &self,
        admin_id: Uuid,
        limit: i64,
        offset: i64,
    ) -> anyhow::Result<Vec<XpTransaction>>;
    async fn get_by_source(
        &self,
        source_type: crate::domain::XpSourceType,
        limit: i64,
        offset: i64,
    ) -> anyhow::Result<Vec<XpTransaction>>;
}

/// Repository for achievements
#[async_trait]
pub trait AchievementRepository: Send + Sync {
    async fn get_all(&self) -> anyhow::Result<Vec<Achievement>>;
    async fn get_by_id(&self, id: Uuid) -> anyhow::Result<Option<Achievement>>;
    async fn get_by_slug(&self, slug: &str) -> anyhow::Result<Option<Achievement>>;
    async fn create(&self, achievement: &Achievement) -> anyhow::Result<()>;
    async fn update(&self, achievement: &Achievement) -> anyhow::Result<()>;
    async fn delete(&self, id: Uuid) -> anyhow::Result<()>;
    async fn get_visible(&self) -> anyhow::Result<Vec<Achievement>>; // Non-secret for public listing
}

/// Repository for user achievement progress
#[async_trait]
pub trait UserAchievementRepository: Send + Sync {
    async fn get_user_progress(&self, user_id: Uuid) -> anyhow::Result<Vec<UserAchievement>>;
    async fn get_progress(
        &self,
        user_id: Uuid,
        achievement_id: Uuid,
    ) -> anyhow::Result<Option<UserAchievement>>;
    async fn upsert_progress(&self, progress: &UserAchievement) -> anyhow::Result<()>;
    async fn unlock_tier(
        &self,
        user_id: Uuid,
        achievement_id: Uuid,
        tier: crate::domain::AchievementTier,
        unlocked_at: DateTime<Utc>,
    ) -> anyhow::Result<()>;
}

/// Repository for XP modifiers/boosters
#[async_trait]
pub trait XpModifierRepository: Send + Sync {
    async fn get_all(&self) -> anyhow::Result<Vec<XpModifier>>;
    async fn get_active(&self, at: DateTime<Utc>) -> anyhow::Result<Vec<XpModifier>>;
    async fn get_active_for_user(
        &self,
        user_id: Uuid,
        at: DateTime<Utc>,
    ) -> anyhow::Result<Vec<XpModifier>>;
    async fn get_by_id(&self, id: Uuid) -> anyhow::Result<Option<XpModifier>>;
    async fn create(&self, modifier: &XpModifier) -> anyhow::Result<()>;
    async fn update(&self, modifier: &XpModifier) -> anyhow::Result<()>;
    async fn delete(&self, id: Uuid) -> anyhow::Result<()>;
}

/// Repository for user boosters (activated consumables)
#[async_trait]
pub trait UserBoosterRepository: Send + Sync {
    async fn get_active(
        &self,
        user_id: Uuid,
        at: DateTime<Utc>,
    ) -> anyhow::Result<Vec<UserBooster>>;
    async fn activate(&self, booster: &UserBooster) -> anyhow::Result<()>;
    async fn consume_use(&self, user_id: Uuid, modifier_id: Uuid) -> anyhow::Result<()>;
    async fn cleanup_expired(&self, at: DateTime<Utc>) -> anyhow::Result<u64>;
}

/// Repository for gamification ranks
#[async_trait]
pub trait GamificationRankRepository: Send + Sync {
    async fn get_all(&self) -> anyhow::Result<Vec<GamificationRank>>;
    async fn get_by_id(&self, id: Uuid) -> anyhow::Result<Option<GamificationRank>>;
    async fn get_for_level(&self, level: i32) -> anyhow::Result<Option<GamificationRank>>;
    async fn create(&self, rank: &GamificationRank) -> anyhow::Result<()>;
    async fn update(&self, rank: &GamificationRank) -> anyhow::Result<()>;
    async fn delete(&self, id: Uuid) -> anyhow::Result<()>;
}

/// Repository for special ranks
#[async_trait]
pub trait SpecialRankRepository: Send + Sync {
    async fn get_all(&self) -> anyhow::Result<Vec<SpecialRank>>;
    async fn get_by_id(&self, id: Uuid) -> anyhow::Result<Option<SpecialRank>>;
    async fn create(&self, rank: &SpecialRank) -> anyhow::Result<()>;
    async fn update(&self, rank: &SpecialRank) -> anyhow::Result<()>;
    async fn delete(&self, id: Uuid) -> anyhow::Result<()>;
    async fn assign_to_user(
        &self,
        user_id: Uuid,
        rank_id: Uuid,
        granted_by: Uuid,
    ) -> anyhow::Result<()>;
    async fn remove_from_user(&self, user_id: Uuid, rank_id: Uuid) -> anyhow::Result<()>;
    async fn get_user_ranks(&self, user_id: Uuid) -> anyhow::Result<Vec<SpecialRank>>;
}

/// Configuration repository
#[async_trait]
pub trait GamificationConfigRepository: Send + Sync {
    async fn get(&self) -> anyhow::Result<GamificationConfig>;
    async fn update(&self, config: &GamificationConfig) -> anyhow::Result<()>;
}

/// Combined repository bundle for dependency injection
pub struct Repositories {
    pub profile: Box<dyn UserGamificationProfileRepository>,
    pub transactions: Box<dyn XpTransactionRepository>,
    pub achievements: Box<dyn AchievementRepository>,
    pub user_achievements: Box<dyn UserAchievementRepository>,
    pub modifiers: Box<dyn XpModifierRepository>,
    pub boosters: Box<dyn UserBoosterRepository>,
    pub gamification_ranks: Box<dyn GamificationRankRepository>,
    pub special_ranks: Box<dyn SpecialRankRepository>,
    pub config: Box<dyn GamificationConfigRepository>,
}

/// SQLx implementation of all repository traits
pub mod sqlx_store;
