//! Core gamification engine - processes events, calculates XP, handles achievements, levels, streaks.

use crate::domain::{
    Achievement, AchievementTier, ActivityResult, GamificationConfig, GamificationRank,
    SpecialRank, UnlockedAchievement, UserAchievement, UserBooster, UserGamificationProfile,
    XpModifier, XpSourceType, XpTransaction,
};
use crate::events::GamificationEvent;
use crate::repository::sqlx_store::SqlxGamificationStore;
use crate::repository::{
    AchievementRepository, GamificationConfigRepository, GamificationRankRepository,
    SpecialRankRepository, UserAchievementRepository, UserBoosterRepository,
    UserGamificationProfileRepository, XpModifierRepository, XpTransactionRepository,
};
use anyhow::{anyhow, Result};
use bigdecimal::BigDecimal;
use chrono::{DateTime, Utc};
use std::str::FromStr;
use std::sync::Arc;
use tracing::{debug, info, warn};
use uuid::Uuid;

/// Main gamification engine trait for external use
#[async_trait::async_trait]
pub trait GamificationEngine: Send + Sync {
    /// Process a domain event and apply gamification effects
    async fn process_event(&self, event: GamificationEvent) -> Result<ActivityResult>;

    /// Manually grant XP (admin action)
    async fn grant_xp(
        &self,
        user_id: Uuid,
        amount: i64,
        reason: String,
        admin_id: Uuid,
    ) -> Result<ActivityResult>;

    /// Manually grant karma (admin action)
    async fn grant_karma(
        &self,
        user_id: Uuid,
        amount: i64,
        reason: String,
        admin_id: Uuid,
    ) -> Result<ActivityResult>;

    /// Get user's current ranks and XP info for display
    async fn get_user_ranks(&self, user_id: Uuid) -> Result<UserRanksDisplay>;

    /// Get gamification configuration
    async fn get_config(&self) -> Result<GamificationConfig>;

    /// Update gamification configuration (admin)
    async fn update_config(&self, config: GamificationConfig) -> Result<()>;

    /// Recalculate user's XP from transactions (audit/recovery)
    async fn recalculate_user_xp(&self, user_id: Uuid) -> Result<UserGamificationProfile>;
}

/// Display struct for user ranks (combines gamification + special)
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct UserRanksDisplay {
    pub gamification_rank: Option<GamificationRank>,
    pub special_ranks: Vec<SpecialRank>,
    pub level: i32,
    pub total_xp: i64,
    pub xp_to_next_level: i64,
}

/// Concrete engine implementation using SQLx store
pub struct GamificationEngineImpl {
    store: Arc<SqlxGamificationStore>,
    event_publisher: Arc<dyn crate::events::EventPublisher>,
    config_cache: std::sync::RwLock<Option<GamificationConfig>>,
}

impl GamificationEngineImpl {
    pub fn new(
        store: Arc<SqlxGamificationStore>,
        event_publisher: Arc<dyn crate::events::EventPublisher>,
    ) -> Self {
        Self {
            store,
            event_publisher,
            config_cache: std::sync::RwLock::new(None),
        }
    }

    async fn config(&self) -> Result<GamificationConfig> {
        // Check cache first
        if let Some(cfg) = self.config_cache.read().unwrap().as_ref() {
            return Ok(cfg.clone());
        }
        let cfg = crate::repository::GamificationConfigRepository::get(&*self.store).await?;
        *self.config_cache.write().unwrap() = Some(cfg.clone());
        Ok(cfg)
    }

    fn invalidate_config_cache(&self) {
        *self.config_cache.write().unwrap() = None;
    }

    async fn get_or_create_profile(&self, user_id: Uuid) -> Result<UserGamificationProfile> {
        if let Some(profile) =
            crate::repository::UserGamificationProfileRepository::get(&*self.store, user_id).await?
        {
            Ok(profile)
        } else {
            let profile = UserGamificationProfile {
                user_id,
                total_xp: 0,
                karma: 0,
                current_level: 1,
                streak_days: 0,
                last_activity_at: None,
                last_login_at: None,
                updated_at: Utc::now(),
            };
            crate::repository::UserGamificationProfileRepository::upsert(&*self.store, &profile)
                .await?;
            Ok(profile)
        }
    }

