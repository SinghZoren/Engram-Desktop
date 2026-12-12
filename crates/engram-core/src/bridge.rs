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
        Ok(Self { port, public_url })
    }

    fn load(profile: &Path) -> Result<Option<Self>> {
        let bytes = match std::fs::read(profile.join(SETTINGS)) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e.into()),
        };
        let saved: Self = serde_json::from_slice(&bytes)?;
        Self::new(saved.port, &saved.public_url).map(Some)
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
            "save" | "start" => Some(Settings::new(requested, public_url)?),
            "stop" => Settings::load(&profile).unwrap_or_default(),
            _ => Settings::load(&profile).context(
                "Cannot read gateway settings. Save the correct port and HTTPS origin again.",
            )?,
        };
        let port = if action == "detect" {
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
            "detect" | "status" => {}
            "save" => saved.as_ref().unwrap().save(&profile)?,
            "stop" => {
                let (_, mut child) = guard
                    .take()
                    .context("Manage this gateway with its original service manager")?;
                child.kill().await?;
            }
            "start" => {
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
                settings.save(&profile)?;
                *guard = Some((port, child));
            }
            _ => bail!("Unknown gateway action"),
        }
        let health = probe(port).await.ok();
        Ok(json!({"managed":guard.is_some(),"port":port,"health":health,"saved":saved}))
    }
}
