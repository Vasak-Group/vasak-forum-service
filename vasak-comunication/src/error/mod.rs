//! Error types for the communication module.

use uuid::Uuid;

use thiserror::Error;

#[derive(Debug, Error)]
pub enum CommunicationError {
    #[error("Conversation not found: {0}")]
    ConversationNotFound(Uuid),
    #[error("Message not found: {0}")]
    MessageNotFound(Uuid),
    #[error("Participant not found: {0}")]
    ParticipantNotFound(Uuid),
    #[error("Permission denied: {0}")]
    PermissionDenied(String),
    #[error("Database error: {0}")]
    DatabaseError(#[from] anyhow::Error),
    #[error("Validation error: {0}")]
    ValidationError(String),
}