    async fn calculate_multiplier(
        &self,
        user_id: Uuid,
        activity_type: crate::domain::ActivityType,
        at: DateTime<Utc>,
    ) -> Result<f64> {
        let mut multiplier = 1.0;

        // Global modifiers
        let global_modifiers =
            crate::repository::XpModifierRepository::get_active(&*self.store, at).await?;
        for modifier in global_modifiers {
            if modifier.target_type == crate::domain::ModifierTargetType::Global {
                if let Some(types) = &modifier.activity_types {
                    if types.contains(&activity_type) || types.is_empty() {
                        multiplier *= modifier.multiplier_as_f64();
                    }
                } else {
                    multiplier *= modifier.multiplier_as_f64();
                }
            }
        }

        // User-specific boosters (consumables)
        let user_boosters =
            crate::repository::UserBoosterRepository::get_active(&*self.store, user_id, at).await?;
        for booster in user_boosters {
            if let Some(modifier) = crate::repository::XpModifierRepository::get_by_id(
                &*self.store,
                booster.modifier_id,
            )
            .await?
            {
                if let Some(types) = &modifier.activity_types {
                    if types.contains(&activity_type) || types.is_empty() {
                        multiplier *= modifier.multiplier_as_f64();
                    }
                } else {
                    multiplier *= modifier.multiplier_as_f64();
                }
            }
        }

        Ok(multiplier.min(10.0_f64))
    }

    async fn record_transaction(
        &self,
        user_id: Uuid,
        amount: i64,
        source_type: XpSourceType,
        activity_type: Option<crate::domain::ActivityType>,
        reference_id: Option<Uuid>,
        reason: String,
        created_by: Option<Uuid>,
        multiplier: f64,
    ) -> Result<()> {
        let tx = XpTransaction {
            id: Uuid::new_v4(),
            user_id,
            amount,
            source_type,
            activity_type,
            reference_id,
            reason,
            created_by,
            multiplier_applied: BigDecimal::from_str(&multiplier.to_string())
                .unwrap_or_else(|_| BigDecimal::from(1)),
            created_at: Utc::now(),
        };
        self.store.insert(&tx).await
    }

    async fn process_xp_gain(
        &self,
        user_id: Uuid,
        base_xp: i64,
        source_type: XpSourceType,
        activity_type: Option<crate::domain::ActivityType>,
        reference_id: Option<Uuid>,
        reason: String,
        created_by: Option<Uuid>,
        multiplier: f64,
    ) -> Result<ActivityResult> {
        let final_xp = (base_xp as f64 * multiplier).round() as i64;

        // Record transaction
        self.record_transaction(
            user_id,
            final_xp,
            source_type,
            activity_type,
            reference_id,
            reason,
            created_by,
            multiplier,
        )
        .await?;

        // Update user profile
        let mut profile = self.store.add_xp(user_id, final_xp).await?;

        // Check level up
        let config = self.config().await?;
        let old_level = profile.current_level;
        let new_level = config.level_from_xp(profile.total_xp);
        let mut level_up = None;

        if new_level > old_level {
            self.store.set_level(user_id, new_level).await?;
            level_up = Some(new_level);

            self.event_publisher
                .publish(GamificationEvent::LevelUp {
                    user_id,
                    old_level,
                    new_level,
                    timestamp: Utc::now(),
                })
                .await?;
        }

        // Check achievements
        let new_achievements = self.check_achievements(user_id, &profile).await?;

        Ok(ActivityResult {
            xp_gained: final_xp,
            level_up,
            new_achievements,
            streak_updated: false,
        })
    }

    async fn process_karma_gain(
        &self,
        user_id: Uuid,
        base_karma: i64,
        source_type: XpSourceType,
        activity_type: Option<crate::domain::ActivityType>,
        reference_id: Option<Uuid>,
        reason: String,
        created_by: Option<Uuid>,
        multiplier: f64,
    ) -> Result<ActivityResult> {
        let final_karma = (base_karma as f64 * multiplier).round() as i64;

        // Record transaction
        self.record_transaction(
            user_id,
            final_karma,
            source_type,
            activity_type,
            reference_id,
            reason,
            created_by,
            multiplier,
        )
        .await?;

        // Update user profile - add karma (no level up from karma alone)
        let _profile = self.store.add_karma(user_id, final_karma).await?;

        Ok(ActivityResult {
            xp_gained: 0,
            level_up: None,
            new_achievements: vec![],
            streak_updated: false,
        })
    }

