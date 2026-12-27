use crate::constants;
use config::builder::DefaultState;
use config::{Config, ConfigBuilder, ConfigError, Environment, File};
use poise::serenity_prelude::{ChannelId, GuildId, MessageId};
use serde::{Deserialize, Deserializer};
use std::env;
use std::path::Path;
use calendar3::yup_oauth2::ServiceAccountKey;
use tracing::Level;
use url::Url;

pub trait DeserializeWith: Sized {
    fn deserialize_with<'de, D>(de: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>;
}

impl DeserializeWith for Level {
    fn deserialize_with<'de, D>(de: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let s = String::deserialize(de)?;

        match s.as_ref() {
            "Error" => Ok(Self::ERROR),
            "Warn" => Ok(Self::WARN),
            "Info" => Ok(Self::INFO),
            "Debug" => Ok(Self::DEBUG),
            "Trace" => Ok(Self::TRACE),
            _ => Err(serde::de::Error::custom(
                "error trying to deserialize log level",
            )),
        }
    }
}

#[derive(Debug, Deserialize, Clone)]
#[allow(unused)]
#[cfg(feature = "census")]
pub struct CensusConfig {
    pub realtime_base_url: Url,
    pub census_base_url: Url,
    pub lithafalcon_base_url: Url,
    pub service_id: String,
}

#[derive(Debug, Deserialize, Clone)]
#[allow(unused)]
pub struct DatabaseConfig {
    pub connection_string: String,
}

#[derive(Debug, Deserialize, Clone)]
#[allow(unused)]
pub struct AppConfig {
    #[serde(deserialize_with = "Level::deserialize_with")]
    pub log_level: Level,
}

#[derive(Debug, Deserialize, Clone)]
#[allow(unused, clippy::struct_field_names)]
pub struct DiscordCalendarConfig {
    pub google_calendar_id: String,
    pub channel_id: ChannelId,
    pub guild_id: GuildId,
    pub message_id: Option<MessageId>,
    pub should_update_discord_events: bool,
    pub window_to_show_days: u8,
}

#[derive(Debug, Deserialize, Clone)]
#[allow(unused)]
pub struct DiscordConfig {
    pub token: String,
    pub calendar: Vec<DiscordCalendarConfig>,
}

#[derive(Debug, Deserialize, Clone)]
#[allow(unused)]
pub struct GoogleConfig {
    pub auth: ServiceAccountKey,
}

#[derive(Debug, Deserialize, Clone)]
pub struct DataSource {
    pub name: String,
    pub url: Url,
}

#[derive(Debug, Deserialize, Clone)]
pub struct PlanetsideNewsConfig {
    pub sources: Vec<DataSource>,
}

#[derive(Debug, Deserialize, Clone)]
#[allow(unused)]
pub struct Settings {
    #[cfg(feature = "census")]
    pub census: CensusConfig,
    pub database: DatabaseConfig,
    pub app: AppConfig,
    pub discord: DiscordConfig,
    pub google: GoogleConfig,
    pub planetside_news: PlanetsideNewsConfig,
}

// TODO: Check system config directories for config files
// TODO: Check user config directories for config files
impl Settings {
    pub fn new(config_folder: &Path) -> Result<Self, ConfigError> {
        let run_mode = env::var("RUN_MODE").unwrap_or_else(|_| "production".into());

        let builder = Config::builder()
            // Start off by merging in the "default" configuration file
            .add_source(File::from(config_folder.join("default")))
            // Add in the current environment file
            // Default to 'production' env
            // Note that this file is _optional_
            .add_source(File::from(config_folder.join(run_mode)).required(false))
            // Add in a local configuration file
            // This file shouldn't be checked in to git
            .add_source(File::from(config_folder.join("local")).required(false));

        // Add in settings from the environment
        // Eg.. `NIUMSIDE__APP__LOG_LEVEL=Debug ./target/app` would set the `app.log_level` key
        let s = add_environment(builder, &Environment::default()).build()?;

        // You can deserialize (and thus freeze) the entire configuration as
        s.try_deserialize()
    }
}

