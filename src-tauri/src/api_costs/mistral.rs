use super::{ApiCosts, http::ApiClient, month_start};
use crate::error::Error;
use chrono::{DateTime, Utc};
use serde::Deserialize;

#[derive(Deserialize)]
struct Budgets {
    api_budget: Budget,
}

#[derive(Deserialize)]
struct Budget {
    currency: Option<String>,
    #[serde(default)]
    windows: Vec<Window>,
}

#[derive(Deserialize)]
struct Window {
    name: String,
    used: Option<f64>,
}

/// Costs by model are only available through the Admin API, which is limited to Enterprise plans.
pub async fn fetch(key: &str, now: DateTime<Utc>) -> Result<ApiCosts, Error> {
    let client = ApiClient::new("https://api.mistral.ai/v1", key)?;
    let budgets: Budgets = client.send(client.get("/billing/budget")).await?;
    summarize(budgets.api_budget, now)
}

fn summarize(budget: Budget, now: DateTime<Utc>) -> Result<ApiCosts, Error> {
    let used = budget
        .windows
        .iter()
        .find(|window| window.name == "month")
        .and_then(|window| window.used);
    let (Some(total_cost), Some(currency)) = (used, budget.currency) else {
        return Err(Error::ApiFailed("no monthly spending reported".into()));
    };
    Ok(ApiCosts {
        month_start: month_start(now),
        refreshed_at: None,
        currency,
        total_cost,
        total_tokens: None,
        models: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn summarize_json(budget: Value) -> Result<ApiCosts, Error> {
        summarize(serde_json::from_value(budget).unwrap(), Utc::now())
    }

    #[test]
    fn reads_the_monthly_spending_in_the_budget_currency() {
        let costs = summarize_json(json!({
            "currency": "EUR",
            "initial_budget": 300,
            "usage_percentage": 40,
            "windows": [
                { "name": "week", "used": 5 },
                { "name": "month", "used": 120.5 }
            ]
        }))
        .unwrap();

        assert_eq!(costs.total_cost, 120.5);
        assert_eq!(costs.currency, "EUR");
        assert_eq!(costs.total_tokens, None);
    }

    #[test]
    fn reports_missing_spending_instead_of_zero() {
        let result = summarize_json(json!({
            "currency": null, "initial_budget": 300, "usage_percentage": 40
        }));

        assert!(matches!(result, Err(Error::ApiFailed(_))));
    }
}
