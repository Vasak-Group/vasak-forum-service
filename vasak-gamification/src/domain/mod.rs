//! Domain models for the gamification module.
//! These are pure data types with no external dependencies.

use bigdecimal::BigDecimal;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::Type;
use uuid::Uuid;

/// Source of an XP transaction - determines audit trail and display
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[sqlx(type_name = "TEXT", rename_all = "snake_case")]
#[serde(rename_all = "snake_case")]
pub enum XpSourceType {
    /// Normal activity (post, reply, like, etc.)
    Activity,
    /// Achievement unlocked (including tier upgrades)
    Achievement,
    /// Global or targeted event multiplier
    BonusEvent,
    /// Manual admin grant/penalty
    AdminGrant,
    /// Karma received from community interactions
    Karma,
}

impl XpSourceType {
    pub fn to_str(&self) -> &'static str {
        match self {
            Self::Activity => "activity",
            Self::Achievement => "achievement",
            Self::BonusEvent => "bonus_event",
            Self::AdminGrant => "admin_grant",
            Self::Karma => "karma",
        }
    }
}

/// Type of activity that generates XP
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[sqlx(type_name = "TEXT", rename_all = "snake_case")]
#[serde(rename_all = "snake_case")]
pub enum ActivityType {
    Register,
    CompleteProfile,
    DailyLogin,
    CreateThread,
    Reply,
    ReceiveLike,
    MarkSolution,
    UnlockAchievement,
    ReceiveKarma,
}

impl ActivityType {
    pub fn to_str(&self) -> &'static str {
        match self {
            Self::Register => "register",
            Self::CompleteProfile => "complete_profile",
            Self::DailyLogin => "daily_login",
            Self::CreateThread => "create_thread",
            Self::Reply => "reply",
            Self::ReceiveLike => "receive_like",
            Self::MarkSolution => "mark_solution",
            Self::UnlockAchievement => "unlock_achievement",
            Self::ReceiveKarma => "receive_karma",
        }
    }
}

/// Tier of an achievement (Bronze=1, Silver=2, Gold=3)
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, Type)]
#[sqlx(type_name = "INT4")]
#[serde(rename_all = "lowercase")]
pub enum AchievementTier {
    None = 0,
    Bronze = 1,
    Silver = 2,
    Gold = 3,
}

impl AchievementTier {
    pub fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(Self::None),
            1 => Some(Self::Bronze),
            2 => Some(Self::Silver),
            3 => Some(Self::Gold),
            _ => None,
        }
    }
}

/// Trigger type for automatic achievement unlocking
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[sqlx(type_name = "TEXT", rename_all = "snake_case")]
#[serde(rename_all = "snake_case")]
pub enum TriggerType {
    /// Total posts created by user
    PostsCount,
    /// Total threads created by user
    ThreadsCount,
    /// Total likes received on user's content
    LikesReceived,
    /// Days since registration
    DaysRegistered,
    /// Current streak days
    StreakDays,
    /// Total XP earned
    TotalXp,
    /// Solutions marked
    SolutionsCount,
    /// Custom SQL/count (for complex triggers)
    Custom,
}

impl TriggerType {
    pub fn to_str(&self) -> &'static str {
        match self {
            Self::PostsCount => "posts_count",
            Self::ThreadsCount => "threads_count",
            Self::LikesReceived => "likes_received",
            Self::DaysRegistered => "days_registered",
            Self::StreakDays => "streak_days",
            Self::TotalXp => "total_xp",
            Self::SolutionsCount => "solutions_count",
            Self::Custom => "custom",
        }
    }
}

/// Target type for XP modifiers/boosters
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[sqlx(type_name = "TEXT", rename_all = "snake_case")]
#[serde(rename_all = "snake_case")]
pub enum ModifierTargetType {
    /// Applies to everyone
    Global,
    /// Applies to users with specific role
    Role,
    /// Applies to specific user
    User,
}

impl ModifierTargetType {
    pub fn to_str(&self) -> &'static str {
        match self {
            Self::Global => "global",
            Self::Role => "role",
            Self::User => "user",
        }
    }
}

/// An immutable XP transaction record (ledger entry)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct XpTransaction {
    pub id: Uuid,
    pub user_id: Uuid,
    pub amount: i64,
    pub source_type: XpSourceType,
    pub activity_type: Option<ActivityType>,
    pub reference_id: Option<Uuid>,
    pub reason: String,
    pub created_by: Option<Uuid>,       // None = system, Some = admin_id
    pub multiplier_applied: BigDecimal, // 1.0, 1.5, 2.0, etc.
    pub created_at: DateTime<Utc>,
}