/// Adds the settings in `environment`, such as `NIUMSIDE__APP__LOG_LEVEL` for `app.log_level`.
/// `NIUMSIDE.APP.LOG_LEVEL` works too, but a shell can't set names with periods.
fn add_environment(
    mut builder: ConfigBuilder<DefaultState>,
    environment: &Environment,
) -> ConfigBuilder<DefaultState> {
    // Later sources win, so `APPLICATION_NAME` takes precedence over `PROJECT_NAME`
    for name in [constants::PROJECT_NAME, constants::APPLICATION_NAME] {
        for separator in [".", "__"] {
            builder = builder.add_source(
                environment
                    .clone()
                    .prefix(&name.to_uppercase().replace(' ', ""))
                    .separator(separator)
                    .list_separator(","),
            );
        }
    }

    builder
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use config::FileFormat;

    const FILE: &str = "
census:
  service_id: file
  realtime_base_url: wss://file.example.com
  census_base_url: https://file.example.com
  lithafalcon_base_url: https://file.example.com
planetside_news:
  sources: []
database:
  connection_string: postgres://file
app:
  log_level: Info
discord:
  token: file
  calendar:
    - google_calendar_id: file
      channel_id: 1
      guild_id: 2
      should_update_discord_events: false
      window_to_show_days: 7
google:
  auth:
    private_key: file
    client_email: file@example.com
    token_uri: https://file.example.com
";

    /// The settings in `FILE`, overridden by `variables` instead of the real environment
    fn settings(variables: &[(&str, &str)]) -> Settings {
        let variables = variables
            .iter()
            .map(|&(name, value)| (name.to_string(), value.to_string()))
            .collect();

        add_environment(
            Config::builder().add_source(File::from_str(FILE, FileFormat::Yaml)),
            &Environment::default().source(Some(variables)),
        )
        .build()
        .unwrap()
        .try_deserialize()
        .unwrap()
    }

    #[test]
    fn test_environment_names() {
        for name in [
            "NIUMSIDE__DATABASE__CONNECTION_STRING",
            "NIUMSIDE.DATABASE.CONNECTION_STRING",
            "NIUMSIDEPOPULATIONTRACKER__DATABASE__CONNECTION_STRING",
            "NIUMSIDEPOPULATIONTRACKER.DATABASE.CONNECTION_STRING",
        ] {
            let database = settings(&[(name, "postgres://env")]).database;
            assert_eq!(database.connection_string, "postgres://env", "{name}");
        }
    }

    #[test]
    fn test_environment_application_name_wins() {
        for name in [
            "NIUMSIDEPOPULATIONTRACKER__DISCORD__TOKEN",
            "NIUMSIDEPOPULATIONTRACKER.DISCORD.TOKEN",
        ] {
            let discord = settings(&[
                ("NIUMSIDE__DISCORD__TOKEN", "project"),
                (name, "application"),
            ])
            .discord;
            assert_eq!(discord.token, "application", "{name}");
        }
    }

    #[test]
    fn test_environment_ignores_other_variables() {
        let database = settings(&[
            ("NIUMSIDE", "env"),
            ("NIUMSIDE_DATABASE", "env"),
            ("NIUMSIDE_DATABASE_CONNECTION_STRING", "env"),
            ("DATABASE__CONNECTION_STRING", "env"),
        ])
        .database;
        assert_eq!(database.connection_string, "postgres://file");
    }

    #[test]
    fn test_environment_value_types() {
        let url = "wss://env.example.com/streaming?worlds=1,2";
        let settings = settings(&[
            ("NIUMSIDE__APP__LOG_LEVEL", "Debug"),
            ("NIUMSIDE__CENSUS__REALTIME_BASE_URL", url),
            ("NIUMSIDE__DISCORD__TOKEN", "0123"),
            ("NIUMSIDE__GOOGLE__AUTH__PROJECT_ID", "env"),
        ]);
        assert_eq!(settings.app.log_level, Level::DEBUG);
        #[cfg(feature = "census")]
        assert_eq!(settings.census.realtime_base_url.as_str(), url);
        assert_eq!(settings.discord.token, "0123");
        assert_eq!(settings.google.auth.project_id.as_deref(), Some("env"));
    }

    #[test]
    fn test_environment_list_entry() {
        let calendar = settings(&[
            ("NIUMSIDE__DISCORD__CALENDAR[0]__MESSAGE_ID", "3"),
            (
                "NIUMSIDE__DISCORD__CALENDAR[0]__SHOULD_UPDATE_DISCORD_EVENTS",
                "true",
            ),
            ("NIUMSIDE__DISCORD__CALENDAR[0]__WINDOW_TO_SHOW_DAYS", "30"),
        ])
        .discord
        .calendar;
        assert_eq!(calendar.len(), 1);
        assert_eq!(calendar[0].channel_id, ChannelId::new(1));
        assert_eq!(calendar[0].message_id, Some(MessageId::new(3)));
        assert!(calendar[0].should_update_discord_events);
        assert_eq!(calendar[0].window_to_show_days, 30);
    }
}
