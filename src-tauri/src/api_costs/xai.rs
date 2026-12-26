use super::{ApiCosts, UsageByModel, http::ApiClient, month_start};
use crate::error::Error;
use chrono::{DateTime, Utc};
use serde::Deserialize;
use serde_json::json;

const TIME_FORMAT: &str = "%Y-%m-%d %H:%M:%S";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", default)]
#[derive(Default)]
struct KeyInfo {
    scope: String,
    scope_id: String,
    team_id: String,
}

impl KeyInfo {
    fn into_team_id(self) -> Option<String> {
        let id = if self.scope == "SCOPE_TEAM" {
            self.scope_id
        } else {
            self.team_id
        };
        // The id becomes part of a URL path.
        let is_valid = !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
        is_valid.then_some(id)
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct UsageReport {
    #[serde(default)]
    time_series: Vec<TimeSeries>,
    #[serde(default)]
    limit_reached: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct TimeSeries {
    /// Unit type and description, in the order of `groupBy`.
    group: (String, String),
    data_points: Vec<DataPoint>,
}

#[derive(Deserialize)]
struct DataPoint {
    /// US dollars and units, in the order of the requested values.
    values: (f64, f64),
}

pub async fn fetch(management_key: &str, now: DateTime<Utc>) -> Result<ApiCosts, Error> {
    let client = ApiClient::new("https://management-api.x.ai", management_key)?;
    fetch_from(&client, now).await
}

async fn fetch_from(client: &ApiClient, now: DateTime<Utc>) -> Result<ApiCosts, Error> {
    let month_start = month_start(now);
    let key_info: KeyInfo = client
        .send(client.get("/auth/management-keys/validation"))
        .await?;
    let team_id = key_info
        .into_team_id()
        .ok_or_else(|| Error::ApiFailed("the key belongs to no team".into()))?;

    let request = json!({
        "analyticsRequest": {
            "timeRange": {
                "startTime": month_start.format(TIME_FORMAT).to_string(),
                "endTime": now.format(TIME_FORMAT).to_string(),
                "timezone": "Etc/GMT"
            },
            "timeUnit": "TIME_UNIT_DAY",
            "values": [
                { "name": "usd", "aggregation": "AGGREGATION_SUM" },
                { "name": "units", "aggregation": "AGGREGATION_SUM" }
            ],
            "groupBy": ["unit_type", "description"],
            "filters": []
        }
    });
    let report: UsageReport = client
        .send(
            client
                .post(&format!("/v1/billing/teams/{team_id}/usage"))
                .json(&request),
        )
        .await?;
    if report.limit_reached {
        return Err(Error::ApiFailed("the usage report is incomplete".into()));
    }

    let mut models = UsageByModel::new();
    for series in report.time_series {
        let (unit_type, description) = series.group;
        let counts_tokens = unit_type.to_lowercase().contains("token");
        let usage = models.entry(Some(description)).or_default();
        for DataPoint {
            values: (usd, units),
        } in series.data_points
        {
            usage.cost += usd;
            if counts_tokens {
                usage.tokens += units.round() as i64;
            }
        }
    }
    Ok(ApiCosts::from_models(month_start, "USD", models))
}

#[cfg(test)]
mod tests {
    use super::{super::http::test_server, *};

    #[tokio::test]
    async fn sums_costs_and_only_counts_token_units() {
        let key_info = json!({ "scope": "SCOPE_TEAM", "scopeId": "team-1", "teamId": "old" });
        let report = json!({
            "timeSeries": [
                {
                    "group": ["Prompt text tokens", "Chat grok-4"],
                    "dataPoints": [{ "values": [0.5, 100] }, { "values": [0.25, 50] }]
                },
                {
                    "group": ["Completion text tokens", "Chat grok-4"],
                    "dataPoints": [{ "values": [1, 10] }]
                },
                {
                    "group": ["Generated images", "Image grok"],
                    "dataPoints": [{ "values": [2, 7] }]
                }
            ],
            "limitReached": false
        });
        let (base_url, requests) = test_server::serve(vec![
            ("200 OK", key_info.to_string()),
            ("200 OK", report.to_string()),
        ])
        .await;
        let client = ApiClient::insecure(&base_url, "key");

        let costs = fetch_from(&client, "2026-12-25T10:30:00Z".parse().unwrap())
            .await
            .unwrap();

        assert_eq!(costs.total_cost, 3.75);
        assert_eq!(costs.total_tokens, Some(160));
        assert_eq!(costs.models[0].model.as_deref(), Some("Image grok"));
        let requests = requests.await.unwrap();
        assert!(requests[1].starts_with("POST /v1/billing/teams/team-1/usage "));
    }

    #[test]
    fn rejects_team_ids_that_would_change_the_path() {
        let key_info = KeyInfo {
            team_id: "../other".into(),
            ..KeyInfo::default()
        };

        assert_eq!(key_info.into_team_id(), None);
    }
}
