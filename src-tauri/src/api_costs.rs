use crate::error::Error;
use anthropic::{
    ApiErrorKind, CallError, Client, Timestamp,
    types::beta::organization::analytics::{
        cost::{BetaAnalyticsCostGroupBy, CostListParams},
        usage::{BetaAnalyticsUsageGroupBy, UsageListParams},
    },
};
use chrono::{DateTime, Datelike, TimeZone, Utc};
use serde::Serialize;
use std::{collections::BTreeMap, time::Duration};

const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
const MAX_ROWS: i64 = 1000;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiCosts {
    month_start: DateTime<Utc>,
    refreshed_at: Option<String>,
    total_usd: f64,
    total_tokens: i64,
    models: Vec<ModelCosts>,
}

#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
struct ModelCosts {
    /// `None` for costs that belong to no model, such as code execution.
    model: Option<String>,
    cost_usd: f64,
    tokens: i64,
}

pub async fn fetch_month_to_date(admin_key: &str) -> Result<ApiCosts, Error> {
    let client = Client::builder()
        .api_key(admin_key)
        .timeout(REQUEST_TIMEOUT)
        .build()
        .map_err(|_| Error::AdminKeyRejected)?;
    fetch(&client, Utc::now()).await
}

async fn fetch(client: &Client, now: DateTime<Utc>) -> Result<ApiCosts, Error> {
    let month_start = Utc
        .with_ymd_and_hms(now.year(), now.month(), 1, 0, 0, 0)
        .single()
        .expect("the first of a month at midnight is a valid UTC time");
    let starting_at = Timestamp::try_from(month_start.to_rfc3339().as_str())
        .map_err(|error| Error::ApiFailed(error.to_string()))?;
    let organization = client.beta().organization();
    let analytics = organization.analytics();

    let mut models: BTreeMap<Option<String>, ModelCosts> = BTreeMap::new();

    let mut costs = analytics
        .cost()
        .list(
            CostListParams::builder()
                .starting_at(starting_at)
                .build()
                .group_by([BetaAnalyticsCostGroupBy::Model])
                .limit(MAX_ROWS),
        )
        .await
        .map_err(api_error)?;
    let refreshed_at = costs.data_refreshed_at().map(|time| time.to_string());
    loop {
        for row in costs.iter() {
            let cents: f64 =
                row.cost.amount.parse().map_err(|_| {
                    Error::ApiFailed(format!("unexpected amount: {}", row.cost.amount))
                })?;
            models.entry(row.group.model.clone()).or_default().cost_usd += cents / 100.0;
        }
        let Some(next_page) = costs.next_page() else {
            break;
        };
        costs = next_page.await.map_err(api_error)?;
    }

    let mut usage = analytics
        .usage()
        .list(
            UsageListParams::builder()
                .starting_at(starting_at)
                .build()
                .group_by([BetaAnalyticsUsageGroupBy::Model])
                .limit(MAX_ROWS),
        )
        .auto_pager();
    while let Some(row) = usage.try_next().await.map_err(api_error)? {
        models.entry(row.group.model.clone()).or_default().tokens += row.usage.total_tokens;
    }

    let mut models: Vec<ModelCosts> = models
        .into_iter()
        .map(|(model, costs)| ModelCosts { model, ..costs })
        .filter(|costs| costs.cost_usd > 0.0 || costs.tokens > 0)
        .collect();
    models.sort_by(|a, b| b.cost_usd.total_cmp(&a.cost_usd));

    Ok(ApiCosts {
        month_start,
        refreshed_at,
        total_usd: models.iter().map(|model| model.cost_usd).sum(),
        total_tokens: models.iter().map(|model| model.tokens).sum(),
        models,
    })
}

fn api_error(error: CallError) -> Error {
    match error {
        CallError::Api(error)
            if matches!(
                error.kind(),
                ApiErrorKind::Authentication | ApiErrorKind::PermissionDenied
            ) =>
        {
            Error::AdminKeyRejected
        }
        error => Error::ApiFailed(error.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use anthropic::transport::mock::MockHttpClient;
    use serde_json::{Value, json};

    fn now() -> DateTime<Utc> {
        "2026-12-25T10:30:00Z".parse().unwrap()
    }

    fn page(rows: Vec<Value>, next_page: Option<&str>) -> Value {
        json!({
            "data": rows,
            "has_more": next_page.is_some(),
            "next_page": next_page,
            "data_refreshed_at": "2026-12-25T08:00:00Z"
        })
    }

    fn cost_row(model: Option<&str>, cents: &str) -> Value {
        json!({
            "starting_at": "2026-12-01T00:00:00Z",
            "ending_at": "2026-12-25T10:00:00Z",
            "group": { "model": model },
            "cost": { "currency": "USD", "amount": cents, "list_amount": cents, "requests": 1 }
        })
    }

    fn usage_row(model: &str, total_tokens: i64) -> Value {
        json!({
            "starting_at": "2026-12-01T00:00:00Z",
            "ending_at": "2026-12-25T10:00:00Z",
            "group": { "model": model },
            "usage": {
                "uncached_input_tokens": total_tokens,
                "cache_creation": {
                    "ephemeral_1h_input_tokens": 0,
                    "ephemeral_5m_input_tokens": 0
                },
                "cache_read_input_tokens": 0,
                "output_tokens": 0,
                "server_tool_use": { "web_search_requests": 0 },
                "requests": 1,
                "total_tokens": total_tokens
            }
        })
    }

    #[tokio::test]
    async fn combines_costs_and_tokens_of_all_pages_by_model() {
        let api = MockHttpClient::new();
        api.push_json(
            200,
            page(
                vec![cost_row(Some("claude-haiku-5-5"), "50.5")],
                Some("page_2"),
            ),
        );
        api.push_json(
            200,
            page(
                vec![
                    cost_row(Some("claude-opus-5-6"), "1234.500000"),
                    cost_row(None, "10"),
                ],
                None,
            ),
        );
        api.push_json(
            200,
            page(
                vec![
                    usage_row("claude-opus-5-6", 5000),
                    usage_row("claude-haiku-5-5", 700),
                ],
                None,
            ),
        );

        let costs = fetch(&api.client(), now()).await.unwrap();

        assert!((costs.total_usd - 12.95).abs() < 1e-9);
        assert_eq!(costs.total_tokens, 5700);
        let models: Vec<_> = costs
            .models
            .iter()
            .map(|costs| costs.model.as_deref())
            .collect();
        assert_eq!(
            models,
            [Some("claude-opus-5-6"), Some("claude-haiku-5-5"), None]
        );
        assert_eq!(costs.refreshed_at.as_deref(), Some("2026-12-25T08:00:00Z"));
        let query = api.requests()[0].query_pairs();
        assert!(query.iter().any(|(name, value)| {
            name == "starting_at" && value.starts_with("2026-12-01T00:00:00")
        }));
    }

    #[tokio::test]
    async fn reports_a_rejected_key() {
        let api = MockHttpClient::new();
        api.push_json(
            401,
            json!({
                "type": "error",
                "error": { "type": "authentication_error", "message": "invalid x-api-key" }
            }),
        );

        let result = fetch(&api.client(), now()).await;

        assert!(matches!(result, Err(Error::AdminKeyRejected)));
    }
}
