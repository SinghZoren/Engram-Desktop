use super::*;
use std::{process::Stdio, sync::Arc};
use tokio::{process::Child, sync::Mutex};

#[derive(Clone, Default)]
pub struct Gateway(Arc<Mutex<Option<(u16, Child)>>>);

const SETTINGS: &str = "gateway-settings.json";

#[derive(serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
struct Settings {
    port: u16,
    public_url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    keycloak: Option<String>,
}

impl Settings {
    fn new(port: u16, origin: &str) -> Result<Self> {
        ensure!(port >= 1024, "Enter a port from 1024 to 65535");
        let origin = origin.trim();
        let public_url = if origin.is_empty() {
            String::new()
        } else {
            let error = "Enter an HTTPS origin without a path or credentials";
            let url = reqwest::Url::parse(origin).context(error)?;
            ensure!(
                url.scheme() == "https"
                    && url.username().is_empty()
                    && url.password().is_none()
                    && url.path() == "/"
                    && url.query().is_none()
                    && url.fragment().is_none()
                    && origin.len() <= 2048,
                error
            );
            url.origin().ascii_serialization()
        };
        Ok(Self {
            port,
            public_url,
            keycloak: None,
        })
    }

    fn load(profile: &Path) -> Result<Option<Self>> {
        let bytes = match std::fs::read(profile.join(SETTINGS)) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e.into()),
        };
        let saved: Self = serde_json::from_slice(&bytes)?;
        let mut checked = Self::new(saved.port, &saved.public_url)?;
        checked.keycloak = saved.keycloak.map(|s| realm(&s)).transpose()?;
        Ok(Some(checked))
    }

    fn save(&self, profile: &Path) -> Result<()> {
        let temp = profile.join(format!("gateway-settings-{}.tmp", uid()));
        let result = vault::durable_file(&temp, &serde_json::to_vec(self)?)
            .and_then(|()| std::fs::rename(&temp, profile.join(SETTINGS)).map_err(Into::into));
        if result.is_err() {
            let _ = std::fs::remove_file(temp);
        }
        result.context("Could not save gateway settings in the local profile")
    }
}

const GATEWAY_CLIENT: &str = "engram-gateway";

fn realm(input: &str) -> Result<String> {
    let raw = input.trim().trim_end_matches('/');
    let raw = raw
        .strip_suffix("/.well-known/openid-configuration")
        .unwrap_or(raw);
    let message = "Copy the issuer from Keycloak → Realm settings → OpenID Endpoint Configuration. It ends in /realms/your-realm.";
    let url = reqwest::Url::parse(raw).context(message)?;
    let (_, name) = url.path().rsplit_once("/realms/").context(message)?;
    ensure!(
        raw.len() <= 512
            && url.scheme() == "https"
            && url.username().is_empty()
            && url.password().is_none()
            && url.query().is_none()
            && url.fragment().is_none()
            && !name.is_empty()
            && !name.contains('/')
            && name != "master",
        message
    );
    Ok(url.to_string())
}

// Bind the saved credential to the exact issuer and local profile. Changing
// a JSON setting must never forward an existing secret to a different host.
fn credential_account(profile: &Path, issuer: &str) -> String {
    let name = json!(["keycloak-v1", profile.to_string_lossy(), issuer]);
    format!("oauth-{}", engram_protocol::digest(&name.to_string()))
}

fn entry(account: &str) -> Result<keyring::Entry> {
    keyring::Entry::new("org.engram.desktop", account)
        .context("Unlock the system credential store and try again.")
}

fn configure_login(process: &mut tokio::process::Command, issuer: &str, secret: String) {
    process
        .env("ENGRAM_ISSUER", issuer)
        .env(
            "ENGRAM_INTROSPECTION_URL",
            format!("{issuer}/protocol/openid-connect/token/introspect"),
        )
        .env("ENGRAM_INTROSPECTION_CLIENT", GATEWAY_CLIENT)
        .env("ENGRAM_INTROSPECTION_SECRET", secret);
}

