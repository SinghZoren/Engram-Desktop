use super::*;

fn config(path: &Path, exe: &Path, on: bool) -> Result<(Vec<u8>, Vec<u8>)> {
    ensure!(
        regular(path)?.is_file(),
        "Open T3 Code once to create its settings."
    );
    let before = fs::read(path)?;
    let mut data: Value = serde_json::from_slice(&before).context("Invalid T3 Code settings")?;
    let root = data
        .as_object_mut()
        .context("Expected T3 settings object")?;
    let servers = root
        .entry("mcpServers")
        .or_insert_with(|| json!({}))
        .as_object_mut()
        .context("Invalid T3 MCP server list")?;
    if let Some(current) = servers.get("engram") {
        ensure!(
            current["args"] == json!(["--stdio", "--t3"])
                && current["command"]
                    .as_str()
                    .is_some_and(|p| Path::new(p).file_name() == exe.file_name()),
            "An unrelated server named engram exists in T3 Code. Rename it first."
        )
    }
    if on {
        let path = exe
            .to_str()
            .context("Unsupported installation path")?
            .trim_start_matches(r"\\?\");
        servers.insert(
            "engram".into(),
            json!({"command":path,"args":["--stdio","--t3"]}),
        );
    } else {
        servers.remove("engram");
    }
    Ok((before, serde_json::to_vec_pretty(&data)?))
}
pub(super) async fn configure(db: &mut Db, on: bool) -> Result<Value> {
    ensure!(
        std::env::var_os("ENGRAM_HOME").is_none(),
        "T3 is available only in the primary profile"
    );
    let home = std::env::var_os("T3CODE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::home_dir().map(|h| h.join(".t3")))
        .context("Missing home folder")?;
    ensure!(home.is_absolute(), "Invalid T3 home");
    let path = home.join("userdata/settings.json");
    let exe = std::env::current_exe()?
        .with_file_name(format!("engram-gateway{}", std::env::consts::EXE_SUFFIX));
    ensure!(exe.is_file(), "Keep the gateway next to Engram Core.");
    let credential = keyring::Entry::new("org.engram.desktop", "t3-code")?;
    let current = sqlx::query_scalar::<_, String>(
        "SELECT agent FROM t3_connection JOIN connections USING(agent) WHERE revoked IS NULL",
    )
    .fetch_optional(&mut *db)
    .await?;
    if !on {
        if let Some(id) = current {
            inbox::revoke(db, "local", &id).await?;
        }
        exec!(db, "DELETE FROM t3_connection");
        let _ = credential.delete_credential();
        if let Ok((before, after)) = config(&path, &exe, false) {
            let _ = save(&path, Some(&before), &after);
        }
        return Ok(json!({"connected":false}));
    }
    let (before, after) = config(&path, &exe, true)
        .context("Open T3 Code and check its MCP settings before connecting")?;
    let paired = if let Some(id) = current {
        inbox::rotate(db, "local", &id, None).await?
    } else {
        let v = inbox::pair(
            db,
            "local",
            Command::Pair {
                name: "T3 Code".into(),
                platform: "custom".into(),
                mode: "token".into(),
                scopes: vec!["inbox".into(), "messages".into()],
                issuer: String::new(),
                client: String::new(),
                subject: String::new(),
            },
        )
        .await?;
        exec!(
            db,
            "INSERT OR REPLACE INTO t3_connection VALUES(1,?)",
            v["id"].as_str()
        );
        v
    };
    let key = paired["token"].as_str().context("Missing local key")?;
    let previous = credential.get_password().ok();
    credential
        .set_password(key)
        .context("Unlock your operating system credential store")?;
    if let Err(e) = save(&path, Some(&before), &after) {
        if let Some(old) = previous {
            let _ = credential.set_password(&old);
        } else {
            let _ = credential.delete_credential();
        }
        return Err(e);
    }
    Ok(json!({"connected":true,"id":paired["id"]}))
}
#[test]
fn only_edit_our_t3_entry() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let path = temp.path().join("settings.json");
    let exe = temp.path().join("engram-gateway");
    let original = json!({"color":1,"mcpServers":{"other":{"command":"example"}}});
    fs::write(&path, original.to_string())?;
    let (before, after) = config(&path, &exe, true)?;
    let v: Value = serde_json::from_slice(&after)?;
    assert_eq!(
        v["mcpServers"]["engram"]["args"],
        json!(["--stdio", "--t3"])
    );
    assert!(!v.to_string().contains("token"));
    save(&path, Some(&before), &after)?;
    let (_, removed) = config(&path, &exe, false)?;
    assert_eq!(serde_json::from_slice::<Value>(&removed)?, original);
    fs::write(
        &path,
        r#"{"mcpServers":{"engram":{"command":"someone-else"}}}"#,
    )?;
    assert!(config(&path, &exe, true).is_err());
    Ok(())
}
