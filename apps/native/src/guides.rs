//! In-app setup instructions. The links are optional reading, never a source of UI state.
use super::*;

type Step = (&'static str, &'static str);

fn assistant_steps(p: &catalog::Platform, oauth: bool, key_header: bool) -> Vec<Step> {
    const CREATE_KEY: Step = (
        "Create a private key",
        "Review permissions, choose Create key and save it in a password manager before closing. Use a separate key per assistant. If you already saved one, use that key. If lost, revoke just this entry and reconnect.",
    );
    if p.id == "dots" && !oauth {
        return vec![(
            "Use the hosted setup",
            "A fixed key cannot authenticate the ChatGPT web plugin. Use an OAuth identity for the hosted Dot. A separate local MCP client can use a key.",
        )];
    }
    let mut steps = Vec::new();
    if p.id != "custom" || oauth {
        steps.push(("Use the public endpoint", "In More → Connections, start the gateway with a public HTTPS origin and a tunnel or proxy. Copy the MCP endpoint ending in /mcp. A cloud app can’t reach 127.0.0.1."));
    }
    if oauth {
        steps.push(("Set up browser sign-in once", "Open More → Connections → Set up OAuth. Complete the five steps and start the gateway. If you already see OAuth enabled, reuse that sign-in service."));
        steps.push(match p.id {
            "dots" => ("ChatGPT · Copy the Callback URL", "Open Advanced OAuth settings → Registration method → User-Defined OAuth Client. Click the copy icon beside Callback URL. The visible text can be cut off. Leave this form open."),
            "duet" => ("Register Claude’s callback", "For a pre-registered Claude connector use https://claude.ai/api/mcp/auth_callback as the redirect URI. If Claude shows a different callback for your connector, follow its current instructions."),
            "grok" => ("Check Grok Bot registration", "In Grok Bot → Connect apps → Add a custom connector, check OAuth settings for a callback URL and client fields. Use only a URL Grok provides. If unavailable, use supported automatic registration or a private header instead."),
            "muse" => ("Check Muse’s secure form", "Ask Muse for the OAuth callback URL and a secure client setup link for your MCP server. If neither registration nor a secure form is offered, keep your existing key. Never send credentials in chat."),
            _ => ("Check your client", "Find your MCP client’s redirect URI and registration method in its OAuth settings or documentation. For a local public client use authorization code with PKCE, without a client secret."),
        });
        steps.extend([
            if p.id == "dots" {
                ("Keycloak · Allow ChatGPT to return", "Open your realm → Clients → engram-chatgpt. Create it as an OpenID Connect client if missing. Enable Client authentication and Standard flow. Under Settings → Access settings → Valid redirect URIs, add the copied Callback URL exactly and save. Set PKCE to S256 under Advanced.")
            } else {
                ("Create the assistant client", "In Keycloak → Clients → Create client choose OpenID Connect. Use the ID shown below the guide. Enable Standard flow and PKCE S256. Turn on Client authentication for a confidential client. Under Valid redirect URIs paste the exact callback. For automatic registration use the assigned client instead.")
            },
            ("Give that client access", "In Keycloak → Clients → this client → Client scopes → Add client scope, add engram as Default. If the assistant asks for a secret, use only this client’s Credentials tab and its secure OAuth form. Keep the gateway secret in Engram."),
            ("Link one identity", "In Engram check the issuer and assistant client ID. Enter your Keycloak user ID from Users → your user → Details. Review permissions and choose Link identity. If you use another sign-in service, use the exact issuer, sub and client_id it issues."),
        ]);
    } else {
        steps.push(CREATE_KEY);
    }
    match p.id {
        "dots" => {
            steps.push(("ChatGPT · Enter the client details", "OAuth client ID is the ID you linked here, usually engram-chatgpt. Copy its Credentials → Client secret into OAuth client secret in ChatGPT only. Never use the engram-gateway secret. Keep engram checked under Default scopes."));
            steps.push(("Create and install", "Review access, choose Create as a plugin and install it. Sign in with your regular Keycloak user. If you see Invalid parameter: redirect_uri, copy Callback URL into Valid redirect URIs again, save and retry Connect. Select Engram with @ in the intended Dot."));
        }
        "duet" => {
            steps.push(("Add the web connector", "Open Claude’s Connectors directory → Add → Add custom connector. Choose Web if prompted. Enter Engram and the endpoint, then Continue. A saved connector needs to be removed and added again to change credentials."));
            if oauth {
                steps.push(("Use Sign in now", "Leave request headers empty. Under OAuth client choose Your own OAuth client and enter Claude’s client details, or use supported automatic registration. Choose Add → Connect and approve the sign-in."));
            } else {
                steps.push(("Use one credential", "If you see API key, choose Send as → Authorization: Bearer. Paste Copy key. Claude adds Bearer for you. A fixed header on an organization connector shares access with everyone who can use it."));
                steps.push(("If Claude shows Sign in now", if key_header {
                    "Choose No sign-in even if sign-in is marked Detected. Open Request headers → Add header → x-api-key. Paste Copy key without Bearer. Remove any other authentication headers. This works when authorization is greyed out."
                } else {
                    "Choose No sign-in → Request headers → Add header → authorization. Paste Copy Bearer value. If disabled, check the selected method. For x-api-key, update and restart the gateway first."
                }));
            }
            steps.push(("Enable Engram", "Choose Add, then Connect if shown. In the intended chat use + → Connectors or Plugins and enable Engram. Test inside Duet if that’s where you plan to use it."));
        }
        "grok" => {
            steps.push(("Add a remote server", "On Grok Bot desktop open Connect apps → Add a custom connector. Name it Engram. Set Type to Remote HTTPS and paste the MCP endpoint under Server URL."));
            steps.push(if oauth {
                ("Sign in", "Use automatic registration where available or supply the assigned OAuth client ID and secret in secure fields. Choose Add plugin and authorize with your provider.")
            } else {
                ("Add a private HTTP header", "Set Authorization to Copy Bearer value. Leave the OAuth client ID blank. Select Add plugin. If your organization blocks custom servers, request access from the admin.")
            });
            steps.push(("Enable tools for this Bot", "Check that the Bot can see Engram’s tools. Test on demand first. If you later create a routine, review its permissions and schedule. Keep secrets out of the routine."));
        }
        "muse" => {
            steps.push(("Ask in Muse chat", "Choose Copy setup request and paste that request into Muse. It includes the URL and desired tools only. Ask Muse to check for an existing connector before creating another one."));
            steps.push(if oauth {
                ("Approve the sign-in", "Use Muse’s secure connect link. Check the domain, sign in with the linked provider account and approve access to Engram.")
            } else {
                ("Use the secure form", "Follow Muse’s connect link. Paste Copy key in a Bearer token field, or Copy Bearer value for an Authorization header. If Muse asks for the key in chat, stop and request a secure form.")
            });
            steps.push(("Save the connector", "Ask Muse to save Engram for future conversations. Confirm it can call the tools in this chat. You don’t need to turn on Poppy discovery."));
        }
        _ if oauth => steps.push(("Choose Streamable HTTP", "Add the /mcp address and select OAuth. Let the client discover the provider, sign in and approve engram access. Leave static credentials empty.")),
        _ => steps.extend([
            ("For HTTP", "Connect to the MCP endpoint using Streamable HTTP. Only a client on this computer can use the loopback address. Use the exact host shown in Connections. Send Copy Bearer value as Authorization on every POST."),
            ("For local stdio instead", "Start Core. Set the command to the full path of engram-gateway and add --stdio as its argument. Inject Copy key as ENGRAM_ACCESS_TOKEN using the client’s secret store. Use the same profile as Core. No tunnel is needed."),
        ]),
    }
    steps.push(("Verify two fresh calls", "Open Agents → your assistant → Setup and connection test. Choose Start test, then Copy test prompt. Send it to the assistant. Wait for Both calls verified. If you see 401, check the credential and remove duplicate headers."));
    steps
}

