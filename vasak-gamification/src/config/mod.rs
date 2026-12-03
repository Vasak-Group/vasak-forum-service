//! Configuration loading for the gamification module.

use crate::domain::GamificationConfig;
use anyhow::Result;
use config::{Config, Environment, File};
use std::path::Path;

/// Load gamification configuration from files and environment
pub fn load_config(config_dir: Option<&Path>) -> Result<GamificationConfig> {
    let mut builder = Config::builder();

    // Default config
    builder = builder.add_source(File::from_str(
        DEFAULT_GAMIFICATION_TOML,
        config::FileFormat::Toml,
    ));

    // External config directory (for production overrides)
    if let Some(dir) = config_dir {
        let gamification_file = dir.join("gamification.toml");
        if gamification_file.exists() {
            builder = builder.add_source(File::from(gamification_file));
        }
    }

    // Environment variables with APP_GAMIFICATION__ prefix
    builder = builder.add_source(
        Environment::with_prefix("APP_GAMIFICATION")
            .separator("__")
            .try_parsing(true),
    );

    let config = builder.build()?;
    Ok(config.try_deserialize()?)
}

/// Default gamification configuration as TOML string
pub const DEFAULT_GAMIFICATION_TOML: &str = r#"
max_streak_bonus = 100
streak_bonus_per_day = 5

[xp]
register = { base_xp = 50, daily_limit = 1, enabled = true }
complete_profile = { base_xp = 50, daily_limit = 1, enabled = true }
daily_login = { base_xp = 10, daily_limit = 1, enabled = true }
create_thread = { base_xp = 25, daily_limit = 3, cooldown_seconds = 0, min_chars = 150, enabled = true }
reply = { base_xp = 10, daily_limit = 10, cooldown_seconds = 60, enabled = true }
receive_like = { base_xp = 5, daily_limit = 0, enabled = true }
mark_solution = { base_xp = 50, daily_limit = 0, enabled = true }
unlock_achievement = { base_xp = 50, daily_limit = 0, enabled = true }

[levels]
base_xp_per_level = 100
block_size = 10
xp_increase_per_block = 100
"#;

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;

    #[test]
    fn test_load_default_config() {
        let config = load_config(None).expect("Failed to load default config");
        assert_eq!(config.xp.register.base_xp, 50);
        assert_eq!(config.xp.create_thread.base_xp, 25);
        assert_eq!(config.levels.base_xp_per_level, 100);
    }

    #[test]
    fn test_load_from_file() {
        let dir = tempdir().unwrap();
        let config_path = dir.path().join("gamification.toml");
        fs::write(
            &config_path,
            r#"
[xp]
register = { base_xp = 100, daily_limit = 1, enabled = true }
"#,
        )
        .unwrap();

        let config = load_config(Some(dir.path())).expect("Failed to load config from file");
        assert_eq!(config.xp.register.base_xp, 100); // Overridden
        assert_eq!(config.xp.create_thread.base_xp, 25); // From defaults
    }
}
