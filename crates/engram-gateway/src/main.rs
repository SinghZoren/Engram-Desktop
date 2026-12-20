mod oauth;
mod tools;
use anyhow::{Context, Result, ensure};
use axum::{
    Json, Router,
    body::Body,
    extract::State,
    http::{HeaderMap, Request, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use engram_protocol::{Role, Session, data_dir, token_proof};
use rmcp::{
    ServiceExt,
    transport::streamable_http_server::{
        StreamableHttpServerConfig, StreamableHttpService, session::local::LocalSessionManager,
    },
};
use serde_json::json;
use std::{
    collections::HashMap,
    env,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tools::Connection;
use tower::ServiceExt as Tower;
use tower_http::{limit::RequestBodyLimitLayer, timeout::TimeoutLayer};

struct Budget {
    start: Instant,
    total: u32,
    counts: HashMap<String, u32>,
}
impl Budget {
    fn allow(&mut self, identity: &str) -> bool {
        if self.start.elapsed() >= Duration::from_secs(60) {
            self.start = Instant::now();
            self.total = 0;
            self.counts.clear();
        }
        if self.total >= 600 {
            return false;
        }
        self.total += 1;
        let count = self.counts.entry(identity.to_owned()).or_default();
        *count += 1;
        *count <= 90
    }
}
struct Gateway {
    base: String,
    host: String,
    oauth: Option<oauth::OAuth>,
    poppy: bool,
    budget: Mutex<Budget>,
}
impl Gateway {
    fn unauthorized(&self) -> Response {
        let challenge = if self.oauth.is_some() {
            format!(
                "Bearer resource_metadata=\"{}/.well-known/oauth-protected-resource/mcp\", scope=\"engram\"",
                self.base
            )
        } else {
            "Bearer realm=\"engram\"".into()
        };
        (
            StatusCode::UNAUTHORIZED,
            [
                (header::WWW_AUTHENTICATE, challenge),
                (header::CACHE_CONTROL, "no-store".into()),
            ],
        )
            .into_response()
    }
    fn metadata(&self, resource: String) -> Response {
        if let Some(auth) = &self.oauth {
            Json(json!({"resource":resource,"authorization_servers":[auth.issuer],"scopes_supported":["engram"],"bearer_methods_supported":["header"]})).into_response()
        } else {
            StatusCode::NOT_FOUND.into_response()
        }
    }
}
// Clients that reserve Authorization can send one raw Engram key instead.
fn credential(h: &HeaderMap) -> Option<&str> {
    let mut bearer = h.get_all(header::AUTHORIZATION).iter();
    let mut keys = h.get_all("x-api-key").iter();
    let token = match (bearer.next(), keys.next()) {
        (Some(value), None) if bearer.next().is_none() => {
            value.to_str().ok()?.strip_prefix("Bearer ")?
        }
        (None, Some(value)) if keys.next().is_none() => {
            let key = value.to_str().ok()?;
            if !key.starts_with("eg_") || key.len() == 3 {
                return None;
            }
            key
        }
        _ => return None,
    };
    (!token.is_empty() && token.len() <= 8192 && !token.contains([',', ' ', '\t'])).then_some(token)
}

async fn mcp(State(state): State<Arc<Gateway>>, mut req: Request<Body>) -> Response {
    let h = req.headers();
    if h.get(header::HOST).and_then(|v| v.to_str().ok()) != Some(&state.host)
        || h.contains_key(header::ORIGIN)
    {
        return StatusCode::FORBIDDEN.into_response();
    }
    let Some(token) = credential(h) else {
        return state.unauthorized();
    };
    let hash = token_proof(token);
    if !state.budget.lock().unwrap().allow(&hash) {
        return StatusCode::TOO_MANY_REQUESTS.into_response();
    }
    let proof = if token.starts_with("eg_") {
        hash
    } else if let Some(auth) = &state.oauth {
        match auth.verify(token, &format!("{}/mcp", state.base)).await {
            Ok(proof) => proof,
            Err(_) => return state.unauthorized(),
        }
    } else {
        return state.unauthorized();
    };
    req.headers_mut().remove(header::AUTHORIZATION);
    req.headers_mut().remove("x-api-key");
    let Ok(connection) = Connection::authenticate(proof).await else {
        return state.unauthorized();
    };
    let config = StreamableHttpServerConfig::default()
        .with_legacy_session_mode(false)
        .with_json_response(true)
        .with_sse_keep_alive(None)
        .with_allowed_hosts([state.host.clone()]);
    let service: StreamableHttpService<Connection, LocalSessionManager> =
        StreamableHttpService::new(move || Ok(connection.clone()), Default::default(), config);
    match service.oneshot(req).await {
        Ok(reply) => {
            let mut response = reply.into_response();
            response.headers_mut().insert(
                header::CACHE_CONTROL,
                header::HeaderValue::from_static("no-store"),
            );
            response
        }
        Err(never) => match never {},
    }
}
async fn discovery(State(g): State<Arc<Gateway>>) -> Response {
    if let Some(auth) = &g.oauth
        && g.poppy
    {
        return Json(json!({"protocol_version":"1.0","organization":{"name":"ENGRAM","domain":g.host},"auth":{"issuer":auth.issuer,"scopes":{"engram":"Use a scoped assistant inbox"}},"apis":[{"type":"mcp","url":format!("{}/mcp",g.base),"description":"Claim assigned tasks and return results under owner permissions."}]})).into_response();
    }
    StatusCode::NOT_FOUND.into_response()
}
#[tokio::main(worker_threads = 2)]
async fn main() -> Result<()> {
    if env::args().any(|a| a == "--stdio") {
        let key = if env::args().any(|a| a == "--t3") {
            ensure!(
                env::var_os("ENGRAM_HOME").is_none(),
                "T3 uses the default profile"
            );
            let token = keyring::Entry::new("org.engram.desktop", "t3-code")?
                .get_password()
                .context("Connect T3 Code in Engram Settings")?;
            engram_protocol::ensure_core(&data_dir()?).await?;
            token
        } else {
            env::var("ENGRAM_ACCESS_TOKEN").context("Missing ENGRAM_ACCESS_TOKEN")?
        };
        let conn = Connection::authenticate(token_proof(&key)).await?;
        conn.serve(rmcp::transport::stdio())
            .await?
            .waiting()
            .await?;
        return Ok(());
    }
    let dir = data_dir()?;
    let session = Session::read(&dir, Role::Gateway)?;
    let port = env::var("ENGRAM_GATEWAY_PORT")
        .unwrap_or("42731".into())
        .parse::<u16>()?;
    ensure!(port >= 1024, "Choose a port above 1023");
    let auth = oauth::OAuth::load()?;
    let (base, host) = match env::var("ENGRAM_PUBLIC_URL") {
        Ok(url) => {
            let url = oauth::https(&url)?;
            ensure!(url.path() == "/", "Expected a public HTTPS origin");
            (
                url.origin().ascii_serialization(),
                url.origin()
                    .ascii_serialization()
                    .trim_start_matches("https://")
                    .to_owned(),
            )
        }
        Err(_) => {
            ensure!(auth.is_none(), "OAuth requires ENGRAM_PUBLIC_URL");
            (
                format!("http://127.0.0.1:{port}"),
                format!("127.0.0.1:{port}"),
            )
        }
    };
    let state = Arc::new(Gateway {
        host,
        base,
        oauth: auth,
        poppy: env::var("ENGRAM_POPPY_DISCOVERY").as_deref() == Ok("1"),
        budget: Mutex::new(Budget {
            start: Instant::now(),
            total: 0,
            counts: HashMap::new(),
        }),
    });
    let router=Router::new()
 .route("/mcp",post(mcp))
 .route("/health",get(|State(g):State<Arc<Gateway>>|async move{Json(json!({"service":"engram-gateway","tool_count":tools::Connection::tool_count(),"events":["inbox.message"],"endpoint":format!("{}/mcp",g.base),"api_key_header":true,"oauth":g.oauth.is_some(),"oauth_issuer":g.oauth.as_ref().map(|auth| &auth.issuer),"poppy":g.poppy&&g.oauth.is_some()}))}))
 .route("/.well-known/oauth-protected-resource/mcp",get(|State(g):State<Arc<Gateway>>|async move{g.metadata(format!("{}/mcp",g.base))}))
 .route("/.well-known/oauth-protected-resource",get(|State(g):State<Arc<Gateway>>|async move{g.metadata(g.base.clone())}))
 .route("/.well-known/poppy.json",get(discovery))
 .layer(RequestBodyLimitLayer::new(48*1024))
 .layer(TimeoutLayer::with_status_code(StatusCode::REQUEST_TIMEOUT,Duration::from_secs(25)))
 .layer(tower::limit::ConcurrencyLimitLayer::new(32)).with_state(state);
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", port)).await?;
    eprintln!("ENGRAM gateway listening on loopback port {port}");
    axum::serve(listener, router)
        .with_graceful_shutdown(async move {
            loop {
                tokio::time::sleep(Duration::from_secs(3)).await;
                if !Session::read(&dir, Role::Gateway).is_ok_and(|s| s.endpoint == session.endpoint)
                {
                    break;
                }
            }
        })
        .await?;
    Ok(())
}
#[test]
fn accepts_one_unambiguous_credential() {
    let mut h = HeaderMap::new();
    assert_eq!(credential(&h), None);
    for invalid in ["eg_", "oauth", "Bearer eg_key", "eg_key,eg_other"] {
        h.insert("x-api-key", invalid.parse().unwrap());
        assert_eq!(credential(&h), None);
    }
    h.insert("X-API-Key", "eg_key".parse().unwrap());
    assert_eq!(credential(&h), Some("eg_key"));
    h.append("x-api-key", "eg_key".parse().unwrap());
    assert_eq!(credential(&h), None);
    h.remove("x-api-key");
    h.insert(header::AUTHORIZATION, "Bearer oauth".parse().unwrap());
    assert_eq!(credential(&h), Some("oauth"));
    h.insert("x-api-key", "eg_key".parse().unwrap());
    assert_eq!(credential(&h), None);
    h.remove("x-api-key");
    h.append(header::AUTHORIZATION, "Bearer eg_key".parse().unwrap());
    assert_eq!(credential(&h), None);
}

#[test]
fn throttles_and_bounds_distinct_callers() {
    let mut b = Budget {
        start: Instant::now(),
        total: 0,
        counts: HashMap::new(),
    };
    for _ in 0..90 {
        assert!(b.allow("a"))
    }
    assert!(!b.allow("a"));
    assert!(b.allow("b"));
    b.total = 600;
    assert!(!b.allow("z"));
}
