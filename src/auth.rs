use crate::api::{ApiError, base_url, client};
use keyring::Entry;
use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

const SERVICE: &str = "com.playferrosa.launcher";
const ACCOUNT: &str = "session";
const GRACE_SECONDS: i64 = 7 * 24 * 60 * 60;

static SESSION: Mutex<Option<Stored>> = Mutex::new(None);

#[derive(Serialize, Deserialize, Clone)]
struct Stored {
    token: String,
    email: String,
    verified_at: i64,
}

#[derive(Clone, Default, Debug)]
pub struct AuthState {
    pub signed_in: bool,
    pub email: Option<String>,
    pub stale: bool,
}

pub fn token() -> Option<String> {
    SESSION.lock().unwrap().as_ref().map(|stored| stored.token.clone())
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs() as i64)
        .unwrap_or(0)
}

fn entry() -> Result<Entry, ApiError> {
    Entry::new(SERVICE, ACCOUNT).map_err(|error| ApiError::keychain(error.to_string()))
}

fn save(stored: &Stored) -> Result<(), ApiError> {
    let encoded = serde_json::to_string(stored).map_err(|error| ApiError::keychain(error.to_string()))?;

    entry()?
        .set_password(&encoded)
        .map_err(|error| ApiError::keychain(error.to_string()))
}

fn load() -> Option<Stored> {
    let encoded = entry().ok()?.get_password().ok()?;

    serde_json::from_str(&encoded).ok()
}

fn forget() {
    if let Ok(entry) = entry() {
        let _ = entry.delete_credential();
    }
}

#[derive(Deserialize)]
struct VerifyResponse {
    token: String,
}

#[derive(Deserialize)]
struct MeResponse {
    email: String,
}

pub async fn request_code(email: String) -> Result<(), ApiError> {
    let response = client()
        .post(format!("{}/auth/login", base_url()))
        .json(&serde_json::json!({ "email": email }))
        .send()
        .await
        .map_err(ApiError::offline)?;

    if !response.status().is_success() {
        return Err(ApiError::http(response.status().as_u16()));
    }

    Ok(())
}

pub async fn verify(email: String, code: u32) -> Result<AuthState, ApiError> {
    let response = client()
        .post(format!("{}/auth/verify", base_url()))
        .json(&serde_json::json!({ "email": email, "code": code }))
        .send()
        .await
        .map_err(ApiError::offline)?;

    if !response.status().is_success() {
        return Err(ApiError::http(response.status().as_u16()));
    }

    let verified: VerifyResponse = response.json().await.map_err(ApiError::decode)?;

    let stored = Stored { token: verified.token, email: email.clone(), verified_at: now() };

    save(&stored)?;
    *SESSION.lock().unwrap() = Some(stored);

    Ok(AuthState { signed_in: true, email: Some(email), stale: false })
}

pub async fn state() -> Result<AuthState, ApiError> {
    let stored = match SESSION.lock().unwrap().clone().or_else(load) {
        Some(stored) => stored,
        None => return Ok(AuthState::default()),
    };

    let response = client()
        .get(format!("{}/auth/me", base_url()))
        .bearer_auth(&stored.token)
        .send()
        .await;

    match response {
        Ok(response) if response.status().is_success() => {
            let me: MeResponse = response.json().await.map_err(ApiError::decode)?;

            let refreshed = Stored { token: stored.token, email: me.email.clone(), verified_at: now() };

            let _ = save(&refreshed);
            *SESSION.lock().unwrap() = Some(refreshed);

            Ok(AuthState { signed_in: true, email: Some(me.email), stale: false })
        }

        Ok(_) => {
            forget();
            *SESSION.lock().unwrap() = None;

            Ok(AuthState::default())
        }

        Err(_) if now() - stored.verified_at < GRACE_SECONDS => {
            let email = stored.email.clone();
            *SESSION.lock().unwrap() = Some(stored);

            Ok(AuthState { signed_in: true, email: Some(email), stale: true })
        }

        Err(error) => Err(ApiError::offline(error)),
    }
}

pub async fn logout() -> AuthState {
    let token = token();

    *SESSION.lock().unwrap() = None;
    forget();

    if let Some(token) = token {
        let _ = client()
            .post(format!("{}/auth/logout", base_url()))
            .bearer_auth(token)
            .send()
            .await;
    }

    AuthState::default()
}