fn save_login<E: std::borrow::Borrow<keyring::Entry>>(
    profile: &Path,
    issuer: Option<String>,
    secret: String,
    open: impl FnOnce(&str) -> Result<E>,
) -> Result<Value> {
    let mut settings =
        Settings::load(profile)?.context("Save your public origin in Connections first.")?;
    if let Some(input) = issuer {
        ensure!(
            !settings.public_url.is_empty(),
            "Save your public HTTPS origin in Connections first."
        );
        let issuer = realm(&input)?;
        ensure!(
            settings
                .keycloak
                .as_ref()
                .is_none_or(|current| current == &issuer),
            "Remove the current sign-in settings before switching to a different realm."
        );
        ensure!(
            !secret.trim().is_empty()
                && secret.len() <= 1024
                && !secret.contains(['\0', '\n', '\r']),
            "Paste the engram-gateway client secret from Keycloak’s Credentials tab."
        );
        let credential = open(&credential_account(profile, &issuer))?;
        let credential = credential.borrow();
        credential
            .set_password(secret.trim())
            .context("Could not store the gateway secret. Unlock your system credential store.")?;
        if settings.keycloak.is_none() {
            settings.keycloak = Some(issuer);
            if let Err(error) = settings.save(profile) {
                let _ = credential.delete_credential();
                return Err(error);
            }
        }
    } else if let Some(issuer) = settings.keycloak.take() {
        let credential = open(&credential_account(profile, &issuer))?;
        match credential.borrow().delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => (),
            Err(_) => bail!("Unlock the system credential store to remove this credential."),
        }
        settings.save(profile)?;
    }
    Ok(json!(settings))
}

async fn probe(port: u16) -> Result<Value> {
    let response = reqwest::Client::builder()
        .no_proxy()
        .timeout(Duration::from_millis(600))
        .redirect(reqwest::redirect::Policy::none())
        .build()?
        .get(format!("http://127.0.0.1:{port}/health"))
        .send()
        .await?;
    ensure!(
        response.status().is_success() && response.content_length().is_some_and(|n| n < 4096),
        "Invalid health response"
    );
    let data: Value = response.json().await?;
    ensure!(data["service"] == "engram-gateway", "Unexpected service");
    Ok(data)
}
impl Gateway {
    pub async fn login(&self, issuer: Option<String>, secret: String) -> Result<Value> {
        let _guard = self.0.lock().await;
        ensure!(
            std::env::var_os("ENGRAM_ISSUER").is_none(),
            "OAuth is configured by your service environment. Manage it there."
        );
        tokio::task::spawn_blocking(move || {
            let profile = engram_protocol::data_dir()?;
            save_login(&profile, issuer, secret, entry)
        })
        .await?
    }

