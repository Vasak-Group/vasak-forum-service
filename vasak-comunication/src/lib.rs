//! Communication module for VasakOS Forum.
//! Handles private messaging between users.
//!
//! This module provides:
//! - Conversation management (create, list, participants)
//! - Message sending and tracking
//! - Mute/unmute functionality for conversation participants
//!
//! # Modules
//!
//! - `domain`: Data models and types
//! - `error`: Error types for PM operations
//
//! ## Re-exported Types
//!
//! The following types are available for use:
//! - `Conversation`: Represents a conversation between users
//! - `Message`: A message within a conversation
//! - `ConversationParticipant`: A participant in a conversation
//! - `MessageType`: The type of message (Regular or System)
//!
//! # Design
//!
//! This crate is designed to be modular and can be extracted independently
//! in the future. It currently provides the domain types for the PM system,
//! with the database operations implemented in the main service.

pub mod domain;
pub mod error;

pub use self::domain::{Conversation, Message, ConversationParticipant, MessageType};
pub use self::error::CommunicationError;
