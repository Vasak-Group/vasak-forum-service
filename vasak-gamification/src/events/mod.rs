//! Domain events for the gamification module.
//! These are emitted by the forum service and consumed by the gamification engine.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Core domain events that the gamification engine listens to
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum GamificationEvent {
    /// User registered
    UserRegistered {
        user_id: Uuid,
        timestamp: DateTime<Utc>,
    },
    /// User completed their profile
    ProfileCompleted {
        user_id: Uuid,
        timestamp: DateTime<Utc>,
    },
    /// User logged in (daily)
    UserLoggedIn {
        user_id: Uuid,
        timestamp: DateTime<Utc>,
    },
    /// User created a thread
    ThreadCreated {
        user_id: Uuid,
        thread_id: Uuid,
        character_count: u32,
        timestamp: DateTime<Utc>,
    },
    /// User replied to a thread
    ReplyCreated {
        user_id: Uuid,
        post_id: Uuid,
        thread_id: Uuid,
        character_count: u32,
        timestamp: DateTime<Utc>,
    },
    /// User received a like/vote on their content
    LikeReceived {
        user_id: Uuid,
        reference_id: Uuid, // post_id or thread_id
        reference_type: LikeReferenceType,
        timestamp: DateTime<Utc>,
    },
    /// User's reply was marked as solution
    SolutionMarked {
        user_id: Uuid,
        post_id: Uuid,
        thread_id: Uuid,
        marked_by: Uuid, // OP or moderator
        timestamp: DateTime<Utc>,
    },
    /// Admin manually granted/penalized XP
    AdminXpGranted {
        user_id: Uuid,
        amount: i64,
        reason: String,
        admin_id: Uuid,
        timestamp: DateTime<Utc>,
    },
    /// Admin manually granted/penalized karma
    AdminKarmaGranted {
        user_id: Uuid,
        amount: i64,
        reason: String,
        admin_id: Uuid,
        timestamp: DateTime<Utc>,
    },
    /// Achievement was unlocked (emitted by engine, can trigger notifications)
    AchievementUnlocked {
        user_id: Uuid,
        achievement_id: Uuid,
        tier: u8, // 1=Bronze, 2=Silver, 3=Gold
        xp_reward: i64,
        timestamp: DateTime<Utc>,
    },
    /// User leveled up
    LevelUp {
        user_id: Uuid,
        old_level: i32,
        new_level: i32,
        timestamp: DateTime<Utc>,
    },
}

/// Type of content that received a like
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LikeReferenceType {
    Post,
    Thread,
}

/// Event bus trait for publishing events
/// The forum service implements this to emit events
#[async_trait::async_trait]
pub trait EventPublisher: Send + Sync {
    async fn publish(&self, event: GamificationEvent) -> anyhow::Result<()>;
    async fn publish_batch(&self, events: Vec<GamificationEvent>) -> anyhow::Result<()>;
}

/// In-memory event bus for testing or simple deployments
pub struct InMemoryEventBus {
    sender: tokio::sync::mpsc::UnboundedSender<GamificationEvent>,
}

impl InMemoryEventBus {
    pub fn new() -> (
        Self,
        tokio::sync::mpsc::UnboundedReceiver<GamificationEvent>,
    ) {
        let (sender, receiver) = tokio::sync::mpsc::unbounded_channel();
        (Self { sender }, receiver)
    }
}

#[async_trait::async_trait]
impl EventPublisher for InMemoryEventBus {
    async fn publish(&self, event: GamificationEvent) -> anyhow::Result<()> {
        self.sender
            .send(event)
            .map_err(|e| anyhow::anyhow!("Event bus closed: {}", e))
    }

    async fn publish_batch(&self, events: Vec<GamificationEvent>) -> anyhow::Result<()> {
        for event in events {
            self.sender
                .send(event)
                .map_err(|e| anyhow::anyhow!("Event bus closed: {}", e))?;
        }
        Ok(())
    }
}

/// No-op event publisher for when gamification is disabled
pub struct NoopEventPublisher;

#[async_trait::async_trait]
impl EventPublisher for NoopEventPublisher {
    async fn publish(&self, _event: GamificationEvent) -> anyhow::Result<()> {
        Ok(())
    }

    async fn publish_batch(&self, _events: Vec<GamificationEvent>) -> anyhow::Result<()> {
        Ok(())
    }
}
