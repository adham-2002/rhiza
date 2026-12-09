use crate::ProviderError;
use std::collections::HashMap;
use std::sync::Mutex;

/// Account-scoped credential store abstraction (backed by Windows Credential Manager in desktop).
pub trait CredentialStore: Send + Sync {
    fn store_secret(&self, account_id: &str, secret: &str) -> Result<(), ProviderError>;
    fn load_secret(&self, account_id: &str) -> Result<Option<String>, ProviderError>;
    fn delete_secret(&self, account_id: &str) -> Result<(), ProviderError>;
}

#[derive(Debug, Default)]
pub struct InMemoryCredentialStore {
    secrets: Mutex<HashMap<String, String>>,
}

impl CredentialStore for InMemoryCredentialStore {
    fn store_secret(&self, account_id: &str, secret: &str) -> Result<(), ProviderError> {
        self.secrets
            .lock()
            .expect("cred lock")
            .insert(account_id.to_string(), secret.to_string());
        Ok(())
    }

    fn load_secret(&self, account_id: &str) -> Result<Option<String>, ProviderError> {
        Ok(self
            .secrets
            .lock()
            .expect("cred lock")
            .get(account_id)
            .cloned())
    }

    fn delete_secret(&self, account_id: &str) -> Result<(), ProviderError> {
        self.secrets.lock().expect("cred lock").remove(account_id);
        Ok(())
    }
}