impl Ui {
    fn walkthrough(
        &self,
        title: &str,
        steps: &[Step],
        path: &'static str,
        cx: &Context<Self>,
    ) -> Div {
        let k = self.ink;
        let open = self.form.has("show-guide");
        let mut guide = col().gap(px(14.)).child(
            self.hit("show-guide", Msg::Toggle("show-guide"), cx)
                .gap(px(7.))
                .h(px(30.))
                .px(px(4.))
                .child(icon(
                    if open {
                        "chevron-down"
                    } else {
                        "chevron-right"
                    },
                    15.,
                    k.accent,
                ))
                .child(strong(title.to_owned(), k.accent, 14.).flex_1())
                .child(label(format!("{} steps", steps.len()), k.muted, 13.)),
        );
        if open {
            for (i, (heading, detail)) in steps.iter().enumerate() {
                guide = guide.child(connections::step((i + 1) as u8, heading, detail, k));
            }
            guide = guide.child(
                self.hit("online-guide", Msg::Guide(path), cx)
                    .gap(px(6.))
                    .h(px(28.))
                    .child(strong("Open documentation", k.accent, 14.))
                    .child(icon("arrow-up-right", 14., k.accent)),
            );
        }
        guide
    }

    fn dot_help(&self, cx: &Context<Self>) -> Div {
        let k = self.ink;
        let tunnel = self.form.val("route") == "tunnel";
        let enabled = self.gateway["health"]["oauth"] == true;
        let p = platform("dots");
        let mut routes = row().gap(px(8.));
        for (id, title) in [("url", "Server URL"), ("tunnel", "Tunnel")] {
            routes = routes.child(self.btn(
                title,
                Msg::Select("route", id.into()),
                (id == "tunnel") == tunnel,
                cx,
            ));
        }
        let mut steps = assistant_steps(p, true, false);
        if tunnel {
            steps.splice(0..1, [
                ("Create an OpenAI Secure MCP Tunnel", "In OpenAI Platform tunnel settings, create a tunnel and associate the target ChatGPT workspace. Creation needs Tunnels Read + Manage. Running or selecting it needs Read + Use."),
                ("Run OpenAI’s tunnel-client", "Configure an HTTP profile on a host that can reach the MCP endpoint. Supply the OpenAI tunnel ID, runtime API key and server URL through the official setup. Run doctor and keep the client running. The runtime key is separate from Engram authentication."),
                ("Select Tunnel in ChatGPT", "Under Connection choose the listed tunnel or enter its tunnel_… ID. The OAuth provider must still be reachable. This route hasn’t been tested with a live ChatGPT workspace."),
            ]);
        } else {
            steps.insert(1, ("Select Server URL in ChatGPT", "Paste the full public HTTPS address ending in /mcp. Cloudflare Tunnel, ngrok and custom HTTPS domains all use Server URL. Keep the tunnel or proxy running."));
        }
        let mut view = col().gap(px(12.))
            .child(strong("Connection in ChatGPT", k.text, 15.))
            .child(routes)
            .child(label(if tunnel {
                "Select an OpenAI Secure MCP Tunnel or enter its tunnel_… ID. Cloudflare and ngrok addresses go under Server URL."
            } else {
                "Use Server URL for a public HTTPS endpoint, including Cloudflare Tunnel and ngrok. Paste the entire URL ending in /mcp."
            }, k.soft, 14.));
        if !tunnel {
            view = view.child(self.endpoint(cx));
        }
        view.child(col().gap(px(10.)).p(px(16.)).rounded(px(16.)).bg(rgb(k.side))
            .child(strong(if enabled {"Authentication · OAuth"} else {"Set up OAuth before connecting"}, k.text, 15.))
            .child(label(if enabled {"For engram-chatgpt, choose User-Defined OAuth Client in ChatGPT. DCR requests a new client. Copy ChatGPT’s Callback URL to the client’s Valid redirect URIs in Keycloak before connecting."} else {"Use Set up OAuth once for the gateway. ChatGPT needs browser sign-in to list Engram’s tools. Its web form has no fixed key field."}, k.soft, 14.))
            .child(self.walkthrough(if tunnel {"OpenAI Tunnel guide"} else {"Server URL guide"}, &steps, p.guide, cx))
            .when(enabled, |d| d.child(row().child(self.btn("Registration help", Msg::Guide("authentication.md#chatgpt"), false, cx))))
            .child(row().flex_wrap().gap(px(8.))
                .child(self.btn(if enabled {"Manage OAuth"} else {"Set up OAuth"}, open(Sheet::Login,""), false, cx))
                .when(!enabled, |d| d.child(self.btn("Connections", Msg::Go(Page::Gateway), false, cx)))))
    }