    async fn check_achievements(
        &self,
        user_id: Uuid,
        _profile: &UserGamificationProfile,
    ) -> Result<Vec<UnlockedAchievement>> {
        let achievements = crate::repository::AchievementRepository::get_all(&*self.store).await?;
        let mut unlocked = Vec::new();

        for achievement in achievements {
            let progress = self.get_trigger_progress(user_id, &achievement).await?;
            let user_achievement = crate::repository::UserAchievementRepository::get_progress(
                &*self.store,
                user_id,
                achievement.id,
            )
            .await?;

            let current_tier = user_achievement
                .map(|ua| ua.current_tier)
                .unwrap_or(AchievementTier::None);

            for tier in [
                AchievementTier::Bronze,
                AchievementTier::Silver,
                AchievementTier::Gold,
            ] {
                if current_tier >= tier {
                    continue;
                }

                let threshold = self.get_tier_threshold(&achievement, tier);
                if progress >= threshold {
                    let tier_xp = achievement.xp_reward * tier as i64;
                    crate::repository::UserAchievementRepository::unlock_tier(
                        &*self.store,
                        user_id,
                        achievement.id,
                        tier,
                        Utc::now(),
                    )
                    .await?;

                    self.record_transaction(
                        user_id,
                        tier_xp,
                        XpSourceType::Achievement,
                        None,
                        Some(achievement.id),
                        format!(
                            "Logro desbloqueado: {} ({})",
                            achievement.name,
                            tier_label(tier)
                        ),
                        None,
                        1.0,
                    )
                    .await?;

                    unlocked.push(UnlockedAchievement {
                        achievement_id: achievement.id,
                        achievement_name: achievement.name.clone(),
                        tier,
                        xp_reward: tier_xp,
                    });

                    self.event_publisher
                        .publish(GamificationEvent::AchievementUnlocked {
                            user_id,
                            achievement_id: achievement.id,
                            tier: tier as u8,
                            xp_reward: tier_xp,
                            timestamp: Utc::now(),
                        })
                        .await?;
                }
            }
        }

        Ok(unlocked)
    }

    /// Get current progress value for an achievement trigger
    /// This is a placeholder - the forum service should provide actual counts via a callback
    async fn get_trigger_progress(
        &self,
        _user_id: Uuid,
        _achievement: &Achievement,
    ) -> Result<i64> {
        // TODO: This needs to query the forum service for actual counts
        // For now, return 0 - achievements will only unlock via manual admin assignment
        // or when the forum service integrates the trigger callbacks
        Ok(0)
    }

    fn get_tier_threshold(&self, achievement: &Achievement, tier: AchievementTier) -> i64 {
        let base = achievement.trigger_value;
        match tier {
            AchievementTier::Bronze => base,
            AchievementTier::Silver => base * 10,
            AchievementTier::Gold => base * 100,
            AchievementTier::None => 0,
        }
    }

    async fn update_streak(&self, user_id: Uuid) -> Result<bool> {
        let mut profile = self.get_or_create_profile(user_id).await?;
        let now = Utc::now();
        let mut streak_updated = false;

        if let Some(last_login) = profile.last_login_at {
            let days_diff = (now.date_naive() - last_login.date_naive()).num_days();
            if days_diff == 1 {
                profile.streak_days += 1;
                streak_updated = true;
            } else if days_diff > 1 {
                profile.streak_days = 1;
                streak_updated = true;
            }
        } else {
            profile.streak_days = 1;
            streak_updated = true;
        }

        profile.last_login_at = Some(now);
        profile.last_activity_at = Some(now);
        self.store
            .update_streak(user_id, profile.streak_days, now)
            .await?;
        self.store.update_last_login(user_id, now).await?;

        let config = self.config().await?;
        if profile.streak_days > 1 {
            let bonus = (profile.streak_days as u64 * config.streak_bonus_per_day as u64)
                .min(config.max_streak_bonus as u64) as i64;
            if bonus > 0 {
                self.record_transaction(
                    user_id,
                    bonus,
                    XpSourceType::Activity,
                    Some(crate::domain::ActivityType::DailyLogin),
                    None,
                    format!("Bonus por racha de {} días", profile.streak_days),
                    None,
                    1.0,
                )
                .await?;
                self.store.add_xp(user_id, bonus).await?;
            }
        }

        Ok(streak_updated)
    }
}

