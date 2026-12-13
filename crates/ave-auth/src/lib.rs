
use ave_security::{CredentialStore, SecurityError};
use ave_storage::{AveDatabase, StorageError};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use thiserror::Error;
use uuid::Uuid;

const CREDENTIAL_SERVICE: &str = "io.ave-launcher.auth";

#[derive(Debug, Error)]
pub enum AuthError {
    #[error("HTTP error during authentication: {0}")]
    Http(#[from] reqwest::Error),
    #[error("storage error: {0}")]
    Storage(#[from] StorageError),
    #[error("credential store error: {0}")]
    Security(#[from] SecurityError),
    #[error("invalid username: {0}")]
    InvalidUsername(String),
    #[error("account does not own Minecraft Java Edition")]
    NoMinecraftOwnership,
    #[error("authentication flow error: {0}")]
    Flow(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AccountKind {
    Microsoft,
    Offline,
}

impl AccountKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Microsoft => "microsoft",
            Self::Offline => "offline",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "microsoft" => Self::Microsoft,
            _ => Self::Offline,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccountProfile {
    pub id: String,
    pub username: String,
    pub uuid: String,
    pub kind: AccountKind,
    pub is_default: bool,
    pub last_used_iso: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MicrosoftTokenBundle {
    pub ms_access_token: String,
    pub ms_refresh_token: String,
    pub mc_access_token: String,
    pub expires_at_unix: i64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct DeviceCodePrompt {
    pub user_code: String,
    pub device_code: String,
    pub verification_uri: String,
    pub expires_in: u64,
    pub interval: u64,
    pub message: String,
}

pub struct AccountManager {
    db: Arc<AveDatabase>,
    creds: Arc<dyn CredentialStore>,
    http: reqwest::Client,
}

impl AccountManager {
    pub fn new(db: Arc<AveDatabase>, creds: Arc<dyn CredentialStore>) -> Result<Self, AuthError> {
        let http = reqwest::Client::builder()
            .user_agent("AVE-Launcher/1.0.0")
            .build()?;
        Ok(Self { db, creds, http })
    }

    pub fn list_accounts(&self) -> Result<Vec<AccountProfile>, AuthError> {
        let rows = self.db.list_account_rows()?;
        Ok(rows
            .into_iter()
            .map(|(id, username, uuid, kind, is_default, last_used_iso)| AccountProfile {
                id,
                username,
                uuid,
                kind: AccountKind::from_str(&kind),
                is_default,
                last_used_iso,
            })
            .collect())
    }

    pub fn create_offline_account(
        &self,
        username: &str,
        make_default: bool,
    ) -> Result<AccountProfile, AuthError> {
        let trimmed = username.trim();
        if trimmed.len() < 3 || trimmed.len() > 16 || !trimmed.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            return Err(AuthError::InvalidUsername(
                "Minecraft usernames must be 3-16 ASCII alphanumeric/underscore characters".into(),
            ));
        }

        let offline_seed = format!("OfflinePlayer:{trimmed}");
        let uuid = Uuid::new_v3(&Uuid::NAMESPACE_DNS, offline_seed.as_bytes()).to_string();
        let id = format!("offline-{trimmed}");
        let now = Utc::now().to_rfc3339();

        self.db.upsert_account_row(
            &id,
            trimmed,
            &uuid,
            AccountKind::Offline.as_str(),
            make_default,
            &now,
        )?;

        Ok(AccountProfile {
            id,
            username: trimmed.to_string(),
            uuid,
            kind: AccountKind::Offline,
            is_default: make_default,
            last_used_iso: now,
        })
    }

    pub fn set_default_account(&self, account_id: &str) -> Result<(), AuthError> {
        let accounts = self.list_accounts()?;
        if let Some(acc) = accounts.into_iter().find(|a| a.id == account_id) {
            self.db.upsert_account_row(
                &acc.id,
                &acc.username,
                &acc.uuid,
                acc.kind.as_str(),
                true,
                &Utc::now().to_rfc3339(),
            )?;
        }
        Ok(())
    }

    pub fn remove_account(&self, account_id: &str) -> Result<(), AuthError> {
        self.creds.delete_secret(CREDENTIAL_SERVICE, account_id)?;
        self.db.delete_account(account_id)?;
        Ok(())
    }

    pub fn store_ms_tokens(
        &self,
        account_id: &str,
        bundle: &MicrosoftTokenBundle,
    ) -> Result<(), AuthError> {
        let json = serde_json::to_string(bundle)
            .map_err(|e| AuthError::Flow(format!("token serialize error: {e}")))?;
        self.creds.store_secret(CREDENTIAL_SERVICE, account_id, &json)?;
        Ok(())
    }

    pub fn load_ms_tokens(&self, account_id: &str) -> Result<Option<MicrosoftTokenBundle>, AuthError> {
        let Some(raw) = self.creds.load_secret(CREDENTIAL_SERVICE, account_id)? else {
            return Ok(None);
        };
        let bundle = serde_json::from_str(&raw)
            .map_err(|e| AuthError::Flow(format!("token parse error: {e}")))?;
        Ok(Some(bundle))
    }

    pub fn microsoft_authorize_url(_client_id: &str) -> String {
        "https://www.microsoft.com/link".to_string()
    }

    pub async fn start_device_code_flow(&self, client_id: &str) -> Result<DeviceCodePrompt, AuthError> {
        let resp = self
            .http
            .post("https://login.microsoftonline.com/consumers/oauth2/v2.0/devicecode")
            .form(&[
                ("client_id", client_id),
                ("scope", "XboxLive.signin offline_access"),
            ])
            .send()
            .await?
            .error_for_status()?
            .json::<serde_json::Value>()
            .await?;

        Ok(DeviceCodePrompt {
            device_code: resp["device_code"]
                .as_str()
                .ok_or_else(|| AuthError::Flow("missing device_code".into()))?
                .to_string(),
            user_code: resp["user_code"]
                .as_str()
                .ok_or_else(|| AuthError::Flow("missing user_code".into()))?
                .to_string(),
            verification_uri: resp["verification_uri"]
                .as_str()
                .unwrap_or("https://www.microsoft.com/link")
                .to_string(),
            interval: resp["interval"].as_u64().unwrap_or(3).max(2),
            expires_in: resp["expires_in"].as_u64().unwrap_or(600),
            message: resp["message"].as_str().unwrap_or("").to_string(),
        })
    }

    pub async fn poll_device_code_once(
        &self,
        client_id: &str,
        device_code: &str,
    ) -> Result<Option<AccountProfile>, AuthError> {
        let resp = self
            .http
            .post("https://login.microsoftonline.com/consumers/oauth2/v2.0/token")
            .form(&[
                ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
                ("client_id", client_id),
                ("device_code", device_code),
            ])
            .send()
            .await?
            .json::<serde_json::Value>()
            .await?;

        if let Some(err) = resp["error"].as_str() {
            if err == "authorization_pending" || err == "slow_down" {
                return Ok(None);
            }
            let desc = resp["error_description"].as_str().unwrap_or(err);
            return Err(AuthError::Flow(desc.to_string()));
        }

        let ms_access = resp["access_token"]
            .as_str()
            .ok_or_else(|| AuthError::Flow("missing ms access_token".into()))?
            .to_string();
        let ms_refresh = resp["refresh_token"].as_str().unwrap_or("").to_string();
        let profile = self.finish_microsoft_auth(ms_access, ms_refresh).await?;
        Ok(Some(profile))
    }

    pub async fn complete_microsoft_oauth_code(
        &self,
        client_id: &str,
        code_or_url: &str,
    ) -> Result<AccountProfile, AuthError> {
        let code = if let Some(idx) = code_or_url.find("code=") {
            let rest = &code_or_url[idx + 5..];
            rest.split('&').next().unwrap_or(rest).trim().to_string()
        } else {
            code_or_url.trim().to_string()
        };
        if code.is_empty() {
            return Err(AuthError::Flow("empty authorization code".into()));
        }

        let ms_resp = self
            .http
            .post("https://login.live.com/oauth20_token.srf")
            .form(&[
                ("client_id", client_id),
                ("code", code.as_str()),
                ("grant_type", "authorization_code"),
                ("redirect_uri", "https://login.live.com/oauth20_desktop.srf"),
            ])
            .send()
            .await?
            .error_for_status()?
            .json::<serde_json::Value>()
            .await?;

        let ms_access = ms_resp["access_token"]
            .as_str()
            .ok_or_else(|| AuthError::Flow("missing ms access_token".into()))?
            .to_string();
        let ms_refresh = ms_resp["refresh_token"].as_str().unwrap_or("").to_string();

        self.finish_microsoft_auth(ms_access, ms_refresh).await
    }

    async fn finish_microsoft_auth(
        &self,
        ms_access: String,
        ms_refresh: String,
    ) -> Result<AccountProfile, AuthError> {

        let xbl_body = serde_json::json!({
            "Properties": {
                "AuthMethod": "RPS",
                "SiteName": "user.auth.xboxlive.com",
                "RpsTicket": format!("d={ms_access}")
            },
            "RelyingParty": "http://auth.xboxlive.com",
            "TokenType": "JWT"
        });
        let xbl_resp = self
            .http
            .post("https://user.auth.xboxlive.com/user/authenticate")
            .json(&xbl_body)
            .send()
            .await?
            .error_for_status()?
            .json::<serde_json::Value>()
            .await?;

        let xbl_token = xbl_resp["Token"]
            .as_str()
            .ok_or_else(|| AuthError::Flow("missing XBL token".into()))?;
        let user_hash = xbl_resp["DisplayClaims"]["xui"][0]["uhs"]
            .as_str()
            .ok_or_else(|| AuthError::Flow("missing XBL user hash".into()))?;

        let xsts_body = serde_json::json!({
            "Properties": {
                "SandboxId": "RETAIL",
                "UserTokens": [xbl_token]
            },
            "RelyingParty": "rp://api.minecraftservices.com/",
            "TokenType": "JWT"
        });
        let xsts_resp = self
            .http
            .post("https://xsts.auth.xboxlive.com/xsts/authorize")
            .json(&xsts_body)
            .send()
            .await?
            .error_for_status()?
            .json::<serde_json::Value>()
            .await?;

        let xsts_token = xsts_resp["Token"]
            .as_str()
            .ok_or_else(|| AuthError::Flow("missing XSTS token".into()))?;

        let mc_login_body = serde_json::json!({
            "identityToken": format!("XBL3.0 x={user_hash};{xsts_token}")
        });
        let mc_resp = self
            .http
            .post("https://api.minecraftservices.com/authentication/login_with_xbox")
            .json(&mc_login_body)
            .send()
            .await?
            .error_for_status()?
            .json::<serde_json::Value>()
            .await?;

        let mc_token = mc_resp["access_token"]
            .as_str()
            .ok_or_else(|| AuthError::Flow("missing Minecraft access_token".into()))?
            .to_string();
        let expires_in = mc_resp["expires_in"].as_i64().unwrap_or(86400);

        let prof = self
            .http
            .get("https://api.minecraftservices.com/minecraft/profile")
            .bearer_auth(&mc_token)
            .send()
            .await?
            .error_for_status()?
            .json::<serde_json::Value>()
            .await?;

        let username = prof["name"]
            .as_str()
            .ok_or(AuthError::NoMinecraftOwnership)?
            .to_string();
        let uuid = prof["id"]
            .as_str()
            .ok_or(AuthError::NoMinecraftOwnership)?
            .to_string();

        let id = format!("msa-{uuid}");
        let now = Utc::now().to_rfc3339();

        self.store_ms_tokens(
            &id,
            &MicrosoftTokenBundle {
                ms_access_token: ms_access,
                ms_refresh_token: ms_refresh,
                mc_access_token: mc_token,
                expires_at_unix: Utc::now().timestamp() + expires_in,
            },
        )?;

        self.db.upsert_account_row(
            &id,
            &username,
            &uuid,
            AccountKind::Microsoft.as_str(),
            true,
            &now,
        )?;

        Ok(AccountProfile {
            id,
            username,
            uuid,
            kind: AccountKind::Microsoft,
            is_default: true,
            last_used_iso: now,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ave_security::MemoryCredentialStore;

    #[test]
    fn offline_account_and_secure_token_storage() {
        let db = Arc::new(AveDatabase::open_in_memory().unwrap());
        let creds = Arc::new(MemoryCredentialStore::new());
        let mgr = AccountManager::new(db, creds).unwrap();

        let acc = mgr.create_offline_account("akm_offline", true).unwrap();
        assert_eq!(acc.username, "akm_offline");
        assert!(acc.is_default);

        let bundle = MicrosoftTokenBundle {
            ms_access_token: "ms-access".into(),
            ms_refresh_token: "ms-refresh".into(),
            mc_access_token: "mc-jwt".into(),
            expires_at_unix: 1_900_000_000,
        };
        mgr.store_ms_tokens(&acc.id, &bundle).unwrap();
        let loaded = mgr.load_ms_tokens(&acc.id).unwrap().unwrap();
        assert_eq!(loaded.mc_access_token, "mc-jwt");
    }
}
