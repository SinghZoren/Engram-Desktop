use super::*;

pub(super) const METHODS: [&str; 3] = ["Cloudflare Tunnel", "ngrok", "Custom domain"];
const POLICY: &str = include_str!("../../../docs/engram-ngrok.json");

pub(super) fn valid_port(value: &str) -> Option<u16> {
    value.parse::<u16>().ok().filter(|p| *p >= 1024)
}

fn service_url(port: &str) -> Option<String> {
    valid_port(port).map(|p| format!("http://127.0.0.1:{p}"))
}

// Only interpolate a plain DNS hostname into commands copied to a terminal.
fn https_origin(value: &str) -> Option<&str> {
    let origin = value.trim_end_matches('/');
    let host = origin.strip_prefix("https://")?;
    (host.contains('.')
        && host.split('.').all(|part| {
            !part.is_empty() && part.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        }))
    .then_some(origin)
}

pub(super) fn step(n: u8, title: &str, text: &str, k: Ink) -> Div {
    row()
        .items_start()
        .gap(px(13.))
        .child(
            row()
                .size(px(24.))
                .justify_center()
                .flex_none()
                .rounded_full()
                .bg(rgb(k.accent).opacity(0.13))
                .child(strong(n.to_string(), k.accent, 13.)),
        )
        .child(
            col()
                .flex_1()
                .gap(px(4.))
                .child(strong(title.to_owned(), k.text, 15.))
                .child(label(text.to_owned(), k.soft, 14.).line_height(px(21.))),
        )
}

impl Ui {
    pub(super) fn restore_gateway_fields(&mut self, value: &Value) {
        let saved = &value["saved"];
        if let Some(port) = saved["port"].as_u64().or_else(|| value["port"].as_u64()) {
            self.port = port.to_string();
        }
        if let Some(origin) = saved["public_url"].as_str() {
            self.origin = origin.to_owned();
        } else if let Some(endpoint) = value["health"]["endpoint"].as_str()
            && let Some(origin) = endpoint.strip_suffix("/mcp").and_then(https_origin)
        {
            self.origin = origin.into();
        }
    }

    fn setup_guide(&self, service: Option<&str>, cx: &Context<Self>) -> Div {
        let k = self.ink;
        let origin = self.form.get("origin", cx);
        let origin = https_origin(&origin);
        let steps = col().gap(px(19.));
        let steps = match self.filter {
            "ngrok" => steps
                .child(step(1, "Get your HTTPS address", "Install ngrok on this computer and sign in. Find your assigned dev domain under Domains. Enter it with https:// in Public origin.", k))
                .child(step(2, "Save the route policy", "Save the copied text as engram-ngrok.json in a new folder. It only forwards POST /mcp. Keep your authtoken private.", k))
                .child(row().pl(px(37.)).child(self.btn("Copy policy", Msg::Copy(POLICY.into()), false, cx)))
                .child(step(3, "Run ngrok in that folder", "Start the gateway, then run the command in a terminal. Keep the terminal open while connected.", k))
                .child(row().pl(px(37.)).child(match (service, origin) {
                    (Some(service), Some(origin)) => self.btn("Copy command", Msg::Copy(format!(
                        "ngrok http {service} --url {origin} --inspect=false --traffic-policy-file engram-ngrok.json"
                    )), false, cx).into_any_element(),
                    _ => label("Enter a valid port and HTTPS origin to copy the command.", k.muted, 13.).into_any_element(),
                })),
            "Custom domain" => steps
                .child(step(1, "Choose an unused subdomain", "Add a hostname such as engram.example.com to your tunnel or HTTPS proxy. Check whether your plan supports custom domains.", k))
                .child(step(2, "Connect your DNS", "Add the record your provider supplies. For a CNAME, use the subdomain as the name and the provider’s target as the value. Wait for HTTPS to activate.", k))
                .child(step(3, "Forward the MCP path", "Route /mcp to the Service URL on this computer. Preserve the public Host, Authorization header and path. Keep /health private.", k))
                .child(step(4, "Set the public origin", "Enter the HTTPS address without /mcp. Start the gateway or stop and start it to apply changes.", k)),
            _ => steps
                .child(step(1, "Create a tunnel", "Use a domain on Cloudflare. Under Networking → Tunnels, create a tunnel and run the private installation command on this computer.", k))
                .child(step(2, "Add a published application", "Under Routes → Add route, choose Published application. Pick a hostname and set Path to ^/mcp$ for Bearer access. Leave other paths on the 404 fallback.", k))
                .child(step(3, "Paste the full Service URL", "Copy the Service URL with its http:// prefix. Under HTTP Host Header, enter just the public hostname. Save the route.", k))
                .child(step(4, "Start the gateway", "Enter your public origin with https:// and no /mcp. If the gateway is running, stop and start it to apply changes.", k)),
        };
        col()
            .gap(px(15.))
            .rounded(px(22.))
            .bg(rgb(k.side))
            .p(px(24.))
            .child(
                row()
                    .justify_between()
                    .child(strong("Cloud setup", k.text, 18.))
                    .child(
                        self.hit("connection-guide", Msg::Guide("custom-domain.md"), cx)
                            .gap(px(5.))
                            .px(px(7.))
                            .h(px(30.))
                            .child(strong("Full guide", k.accent, 14.))
                            .child(icon("arrow-up-right", 15., k.accent)),
                    ),
            )
            .child(self.tabs(&METHODS, cx))
            .child(steps)
            .child(rule(k))
            .child(
                self.hit("auth-guide", Msg::Guide("authentication.md"), cx)
                    .gap(px(6.))
                    .h(px(30.))
                    .child(strong(
                        "Using a key or signing in with OAuth?",
                        k.accent,
                        14.,
                    ))
                    .child(icon("arrow-up-right", 15., k.accent)),
            )
    }

