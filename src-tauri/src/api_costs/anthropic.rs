use super::{ApiCosts, UsageByModel, month_start};
use crate::error::Error;
use anthropic::{
    ApiErrorKind, CallError, Client, Timestamp,
    types::beta::organization::analytics::{
        cost::{BetaAnalyticsCostGroupBy, CostListParams},
        usage::{BetaAnalyticsUsageGroupBy, UsageListParams},
    },
};
use chrono::{DateTime, Utc};
use std::time::Duration;

const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
const MAX_ROWS: i64 = 1000;

pub async fn fetch(admin_key: &str, now: DateTime<Utc>) -> Result<ApiCosts, Error> {
    let client = Client::builder()
        .api_key(admin_key)
        .timeout(REQUEST_TIMEOUT)
        .max_redirects(0)
        .build()
        .map_err(|_| Error::KeyRejected)?;
    fetch_from(&client, now).await
}

async fn fetch_from(client: &Client, now: DateTime<Utc>) -> Result<ApiCosts, Error> {
    let month_start = month_start(now);
    let starting_at = Timestamp::try_from(month_start.to_rfc3339().as_str())
        .map_err(|error| Error::ApiFailed(error.to_string()))?;
    let organization = client.beta().organization();
    let analytics = organization.analytics();

    let mut models = UsageByModel::new();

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
            let cents: f64 = row
                .cost
                .amount
                .parse()
                .map_err(|_| Error::ApiFailed("unexpected amount".into()))?;
            models.entry(row.group.model.clone()).or_default().cost += cents / 100.0;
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

    Ok(ApiCosts {
        refreshed_at,
        ..ApiCosts::from_models(month_start, "USD", models)
    })
}

/// The SDK's messages can contain text from the server, so only the kind of error is reported.
fn api_error(error: CallError) -> Error {
    match error {
        CallError::Api(error)
            if matches!(
                error.kind(),
                ApiErrorKind::Authentication | ApiErrorKind::PermissionDenied
            ) =>
        {
            Error::KeyRejected
        }
        CallError::Api(error) => Error::ApiFailed(format!("{:?}", error.kind())),
        CallError::Timeout(_) => Error::ApiFailed("timeout".into()),
        CallError::Connection(_) => Error::ApiFailed("connection failed".into()),
        CallError::Decode(_) => Error::ApiFailed("unexpected response".into()),
        _ => Error::ApiFailed("request failed".into()),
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

        let costs = fetch_from(&api.client(), now()).await.unwrap();

        assert!((costs.total_cost - 12.95).abs() < 1e-9);
        assert_eq!(costs.total_tokens, Some(5700));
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

        let result = fetch_from(&api.client(), now()).await;

        assert!(matches!(result, Err(Error::KeyRejected)));
    }
}