    pub(super) fn setup_help(&self, p: &catalog::Platform, oauth: bool, cx: &Context<Self>) -> Div {
        if p.id == "dots" && oauth {
            return self.dot_help(cx);
        }
        let k = self.ink;
        let health = &self.gateway["health"];
        let key_header = health["api_key_header"] == true;
        let mut help = col()
            .gap(px(9.))
            .p(px(16.))
            .rounded(px(16.))
            .bg(rgb(k.side));
        if oauth && health["oauth"] != true {
            help = help.child(label("Browser sign-in needs a running gateway with OAuth enabled. Set it up once, or choose Bearer key for this assistant.", k.text, 14.));
        }
        help = help.child(
            label(if oauth { p.oauth_help } else { p.key_help }, k.soft, 14.).line_height(px(20.)),
        );
        if !oauth && p.id == "duet" {
            help = help.child(label(if key_header {
                "If authorization is greyed out, choose No sign-in → Add header → x-api-key. Use Copy key without Bearer. Send only one credential."
            } else {
                "For a manual authorization header, use Copy Bearer value. If it’s greyed out, check No sign-in. This gateway hasn’t confirmed x-api-key support."
            }, k.soft, 14.).line_height(px(20.)));
        }
        help = help.child(self.walkthrough(
            if oauth {
                "OAuth setup guide"
            } else {
                "Bearer key setup guide"
            },
            &assistant_steps(p, oauth, key_header),
            p.guide,
            cx,
        ));
        if oauth {
            help = help.child(row().child(self.btn(
                if health["oauth"] == true {
                    "Manage OAuth"
                } else {
                    "Set up OAuth"
                },
                open(Sheet::Login, ""),
                false,
                cx,
            )));
        }
        help
    }

