//! Authenticated MCP Events. Only the recipient's new inbox IDs leave the vault.
use super::*;
use base64::{Engine, engine::general_purpose::STANDARD};
use chrono::{DateTime, SecondsFormat};
use hmac::{Hmac, Mac};
use reqwest::{Client, Url};
use ring::{
    aead,
    rand::{SecureRandom, SystemRandom},
};
use sha2::Sha256;
use std::{fs, net::IpAddr};
use subtle::ConstantTimeEq;

const NAME: &str = "inbox.message";
const DAY: i64 = 86_400_000;

pub fn catalog(params: &Value) -> Result<Value> {
    ensure!(params["cursor"].is_null(), "Unknown cursor");
    let kinds = json!({"type":"string","enum":["note","assignment","result"]});
    Ok(json!({"events":[{
        "name":NAME,"description":"A new note, released assignment or result arrived in your own Engram inbox. Fetch the content with engram.inbox.list.",
        "delivery":["webhook"],
        "inputSchema":{"type":"object","properties":{"kind":kinds},"additionalProperties":false},
        "payloadSchema":{"type":"object","properties":{"message_id":{"type":"integer"},"kind":kinds},"required":["message_id","kind"],"additionalProperties":false}
    }]}))
}
fn identity(agent: &str, p: &Value) -> Result<(String, String, Url)> {
    let delivery = &p["delivery"];
    ensure!(
        p["name"] == NAME && delivery["mode"] == "webhook",
        "Unsupported event"
    );
    let args = &p["arguments"];
    ensure!(
        args.is_null()
            || args
                .as_object()
                .is_some_and(|o| o.keys().all(|k| k == "kind")),
        "Invalid filters"
    );
    let filter = match args.get("kind") {
        None => "",
        Some(k) => k
            .as_str()
            .filter(|s| matches!(*s, "note" | "assignment" | "result"))
            .context("Invalid kind")?,
    };
    let url = Url::parse(inbox::field(delivery, "url", 4096)?)
        .map_err(|_| anyhow::anyhow!("invalid_url"))?;
    ensure!(
        url.scheme() == "https"
            && url.domain().is_some()
            && url.username().is_empty()
            && url.password().is_none()
            && url.fragment().is_none()
            && url.port().is_none(),
        "invalid_url"
    );
    let digest = engram_protocol::digest(&json!([agent, url.as_str(), NAME, filter]).to_string());
    Ok((format!("sub_{digest}"), filter.into(), url))
}
// Only the local owner may add a bearer-authenticated automation URL.
// MCP subscribers always use the verified Standard Webhooks path.
pub(super) async fn configure_routine(
    db: &mut Db,
    profile: &Path,
    agent: &str,
    url: &str,
    secret: &str,
) -> Result<()> {
    ensure!(sqlx::query_scalar::<_,bool>(
        "SELECT EXISTS(SELECT 1 FROM connections c JOIN agents a ON a.id=c.agent WHERE c.agent=? AND a.enabled AND c.workspace='local' AND c.revoked IS NULL AND c.mode!='manual' AND (c.expires IS NULL OR c.expires>?))"
    ).bind(agent).bind(now()).fetch_one(&mut *db).await?, "Choose an enabled MCP assistant");
    let (_, _, endpoint) = identity(
        agent,
        &json!({"name":NAME,"delivery":{"mode":"webhook","url":url}}),
    )
    .context("Enter the complete public HTTPS URL for this routine")?;
    let key = secret.trim();
    ensure!(
        !key.starts_with("eg_"),
        "Use the receiving routine's secret. Engram access keys cannot be used here."
    );
    ensure!(
        !key.is_empty() && key.len() <= 2048 && key.bytes().all(|b| b.is_ascii_graphic()),
        "Paste the raw routine key without the Bearer prefix"
    );
    let id = format!("hook_{}", uid());
    let dest = Destination {
        url: endpoint.to_string(),
        secret: key.to_owned(),
        previous: None,
    };
    let encrypted = dest.seal(profile, &id)?;
    // A replacement cannot inherit pending deliveries for the previous address.
    exec!(
        db,
        "DELETE FROM subscriptions WHERE agent=? AND id GLOB 'hook_*'",
        agent
    );
    exec!(
        db,
        "INSERT INTO subscriptions(id,agent,filter,destination,verified,expires) VALUES(?,?,'',?,0,?)",
        id,
        agent,
        encrypted,
        i64::MAX
    );
    Ok(())
}
pub async fn unsubscribe(db: &mut Db, agent: &str, p: &Value) -> Result<Value> {
    let (id, ..) = identity(agent, p)?;
    exec!(
        db,
        "DELETE FROM subscriptions WHERE id=? AND agent=?",
        id,
        agent
    );
    Ok(json!({}))
}
fn public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v) => {
            !v.is_private()
                && !v.is_loopback()
                && !v.is_link_local()
                && !v.is_documentation()
                && !matches!(
                    v.octets(),
                    [0 | 224..=255, ..]
                        | [100, 64..=127, ..]
                        | [192, 0, 0, _]
                        | [192, 88, 99, _]
                        | [198, 18..=19, ..]
                )
        }
        IpAddr::V6(v) => {
            matches!(v.segments()[0], 0x2000..=0x3fff)
                && !matches!(
                    v.segments(),
                    [0x2001, 0..=0x1ff | 0xdb8, ..] | [0x2002, ..] | [0x3fff, 0..=0xfff, ..]
                )
        }
    }
}
fn key_bytes(s: &str) -> Result<Vec<u8>> {
    let key = STANDARD.decode(s.strip_prefix("whsec_").context("Invalid secret")?)?;
    ensure!((24..=64).contains(&key.len()), "Invalid secret");
    Ok(key)
}
fn signature(key: &str, event: &str, seconds: i64, body: &str) -> Result<String> {
    let mut mac = Hmac::<Sha256>::new_from_slice(&key_bytes(key)?)?;
    mac.update(format!("{event}.{seconds}.").as_bytes());
    mac.update(body.as_bytes());
    Ok(format!(
        "v1,{}",
        STANDARD.encode(mac.finalize().into_bytes())
    ))
}
fn timestamp(ms: i64) -> String {
    DateTime::from_timestamp_millis(ms)
        .unwrap()
        .to_rfc3339_opts(SecondsFormat::Millis, true)
}
#[derive(serde::Serialize, serde::Deserialize)]
struct Destination {
    url: String,
    secret: String,
    previous: Option<(String, i64)>,
}
fn random<const N: usize>() -> Result<[u8; N]> {
    let mut b = [0; N];
    SystemRandom::new()
        .fill(&mut b)
        .map_err(|_| anyhow::anyhow!("Randomness unavailable"))?;
    Ok(b)
}
fn wrapping_key(profile: &Path) -> Result<aead::LessSafeKey> {
    let path = profile.join("callbacks.key");
    if !path.try_exists()? {
        match vault::durable_file(&path, &random::<32>()?) {
            Err(e) if !path.is_file() => return Err(e),
            _ => {}
        }
    }
    let key = aead::UnboundKey::new(&aead::AES_256_GCM, &fs::read(path)?)
        .map_err(|_| anyhow::anyhow!("Invalid callback key"))?;
    Ok(aead::LessSafeKey::new(key))
}
impl Destination {
    fn seal(&self, profile: &Path, id: &str) -> Result<Vec<u8>> {
        let mut data = serde_json::to_vec(self)?;
        let nonce = random::<12>()?;
        wrapping_key(profile)?
            .seal_in_place_append_tag(
                aead::Nonce::assume_unique_for_key(nonce),
                aead::Aad::from(id.as_bytes()),
                &mut data,
            )
            .map_err(|_| anyhow::anyhow!("Cannot protect callback"))?;
        data.extend(nonce);
        Ok(data)
    }
    fn open(profile: &Path, id: &str, mut data: Vec<u8>) -> Result<Self> {
        ensure!(data.len() > 12, "Invalid callback");
        let bytes = data.split_off(data.len() - 12);
        let plain = wrapping_key(profile)?
            .open_in_place(
                aead::Nonce::try_assume_unique_for_key(&bytes).unwrap(),
                aead::Aad::from(id.as_bytes()),
                &mut data,
            )
            .map_err(|_| anyhow::anyhow!("Cannot unlock callback"))?;
        Ok(serde_json::from_slice(plain)?)
    }
    async fn send(
        &self,
        id: &str,
        event: &str,
        body: Value,
        challenge: Option<&str>,
    ) -> Result<u16> {
        let url = Url::parse(&self.url)?;
        let host = url.domain().context("invalid_url")?;
        let addresses: Vec<_> = tokio::net::lookup_host((host, 443)).await?.collect();
        ensure!(
            !addresses.is_empty() && addresses.iter().all(|a| public(a.ip())),
            "invalid_url"
        );
        let client = Client::builder()
            .https_only(true)
            .redirect(reqwest::redirect::Policy::none())
            .no_proxy()
            .resolve_to_addrs(host, &addresses)
            .timeout(Duration::from_secs(6))
            .build()?;
        self.post(client, id, event, body, challenge).await
    }
    async fn post(
        &self,
        client: Client,
        id: &str,
        event: &str,
        body: Value,
        challenge: Option<&str>,
    ) -> Result<u16> {
        if id.starts_with("hook_") {
            ensure!(challenge.is_none(), "A routine is owner-configured");
            // Retain the event ID across retries. No inbox content, agent names or connector tokens.
            let response = client
                .post(&self.url)
                .bearer_auth(&self.secret)
                .header("Idempotency-Key", event)
                .json(&body)
                .send()
                .await?;
            return Ok(response.status().as_u16());
        }
        let bytes = body.to_string();
        let secs = now() / 1000;
        let mut sig = signature(&self.secret, event, secs, &bytes)?;
        if let Some((old, until)) = &self.previous
            && *until > now()
        {
            sig.push(' ');
            sig.push_str(&signature(old, event, secs, &bytes)?)
        }
        let mut response = client
            .post(&self.url)
            .header("Content-Type", "application/json")
            .header("webhook-id", event)
            .header("webhook-timestamp", secs)
            .header("webhook-signature", sig)
            .header("X-MCP-Subscription-Id", id)
            .body(bytes)
            .send()
            .await?;
        if let Some(expected) = challenge {
            ensure!(response.status().is_success(), "challenge_failed");
            let mut answer = Vec::new();
            while let Some(chunk) = response.chunk().await? {
                ensure!(answer.len() + chunk.len() <= 4096, "challenge_failed");
                answer.extend_from_slice(&chunk);
            }
            verify_challenge(expected, &answer)?;
        }
        Ok(response.status().as_u16())
    }
}
fn verify_challenge(expected: &str, answer: &[u8]) -> Result<()> {
    let reply: Value = serde_json::from_slice(answer)?;
    let got = reply["challenge"].as_str().context("challenge_failed")?;
    ensure!(
        bool::from(expected.as_bytes().ct_eq(got.as_bytes())),
        "challenge_failed"
    );
    Ok(())
}
pub struct Subscription {
    id: String,
    agent: String,
    filter: String,
    sealed: Vec<u8>,
    expires: i64,
    verified: i64,
}
impl Subscription {
    pub async fn save(self, db: &mut Db, agent: &str) -> Result<Value> {
        ensure!(agent == self.agent, "Identity changed");
        changed(exec!(db,"INSERT INTO subscriptions(id,agent,filter,destination,verified,expires)
            SELECT ?,?,?,?,?,? WHERE EXISTS(SELECT 1 FROM subscriptions WHERE id=?) OR (SELECT count(*) FROM subscriptions WHERE agent=? AND expires>?)<16
            ON CONFLICT(id) DO UPDATE SET destination=excluded.destination,verified=excluded.verified,expires=excluded.expires",
            &self.id,agent,self.filter,self.sealed,self.verified,self.expires,&self.id,agent,now()))?;
        Ok(
            json!({"id":self.id,"refreshBefore":timestamp(self.expires),"cursor":null,"truncated":false}),
        )
    }
}
impl Core {
    pub(super) async fn prepare_callback(&self, proof: &str, p: &Value) -> Result<Subscription> {
        let mut db = self.pool.acquire().await?;
        let (agent, _) = inbox::authenticated(&mut db, proof).await?;
        let (id, filter, url) = identity(&agent, p)?;
        let secret = inbox::field(&p["delivery"], "secret", 128)?;
        key_bytes(secret)?;
        let ttl = if p["ttlMs"].is_null() {
            DAY
        } else {
            p["ttlMs"]
                .as_i64()
                .context("Invalid lifetime")?
                .clamp(60_000, DAY)
        };
        let prior = sqlx::query_as::<_, (Vec<u8>, i64)>(
            "SELECT destination,verified FROM subscriptions WHERE id=? AND expires>?",
        )
        .bind(&id)
        .bind(now())
        .fetch_optional(&mut *db)
        .await?;
        drop(db);
        let profile = engram_protocol::data_dir()?;
        let mut dest = Destination {
            url: url.to_string(),
            secret: secret.into(),
            previous: None,
        };
        let mut verified = 0;
        if let Some((data, time)) = prior
            && let Ok(old) = Destination::open(&profile, &id, data)
        {
            if old.secret == secret {
                verified = time;
                dest.previous = old.previous.filter(|(_, until)| *until > now());
            } else {
                dest.previous = Some((old.secret, now() + 300_000));
            }
        }
        if now() - verified >= 300_000 {
            let challenge = uid();
            let event = format!("msg_{}", uid());
            let body = json!({"type":"verification","challenge":challenge});
            tokio::time::timeout(
                Duration::from_secs(8),
                dest.send(&id, &event, body, Some(&challenge)),
            )
            .await
            .context("timeout")?
            .map_err(|_| anyhow::anyhow!("challenge_failed"))?;
            verified = now();
        }
        Ok(Subscription {
            sealed: dest.seal(&profile, &id)?,
            agent,
            id,
            filter,
            verified,
            expires: now() + ttl,
        })
    }
    pub(super) async fn webhooks(&self) {
        let mut rx = self.revision.subscribe();
        loop {
            rx.borrow_and_update();
            let wait = match self.deliver().await {
                Ok(Some(delay)) => delay,
                Ok(None) => continue,
                Err(_) => Duration::from_secs(15),
            };
            tokio::select! {_=tokio::time::sleep(wait)=>{},_=rx.changed()=>{}}
        }
    }
    async fn deliver(&self) -> Result<Option<Duration>> {
        let mut db = self.pool.acquire().await?;
        let time = now();
        sqlx::query("DELETE FROM subscriptions WHERE expires<=? OR agent IN (SELECT agent FROM connections WHERE expires<=?)").bind(time).bind(time).execute(&mut *db).await?;
        let next=sqlx::query("SELECT d.id,d.attempts,d.created,d.due,d.message,m.kind,s.id AS sub,s.destination
            FROM deliveries d JOIN subscriptions s ON s.id=d.subscription JOIN messages m ON m.id=d.message AND m.recipient=s.agent
            JOIN connections c ON c.agent=s.agent JOIN agents a ON a.id=c.agent
            WHERE c.revoked IS NULL AND a.enabled AND m.failed IS NULL AND m.acknowledged IS NULL ORDER BY d.due LIMIT 1")
            .fetch_optional(&mut *db).await?;
        drop(db);
        let Some(row) = next else {
            return Ok(Some(Duration::from_secs(60)));
        };
        let delay = row.try_get::<i64, _>("due")? - time;
        if delay > 0 {
            return Ok(Some(Duration::from_millis(delay.min(60_000) as u64)));
        }
        let sub: String = row.try_get("sub")?;
        let event: String = row.try_get("id")?;
        let payload = json!({"eventId":event,"name":NAME,"timestamp":timestamp(row.try_get("created")?),"cursor":null,
            "data":{"message_id":row.try_get::<i64,_>("message")?,"kind":row.try_get::<String,_>("kind")?}});
        let code = match Destination::open(
            &engram_protocol::data_dir()?,
            &sub,
            row.try_get("destination")?,
        ) {
            Ok(dest) => tokio::time::timeout(
                Duration::from_secs(9),
                dest.send(&sub, &event, payload, None),
            )
            .await
            .ok()
            .and_then(Result::ok)
            .unwrap_or(0),
            Err(_) => 400,
        };
        let mut tx = self.pool.begin().await?;
        settle(&mut tx, &sub, &event, row.try_get("attempts")?, code).await?;
        tx.commit().await?;
        self.notify();
        Ok(None)
    }
}
async fn settle(db: &mut Db, sub: &str, id: &str, attempt: i64, code: u16) -> Result<()> {
    if code == 410 {
        exec!(db, "DELETE FROM subscriptions WHERE id=?", sub);
        return Ok(());
    }
    if (200..300).contains(&code) {
        exec!(
            db,
            "UPDATE subscriptions SET last_success=? WHERE id=?",
            now(),
            sub
        );
    } else {
        exec!(
            db,
            "UPDATE subscriptions SET last_failure=? WHERE id=?",
            now(),
            sub
        );
        // A routine may start a run even when its HTTP response gets lost.
        // Retry only explicit throttling for these non-MCP destinations.
        let retry = if sub.starts_with("hook_") {
            code == 429
        } else {
            matches!(code, 0 | 408 | 425 | 429 | 500..=599)
        };
        if attempt < 5 && retry {
            exec!(
                db,
                "UPDATE deliveries SET attempts=attempts+1,due=? WHERE id=?",
                now() + 5000 * (1 << attempt),
                id
            );
            return Ok(());
        }
    }
    exec!(db, "DELETE FROM deliveries WHERE id=?", id);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{Json, Router, http::HeaderMap, routing::post};

    fn destination() -> Destination {
        Destination {
            url: "https://example.org/receive".into(),
            secret: format!("whsec_{}", STANDARD.encode([7u8; 32])),
            previous: None,
        }
    }
    #[test]
    fn public_https_and_signature_contract() {
        for ip in [
            "127.0.0.1",
            "10.2.3.4",
            "169.254.169.254",
            "100.64.2.3",
            "192.0.2.1",
            "192.168.1.1",
            "172.31.1.1",
            "::1",
            "::ffff:127.0.0.1",
            "fd00::1",
            "2001:db8::2",
            "fc00::1",
        ] {
            assert!(!public(ip.parse().unwrap()));
        }
        for ip in ["8.8.8.8", "2606:4700:4700::1111"] {
            assert!(public(ip.parse().unwrap()));
        }
        for url in [
            "http://example.org",
            "https://a@host",
            "https://example.org/#fragment",
            "https://127.0.0.1",
            "https://example.org:444",
        ] {
            assert!(
                identity(
                    "agent",
                    &json!({"name":NAME,"delivery":{"mode":"webhook","url":url}})
                )
                .is_err()
            );
        }
        assert_eq!(
            signature(&destination().secret, "evt_1", 1782070000, "{}").unwrap(),
            "v1,dcL+IEhrhQOeG+4d+zGSmVXRGuHQmj3gAb0y2hA6tJ0="
        );
        assert!(key_bytes("whsec_YWJj").is_err());
        assert!(verify_challenge("one", br#"{"challenge":"two"}"#).is_err());
        let temp = tempfile::tempdir().unwrap();
        let sealed = destination().seal(temp.path(), "sub").unwrap();
        assert!(!String::from_utf8_lossy(&sealed).contains("whsec_"));
        assert!(Destination::open(temp.path(), "another", sealed.clone()).is_err());
        assert_eq!(
            Destination::open(temp.path(), "sub", sealed)
                .unwrap()
                .secret,
            destination().secret
        );
    }

    #[tokio::test]
    async fn signed_challenge_and_notifications() {
        let server = Router::new().route(
            "/",
            post(|headers: HeaderMap, body: String| async move {
                let id = headers["webhook-id"].to_str().unwrap();
                let time = headers["webhook-timestamp"]
                    .to_str()
                    .unwrap()
                    .parse::<i64>()
                    .unwrap();
                let sig = signature(&destination().secret, id, time, &body).unwrap();
                assert_eq!(headers["webhook-signature"], sig);
                assert_eq!(headers["X-MCP-Subscription-Id"], "sub");
                let body: Value = serde_json::from_str(&body).unwrap();
                if body["type"] == "verification" {
                    Json(json!({"challenge":body["challenge"]}))
                } else {
                    assert_eq!(body["eventId"], id);
                    assert_eq!(body["name"], NAME);
                    Json(json!({}))
                }
            }),
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let mut dest = destination();
        dest.url = format!("http://{}/", listener.local_addr().unwrap());
        let task = tokio::spawn(async move { axum::serve(listener, server).await.unwrap() });
        let client = Client::builder().no_proxy().build().unwrap();
        dest.post(
            client.clone(),
            "sub",
            "verify",
            json!({"type":"verification","challenge":"unique"}),
            Some("unique"),
        )
        .await
        .unwrap();
        assert_eq!(
            dest.post(
                client,
                "sub",
                "evt",
                json!({"name":NAME,"eventId":"evt"}),
                None
            )
            .await
            .unwrap(),
            200
        );
        task.abort();
    }

    #[tokio::test]
    async fn routine_auth_is_owner_only_and_scoped() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let core = Core::open(&temp.path().join("vault.db")).await?;
        let recipient = core
            .execute(
                Role::Owner,
                "local",
                Command::Pair {
                    name: "Bot".into(),
                    platform: "grok".into(),
                    mode: "token".into(),
                    scopes: vec!["inbox".into()],
                    issuer: String::new(),
                    subject: String::new(),
                    client: String::new(),
                },
            )
            .await?;
        let id = recipient["id"].as_str().unwrap();
        let hook = Command::InboxHook {
            id: id.into(),
            url: "https://example.org/unique".into(),
            secret: "test-hook-key".into(),
        };
        assert!(
            core.execute(Role::Gateway, "local", hook.clone())
                .await
                .is_err()
        );
        assert!(core.execute(Role::Bridge, "local", hook).await.is_err());
        let mut db = core.pool.acquire().await?;
        assert!(
            configure_routine(&mut db, temp.path(), id, "http://127.0.0.1/", "test")
                .await
                .is_err()
        );
        assert!(
            configure_routine(
                &mut db,
                temp.path(),
                id,
                "https://example.org/",
                "Bearer copied"
            )
            .await
            .is_err()
        );
        configure_routine(
            &mut db,
            temp.path(),
            id,
            "https://example.org/unique",
            "test-hook-key",
        )
        .await?;
        drop(db);
        let snap = core
            .execute(Role::Owner, "local", Command::Snapshot)
            .await?;
        assert!(
            snap["connections"][0]["routine_hook"] == 1
                || snap["connections"][0]["routine_hook"] == true
        );
        assert!(
            !snap.to_string().contains("test-hook-key") && !snap.to_string().contains("/unique")
        );
        core.execute(
            Role::Owner,
            "local",
            Command::Post {
                to: id.into(),
                content: "Private test content".into(),
                task: None,
            },
        )
        .await?;
        let (sub,data,event):(String,Vec<u8>,String)=sqlx::query_as("SELECT s.id,s.destination,d.id FROM subscriptions s JOIN deliveries d ON s.id=d.subscription").fetch_one(&core.pool).await?;
        let mut dest = Destination::open(temp.path(), &sub, data)?;
        let server = Router::new().route(
            "/",
            post(|headers: HeaderMap, body: String| async move {
                assert_eq!(headers["authorization"], "Bearer test-hook-key");
                assert!(!headers.contains_key("webhook-signature"));
                let payload: Value = serde_json::from_str(&body).unwrap();
                assert_eq!(
                    headers["idempotency-key"],
                    payload["eventId"].as_str().unwrap()
                );
                assert!(!body.contains("Private test content"));
                "accepted"
            }),
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        dest.url = format!("http://{}/", listener.local_addr()?);
        let task = tokio::spawn(async move { axum::serve(listener, server).await.unwrap() });
        assert_eq!(
            dest.post(
                Client::builder().no_proxy().build()?,
                &sub,
                &event,
                json!({"eventId":event,"name":NAME,"data":{"message_id":1,"kind":"note"}}),
                None
            )
            .await?,
            200
        );
        task.abort();
        core.execute(Role::Owner, "local", Command::StopEvents { id: id.into() })
            .await?;
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM deliveries")
                .fetch_one(&core.pool)
                .await?,
            0
        );
        Ok(())
    }
    #[tokio::test]
    async fn durable_scoped_queue_and_retry() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let path = temp.path().join("vault.db");
        let core = Core::open(&path).await?;
        let mut db = core.pool.acquire().await?;
        let identity1 = inbox::pair(
            &mut db,
            "local",
            Command::Pair {
                name: "Dot".into(),
                platform: "dots".into(),
                mode: "token".into(),
                scopes: vec!["inbox".into()],
                issuer: String::new(),
                subject: String::new(),
                client: String::new(),
            },
        )
        .await?;
        let who = identity1["id"].as_str().unwrap();
        let p = json!({"name":NAME,"arguments":{"kind":"note"},"delivery":{"mode":"webhook","url":destination().url}});
        let (id, filter, _) = identity(who, &p)?;
        let install = || Subscription {
            id: id.clone(),
            agent: who.into(),
            filter: filter.clone(),
            sealed: vec![1, 2],
            expires: now() + DAY,
            verified: now(),
        };
        install().save(&mut db, who).await?;
        install().save(&mut db, who).await?;
        for kind in ["note", "result"] {
            exec!(
                db,
                "INSERT INTO messages(workspace,sender,recipient,kind,content,time) VALUES('local','user',?,?,'untrusted',?)",
                who,
                kind,
                now()
            );
        }
        assert_eq!(rows!(db, "SELECT id FROM deliveries").len(), 1);
        let event: String = sqlx::query_scalar("SELECT id FROM deliveries")
            .fetch_one(&mut *db)
            .await?;
        settle(&mut db, &id, &event, 0, 503).await?;
        drop(db);
        core.pool.close().await;
        let restarted = Core::open(&path).await?;
        let mut db = restarted.pool.acquire().await?;
        assert_eq!(
            rows!(db, "SELECT id,attempts FROM deliveries")[0],
            json!({"id":event,"attempts":1})
        );
        settle(&mut db, &id, &event, 1, 200).await?;
        assert!(rows!(db, "SELECT id FROM deliveries").is_empty());
        unsubscribe(&mut db, "another", &p).await?;
        assert_eq!(rows!(db, "SELECT id FROM subscriptions").len(), 1);
        unsubscribe(&mut db, who, &p).await?;
        unsubscribe(&mut db, who, &p).await?;
        assert!(rows!(db, "SELECT id FROM subscriptions").is_empty());
        install().save(&mut db, who).await?;
        inbox::revoke(&mut db, "local", who).await?;
        assert!(rows!(db, "SELECT id FROM subscriptions").is_empty());
        Ok(())
    }
}
