use super::{ApiCosts, UsageByModel, http::ApiClient, month_start};
use crate::error::Error;
use chrono::{DateTime, Utc};
use serde::Deserialize;

const DAYS_PER_PAGE: &str = "31";

#[derive(Deserialize)]
struct Page {
    data: Vec<Bucket>,
    next_page: Option<String>,
}

#[derive(Deserialize)]
struct Bucket {
    results: Vec<Cost>,
}

#[derive(Deserialize)]
struct Cost {
    amount: Amount,
    line_item: Option<String>,
    model: Option<String>,
    quantity: Option<f64>,
    quantity_unit: Option<String>,
}

#[derive(Deserialize)]
struct Amount {
    value: f64,
    currency: String,
}

impl Cost {
    fn tokens(&self) -> i64 {
        let factor = match self.quantity_unit.as_deref() {
            Some("tokens") => 1.0,
            Some("1000_tokens") => 1000.0,
            _ => return 0,
        };
        (self.quantity.unwrap_or_default() * factor).round() as i64
    }
}

pub async fn fetch(admin_key: &str, now: DateTime<Utc>) -> Result<ApiCosts, Error> {
    let client = ApiClient::new("https://api.openai.com/v1", admin_key)?;
    fetch_from(&client, now).await
}

async fn fetch_from(client: &ApiClient, now: DateTime<Utc>) -> Result<ApiCosts, Error> {
    let month_start = month_start(now);
    let start_time = month_start.timestamp().to_string();
    let mut models = UsageByModel::new();
    let mut currency = "USD".to_owned();
    let mut next_page: Option<String> = None;
    loop {
        let mut request = client.get("/organization/costs").query(&[
            ("start_time", start_time.as_str()),
            ("group_by", "line_item"),
            ("limit", DAYS_PER_PAGE),
        ]);
        if let Some(cursor) = &next_page {
            request = request.query(&[("page", cursor)]);
        }
        let page: Page = client.send(request).await?;
        for cost in page.data.into_iter().flat_map(|bucket| bucket.results) {
            let tokens = cost.tokens();
            let usage = models.entry(cost.model.or(cost.line_item)).or_default();
            usage.cost += cost.amount.value;
            usage.tokens += tokens;
            currency = cost.amount.currency;
        }
        next_page = page.next_page;
        if next_page.is_none() {
            break;
        }
    }
    Ok(ApiCosts::from_models(month_start, &currency, models))
}

#[cfg(test)]
mod tests {
    use super::{super::http::test_server, *};
    use serde_json::{Value, json};

    fn page(results: Value, next_page: Option<&str>) -> (&'static str, String) {
        let body = json!({
            "object": "page",
            "data": [{ "object": "bucket", "start_time": 1, "end_time": 2, "results": results }],
            "has_more": next_page.is_some(),
            "next_page": next_page
        });
        ("200 OK", body.to_string())
    }

    #[tokio::test]
    async fn combines_line_items_of_all_pages_by_model() {
        let (base_url, requests) = test_server::serve(vec![
            page(
                json!([
                    {
                        "amount": { "value": 0.5, "currency": "usd" },
                        "line_item": "gpt-6.3-astra, input_tokens",
                        "model": "gpt-6.3-astra",
                        "quantity": 10000,
                        "quantity_unit": "tokens"
                    },
                    {
                        "amount": { "value": 0.1, "currency": "usd" },
                        "line_item": "web search",
                        "model": null,
                        "quantity": 3,
                        "quantity_unit": null
                    }
                ]),
                Some("page&2"),
            ),
            page(
                json!([{
                    "amount": { "value": 1.5, "currency": "usd" },
                    "line_item": "gpt-6.3-astra, output_tokens",
                    "model": "gpt-6.3-astra",
                    "quantity": 2,
                    "quantity_unit": "1000_tokens"
                }]),
                None,
            ),
        ])
        .await;
        let client = ApiClient::insecure(&base_url, "key");

        let costs = fetch_from(&client, "2026-12-25T10:30:00Z".parse().unwrap())
            .await
            .unwrap();

        assert!((costs.total_cost - 2.1).abs() < 1e-9);
        assert_eq!(costs.currency, "USD");
        assert_eq!(costs.total_tokens, Some(12000));
        assert_eq!(costs.models[0].model.as_deref(), Some("gpt-6.3-astra"));
        assert_eq!(costs.models[1].model.as_deref(), Some("web search"));
        let requests = requests.await.unwrap();
        assert!(requests[0].contains("start_time=1796083200"));
        assert!(requests[1].contains("page=page%262"));
    }
}