    pub(super) fn worker_help(&self, sheet: Sheet, cx: &Context<Self>) -> Div {
        let f = &self.form;
        let id = match sheet {
            Sheet::Worker => f.val("provider"),
            Sheet::WorkerDetails => {
                let a = find(&self.data, "agents", &f.id);
                if string(a, "runtime").is_empty() {
                    string(a, "provider")
                } else {
                    string(a, "runtime")
                }
            }
            _ => &f.id,
        };
        let mut steps: Vec<Step> = match id {
            "mock" => vec![(
                "Create a simulator",
                "Choose a unique name and Simulator. Select Add worker. No key, network or installed model is needed.",
            )],
            "external" => vec![(
                "Save a profile",
                "Add a name and description. This entry is a reference only. To connect a real assistant, use Agents and select its service.",
            )],
            "openai" | "anthropic" => vec![
                if id == "openai" {
                    (
                        "Prepare OpenAI API access",
                        "In your OpenAI developer project create a private API key with access to Responses. Check billing and choose an available model ID. ChatGPT sign-in won’t supply this key.",
                    )
                } else {
                    (
                        "Prepare Anthropic API access",
                        "In the Claude Console create a developer API key with Messages access, check billing and copy an available model ID. Your Claude subscription and Engram keys are separate.",
                    )
                },
                (
                    "Store the key",
                    "In More → API workers → Developer credentials, pick the provider, paste its raw developer key and choose Store key. All workers for this provider share the saved credential.",
                ),
                (
                    "Register the worker",
                    "Choose Add worker, enter a unique name, select the matching provider and fill in the exact model ID. Save with Add worker. Only an approved task will verify the credentials.",
                ),
            ],
            _ => vec![
                match id {
                    "ollama" => (
                        "Start Ollama",
                        "Open Ollama or run ollama serve on this computer. Install a chat model and check its tag using ollama list. The usual port is 11434.",
                    ),
                    "lmstudio" => (
                        "Start LM Studio",
                        "Download and load a model, then start the server in Developer. Use its listening port, usually 1234. Copy the model identifier it serves.",
                    ),
                    "openclaw" => (
                        "Prepare OpenClaw",
                        "Enable gateway.http.endpoints.chatCompletions.enabled and restart OpenClaw. Use port 18789 or the configured port. Its key can grant operator access, including tools and paid calls. Use only a trusted local instance.",
                    ),
                    _ => (
                        "Prepare the server",
                        "Start a trusted OpenAI-compatible service on this computer. It must accept POST /v1/chat/completions on 127.0.0.1. Choose a port between 1024 and 65535.",
                    ),
                },
                (
                    "Choose a model",
                    "Enter a unique worker name and the actual port. If authentication is enabled, enter the raw server token. Find models sends that token to the port. Select an ID or enter it directly if /v1/models is unavailable.",
                ),
                (
                    "Save the worker",
                    "Choose Add worker. A supplied token is saved in the system credential manager. If the server is unreachable, check its port and whether it accepts IPv4 loopback connections.",
                ),
            ],
        };
        if id != "external" {
            steps.push(("Try a small task", "Create a task for this worker using sample text. Review any approval request, then inspect the result in Tasks. For 401 check the credential. For 404 check the model ID and enabled endpoint."));
        }
        self.walkthrough("Worker setup guide", &steps, "providers.md", cx)
    }
}

