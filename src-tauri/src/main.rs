#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod api_costs;
mod credentials;
mod error;
mod settings;
mod subscription;
mod transcripts;

use api_costs::ApiCosts;
use error::Error;
use settings::Settings;
use subscription::SubscriptionUsage;
use tauri::AppHandle;

#[tauri::command]
fn load_settings(app: AppHandle) -> Result<Settings, Error> {
    settings::load(&settings::file_path(&app)?)
}

#[tauri::command]
fn save_settings(app: AppHandle, settings: Settings) -> Result<(), Error> {
    settings::save(&settings::file_path(&app)?, &settings)
}

#[tauri::command]
async fn fetch_subscription_usage(claude_path: Option<String>) -> Result<SubscriptionUsage, Error> {
    subscription::fetch_usage(claude_path).await
}

#[tauri::command]
async fn has_admin_key() -> Result<bool, Error> {
    Ok(credentials::load_admin_key().await?.is_some())
}

/// Only stores the key once the API has accepted it.
#[tauri::command]
async fn save_admin_key(key: String) -> Result<(), Error> {
    let key = key.trim().to_owned();
    api_costs::fetch_month_to_date(&key).await?;
    credentials::store_admin_key(key).await
}

#[tauri::command]
async fn delete_admin_key() -> Result<(), Error> {
    credentials::delete_admin_key().await
}

#[tauri::command]
async fn fetch_api_costs() -> Result<ApiCosts, Error> {
    let key = credentials::load_admin_key()
        .await?
        .ok_or(Error::AdminKeyMissing)?;
    api_costs::fetch_month_to_date(&key).await
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            load_settings,
            save_settings,
            fetch_subscription_usage,
            has_admin_key,
            save_admin_key,
            delete_admin_key,
            fetch_api_costs,
        ])
        .run(tauri::generate_context!())
        .expect("failed to start the application");
}
