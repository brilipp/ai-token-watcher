use crate::error::Error;
use keyring::Entry;

pub async fn load_admin_key() -> Result<Option<String>, Error> {
    with_entry(|entry| match entry.get_password() {
        Ok(key) => Ok(Some(key)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(error) => Err(error),
    })
    .await
}

pub async fn store_admin_key(key: String) -> Result<(), Error> {
    with_entry(move |entry| entry.set_password(&key)).await
}

pub async fn delete_admin_key() -> Result<(), Error> {
    with_entry(|entry| match entry.delete_credential() {
        Err(keyring::Error::NoEntry) => Ok(()),
        result => result,
    })
    .await
}

/// Keychain access can block on an unlock prompt, so it must stay off the async threads.
async fn with_entry<T: Send + 'static>(
    action: impl FnOnce(Entry) -> keyring::Result<T> + Send + 'static,
) -> Result<T, Error> {
    tauri::async_runtime::spawn_blocking(move || {
        Entry::new("ai-token-watcher", "anthropic-admin-key").and_then(action)
    })
    .await
    .map_err(|error| Error::KeychainFailed(error.to_string()))?
    .map_err(|error| Error::KeychainFailed(error.to_string()))
}
