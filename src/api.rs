use serde::{Deserialize, Serialize};
use std::sync::OnceLock;
use std::time::Duration;

static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();

pub fn client() -> &'static reqwest::Client {
    CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .timeout(Duration::from_secs(10))
            .user_agent(concat!("ferrosa-launcher/", env!("CARGO_PKG_VERSION")))
            .build()
            .expect("failed to build http client")
    })
}

pub fn base_url() -> String {
    std::env::var("FERROSA_API").unwrap_or_else(|_| "https://auth.playferrosa.com".to_string())
}

#[derive(Debug, Clone)]
pub struct ApiError {
    pub kind: &'static str,
    pub message: String,
    pub status: Option<u16>,
}

impl ApiError {
    pub fn io(message: String) -> Self {
        Self { kind: "io", message, status: None }
    }

    pub fn integrity(message: String) -> Self {
        Self { kind: "integrity", message, status: None }
    }

    pub fn archive(message: String) -> Self {
        Self { kind: "archive", message, status: None }
    }

    pub fn keychain(message: String) -> Self {
        Self { kind: "keychain", message, status: None }
    }

    pub fn offline(error: reqwest::Error) -> Self {
        Self { kind: "offline", message: error.to_string(), status: None }
    }

    pub fn http(status: u16) -> Self {
        Self { kind: "http", message: format!("master returned {status}"), status: Some(status) }
    }

    pub fn decode(error: reqwest::Error) -> Self {
        Self { kind: "decode", message: error.to_string(), status: None }
    }

    pub fn explain(&self) -> String {
        let copy = match self.kind {
            "offline" => "NO ROUTE TO MASTER.",
            "keychain" => "THE OS KEYCHAIN REFUSED TO STORE THE SESSION.",
            "integrity" => "THE DOWNLOAD FAILED ITS HASH CHECK.",
            "archive" => "THE CLIENT ARCHIVE IS MALFORMED.",
            "decode" => "MASTER SENT SOMETHING THIS BUILD CANNOT READ.",
            "io" => "THE DISK REFUSED THE WRITE.",
            _ => "",
        };

        if !copy.is_empty() {
            return copy.to_string();
        }

        match self.status {
            Some(401) => "REJECTED. CHECK THE CODE AND TRY AGAIN.".to_string(),
            Some(409) => "KEY LIMIT REACHED. REVOKE ONE FIRST.".to_string(),
            Some(429) => "TOO MANY ATTEMPTS. WAIT AND RETRY.".to_string(),
            Some(status) => format!("MASTER REFUSED THE REQUEST ({status})."),
            None => self.message.to_uppercase(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ServerListing {
    pub name: String,
    pub address: String,
    pub port: u16,
    pub version: String,
    pub mode: String,
    pub client_mode: String,
    pub map: String,
    pub players: u8,
    pub max_players: u8,
    pub password: bool,
    pub voice_chat: bool,
    pub stale_for: u32,
}

impl ServerListing {
    pub fn key(&self) -> String {
        format!("{}:{}", self.address, self.port)
    }
}

pub async fn fetch_servers() -> Result<Vec<ServerListing>, ApiError> {
    let response = client()
        .get(format!("{}/serverlist", base_url()))
        .send()
        .await
        .map_err(ApiError::offline)?;

    if !response.status().is_success() {
        return Err(ApiError::http(response.status().as_u16()));
    }

    response.json().await.map_err(ApiError::decode)
}
