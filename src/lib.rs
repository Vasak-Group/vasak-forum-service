//! Vasak Forum Service Library
//! This crate provides the core functionality for the Vasak Forum Service.

#![allow(dead_code)]
#![allow(clippy::too_many_arguments)]

pub mod application;
pub mod config;
pub mod domain;
pub mod infrastructure;
pub mod presentation;

// Re-export commonly used types
pub use domain::models::*;
