const SERVICE: &str = "zato-pereveli-studio";

pub fn init() {
    // keyring v1 compatibility mode selects the platform-native store itself.
}

fn entry(provider_id: &str) -> Result<keyring::Entry, String> {
    keyring::Entry::new(SERVICE, provider_id)
        .map_err(|error| format!("Хранилище секретов недоступно: {error}"))
}

pub fn set(provider_id: &str, value: &str) -> Result<(), String> {
    if value.trim().is_empty() {
        return delete(provider_id);
    }
    entry(provider_id)?
        .set_password(value)
        .map_err(|error| format!("Не удалось сохранить API-ключ: {error}"))
}

pub fn get(provider_id: &str) -> Result<Option<String>, String> {
    match entry(provider_id)?.get_password() {
        Ok(value) if !value.is_empty() => Ok(Some(value)),
        Ok(_) => Ok(None),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(error) => Err(format!("Не удалось прочитать API-ключ: {error}")),
    }
}

pub fn delete(provider_id: &str) -> Result<(), String> {
    match entry(provider_id)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(error) => Err(format!("Не удалось удалить API-ключ: {error}")),
    }
}

pub fn status(provider_id: &str) -> bool {
    matches!(get(provider_id), Ok(Some(_)))
}
