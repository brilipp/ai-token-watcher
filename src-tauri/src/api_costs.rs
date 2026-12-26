mod anthropic;
mod gemini;
mod http;
mod mistral;
mod openai;
mod xai;

use crate::error::Error;
use chrono::{DateTime, Datelike, TimeZone, Utc};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "camelCase")]
pub enum Provider {
    Anthropic,
    OpenAi,
    Gemini,
    Mistral,
    Xai,
}

impl Provider {
    pub const ALL: [Self; 5] = [
        Self::Anthropic,
        Self::OpenAi,
        Self::Gemini,
        Self::Mistral,
        Self::Xai,
    ];
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ApiCosts {
    month_start: DateTime<Utc>,
    refreshed_at: Option<String>,
    /// ISO 4217 code. Some providers bill in the account's own currency.
    currency: String,
    total_cost: f64,
    /// `None` if the provider only reports costs.
    total_tokens: Option<i64>,
    models: Vec<ModelCosts>,
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
struct ModelCosts {
    /// `None` for costs that belong to no model, such as code execution.
    model: Option<String>,
    cost: f64,
    tokens: i64,
}

#[derive(Default)]
struct Usage {
    cost: f64,
    tokens: i64,
}

type UsageByModel = BTreeMap<Option<String>, Usage>;

impl ApiCosts {
    fn from_models(month_start: DateTime<Utc>, currency: &str, models: UsageByModel) -> Self {
        let mut models: Vec<ModelCosts> = models
            .into_iter()
            .filter(|(_, usage)| usage.cost != 0.0 || usage.tokens > 0)
            .map(|(model, Usage { cost, tokens })| ModelCosts {
                model,
                cost,
                tokens,
            })
            .collect();
        models.sort_by(|a, b| b.cost.total_cmp(&a.cost));
        Self {
            month_start,
            refreshed_at: None,
            currency: currency.to_uppercase(),
            total_cost: models.iter().map(|model| model.cost).sum(),
            total_tokens: Some(models.iter().map(|model| model.tokens).sum()),
            models,
        }
    }
}

/// `credential` is an API key, except for Gemini, where it names the billing export table.
pub async fn fetch_month_to_date(provider: Provider, credential: &str) -> Result<ApiCosts, Error> {
    let now = Utc::now();
    match provider {
        Provider::Anthropic => anthropic::fetch(credential, now).await,
        Provider::OpenAi => openai::fetch(credential, now).await,
        Provider::Gemini => gemini::fetch(credential, now).await,
        Provider::Mistral => mistral::fetch(credential, now).await,
        Provider::Xai => xai::fetch(credential, now).await,
    }
}

fn month_start(now: DateTime<Utc>) -> DateTime<Utc> {
    Utc.with_ymd_and_hms(now.year(), now.month(), 1, 0, 0, 0)
        .single()
        .expect("the first of a month at midnight is a valid UTC time")
}