#[async_trait::async_trait]
impl GamificationEngine for GamificationEngineImpl {
    async fn process_event(&self, event: GamificationEvent) -> Result<ActivityResult> {
        let config = self.config().await?;
        let now = Utc::now();

        match event {
            GamificationEvent::UserRegistered { user_id, .. } => {
                if config.xp.register.enabled {
                    return self
                        .process_xp_gain(
                            user_id,
                            config.xp.register.base_xp,
                            XpSourceType::Activity,
                            Some(crate::domain::ActivityType::Register),
                            None,
                            "Registro de cuenta".into(),
                            None,
                            1.0,
                        )
                        .await;
                }
            }

            GamificationEvent::ProfileCompleted { user_id, .. } => {
                if config.xp.complete_profile.enabled {
                    return self
                        .process_xp_gain(
                            user_id,
                            config.xp.complete_profile.base_xp,
                            XpSourceType::Activity,
                            Some(crate::domain::ActivityType::CompleteProfile),
                            None,
                            "Perfil completado".into(),
                            None,
                            1.0,
                        )
                        .await;
                }
            }

            GamificationEvent::UserLoggedIn { user_id, .. } => {
                self.update_streak(user_id).await?;
                if config.xp.daily_login.enabled {
                    return self
                        .process_xp_gain(
                            user_id,
                            config.xp.daily_login.base_xp,
                            XpSourceType::Activity,
                            Some(crate::domain::ActivityType::DailyLogin),
                            None,
                            "Inicio de sesión diario".into(),
                            None,
                            1.0,
                        )
                        .await;
                }
            }

            GamificationEvent::ThreadCreated {
                user_id,
                thread_id,
                character_count,
                ..
            } => {
                if config.xp.create_thread.enabled {
                    if let Some(min) = config.xp.create_thread.min_chars {
                        if character_count < min {
                            return Ok(ActivityResult {
                                xp_gained: 0,
                                level_up: None,
                                new_achievements: vec![],
                                streak_updated: false,
                            });
                        }
                    }
                    let multiplier = self
                        .calculate_multiplier(
                            user_id,
                            crate::domain::ActivityType::CreateThread,
                            now,
                        )
                        .await?;
                    return self
                        .process_xp_gain(
                            user_id,
                            config.xp.create_thread.base_xp,
                            XpSourceType::Activity,
                            Some(crate::domain::ActivityType::CreateThread),
                            Some(thread_id),
                            "Hilo creado".into(),
                            None,
                            multiplier,
                        )
                        .await;
                }
            }

            GamificationEvent::ReplyCreated {
                user_id,
                post_id,
                thread_id: _,
                character_count,
                ..
            } => {
                if config.xp.reply.enabled {
                    if let Some(min) = config.xp.reply.min_chars {
                        if character_count < min {
                            return Ok(ActivityResult {
                                xp_gained: 0,
                                level_up: None,
                                new_achievements: vec![],
                                streak_updated: false,
                            });
                        }
                    }
                    let multiplier = self
                        .calculate_multiplier(user_id, crate::domain::ActivityType::Reply, now)
                        .await?;
                    return self
                        .process_xp_gain(
                            user_id,
                            config.xp.reply.base_xp,
                            XpSourceType::Activity,
                            Some(crate::domain::ActivityType::Reply),
                            Some(post_id),
                            "Respuesta publicada".into(),
                            None,
                            multiplier,
                        )
                        .await;
                }
            }

            GamificationEvent::LikeReceived {
                user_id,
                reference_id,
                reference_type,
                ..
            } => {
                if config.xp.receive_like.enabled {
                    let multiplier = self
                        .calculate_multiplier(
                            user_id,
                            crate::domain::ActivityType::ReceiveLike,
                            now,
                        )
                        .await?;
                    let ref_label = match reference_type {
                        crate::events::LikeReferenceType::Post => "mensaje",
                        crate::events::LikeReferenceType::Thread => "hilo",
                    };
                    return self
                        .process_xp_gain(
                            user_id,
                            config.xp.receive_like.base_xp,
                            XpSourceType::Activity,
                            Some(crate::domain::ActivityType::ReceiveLike),
                            Some(reference_id),
                            format!("Me gusta recibido en {}", ref_label).into(),
                            None,
                            multiplier,
                        )
                        .await;
                }
            }

            GamificationEvent::SolutionMarked {
                user_id, post_id, ..
            } => {
                if config.xp.mark_solution.enabled {
                    let multiplier = self
                        .calculate_multiplier(
                            user_id,
                            crate::domain::ActivityType::MarkSolution,
                            now,
                        )
                        .await?;
                    return self
                        .process_xp_gain(
                            user_id,
                            config.xp.mark_solution.base_xp,
                            XpSourceType::Activity,
                            Some(crate::domain::ActivityType::MarkSolution),
                            Some(post_id),
                            "Respuesta marcada como solución".into(),
                            None,
                            multiplier,
                        )
                        .await;
                }
            }

            GamificationEvent::AdminXpGranted {
                user_id,
                amount,
                reason,
                admin_id,
                ..
            } => {
                let multiplier = self
                    .calculate_multiplier(user_id, crate::domain::ActivityType::Reply, now)
                    .await?;
                return self
                    .process_xp_gain(
                        user_id,
                        amount,
                        XpSourceType::AdminGrant,
                        None,
                        None,
                        reason,
                        Some(admin_id),
                        multiplier,
                    )
                    .await;
            }

            GamificationEvent::AdminKarmaGranted {
                user_id,
                amount,
                reason,
                admin_id,
                ..
            } => {
                let multiplier = self
                    .calculate_multiplier(user_id, crate::domain::ActivityType::Reply, now)
                    .await?;
                return self
                    .process_karma_gain(
                        user_id,
                        amount,
                        XpSourceType::Karma,
                        None,
                        None,
                        reason,
                        Some(admin_id),
                        multiplier,
                    )
                    .await;
            }

            GamificationEvent::AchievementUnlocked { .. } | GamificationEvent::LevelUp { .. } => {
                // Engine-internal events, not processed again
            }
        }

        Ok(ActivityResult {
            xp_gained: 0,
            level_up: None,
            new_achievements: vec![],
            streak_updated: false,
        })
    }

