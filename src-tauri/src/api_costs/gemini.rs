use super::{
    ApiCosts, UsageByModel,
    http::{ApiClient, RequestError},
    month_start,
};
use crate::{error::Error, programs};
use chrono::{DateTime, Utc};
use reqwest::StatusCode;
use serde::Deserialize;
use serde_json::{Value, json};
use std::{path::PathBuf, time::Duration};
use tokio::time::timeout;

const GCLOUD_TIMEOUT: Duration = Duration::from_secs(30);
const QUERY_TIMEOUT_MS: u32 = 25_000;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct QueryResponse {
    job_complete: bool,
    #[serde(default)]
    rows: Vec<Row>,
}

#[derive(Deserialize)]
struct Row {
    #[serde(rename = "f")]
    cells: Vec<Cell>,
}

/// BigQuery sends every value as a string.
#[derive(Deserialize)]
struct Cell {
    #[serde(rename = "v")]
    value: Option<String>,
}

/// Google has no API for the costs of a Gemini key. The Cloud Billing export to BigQuery is the
/// only programmatic source.
pub async fn fetch(table: &str, now: DateTime<Utc>) -> Result<ApiCosts, Error> {
    let project = billing_project(table).ok_or(Error::BillingTableInvalid)?;
    let client = ApiClient::new(
        "https://bigquery.googleapis.com/bigquery/v2",
        &access_token().await?,
    )?;
    let month_start = month_start(now);
    let request = client
        .post(&format!("/projects/{project}/queries"))
        .json(&query(table, month_start));
    let response = client.send(request).await.map_err(|error| match error {
        RequestError::Status(
            StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN | StatusCode::NOT_FOUND,
        ) => Error::BillingTableInaccessible,
        error => error.into(),
    })?;
    summarize(response, month_start)
}

/// Returns the project of a `project.dataset.table` name. The name ends up in a URL and an SQL
/// statement, so nothing but plain identifiers is allowed.
fn billing_project(table: &str) -> Option<&str> {
    let parts: Vec<&str> = table.split('.').collect();
    let is_identifier = |part: &&str| {
        !part.is_empty()
            && part
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    };
    (parts.len() == 3 && parts.iter().all(is_identifier)).then(|| parts[0])
}

/// Google Cloud CLI keeps the login, so this app never stores Google credentials.
async fn access_token() -> Result<String, Error> {
    let gcloud = programs::find(
        if cfg!(windows) {
            &["gcloud.cmd"]
        } else {
            &["gcloud"]
        },
        &["google-cloud-sdk/bin"],
        &["/snap/bin"].map(PathBuf::from),
    )
    .ok_or(Error::GcloudNotFound)?;
    let mut command = programs::background_command(&gcloud);
    command.args(["auth", "print-access-token", "--quiet"]);
    let output = timeout(GCLOUD_TIMEOUT, command.output())
        .await
        .map_err(|_| Error::GcloudFailed)?
        .map_err(|_| Error::GcloudFailed)?;
    let token = String::from_utf8(output.stdout).map_err(|_| Error::GcloudFailed)?;
    if !output.status.success() || token.trim().is_empty() {
        return Err(Error::GcloudFailed);
    }
    Ok(token.trim().to_owned())
}

fn query(table: &str, month_start: DateTime<Utc>) -> Value {
    let sql = format!(
        "SELECT model, ANY_VALUE(currency), SUM(net_cost), \
           CAST(ROUND(SUM(tokens)) AS INT64), \
           FORMAT_TIMESTAMP('%FT%TZ', MAX(export_time)) \
         FROM ( \
           SELECT currency, export_time, \
             COALESCE( \
               (SELECT value FROM UNNEST(labels) \
                WHERE key = 'goog-generativelanguage-model' LIMIT 1), \
               sku.description) AS model, \
             cost + IFNULL((SELECT SUM(credit.amount) FROM UNNEST(credits) credit), 0) \
               AS net_cost, \
             IF(CONTAINS_SUBSTR(sku.description, 'token'), IFNULL(usage.amount, 0), 0) AS tokens \
           FROM `{table}` \
           WHERE service.description = 'Gemini API' AND usage_start_time >= @month_start \
         ) \
         GROUP BY model"
    );
    json!({
        "query": sql,
        "useLegacySql": false,
        "timeoutMs": QUERY_TIMEOUT_MS,
        "parameterMode": "NAMED",
        "queryParameters": [{
            "name": "month_start",
            "parameterType": { "type": "TIMESTAMP" },
            "parameterValue": { "value": month_start.to_rfc3339() }
        }]
    })
}

fn summarize(response: QueryResponse, month_start: DateTime<Utc>) -> Result<ApiCosts, Error> {
    if !response.job_complete {
        return Err(RequestError::Timeout.into());
    }
    let mut models = UsageByModel::new();
    let mut account_currency = None;
    let mut refreshed_at = None;
    for row in response.rows {
        let [model, currency, cost, tokens, exported_at] =
            <[Cell; 5]>::try_from(row.cells).map_err(|_| RequestError::UnexpectedResponse)?;
        let usage = models.entry(model.value).or_default();
        usage.cost += parse::<f64>(cost)?;
        usage.tokens += parse::<i64>(tokens)?;
        account_currency = currency.value.or(account_currency);
        refreshed_at = refreshed_at.max(exported_at.value);
    }
    let currency = account_currency.as_deref().unwrap_or("USD");
    Ok(ApiCosts {
        refreshed_at,
        ..ApiCosts::from_models(month_start, currency, models)
    })
}

fn parse<T: std::str::FromStr>(cell: Cell) -> Result<T, RequestError> {
    cell.value
        .and_then(|value| value.parse().ok())
        .ok_or(RequestError::UnexpectedResponse)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_only_plain_table_names() {
        assert_eq!(
            billing_project("my-project.billing.gcp_billing_export_v1_0123AB_4567CD_89EF01"),
            Some("my-project")
        );
        for table in [
            "",
            "dataset.table",
            "a..b",
            "a.b.c.d",
            "a.b.c` WHERE true; --",
            "a/../b.c.d",
        ] {
            assert_eq!(billing_project(table), None, "{table}");
        }
    }

    #[test]
    fn reads_costs_in_the_account_currency() {
        let row = |values: [&str; 5]| json!({ "f": values.map(|value| json!({ "v": value })) });
        let response = serde_json::from_value(json!({
            "jobComplete": true,
            "rows": [
                row(["gemini-flash", "EUR", "0.5", "1000", "2026-12-24T08:00:00Z"]),
                row(["gemini-pro", "EUR", "1.25E1", "5000", "2026-12-25T08:00:00Z"])
            ]
        }))
        .unwrap();

        let costs = summarize(response, month_start(Utc::now())).unwrap();

        assert_eq!(costs.total_cost, 13.0);
        assert_eq!(costs.currency, "EUR");
        assert_eq!(costs.total_tokens, Some(6000));
        assert_eq!(costs.models[0].model.as_deref(), Some("gemini-pro"));
        assert_eq!(costs.refreshed_at.as_deref(), Some("2026-12-25T08:00:00Z"));
    }

    #[test]
    fn treats_a_month_without_rows_as_free() {
        let response = serde_json::from_value(json!({ "jobComplete": true })).unwrap();

        let costs = summarize(response, month_start(Utc::now())).unwrap();

        assert_eq!(costs.total_cost, 0.0);
    }
}