    pub async fn control(&self, action: &str, requested: u16, public_url: &str) -> Result<Value> {
        ensure!(requested >= 1024, "Enter a port from 1024 to 65535");
        let mut guard = self.0.lock().await;
        if let Some((_, child)) = guard.as_mut()
            && child.try_wait()?.is_some()
        {
            *guard = None;
        }
        let profile = engram_protocol::data_dir()?;
        let saved = match action {
            "save" | "start" => {
                let mut next = Settings::new(requested, public_url)?;
                next.keycloak = Settings::load(&profile)?.and_then(|s| s.keycloak);
                Some(next)
            }
            "stop" => Settings::load(&profile).unwrap_or_default(),
            _ => Settings::load(&profile).context(
                "Cannot read gateway settings. Save the correct port and HTTPS origin again.",
            )?,
        };
        let port = if action == "resume" {
            saved
                .as_ref()
                .context("Save your gateway settings in Connections first.")?
                .port
        } else if action == "detect" {
            std::env::var("ENGRAM_GATEWAY_PORT")
                .ok()
                .and_then(|s| s.parse::<u16>().ok())
                .filter(|p| *p >= 1024)
                .or_else(|| saved.as_ref().map(|s| s.port))
                .unwrap_or(requested)
        } else {
            requested
        };
        let port = guard.as_ref().map_or(port, |p| p.0);
        match action {
            "detect" | "status" | "diagnose" => {}
            "save" => saved.as_ref().unwrap().save(&profile)?,
            "stop" => {
                let (_, mut child) = guard
                    .take()
                    .context("Manage this gateway with its original service manager")?;
                child.kill().await?;
            }
            "resume" if guard.is_some() => {}
            "start" | "resume" => {
                ensure!(
                    guard.is_none(),
                    "Stop the managed gateway before restarting it"
                );
                let path = std::env::current_exe()?
                    .with_file_name(format!("engram-gateway{}", std::env::consts::EXE_SUFFIX));
                let mut process = tokio::process::Command::new(path);
                let settings = saved.as_ref().unwrap();
                if !settings.public_url.is_empty() {
                    process.env("ENGRAM_PUBLIC_URL", &settings.public_url);
                    if let Some(issuer) = &settings.keycloak
                        && std::env::var_os("ENGRAM_ISSUER").is_none()
                    {
                        let account = credential_account(&profile, issuer);
                        let secret = tokio::task::spawn_blocking(move || {
                            entry(&account)?.get_password().context("Could not load the gateway secret. Unlock the credential store or save OAuth setup again.")
                        }).await??;
                        configure_login(&mut process, issuer, secret);
                    }
                }
                #[cfg(windows)]
                process.creation_flags(0x08000000);
                let mut child = process
                    .kill_on_drop(true)
                    .env("ENGRAM_GATEWAY_PORT", port.to_string())
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn()
                    .context("Install engram-gateway alongside the daemon")?;
                let mut ready = false;
                for _ in 0..20 {
                    tokio::time::sleep(Duration::from_millis(75)).await;
                    ensure!(
                        child.try_wait()?.is_none(),
                        "Gateway failed to start. Check the port and HTTPS settings."
                    );
                    if probe(port).await.is_ok() {
                        ready = true;
                        break;
                    }
                }
                ensure!(
                    ready && child.try_wait()?.is_none(),
                    "Gateway failed to start. Check the port and HTTPS settings."
                );
                if action == "start" {
                    settings.save(&profile)?;
                }
                *guard = Some((port, child));
            }
            _ => bail!("Unknown gateway action"),
        }
        let health = probe(port).await.ok();
        let diagnostic = if action == "diagnose" {
            let origin = saved.as_ref().map(|v| v.public_url.as_str()).unwrap_or("");
            let local = health.as_ref().and_then(|v| v["endpoint"].as_str());
            Some(diagnose(origin, local).await)
        } else {
            None
        };
        Ok(
            json!({"diagnostic":diagnostic,"managed":guard.is_some(),"port":port,"health":health,"saved":saved,"environment_oauth":std::env::var_os("ENGRAM_ISSUER").is_some()}),
        )
    }
}

