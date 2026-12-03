//! Vasak Auth - Authentication and User Management for VasakOS
//!
//! This crate provides a shared authentication library with:
//! - User registration, login, JWT tokens
//! - Password hashing with Argon2
//! - Role-based access control (User, Moderator, Admin)
//! - User profiles and admin management
//! - Event publishing for gamification integration

pub mod config;
pub mod domain;
pub mod events;
pub mod repo;
pub mod service;

/// Prelude for convenient imports
pub mod prelude {
    pub use crate::config::load_auth_config;
    pub use crate::domain::*;
    pub use crate::events::{
        EventPublisher, InMemoryEventBus, NoopEventPublisher, UserServiceEvent,
    };
    pub use crate::repo::{AuthRepository, SqlxAuthStore, UserRepository};
    pub use crate::service::{authorize_admin_change, AuthService, UserService};
}
