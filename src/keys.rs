use crate::api::{ApiError, base_url, client};
use crate::auth;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ServerlistKey {
    pub id: String,
    pub label: Option<String>,
    #[serde(rename = "createdAt")]
    pub created_at: String,
    #[serde(rename = "revokedAt")]
    pub revoked_at: Option<String>,
    pub servers: u32,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct CreatedKey {
    pub id: String,
    pub label: Option<String>,
    #[serde(rename = "createdAt")]
    pub created_at: String,
    pub token: String,
}

fn session() -> Result<String, ApiError> {
    auth::token().ok_or_else(|| ApiError::http(401))
}

pub async fn serverlist_keys() -> Result<Vec<ServerlistKey>, ApiError> {
    let response = client()
        .get(format!("{}/serverlist/keys", base_url()))
        .bearer_auth(session()?)
        .send()
        .await
        .map_err(ApiError::offline)?;

    if !response.status().is_success() {
        return Err(ApiError::http(response.status().as_u16()));
    }

    response.json().await.map_err(ApiError::decode)
}

pub async fn create_serverlist_key(label: String) -> Result<CreatedKey, ApiError> {
    let response = client()
        .post(format!("{}/serverlist/keys", base_url()))
        .bearer_auth(session()?)
        .json(&serde_json::json!({ "label": label }))
        .send()
        .await
        .map_err(ApiError::offline)?;

    if !response.status().is_success() {
        return Err(ApiError::http(response.status().as_u16()));
    }

    response.json().await.map_err(ApiError::decode)
}

pub async fn revoke_serverlist_key(id: String) -> Result<(), ApiError> {
    let response = client()
        .delete(format!("{}/serverlist/keys/{id}", base_url()))
        .bearer_auth(session()?)
        .send()
        .await
        .map_err(ApiError::offline)?;

    if !response.status().is_success() {
        return Err(ApiError::http(response.status().as_u16()));
    }

    Ok(())
}