impl XpTransaction {
    pub fn multiplier_as_f64(&self) -> f64 {
        self.multiplier_applied.to_string().parse().unwrap_or(1.0)
    }
}

/// User's gamification profile (cached in users table)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserGamificationProfile {
    pub user_id: Uuid,
    pub total_xp: i64,
    pub karma: i64,
    pub current_level: i32,
    pub streak_days: i32,
    pub last_activity_at: Option<DateTime<Utc>>,
    pub last_login_at: Option<DateTime<Utc>>,
    pub updated_at: DateTime<Utc>,
}

/// Gamification rank definition (level thresholds with visual identity)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GamificationRank {
    pub id: Uuid,
    pub name: String,
    pub min_level: i32,
    pub max_level: Option<i32>, // None = infinite
    pub icon: Option<String>,   // Icon name or URL
    pub color: Option<String>,  // Hex color
    pub sort_order: i32,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Achievement definition with tiered progression
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Achievement {
    pub id: Uuid,
    pub slug: String,
    pub name: String,
    pub description: String,
    pub icon_url: Option<String>,
    pub is_secret: bool,
    pub trigger_type: TriggerType,
    pub trigger_value: i64, // Base threshold for Bronze
    /// Tier thresholds: { "bronze": 1, "silver": 10, "gold": 100 }
    /// Each tier gives xp_reward * tier_multiplier
    pub tier_config: serde_json::Value,
    pub xp_reward: i64, // Base XP for Bronze tier
    pub sort_order: i32,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// User's progress on an achievement (per tier)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserAchievement {
    pub user_id: Uuid,
    pub achievement_id: Uuid,
    pub current_tier: AchievementTier,
    pub progress: i64, // Current value toward next tier
    pub bronze_unlocked_at: Option<DateTime<Utc>>,
    pub silver_unlocked_at: Option<DateTime<Utc>>,
    pub gold_unlocked_at: Option<DateTime<Utc>>,
    pub updated_at: DateTime<Utc>,
}

/// XP Modifier / Booster definition (events, consumables)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct XpModifier {
    pub id: Uuid,
    pub name: String,
    pub multiplier: BigDecimal, // 1.5, 2.0, etc.
    pub target_type: ModifierTargetType,
    pub target_id: Option<Uuid>, // role_id or user_id when not global
    pub activity_types: Option<Vec<ActivityType>>, // None = all activities
    pub starts_at: DateTime<Utc>,
    pub ends_at: Option<DateTime<Utc>>, // None = permanent until deleted
    pub is_consumable: bool,            // If true, user must activate it (booster)
    pub max_uses: Option<i32>,          // For consumables: max activations per user
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl XpModifier {
    pub fn multiplier_as_f64(&self) -> f64 {
        self.multiplier.to_string().parse().unwrap_or(1.0)
    }
}

/// User's active booster (consumable modifier)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserBooster {
    pub user_id: Uuid,
    pub modifier_id: Uuid,
    pub activated_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
    pub uses_remaining: i32,
}

/// Configuration for XP sources and anti-spam limits
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct XpConfig {
    pub register: XpActionConfig,
    pub complete_profile: XpActionConfig,
    pub daily_login: XpActionConfig,
    pub create_thread: XpActionConfig,
    pub reply: XpActionConfig,
    pub receive_like: XpActionConfig,
    pub mark_solution: XpActionConfig,
    pub unlock_achievement: XpActionConfig,
}

// Configuration for a single XP-granting action
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct XpActionConfig {
    pub base_xp: i64,
    pub daily_limit: Option<u32>,      // None = unlimited
    pub cooldown_seconds: Option<u32>, // None = no cooldown
    pub min_chars: Option<u32>,        // For thread/reply: minimum characters
    pub enabled: bool,
    /// Karma amount granted (positive or negative)
    pub karma: i64, // 0 = no karma, positive = good karma, negative = bad karma
}

