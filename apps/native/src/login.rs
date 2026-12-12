//! Owner-only setup for a managed gateway backed by an external Keycloak realm.
use super::*;

const STAGES: [(&str, &str); 5] = [
    ("realm", "Sign-in"),
    ("client", "Gateway"),
    ("scope", "Access"),
    ("route", "Tunnel"),
    ("save", "Save"),
];

pub(super) fn client_name(id: &str) -> &'static str {
    match id {
        "dots" => "engram-chatgpt",
        "duet" => "engram-claude",
        "muse" => "engram-muse",
        "grok" => "engram-grok",
        _ => "engram-custom",
    }
}

impl Ui {
    pub(super) fn prefill_login(&mut self, cx: &mut Context<Self>) {
        let health = &self.gateway["health"];
        let issuer = string(health, "oauth_issuer").to_owned();
        if issuer.is_empty() || health["oauth"] != true {
            return;
        }
        let managed = string(&self.gateway["saved"], "keycloak") == issuer;
        if self.form.get("issuer", cx).is_empty() {
            self.field("issuer", &issuer, "", cx);
        }
        if managed && self.form.get("client", cx).is_empty() {
            self.field("client", client_name(&self.form.id), "", cx);
        }
    }

    fn login_origin(&self) -> &str {
        string(&self.gateway["saved"], "public_url")
    }

    pub(super) fn can_save_login(&self) -> bool {
        self.form.val("stage") == "save"
            && !self.login_origin().is_empty()
            && self.gateway["environment_oauth"] != true
    }

