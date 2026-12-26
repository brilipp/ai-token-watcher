use crate::{api_costs::Provider, error::Error};
use keyring::Entry;

fn entry_name(provider: Provider) -> &'static str {
    match provider {
        Provider::Anthropic => "anthropic-admin-key",
        Provider::OpenAi => "openai-admin-key",
        Provider::Gemini => "gemini-billing-table",
        Provider::Mistral => "mistral-api-key",
        Provider::Xai => "xai-management-key",
    }
}

pub async fn load(provider: Provider) -> Result<Option<String>, Error> {
    with_entry(provider, |entry| match entry.get_password() {
        Ok(credential) => Ok(Some(credential)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(error) => Err(error),
    })
    .await
}

pub async fn store(provider: Provider, credential: String) -> Result<(), Error> {
    with_entry(provider, move |entry| entry.set_password(&credential)).await
}

pub async fn delete(provider: Provider) -> Result<(), Error> {
    with_entry(provider, |entry| match entry.delete_credential() {
        Err(keyring::Error::NoEntry) => Ok(()),
        result => result,
    })
    .await
}

/// Keychain access can block on an unlock prompt, so it must stay off the async threads.
async fn with_entry<T: Send + 'static>(
    provider: Provider,
    action: impl FnOnce(Entry) -> keyring::Result<T> + Send + 'static,
) -> Result<T, Error> {
    tauri::async_runtime::spawn_blocking(move || {
        Entry::new("ai-token-watcher", entry_name(provider)).and_then(action)
    })
    .await
    .map_err(|error| Error::KeychainFailed(error.to_string()))?
    .map_err(|error| Error::KeychainFailed(error.to_string()))
}