impl Default for XpConfig {
    fn default() -> Self {
        Self {
            register: XpActionConfig {
                base_xp: 50,
                daily_limit: Some(1),
                cooldown_seconds: None,
                min_chars: None,
                enabled: true,
                karma: 0,
            },
            complete_profile: XpActionConfig {
                base_xp: 50,
                daily_limit: Some(1),
                cooldown_seconds: None,
                min_chars: None,
                enabled: true,
                karma: 0,
            },
            daily_login: XpActionConfig {
                base_xp: 10,
                daily_limit: Some(1),
                cooldown_seconds: None,
                min_chars: None,
                enabled: true,
                karma: 0,
            },
            create_thread: XpActionConfig {
                base_xp: 25,
                daily_limit: Some(3),
                cooldown_seconds: None,
                min_chars: Some(150),
                enabled: true,
                karma: 0,
            },
            reply: XpActionConfig {
                base_xp: 10,
                daily_limit: Some(10),
                cooldown_seconds: Some(60),
                min_chars: None,
                enabled: true,
                karma: 1, // Positive karma for quality replies
            },
            receive_like: XpActionConfig {
                base_xp: 5,
                daily_limit: None,
                cooldown_seconds: None,
                min_chars: None,
                enabled: true,
                karma: 0,
            },
            mark_solution: XpActionConfig {
                base_xp: 50,
                daily_limit: None,
                cooldown_seconds: None,
                min_chars: None,
                enabled: true,
                karma: 0,
            },
            unlock_achievement: XpActionConfig {
                base_xp: 50,
                daily_limit: None,
                cooldown_seconds: None,
                min_chars: None,
                enabled: true,
                karma: 0,
            },
        }
    }
}

/// Level progression curve configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LevelCurveConfig {
    /// Base XP per level (first 10 levels)
    pub base_xp_per_level: i32,
    /// XP increase per block of 10 levels
    pub block_size: i32,
    pub xp_increase_per_block: i32,
}

impl Default for LevelCurveConfig {
    fn default() -> Self {
        Self {
            base_xp_per_level: 100,
            block_size: 10,
            xp_increase_per_block: 100,
        }
    }
}

/// Complete gamification configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GamificationConfig {
    pub xp: XpConfig,
    pub levels: LevelCurveConfig,
    pub max_streak_bonus: i32,     // Cap on streak bonus XP
    pub streak_bonus_per_day: i32, // Additional XP per streak day
}

impl Default for GamificationConfig {
    fn default() -> Self {
        Self {
            xp: XpConfig::default(),
            levels: LevelCurveConfig::default(),
            max_streak_bonus: 100,
            streak_bonus_per_day: 5,
        }
    }
}

/// Result of processing an activity
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActivityResult {
    pub xp_gained: i64,
    pub level_up: Option<i32>, // New level if leveled up
    pub new_achievements: Vec<UnlockedAchievement>,
    pub streak_updated: bool,
}

/// An achievement tier that was just unlocked
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UnlockedAchievement {
    pub achievement_id: Uuid,
    pub achievement_name: String,
    pub tier: AchievementTier,
    pub xp_reward: i64,
}

/// Combined rank info for display
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserRanksDisplay {
    pub gamification_rank: Option<GamificationRank>,
    pub special_ranks: Vec<SpecialRank>,
    pub level: u32,
    pub total_xp: i64,
    pub xp_to_next_level: i64,
}

/// Special rank (manual/awarded, coexists with gamification rank)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpecialRank {
    pub id: Uuid,
    pub name: String,
    pub description: Option<String>,
    pub icon: Option<String>,
    pub color: Option<String>,
    pub sort_order: i32,
}

impl GamificationConfig {
    /// Calculate XP needed for a specific level
    pub fn xp_for_level(&self, level: i32) -> u64 {
        if level <= 1 {
            return 0;
        }
        let mut total = 0u64;
        for l in 1..level {
            let block = (l - 1) / self.levels.block_size;
            let xp_per_level =
                self.levels.base_xp_per_level + block * self.levels.xp_increase_per_block;
            total += xp_per_level as u64;
        }
        total
    }

    /// Calculate current level from total XP
    pub fn level_from_xp(&self, total_xp: i64) -> i32 {
        if total_xp <= 0 {
            return 1;
        }
        let mut level = 1i32;
        let mut remaining = total_xp as u64;
        loop {
            let needed = self.xp_for_level(level + 1) - self.xp_for_level(level);
            if remaining < needed {
                break;
            }
            remaining -= needed;
            level += 1;
            if level > 10000 {
                // Safety cap
                break;
            }
        }
        level
    }

    /// XP needed to reach next level from current XP
    pub fn xp_to_next_level(&self, total_xp: i64) -> i64 {
        let current_level = self.level_from_xp(total_xp);
        let needed = self.xp_for_level(current_level + 1) as i64 - total_xp;
        needed.max(0)
    }
}
