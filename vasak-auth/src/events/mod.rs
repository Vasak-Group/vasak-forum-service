//! Events for the authentication module.

use crate::domain::UserRole;
use anyhow::Result;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use vasak_gamification::GamificationEvent;

/// Event publisher trait - implemented by the service that wants to receive events
#[async_trait::async_trait]
pub trait EventPublisher: Send + Sync {
    async fn publish(&self, event: GamificationEvent) -> Result<()>;
}

/// No-op event publisher for when no consumer is configured
pub struct NoopEventPublisher;

#[async_trait::async_trait]
impl EventPublisher for NoopEventPublisher {
    async fn publish(&self, _event: GamificationEvent) -> Result<()> {
        Ok(())
    }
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
    async fn publish(&self, event: GamificationEvent) -> Result<()> {
        self.sender
            .send(event)
            .map_err(|e| anyhow::anyhow!("Event bus closed: {}", e))
    }
}

/// User service events (for internal use or other consumers)
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum UserServiceEvent {
    UserCreated {
        user_id: Uuid,
        email: String,
        username: String,
        role: UserRole,
        timestamp: DateTime<Utc>,
    },
    UserLoggedIn {
        user_id: Uuid,
        timestamp: DateTime<Utc>,
    },
    UserUpdated {
        user_id: Uuid,
        changes: serde_json::Value,
        timestamp: DateTime<Utc>,
    },
    UserDeactivated {
        user_id: Uuid,
        timestamp: DateTime<Utc>,
    },
}
