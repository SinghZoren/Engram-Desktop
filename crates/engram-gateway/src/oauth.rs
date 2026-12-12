use anyhow::{Context, Result, ensure};
use engram_protocol::oauth_proof;
use reqwest::Url;
use serde_json::Value;
use std::{
    env,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
pub struct OAuth {
    pub issuer: String,
    endpoint: String,
    user: String,
    password: String,
    client: reqwest::Client,
}
pub fn https(raw: &str) -> Result<Url> {
    let url = Url::parse(raw)?;
    ensure!(
        url.scheme() == "https"
            && url.host_str().is_some()
            && url.username().is_empty()
            && url.password().is_none()
            && url.query().is_none()
            && url.fragment().is_none(),
        "Expected an HTTPS URL without credentials, query or fragment"
    );
    Ok(url)
}
impl OAuth {
    pub fn load() -> Result<Option<Self>> {
        let Ok(issuer) = env::var("ENGRAM_ISSUER") else {
            return Ok(None);
        };
        https(&issuer)?;
        let endpoint = env::var("ENGRAM_INTROSPECTION_URL")?;
        https(&endpoint)?;
        let user = env::var("ENGRAM_INTROSPECTION_CLIENT")?;
        let password = env::var("ENGRAM_INTROSPECTION_SECRET")?;
        ensure!(
            !user.is_empty() && !password.is_empty(),
            "Missing confidential client"
        );
        let client = reqwest::Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(6))
            .build()?;
        Ok(Some(Self {
            issuer,
            endpoint,
            user,
            password,
            client,
        }))
    }
    pub async fn verify(&self, token: &str, aud: &str) -> Result<String> {
        let mut response = self
            .client
            .post(&self.endpoint)
            .basic_auth(&self.user, Some(&self.password))
            .form(&[("token", token), ("token_type_hint", "access_token")])
            .send()
            .await?
            .error_for_status()?;
        let mut body = Vec::new();
        while let Some(chunk) = response.chunk().await? {
            ensure!(body.len() + chunk.len() <= 65536, "Response too large");
            body.extend(chunk);
        }
        let data = serde_json::from_slice(&body)?;
        claims(
            &data,
            &self.issuer,
            aud,
            SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs(),
        )
    }
}
fn claims(data: &Value, issuer: &str, aud: &str, now: u64) -> Result<String> {
    ensure!(
        data["active"] == true
            && data["iss"] == issuer
            && (data["aud"] == aud
                || data["aud"]
                    .as_array()
                    .is_some_and(|xs| xs.iter().any(|v| v == aud))),
        "Invalid token audience or issuer"
    );
    ensure!(
        data["exp"].as_u64().is_some_and(|n| n > now)
            && (data["nbf"].is_null() || data["nbf"].as_u64().is_some_and(|n| n <= now)),
        "Token expired or inactive"
    );
    ensure!(
        data["scope"]
            .as_str()
            .is_some_and(|s| s.split_whitespace().any(|scope| scope == "engram")),
        "Missing scope"
    );
    let sub = data["sub"].as_str().context("Missing subject")?;
    let client = data["client_id"].as_str().context("Missing client")?;
    ensure!(!client.is_empty() && !sub.is_empty(), "Missing identity");
    Ok(oauth_proof(issuer, sub, client))
}
#[test]
fn require_issuer_audience_lifetime_scope_and_identity() {
    let v = serde_json::json!({"active":true,"iss":"https://auth.example","aud":["https://host/mcp"],"scope":"engram","sub":"a","client_id":"b","exp":200});
    let check = |data: &Value| claims(data, "https://auth.example", "https://host/mcp", 100);
    assert!(check(&v).is_ok());
    for key in ["active", "iss", "aud", "scope", "sub", "client_id", "exp"] {
        let mut bad = v.clone();
        bad[key] = Value::Null;
        assert!(check(&bad).is_err());
    }
    let mut expired = v;
    expired["exp"] = Value::from(99);
    assert!(check(&expired).is_err());
}