    pub(super) fn gateway_view(&self, wide: bool, cx: &Context<Self>) -> Div {
        let k = self.ink;
        if self.workspace == "demo" {
            return col()
                .child(blank(
                    "Connections are off in Demo",
                    "Switch to your personal workspace to manage the gateway.",
                    k,
                ))
                .child(row().justify_center().child(self.btn(
                    "Return to Personal",
                    Msg::Switch("local"),
                    true,
                    cx,
                )));
        }
        let live = !self.gateway["health"].is_null();
        let managed = self.gateway["managed"] == true;
        let port = self.form.get("port", cx);
        let service = service_url(&port);
        let address = match &service {
            Some(url) => self
                .hit("copy-service", Msg::Copy(url.clone()), cx)
                .w_full()
                .justify_between()
                .h(px(40.))
                .px(px(12.))
                .border_1()
                .border_color(rgb(k.rule))
                .child(label(url.clone(), k.text, 15.))
                .child(
                    row()
                        .gap(px(5.))
                        .child(icon("copy", 15., k.accent))
                        .child(strong("Copy", k.accent, 13.)),
                )
                .into_any_element(),
            None => label("Choose a port from 1024 to 65535.", k.red, 14.).into_any_element(),
        };
        let mut actions = row().flex_wrap().gap(px(10.));
        if managed {
            actions = actions.child(self.btn("Stop gateway", Msg::Bridge("stop"), false, cx));
        } else if !live {
            actions = actions.child(self.btn("Start gateway", Msg::Bridge("start"), true, cx));
        }
        actions = actions.child(self.btn("Check status", Msg::Bridge("status"), false, cx));
        let is_saved = self.gateway["saved"]["port"]
            .as_u64()
            .map(|p| p.to_string())
            .as_deref()
            == Some(port.as_str())
            && self.gateway["saved"]["public_url"].as_str()
                == Some(self.form.get("origin", cx).as_str());
        let controls = col().gap(px(16.))
            .when(wide, |d| d.w(px(360.)).flex_none())
            .child(row().justify_between()
                .child(strong(if live && !managed { "Externally managed" } else { "Local gateway" }, k.text, 18.))
                .child(status(if self.busy { "Checking…" } else if live { "Reachable" } else { "Offline" }, k)))
            .when_some(self.gateway["health"]["tool_count"].as_u64(),|d,count|d.child(label(format!("{count} tools · inbox.message events available"),k.green,14.)))
            .when(!live && is_saved, |d| d.child(label("Gateway offline. Start it here before rescanning any connector. To restore it on launch, open Settings → Background.",k.accent,14.).line_height(px(20.))))
            .child(rule(k))
            .child(self.input("port", "Loopback port", cx))
            .child(col().gap(px(6.)).child(strong("Service URL", k.soft, 13.)).child(address))
            .child(self.input("origin", "Public origin for the next start", cx))
            .child(label("Leave blank for local use. Start gateway saves both fields on this computer.", k.muted, 14.))
            .child(if is_saved {
                row().gap(px(8.)).child(icon("check", 16., k.green)).child(label("Saved for next start", k.soft, 14.))
            } else {
                row().gap(px(10.)).child(self.btn("Save settings", Msg::Bridge("save"), false, cx))
                  .child(label("Applies on next start", k.muted, 13.).flex_1())
            })
            .child(actions)
            .when(is_saved && !self.origin.is_empty(),|d|d.child(row().child(self.btn("Test public URL",Msg::Bridge("diagnose"),false,cx)))
                .when_some(self.gateway["diagnostic"].as_str(),|d,text|d.child(label(text.to_owned(),k.soft,14.).line_height(px(21.)))))
            .when(live, |d| d.child(self.endpoint(cx)))
            .child(rule(k))
            .child(col().gap(px(6.))
                .child(strong("Connect your assistant", k.text, 15.))
                .child(label("Choose a service in Agents for its URL, sign-in steps and test. Give each assistant its own credential.", k.soft, 14.)))
            .when(self.gateway["saved"]["keycloak"].is_string() && self.gateway["health"]["oauth"] != true, |d| d.child(label("Keycloak saved. Start the gateway with the public origin to enable OAuth.", k.soft, 14.)))
            .when(!is_saved, |d| d.child(label("Save the address above to set up OAuth.", k.muted, 14.)))
            .child(row().flex_wrap().gap(px(8.))
                .when(is_saved, |d| d.child(self.btn(if self.gateway["saved"]["keycloak"].is_string() {"Manage OAuth"} else {"Set up OAuth"}, open(Sheet::Login,""), false,cx)))
                .child(self.btn("Manage agents", Msg::Go(Page::Agents), false, cx)));
        let guide = self.setup_guide(service.as_deref(), cx);
        let body = if wide {
            row()
                .items_start()
                .gap(px(40.))
                .child(controls)
                .child(guide.flex_1())
        } else {
            col().gap(px(28.)).child(controls).child(guide)
        };
        col()
            .child(self.heading("Connections", "Gateway status checks this computer only. Keep it awake and online for cloud access.", None, cx))
            .child(body)
    }
}

#[cfg(test)]
mod tests {
    use super::{https_origin, service_url};

    #[test]
    fn tunnel_target_is_an_http_origin_on_the_selected_port() {
        assert_eq!(
            service_url("42731").as_deref(),
            Some("http://127.0.0.1:42731")
        );
        assert_eq!(
            service_url("53000").as_deref(),
            Some("http://127.0.0.1:53000")
        );
        for invalid in ["", "1023", "65536", "4000/mcp"] {
            assert!(service_url(invalid).is_none());
        }
    }

    #[test]
    fn command_only_uses_an_https_hostname() {
        assert_eq!(
            https_origin("https://engram.example.org/"),
            Some("https://engram.example.org")
        );
        for invalid in [
            "http://example.org",
            "https://example.org/mcp",
            "https://user@example.org",
            "https://example.org;exit",
            "https://example.org $(echo)",
            "https://example.org?q=token",
        ] {
            assert_eq!(https_origin(invalid), None);
        }
    }
}
