//! Service layer for the authentication module.

pub mod auth;
pub mod user;

pub use auth::AuthService;
pub use user::{UserService, authorize_admin_change};