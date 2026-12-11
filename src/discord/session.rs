use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

const TOKEN_URL: &str = "https://discord.com/api/oauth2/token";

#[derive(Serialize, Deserialize)]
pub struct Session {
    pub access_token: String,
    expires_at: DateTime<Utc>,
    refresh_token: String,
}

#[derive(Serialize, Deserialize)]
pub struct TokenResponse {
    access_token: String,
    expires_in: i64,
    refresh_token: String,
}

fn get_cache_path() -> std::path::PathBuf {
    dotenvy::var("DISCORD_SESSION_CACHE")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| {
            directories::ProjectDirs::from("com", "flonc", "discord-ipc-bridge")
                .map(|dirs| dirs.cache_dir().to_path_buf())
                .unwrap_or_else(|| ".".into())
        })
}

async fn request_token(params: &[(&str, &str)]) -> Result<TokenResponse> {
    reqwest::Client::new()
        .post(TOKEN_URL)
        .form(params)
        .send()
        .await
        .context("Failed to send token request")?
        .error_for_status()
        .context("Token request was rejected")?
        .json()
        .await
        .context("Failed to parse token response")
}

impl Session {
    fn from_response(response: TokenResponse) -> Session {
        Session {
            access_token: response.access_token,
            expires_at: Utc::now() + chrono::Duration::seconds(response.expires_in),
            refresh_token: response.refresh_token,
        }
    }

    pub async fn from_auth_code(
        auth_code: String,
        client_id: &str,
        client_secret: &str,
    ) -> Result<Session> {
        let response = request_token(&[
            ("client_id", client_id),
            ("client_secret", client_secret),
            ("grant_type", "authorization_code"),
            ("code", &auth_code),
            ("redirect_uri", "http://127.0.0.1"),
        ])
        .await
        .context("Failed to exchange auth code for token")?;

        Ok(Session::from_response(response))
    }

    pub async fn from_cache(client_id: &str, client_secret: &str) -> Result<Session> {
        // Try to read from cache file
        let cache_file_path = get_cache_path().join("session_cache.json");

        tracing::info!(path = ?cache_file_path, "Reading session from cache");

        let raw = tokio::fs::read(&cache_file_path)
            .await
            .with_context(|| format!("Failed to read cache file {}", cache_file_path.display()))?;
        let session: Session =
            serde_json::from_slice(&raw).context("Failed to parse cache file")?;

        // Check to see if its expired
        if session.expires_at > Utc::now() {
            return Ok(session);
        }

        tracing::info!("Token expired, refreshing");

        // Get new session from refresh token
        let response = request_token(&[
            ("client_id", client_id),
            ("client_secret", client_secret),
            ("grant_type", "refresh_token"),
            ("refresh_token", &session.refresh_token),
        ])
        .await
        .context("Failed to refresh token")?;

        let session = Session::from_response(response);

        // Cache the new session
        if let Err(e) = session.cache().await {
            tracing::warn!(error = format!("{e:#}"), "Failed to cache refreshed session");
        }

        Ok(session)
    }

    pub async fn cache(&self) -> Result<()> {
        let cache_path = get_cache_path();

        tokio::fs::create_dir_all(&cache_path)
            .await
            .with_context(|| format!("Failed to create cache dir {}", cache_path.display()))?;

        let json = serde_json::to_vec(self).context("Failed to serialize session")?;
        tokio::fs::write(cache_path.join("session_cache.json"), json)
            .await
            .context("Failed to write cache file")?;

        Ok(())
    }
}