// Only the owner can initiate this probe. Never send credentials or follow redirects.
async fn diagnose(origin: &str, local: Option<&str>) -> &'static str {
    let Some(endpoint) = local else {
        return "Start the local gateway before checking the tunnel.";
    };
    if origin.is_empty() {
        return "Save a public HTTPS origin first.";
    }
    if endpoint != format!("{origin}/mcp") {
        return "The running gateway uses a different origin. Restart it with the saved settings.";
    }
    let Ok(client) = reqwest::Client::builder()
        .timeout(Duration::from_secs(6))
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .build()
    else {
        return "Could not initialize HTTPS.";
    };
    let Ok(response) = client
        .post(endpoint)
        .json(&json!({"jsonrpc":"2.0","method":"ping","id":1}))
        .send()
        .await
    else {
        return "No HTTPS response. Check DNS, the certificate and whether the tunnel is connected.";
    };
    let headers = response.headers();
    if headers
        .get("cf-mitigated")
        .is_some_and(|v| v == "challenge")
    {
        return "Cloudflare issued a browser challenge. Check the event for this /mcp request in Cloudflare Security, including Browser Integrity Check.";
    }
    match response.status().as_u16() {
        401 if headers
            .get("www-authenticate")
            .and_then(|s| s.to_str().ok())
            .is_some_and(|v| {
                v.contains(r#"realm="engram""#)
                    || v.contains(&format!(
                        "{origin}/.well-known/oauth-protected-resource/mcp"
                    ))
            }) =>
        {
            "The public endpoint returned the expected Engram sign-in challenge. Now test your assistant in Agents."
        }
        403 => {
            "Access denied. In the tunnel, clear the HTTP Host Header placeholder or use the public hostname without https://. Check Cloudflare Security events for blocked requests."
        }
        502 | 503 | 504 | 530 => {
            "The proxy could not serve Engram. Check the tunnel connection, Service URL and loopback port."
        }
        300..=399 => {
            "The endpoint redirects. Check the domain and any extra sign-in page in front of /mcp."
        }
        _ => {
            "Unexpected response. Check that POST /mcp reaches this gateway and preserves the public Host header."
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    const ISSUER: &str = "https://login.example.org/realms/engram";

    #[test]
    fn keycloak_issuer_from_realm_or_discovery_page() {
        for suffix in ["", "/", "/.well-known/openid-configuration"] {
            assert_eq!(realm(&format!("{ISSUER}{suffix}")).unwrap(), ISSUER);
        }
        for url in [
            "http://login.example.org/realms/engram",
            "https://user:pass@login.example.org/realms/engram",
            "https://login.example.org/realms/master",
            "https://login.example.org/mcp",
            "https://login.example.org/realms/engram/other",
            "https://login.example.org/realms/engram?query=1",
            "https://login.example.org/realms/engram#fragment",
        ] {
            assert!(realm(url).is_err(), "{url}");
        }
    }

    #[test]
    fn managed_login_persists_only_public_fields_and_can_be_removed() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let profile = dir.path();
        let credential =
            keyring::Entry::new_with_credential(Box::new(keyring::mock::MockCredential::default()));
        let account = credential_account(profile, ISSUER);
        assert_ne!(account, credential_account(&profile.join("other"), ISSUER));
        assert_ne!(
            account,
            credential_account(profile, "https://elsewhere.example/realms/engram")
        );
        let open = |key: &str| {
            assert_eq!(key, account);
            Ok(&credential)
        };
        let setup =
            |secret: &str| save_login(profile, Some(ISSUER.to_owned()), secret.to_owned(), open);
        assert!(setup("test-secret").is_err());
        Settings::new(42731, "https://engram.example.com")?.save(profile)?;
        assert!(setup("").is_err());
        let public = setup("test-secret")?;
        assert_eq!(
            public,
            json!({"port":42731, "public_url":"https://engram.example.com", "keycloak":ISSUER})
        );
        assert_eq!(
            serde_json::from_slice::<Value>(&std::fs::read(profile.join(SETTINGS))?)?,
            public
        );
        assert_eq!(credential.get_password()?, "test-secret");
        setup("replacement")?;
        let saved = Settings::load(profile)?.unwrap();
        let mut cmd = tokio::process::Command::new("unused");
        configure_login(
            &mut cmd,
            saved.keycloak.as_deref().unwrap(),
            credential.get_password()?,
        );
        let vars = cmd
            .as_std()
            .get_envs()
            .map(|(name, value)| (name.to_str().unwrap(), value.unwrap().to_str().unwrap()))
            .collect::<std::collections::HashMap<_, _>>();
        assert_eq!(vars["ENGRAM_ISSUER"], ISSUER);
        assert_eq!(
            vars["ENGRAM_INTROSPECTION_URL"],
            format!("{ISSUER}/protocol/openid-connect/token/introspect")
        );
        assert_eq!(vars["ENGRAM_INTROSPECTION_CLIENT"], "engram-gateway");
        assert_eq!(vars["ENGRAM_INTROSPECTION_SECRET"], "replacement");
        save_login(profile, None, String::new(), open)?;
        assert!(matches!(
            credential.get_password(),
            Err(keyring::Error::NoEntry)
        ));
        assert!(Settings::load(profile)?.unwrap().keycloak.is_none());
        Ok(())
    }
}
