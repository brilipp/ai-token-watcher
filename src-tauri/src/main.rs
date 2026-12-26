#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod api_costs;
mod credentials;
mod error;
mod programs;
mod settings;
mod subscription;
mod transcripts;

use api_costs::{ApiCosts, Provider};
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
async fn connected_providers() -> Result<Vec<Provider>, Error> {
    let mut connected = Vec::new();
    for provider in Provider::ALL {
        if credentials::load(provider).await?.is_some() {
            connected.push(provider);
        }
    }
    Ok(connected)
}

/// Only stores the credential once the provider has accepted it. There is deliberately no command
/// that returns a stored credential to the frontend.
#[tauri::command]
async fn connect_provider(provider: Provider, credential: String) -> Result<(), Error> {
    let credential = credential.trim().to_owned();
    api_costs::fetch_month_to_date(provider, &credential).await?;
    credentials::store(provider, credential).await
}

#[tauri::command]
async fn disconnect_provider(provider: Provider) -> Result<(), Error> {
    credentials::delete(provider).await
}

#[tauri::command]
async fn fetch_api_costs(provider: Provider) -> Result<ApiCosts, Error> {
    let credential = credentials::load(provider)
        .await?
        .ok_or(Error::KeyMissing)?;
    api_costs::fetch_month_to_date(provider, &credential).await
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            load_settings,
            save_settings,
            fetch_subscription_usage,
            connected_providers,
            connect_provider,
            disconnect_provider,
            fetch_api_costs,
        ])
        .run(tauri::generate_context!())
        .expect("failed to start the application");
}
