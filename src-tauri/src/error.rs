use serde::Serialize;

/// The frontend translates `kind` into a user-facing message.
#[derive(Debug, Serialize)]
#[serde(tag = "kind", content = "detail", rename_all = "camelCase")]
pub enum Error {
    ClaudeNotFound,
    ClaudeFailed(String),
    ClaudeTimedOut,
    PlanLimitsUnavailable,
    KeyMissing,
    KeyRejected,
    GcloudNotFound,
    GcloudFailed,
    BillingTableInvalid,
    BillingTableInaccessible,
    ApiFailed(String),
    KeychainFailed(String),
    SettingsFailed(String),
}