    async fn grant_xp(
        &self,
        user_id: Uuid,
        amount: i64,
        reason: String,
        admin_id: Uuid,
    ) -> Result<ActivityResult> {
        let multiplier = self
            .calculate_multiplier(user_id, crate::domain::ActivityType::Reply, Utc::now())
            .await?;
        self.process_xp_gain(
            user_id,
            amount,
            XpSourceType::AdminGrant,
            None,
            None,
            reason,
            Some(admin_id),
            multiplier,
        )
        .await
    }

    async fn grant_karma(
        &self,
        user_id: Uuid,
        amount: i64,
        reason: String,
        admin_id: Uuid,
    ) -> Result<ActivityResult> {
        let multiplier = self
            .calculate_multiplier(user_id, crate::domain::ActivityType::Reply, Utc::now())
            .await?;
        self.process_karma_gain(
            user_id,
            amount,
            XpSourceType::Karma,
            None,
            None,
            reason,
            Some(admin_id),
            multiplier,
        )
        .await
    }

    async fn get_user_ranks(&self, user_id: Uuid) -> Result<UserRanksDisplay> {
        let profile = self.get_or_create_profile(user_id).await?;
        let config = self.config().await?;

        let gamification_rank = self.store.get_for_level(profile.current_level).await?;
        let special_ranks = self.store.get_user_ranks(user_id).await?;
        let level = profile.current_level;
        let total_xp = profile.total_xp;
        let xp_to_next = config.xp_to_next_level(total_xp);

        Ok(UserRanksDisplay {
            gamification_rank,
            special_ranks,
            level,
            total_xp,
            xp_to_next_level: xp_to_next,
        })
    }

    async fn get_config(&self) -> Result<GamificationConfig> {
        self.config().await
    }

    async fn update_config(&self, config: GamificationConfig) -> Result<()> {
        crate::repository::GamificationConfigRepository::update(&*self.store, &config).await?;
        self.invalidate_config_cache();
        Ok(())
    }

    async fn recalculate_user_xp(&self, user_id: Uuid) -> Result<UserGamificationProfile> {
        let total = self.store.get_total_xp(user_id).await?;
        let config = self.config().await?;
        let level = config.level_from_xp(total);

        let profile = UserGamificationProfile {
            user_id,
            total_xp: total,
            karma: 0,
            current_level: level,
            streak_days: 0,
            last_activity_at: None,
            last_login_at: None,
            updated_at: Utc::now(),
        };
        self.store.upsert(&profile).await?;
        Ok(profile)
    }
}

/// Helper to get tier label in Spanish
fn tier_label(tier: AchievementTier) -> &'static str {
    match tier {
        AchievementTier::Bronze => "Bronce",
        AchievementTier::Silver => "Plata",
        AchievementTier::Gold => "Oro",
        AchievementTier::None => "Ninguno",
    }
}