#[cfg(test)]
mod tests {
    use super::{PLATFORMS, assistant_steps, platform};

    #[test]
    fn guides_follow_method_and_running_gateway() {
        for p in &PLATFORMS {
            let keys = assistant_steps(p, false, true);
            let oauth = assistant_steps(p, true, true);
            assert_eq!(
                keys.iter().any(|(s, _)| *s == "Create a private key"),
                p.id != "dots"
            );
            assert!(oauth.iter().any(|(s, _)| *s == "Link one identity"));
            assert!(!oauth.iter().any(|(_, s)| s.contains("Copy key")));
            assert_ne!(keys, oauth);
        }
        let claude = platform("duet");
        let chatgpt = assistant_steps(platform("dots"), true, false);
        let step = |text: &str| {
            chatgpt
                .iter()
                .position(|(_, body)| body.contains(text))
                .unwrap()
        };
        assert!(step("User-Defined OAuth Client") < step("Valid redirect URIs"));
        assert!(step("Valid redirect URIs") < step("Link identity"));
        assert!(step("Link identity") < step("Never use the engram-gateway secret"));
        assert!(step("Never use the engram-gateway secret") < step("Create as a plugin"));
        assert!(
            assistant_steps(claude, false, true)
                .iter()
                .any(|(_, s)| s.contains("Add header → x-api-key"))
        );
        assert!(
            !assistant_steps(claude, false, false)
                .iter()
                .any(|(_, s)| s.contains("Add header → x-api-key"))
        );
    }
}
