use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    env, fs,
    io::{BufRead, BufReader},
    path::{Path, PathBuf},
};

#[derive(Serialize, Default, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TokenTotals {
    input: u64,
    output: u64,
    cache_write: u64,
    cache_read: u64,
}

pub struct Response {
    timestamp: DateTime<Utc>,
    tokens: TokenTotals,
}

#[derive(Deserialize)]
struct Entry {
    timestamp: DateTime<Utc>,
    message: Message,
}

#[derive(Deserialize)]
struct Message {
    id: String,
    usage: Usage,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Usage {
    input_tokens: u64,
    output_tokens: u64,
    cache_creation_input_tokens: u64,
    cache_read_input_tokens: u64,
}

pub fn projects_directory() -> Option<PathBuf> {
    let config_directory = env::var_os("CLAUDE_CONFIG_DIR")
        .map(PathBuf::from)
        .or_else(|| Some(env::home_dir()?.join(".claude")))?;
    Some(config_directory.join("projects"))
}

/// Reads the internal, undocumented transcript format of Claude Code. Lines that don't match are
/// skipped, so a format change lowers the totals instead of raising an error.
pub fn read_responses(directory: &Path, since: DateTime<Utc>) -> Vec<Response> {
    let mut responses = HashMap::new();
    collect_responses(directory, since, &mut responses);
    responses.into_values().collect()
}

pub fn sum_tokens(responses: &[Response], since: DateTime<Utc>) -> TokenTotals {
    responses
        .iter()
        .filter(|response| response.timestamp >= since)
        .fold(TokenTotals::default(), |total, response| TokenTotals {
            input: total.input + response.tokens.input,
            output: total.output + response.tokens.output,
            cache_write: total.cache_write + response.tokens.cache_write,
            cache_read: total.cache_read + response.tokens.cache_read,
        })
}

fn collect_responses(
    directory: &Path,
    since: DateTime<Utc>,
    responses: &mut HashMap<String, Response>,
) {
    let Ok(entries) = fs::read_dir(directory) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(metadata) = entry.metadata() else {
            continue;
        };
        if metadata.is_dir() {
            collect_responses(&path, since, responses);
        } else if path
            .extension()
            .is_some_and(|extension| extension == "jsonl")
            && metadata
                .modified()
                .is_ok_and(|modified| DateTime::<Utc>::from(modified) >= since)
        {
            read_transcript(&path, since, responses);
        }
    }
}

fn read_transcript(path: &Path, since: DateTime<Utc>, responses: &mut HashMap<String, Response>) {
    let Ok(file) = fs::File::open(path) else {
        return;
    };
    for line in BufReader::new(file).lines().map_while(Result::ok) {
        let Ok(entry) = serde_json::from_str::<Entry>(&line) else {
            continue;
        };
        if entry.timestamp < since {
            continue;
        }
        // One response spans several lines that repeat its usage, and resumed sessions copy
        // earlier responses. The message id identifies them; the last line has the final counts.
        responses.insert(
            entry.message.id,
            Response {
                timestamp: entry.timestamp,
                tokens: TokenTotals {
                    input: entry.message.usage.input_tokens,
                    output: entry.message.usage.output_tokens,
                    cache_write: entry.message.usage.cache_creation_input_tokens,
                    cache_read: entry.message.usage.cache_read_input_tokens,
                },
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(id: &str, timestamp: &str, output: u64) -> String {
        format!(
            r#"{{"type":"assistant","timestamp":"{timestamp}","message":{{"id":"{id}","usage":{{"input_tokens":10,"output_tokens":{output},"cache_creation_input_tokens":3,"cache_read_input_tokens":4}}}}}}"#
        )
    }

    #[test]
    fn counts_each_response_once_and_only_inside_the_window() {
        let directory = tempfile::tempdir().unwrap();
        let project = directory.path().join("project");
        fs::create_dir(&project).unwrap();
        let transcript = [
            line("before", "2026-01-01T09:00:00Z", 100),
            line("repeated", "2026-01-01T11:00:00Z", 1),
            line("repeated", "2026-01-01T11:00:01Z", 20),
            r#"{"type":"user","timestamp":"2026-01-01T11:00:02Z","message":{"role":"user"}}"#
                .into(),
            "not json".into(),
        ]
        .join("\n");
        fs::write(project.join("first.jsonl"), transcript).unwrap();
        fs::write(
            project.join("resumed.jsonl"),
            line("repeated", "2026-01-01T11:00:01Z", 20),
        )
        .unwrap();

        let since = "2026-01-01T10:00:00Z".parse().unwrap();
        let responses = read_responses(directory.path(), since);

        assert_eq!(
            sum_tokens(&responses, since),
            TokenTotals {
                input: 10,
                output: 20,
                cache_write: 3,
                cache_read: 4
            }
        );
    }
}
