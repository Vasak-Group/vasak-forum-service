//! Vasak Gamification - Steam-style gamification module for VasakOS
//!
//! This crate provides a fully decoupled gamification system with:
//! - XP and curved level progression
//! - Tiered achievements (Bronze/Silver/Gold)
//! - Event multipliers and consumable boosters
//! - Daily streaks with bonuses
//! - Immutable XP transaction ledger for auditability
//! - Special ranks (manual awards) coexisting with gamification ranks

pub mod config;
pub mod domain;
pub mod engine;
pub mod events;
pub mod repository;

// Re-export core types for downstream crates
pub use crate::events::GamificationEvent;

/// Prelude for convenient imports
pub mod prelude {
    pub use crate::config::load_config;
    pub use crate::domain::*;
    pub use crate::engine::{GamificationEngine, GamificationEngineImpl, UserRanksDisplay};
    pub use crate::events::{
        EventPublisher, GamificationEvent, InMemoryEventBus, NoopEventPublisher,
    };
    pub use crate::repository::*;
}