    pub(super) fn login_view(&self, cx: &Context<Self>) -> Div {
        let k = self.ink;
        let saved = &self.gateway["saved"];
        let configured = saved["keycloak"].is_string();
        let origin = self.login_origin();
        let advanced = || {
            self.btn(
                "Other sign-in services",
                Msg::Guide("authentication.md#other-sign-in-services"),
                false,
                cx,
            )
        };
        if self.gateway["environment_oauth"] == true {
            return col().gap(px(14.))
                .child(strong("OAuth is managed by your service", k.text, 18.))
                .child(label("Your gateway inherits its sign-in settings from Core. Use your existing provider, then link each identity in Agents.", k.soft, 15.))
                .child(row().child(advanced()));
        }
        if origin.is_empty() {
            return col().gap(px(14.))
                .child(strong("Save a public origin first", k.text, 18.))
                .child(label("In More → Connections, enter your HTTPS address without /mcp. Choose Save settings. Come back here to connect your sign-in service.", k.soft, 15.))
                .child(row().child(self.btn("Connections", Msg::Go(Page::Gateway), true, cx)))
                .when(configured, |d| d.child(row().child(self.btn("Remove settings", open(Sheet::RemoveLogin, ""), false, cx))));
        }
        let index = STAGES
            .iter()
            .position(|s| s.0 == self.form.val("stage"))
            .unwrap_or(0);
        let mut nav = row().gap(px(5.));
        for (n, (id, title)) in STAGES.iter().enumerate() {
            nav = nav.child(
                self.hit(*id, Msg::Select("stage", (*id).into()), cx)
                    .px(px(9.))
                    .h(px(31.))
                    .when(index == n, |d| d.bg(rgb(k.side)))
                    .child(strong(
                        format!("{}  {title}", n + 1),
                        if n == index { k.accent } else { k.soft },
                        13.,
                    )),
            );
        }
        let note = |text: &str| label(text.to_owned(), k.soft, 14.).line_height(px(21.));
        let title = |text: &str| strong(text.to_owned(), k.text, 18.);
        let copy = |id: &'static str, value: String| {
            self.hit(id, Msg::Copy(value.clone()), cx)
                .gap(px(10.))
                .rounded(px(12.))
                .p(px(12.))
                .bg(rgb(k.side))
                .child(label(value, k.text, 14.).flex_1().min_w_0())
                .child(icon("copy", 15., k.accent))
        };
        let step = |n, heading, detail| connections::step(n, heading, detail, k);
        let body = col().gap(px(15.));
        let page = match index {
            0 => body
                .child(title("Choose where you’ll sign in"))
                .child(note("ChatGPT needs browser sign-in. Claude, Grok and Muse can keep their own Engram keys. Set up Keycloak once for everyone who needs OAuth."))
                .child(step(1,"Open a Keycloak admin console","Already have one? Use it. Otherwise Cloud-IAM can host Keycloak for you. Review the plan, create a deployment and open the admin console. It will handle sign-ins. Your vault stays on this computer."))
                .child(row().gap(px(8.)).child(self.btn("Open Cloud-IAM",Msg::KeycloakSite,false,cx)).child(advanced()))
                .child(step(2,"Choose a realm","Use your assigned realm or create one called engram. A realm groups this project’s logins. Keep the master administration realm separate."))
                .child(step(3,"Create your own sign-in","In Users → Add user, enter a username and create the user. Under Credentials set a password. Keep the user ID from Details for later. This is the account you’ll use when the assistant opens a browser.")),
            1 => body
                .child(title("Give Engram permission to check sign-ins"))
                .child(note("In Keycloak → Clients → Create client, select OpenID Connect. Use this exact Client ID."))
                .child(copy("gateway-name","engram-gateway".into()))
                .child(step(1,"Create the gateway client","Turn Client authentication on. Disable Standard flow, Direct access grants and Implicit flow. This client only checks tokens. Don’t give it administrator roles. Save."))
                .child(step(2,"Find its secret","Open Clients → engram-gateway → Credentials. Leave that page available for step 5. Only Engram gets this client secret. Never paste it into an assistant or a chat."))
                .child(step(3,"Find your issuer URL","Open Realm settings → OpenID Endpoint Configuration. Find the issuer value at the top of the JSON. It ends with /realms/your-realm. You can also use that page’s address in step 5.")),
            2 => body
                .child(title("Tell Keycloak which tokens Engram accepts"))
                .child(note("Under Client scopes → Create client scope, name it engram. Choose OpenID Connect, Type None and Include in token scope on. Save. Assign this scope only to assistants you connect."))
                .child(step(1,"Add an Audience mapper","Under engram → Mappers → Configure a new mapper → Audience, name it MCP. Paste this into Included Custom Audience. Include it in the access token and introspection response. Save."))
                .child(copy("audience",format!("{origin}/mcp")))
                .child(step(2,"Add a second Audience mapper","Choose Add mapper → By configuration → Audience. Name it Gateway. Set Included Client Audience to engram-gateway. Include it in the access token and introspection response. Save.")),
            3 => body
                .child(title("Let assistants find the sign-in page"))
                .child(note("For Cloudflare, open Networking → Tunnels → your tunnel → Routes. Keep your /mcp route. Add another published application on the same hostname with this Path."))
                .child(copy("discovery-path",r"^/\.well-known/oauth-protected-resource/mcp$".into()))
                .child(note("Use the same Service URL and HTTP Host Header as the existing route. Keep the 404 fallback and /health private."))
                .child(copy("service",format!("http://127.0.0.1:{}",saved["port"])))
                .child(note("For ngrok or a custom proxy, allow GET on the discovery path in addition to POST /mcp. The written guide includes an ngrok policy.")),
            _ => body
                .child(title(if configured {"Update Keycloak sign-in"} else {"Connect Keycloak to Engram"}))
                .child(note("Use the issuer from Realm settings and the secret from Clients → engram-gateway → Credentials. Your system credential manager stores the secret."))
                .child(self.input("issuer","Keycloak issuer URL",cx))
                .child(self.input("secret","engram-gateway client secret",cx))
                .child(step(1,"Save, then restart the gateway","Stop and start the gateway in Connections. This briefly interrupts assistants."))
                .child(step(2,"Check this address after restart","Copy this link into a browser. Look for your MCP URL and Keycloak issuer."))
                .child(copy("metadata",format!("{origin}/.well-known/oauth-protected-resource/mcp")))
                .child(note("Next, open Agents → your assistant for its own OAuth client setup."))
                .when(configured, |d| d.child(row().child(self.btn("Remove settings",open(Sheet::RemoveLogin,""),false,cx)))),
        };
        let mut bottom = row().gap(px(10.)).child(self.btn(
            "Written guide",
            Msg::Guide("authentication.md#oauth-setup"),
            false,
            cx,
        ));
        if let Some((next, title)) = STAGES.get(index + 1) {
            bottom = bottom.child(self.btn(
                &format!("Next · {title}"),
                Msg::Select("stage", (*next).into()),
                true,
                cx,
            ));
        }
        col()
            .gap(px(16.))
            .child(nav)
            .child(page)
            .when(index + 1 < STAGES.len(), |d| d.child(bottom))
    }
}
