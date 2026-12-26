use crate::{
    error::Error,
    transcripts::{self, TokenTotals},
};
use chrono::{DateTime, TimeDelta, Utc};
use serde::{Deserialize, Serialize};
use std::{
    env,
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};
use tokio::{process::Command, time::timeout};

const CLAUDE_TIMEOUT: Duration = Duration::from_secs(45);

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SubscriptionUsage {
    claude_path: PathBuf,
    limits: Vec<LimitUsage>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct LimitUsage {
    kind: String,
    group: String,
    scope: Option<String>,
    percent: f64,
    resets_at: Option<DateTime<Utc>>,
    /// Tokens used by Claude Code on this computer since the window started.
    local_tokens: Option<TokenTotals>,
}

#[derive(Deserialize)]
struct OutputLine {
    usage_report: Option<UsageReport>,
}

#[derive(Deserialize)]
struct UsageReport {
    rate_limits: Option<RateLimits>,
}

#[derive(Deserialize)]
struct RateLimits {
    limits: Option<Vec<Limit>>,
}

#[derive(Deserialize)]
struct Limit {
    kind: String,
    group: String,
    percent: f64,
    resets_at: Option<DateTime<Utc>>,
    scope: Option<Scope>,
}

#[derive(Deserialize)]
struct Scope {
    model: Option<ScopeLabel>,
    surface: Option<ScopeLabel>,
}

#[derive(Deserialize)]
struct ScopeLabel {
    display_name: String,
}

impl Limit {
    fn scope_name(&self) -> Option<String> {
        let scope = self.scope.as_ref()?;
        let label = scope.model.as_ref().or(scope.surface.as_ref())?;
        Some(label.display_name.clone())
    }

    fn window_start(&self) -> Option<DateTime<Utc>> {
        let duration = match self.kind.as_str() {
            "session" => TimeDelta::hours(5),
            "weekly_all" => TimeDelta::days(7),
            _ => return None,
        };
        Some(self.resets_at? - duration)
    }
}

pub async fn fetch_usage(configured_path: Option<String>) -> Result<SubscriptionUsage, Error> {
    let claude_path = find_claude(configured_path).ok_or(Error::ClaudeNotFound)?;
    let limits = parse_limits(&run_usage_command(&claude_path).await?)?;
    let limits = tauri::async_runtime::spawn_blocking(move || add_local_tokens(limits))
        .await
        .map_err(|error| Error::ClaudeFailed(error.to_string()))?;
    Ok(SubscriptionUsage {
        claude_path,
        limits,
    })
}

/// Desktop apps don't inherit the shell's `PATH` on every platform, so the usual install
/// locations are searched as well.
fn find_claude(configured_path: Option<String>) -> Option<PathBuf> {
    if let Some(path) = configured_path {
        return Some(PathBuf::from(path)).filter(|path| path.is_file());
    }
    let names: &[&str] = if cfg!(windows) {
        &["claude.exe", "claude.cmd"]
    } else {
        &["claude"]
    };
    let mut directories: Vec<PathBuf> = env::var_os("PATH")
        .map(|path| env::split_paths(&path).collect())
        .unwrap_or_default();
    if let Some(home) = env::home_dir() {
        directories.push(home.join(".local/bin"));
    }
    if cfg!(unix) {
        directories.extend(["/usr/local/bin", "/opt/homebrew/bin"].map(PathBuf::from));
    }
    directories
        .iter()
        .flat_map(|directory| names.iter().map(|name| directory.join(name)))
        .find(|path| path.is_file())
}

/// `/usage` runs locally in Claude Code and uses no tokens. Claude Code makes the request with its
/// own login, so this app never touches the subscription's credentials.
async fn run_usage_command(claude_path: &Path) -> Result<String, Error> {
    let mut command = Command::new(claude_path);
    command
        .args([
            "-p",
            "/usage",
            "--output-format",
            "stream-json",
            "--verbose",
        ])
        .args(["--no-session-persistence", "--strict-mcp-config"])
        .args(["--settings", r#"{"disableAllHooks":true}"#])
        // With an API key set, Claude Code reports API usage instead of plan limits.
        .env_remove("ANTHROPIC_API_KEY")
        .env_remove("ANTHROPIC_AUTH_TOKEN")
        .current_dir(env::temp_dir())
        .stdin(Stdio::null())
        .kill_on_drop(true);
    #[cfg(windows)]
    {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }

    let output = timeout(CLAUDE_TIMEOUT, command.output())
        .await
        .map_err(|_| Error::ClaudeTimedOut)?
        .map_err(|error| Error::ClaudeFailed(error.to_string()))?;
    if !output.status.success() {
        let message = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        return Err(Error::ClaudeFailed(message));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

fn parse_limits(output: &str) -> Result<Vec<Limit>, Error> {
    output
        .lines()
        .filter_map(|line| serde_json::from_str::<OutputLine>(line).ok())
        .find_map(|line| line.usage_report)
        .and_then(|report| report.rate_limits)
        .and_then(|rate_limits| rate_limits.limits)
        .filter(|limits| !limits.is_empty())
        .ok_or(Error::PlanLimitsUnavailable)
}

fn add_local_tokens(limits: Vec<Limit>) -> Vec<LimitUsage> {
    let earliest_start = limits.iter().filter_map(Limit::window_start).min();
    let responses = earliest_start
        .zip(transcripts::projects_directory())
        .map(|(since, directory)| transcripts::read_responses(&directory, since));
    limits
        .into_iter()
        .map(|limit| LimitUsage {
            scope: limit.scope_name(),
            local_tokens: limit
                .window_start()
                .zip(responses.as_ref())
                .map(|(since, responses)| transcripts::sum_tokens(responses, since)),
            kind: limit.kind,
            group: limit.group,
            percent: limit.percent,
            resets_at: limit.resets_at,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_plan_limits_from_the_usage_report() {
        let output = [
            r#"{"type":"system","subtype":"init"}"#,
            r#"{"type":"assistant","usage_report":{"rate_limits":{"limits":[
                {"kind":"session","group":"session","percent":3,"resets_at":"2026-12-25T13:20:00+00:00","scope":null},
                {"kind":"weekly_scoped","group":"weekly","percent":7.5,"resets_at":null,"scope":{"model":{"display_name":"Opus"}}}
            ]}}}"#
                .replace('\n', "")
                .as_str(),
        ]
        .join("\n");

        let limits = parse_limits(&output).unwrap();

        assert_eq!(limits.len(), 2);
        assert_eq!(limits[0].percent, 3.0);
        assert_eq!(
            limits[0].window_start(),
            Some("2026-12-25T08:20:00Z".parse().unwrap())
        );
        assert_eq!(limits[1].scope_name().as_deref(), Some("Opus"));
        assert_eq!(limits[1].window_start(), None);
    }

    #[test]
    fn reports_missing_plan_limits_when_signed_out() {
        let output = r#"{"type":"assistant","message":{}}"#;

        assert!(matches!(
            parse_limits(output),
            Err(Error::PlanLimitsUnavailable)
        ));
    }

    #[test]
    fn does_not_fall_back_when_the_configured_path_is_wrong() {
        let directory = tempfile::tempdir().unwrap();
        let missing = directory.path().join("claude");

        assert_eq!(find_claude(Some(missing.display().to_string())), None);
    }

    #[cfg(unix)]
    mod with_fake_claude {
        use super::*;
        use std::{fs, os::unix::fs::PermissionsExt};

        fn install(directory: &Path, script: &str) -> PathBuf {
            let path = directory.join("claude");
            fs::write(&path, format!("#!/bin/sh\n{script}\n")).unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
            path
        }

        #[tokio::test]
        async fn asks_for_usage_without_running_a_prompt() {
            let directory = tempfile::tempdir().unwrap();
            let claude = install(directory.path(), r#"echo "$1 $2""#);

            let output = run_usage_command(&claude).await.unwrap();

            assert_eq!(output.trim(), "-p /usage");
        }

        #[tokio::test]
        async fn passes_on_the_error_message() {
            let directory = tempfile::tempdir().unwrap();
            let claude = install(directory.path(), "echo broken >&2; exit 1");

            let result = run_usage_command(&claude).await;

            assert!(matches!(result, Err(Error::ClaudeFailed(message)) if message == "broken"));
        }
    }
}
