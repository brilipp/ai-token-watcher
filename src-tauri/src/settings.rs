use crate::{api_costs::Provider, error::Error};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
};
use tauri::{AppHandle, Manager};

#[derive(Serialize, Deserialize, Default, Debug, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    setup_completed: bool,
    claude_path: Option<String>,
    thresholds: Thresholds,
}

#[derive(Serialize, Deserialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase", default)]
struct Thresholds {
    session_percent: Option<f64>,
    weekly_percent: Option<f64>,
    /// In the currency the provider bills in.
    monthly_costs: BTreeMap<Provider, f64>,
    /// Written by versions that only supported Anthropic.
    #[serde(rename = "monthlyCostUsd", skip_serializing)]
    legacy_anthropic_cost: Option<f64>,
}

impl Default for Thresholds {
    fn default() -> Self {
        Self {
            session_percent: Some(80.0),
            weekly_percent: Some(80.0),
            monthly_costs: BTreeMap::new(),
            legacy_anthropic_cost: None,
        }
    }
}

pub fn load(path: &Path) -> Result<Settings, Error> {
    let mut settings: Settings = match fs::read(path) {
        Ok(content) => serde_json::from_slice(&content).map_err(settings_error)?,
        Err(error) if error.kind() == ErrorKind::NotFound => Settings::default(),
        Err(error) => return Err(settings_error(error)),
    };
    let thresholds = &mut settings.thresholds;
    if let Some(cost) = thresholds.legacy_anthropic_cost.take() {
        thresholds
            .monthly_costs
            .entry(Provider::Anthropic)
            .or_insert(cost);
    }
    Ok(settings)
}

pub fn save(path: &Path, settings: &Settings) -> Result<(), Error> {
    if let Some(directory) = path.parent() {
        fs::create_dir_all(directory).map_err(settings_error)?;
    }
    let content = serde_json::to_vec_pretty(settings).map_err(settings_error)?;
    fs::write(path, content).map_err(settings_error)
}

pub fn file_path(app: &AppHandle) -> Result<PathBuf, Error> {
    let directory = app.path().app_config_dir().map_err(settings_error)?;
    Ok(directory.join("settings.json"))
}

fn settings_error(error: impl std::fmt::Display) -> Error {
    Error::SettingsFailed(error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starts_with_defaults_when_no_file_exists() {
        let directory = tempfile::tempdir().unwrap();

        let settings = load(&directory.path().join("settings.json")).unwrap();

        assert!(!settings.setup_completed);
        assert_eq!(settings.thresholds, Thresholds::default());
    }

    #[test]
    fn restores_saved_settings_including_disabled_thresholds() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("missing-directory/settings.json");
        let settings = Settings {
            setup_completed: true,
            claude_path: Some("/opt/claude".into()),
            thresholds: Thresholds {
                session_percent: None,
                weekly_percent: Some(60.0),
                monthly_costs: BTreeMap::from([
                    (Provider::Anthropic, 25.5),
                    (Provider::OpenAi, 10.0),
                ]),
                legacy_anthropic_cost: None,
            },
        };

        save(&path, &settings).unwrap();

        assert_eq!(load(&path).unwrap(), settings);
    }

    #[test]
    fn keeps_the_cost_threshold_of_older_versions() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("settings.json");
        fs::write(&path, r#"{"thresholds":{"monthlyCostUsd":10}}"#).unwrap();

        let settings = load(&path).unwrap();

        assert_eq!(
            settings.thresholds.monthly_costs,
            BTreeMap::from([(Provider::Anthropic, 10.0)])
        );
    }

    #[test]
    fn reports_a_damaged_file_instead_of_discarding_it() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("settings.json");
        fs::write(&path, "{").unwrap();

        assert!(matches!(load(&path), Err(Error::SettingsFailed(_))));
    }
}
