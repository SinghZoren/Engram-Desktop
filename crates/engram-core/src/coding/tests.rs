use super::*;
use CodingAction::*;
use engram_protocol::token_proof;

#[derive(Clone, Copy)]
struct Mock;
impl Launcher for Mock {
    fn find(self, _: &str) -> Result<(PathBuf, bool)> {
        Ok((std::env::current_exe()?, false))
    }
    fn start(self, spec: &Value) -> Result<()> {
        let dir = Path::new(text(spec, "directory")?);
        assert!(dir.join(".git").is_dir());
        assert!(!dir.join(".env").exists());
        assert!(!dir.join("untracked").exists());
        if spec["review_of"].is_string() {
            assert_eq!(fs::read_to_string(dir.join("main.rs"))?, "second");
            assert_eq!(
                fs::read_to_string(dir.join(".engram-review/before/main.rs"))?,
                "first"
            );
            assert!(dir.join(".engram-review/changes.json").is_file());
            fs::write(dir.join("ENGRAM_REVIEW.md"), "private findings")?;
            return Ok(());
        }
        assert_eq!(fs::read_to_string(dir.join("main.rs"))?, "first");
        assert_eq!(
            fs::read_to_string(dir.join("ENGRAM_REQUEST.md"))?,
            "Improve chat\n\nTest --no-verify $(untrusted)"
        );
        assert!(!spec["args"].to_string().contains("$(untrusted)"));
        fs::write(dir.join("main.rs"), "second")?;
        Ok(())
    }
}
#[tokio::test]
async fn coding_sessions_need_the_owner_and_only_copy_committed_files() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let repo = dir.path().join("test project");
    fs::create_dir(&repo)?;
    let repository = repo.to_str().unwrap().to_owned();
    for args in [
        &["init", "--template=", "-q"][..],
        &["config", "user.email", "fixture@example.invalid"],
        &["config", "user.name", "Engram"],
    ] {
        assert!(
            std::process::Command::new("git")
                .current_dir(&repo)
                .args(args)
                .status()?
                .success()
        );
    }
    fs::write(repo.join("main.rs"), "first")?;
    fs::write(repo.join(".env"), "excluded")?;
    let commit = || -> Result<()> {
        for args in [
            &["add", "-f", "main.rs", ".env"][..],
            &["commit", "-qm", "fixture"],
        ] {
            assert!(
                std::process::Command::new("git")
                    .current_dir(&repo)
                    .args([
                        "-c",
                        "core.hooksPath=/dev/null",
                        "-c",
                        "commit.gpgsign=false"
                    ])
                    .args(args)
                    .status()?
                    .success()
            );
        }
        Ok(())
    };
    commit()?;
    fs::write(repo.join("untracked"), "private")?;
    let core = Core::open(&dir.path().join("core.sqlite")).await?;
    let paired = core
        .execute(
            Role::Owner,
            "local",
            Command::Pair {
                name: "Test".into(),
                platform: "custom".into(),
                mode: "token".into(),
                scopes: vec!["inbox".into(), "messages".into()],
                issuer: String::new(),
                subject: String::new(),
                client: String::new(),
            },
        )
        .await?;
    let gateway = |op: &str, v: Value| Command::Gateway {
        proof: token_proof(paired["token"].as_str().unwrap()),
        operation: op.to_owned(),
        body: v.to_string(),
    };
    for tool in ["claude", "codex", "antigravity", "invalid", "stale"] {
        let req = gateway(
            "sessions.request",
            json!({"tool":if tool=="stale"{"codex"}else{tool},"title":"Improve chat","body":"Test --no-verify $(untrusted)","origin":"internal","key":tool}),
        );
        let res = core.execute(Role::Gateway, "local", req.clone()).await;
        if tool == "invalid" {
            assert!(res.is_err());
            continue;
        }
        let request = res?;
        assert_eq!(core.execute(Role::Gateway, "local", req).await?, request);
        let proposal = text(&request, "id")?.to_owned();
        let prepare = Prepare {
            proposal: proposal.clone(),
            repository: repository.clone(),
        };
        assert!(
            core.execute(
                Role::Gateway,
                "local",
                Command::Coding {
                    action: prepare.clone()
                }
            )
            .await
            .is_err()
        );
        assert!(
            core.execute(
                Role::Owner,
                "demo",
                Command::Coding {
                    action: prepare.clone()
                }
            )
            .await
            .is_err()
        );
        let stage = core.coding(prepare, Mock).await?;
        let digest = text(&stage, "session_digest")?.to_owned();
        assert!(
            core.coding(
                Open {
                    proposal: proposal.clone(),
                    digest: "other".into()
                },
                Mock
            )
            .await
            .is_err()
        );
        let open = Open {
            proposal: proposal.clone(),
            digest,
        };
        let status = gateway("jobs.status", json!({"proposal":proposal}));
        let view = core
            .execute(Role::Gateway, "local", gateway("gc.read", json!({})))
            .await?;
        assert!(!view.to_string().contains("test project"));
        if tool == "stale" {
            fs::write(repo.join("main.rs"), "moved")?;
            commit()?;
            assert!(core.coding(open, Mock).await.is_err());
            assert_eq!(
                core.execute(Role::Gateway, "local", status).await?["state"],
                "failed"
            );
            continue;
        }
        assert_eq!(
            core.coding(open.clone(), Mock).await?["session_state"],
            "opened"
        );
        assert!(core.coding(open, Mock).await.is_err());
        assert_eq!(fs::read_to_string(repo.join("main.rs"))?, "first");
        if tool == "claude" {
            let inspect = Inspect {
                proposal: proposal.clone(),
                file: None,
            };
            assert!(
                core.execute(
                    Role::Gateway,
                    "local",
                    Command::Coding {
                        action: inspect.clone()
                    }
                )
                .await
                .is_err()
            );
            let view = core.coding(inspect.clone(), Mock).await?;
            assert_eq!(view["changes"], json!([["main.rs", "Modified"]]));
            assert!(view["preview"].to_string().contains("second"));
            let expected = text(&view, "digest")?.to_string();
            let path = Path::new(text(&view, "directory")?);
            let saved = core
                .coding(
                    Checkpoint {
                        proposal: proposal.clone(),
                        expected: expected.clone(),
                        label: "Ready for tests".into(),
                    },
                    Mock,
                )
                .await?;
            let point = text(&saved["points"][0], "id")?.to_string();
            let review = |tool: &str, key: &str| {
                gateway(
                    "sessions.request",
                    json!({"review_of":proposal,"tool":tool,"key":key,"title":"Review changes","body":"Check tests","origin":"internal"}),
                )
            };
            assert!(
                core.execute(Role::Gateway, "local", review("claude", "same"))
                    .await
                    .is_err()
            );
            let child = core
                .execute(Role::Gateway, "local", review("codex", "other"))
                .await?;
            let rid = text(&child, "id")?.to_owned();
            let ready = core
                .coding(
                    Prepare {
                        proposal: rid.clone(),
                        repository: String::new(),
                    },
                    Mock,
                )
                .await?;
            assert_eq!(ready["session_spec"]["commit"], expected);
            core.coding(
                Open {
                    proposal: rid.clone(),
                    digest: text(&ready, "session_digest")?.into(),
                },
                Mock,
            )
            .await?;
            let report = core
                .coding(
                    ReadReport {
                        proposal: rid.clone(),
                    },
                    Mock,
                )
                .await?;
            assert_eq!(report["report"], "private findings");
            core.coding(
                Verdict {
                    proposal: rid,
                    verdict: "passed".into(),
                    summary: "All checks passed".into(),
                },
                Mock,
            )
            .await?;
            let shared = core.execute(Role::Gateway, "local", status.clone()).await?;
            assert_eq!(shared["reviews"][0]["verdict"], "passed");
            assert!(!shared.to_string().contains("private findings"));
            let stale = core
                .execute(Role::Gateway, "local", review("codex", "changed"))
                .await?;
            let rid = text(&stale, "id")?.to_owned();
            let ready = core
                .coding(
                    Prepare {
                        proposal: rid.clone(),
                        repository: String::new(),
                    },
                    Mock,
                )
                .await?;
            fs::write(path.join("main.rs"), "third")?;
            assert!(
                core.coding(
                    Open {
                        proposal: rid,
                        digest: text(&ready, "session_digest")?.into()
                    },
                    Mock
                )
                .await
                .is_err()
            );
            assert!(
                core.coding(
                    Restore {
                        proposal: proposal.clone(),
                        expected: expected.clone(),
                        point: point.clone()
                    },
                    Mock
                )
                .await
                .is_err()
            );
            let other = core.coding(inspect.clone(), Mock).await?;
            assert_ne!(other["digest"], other["reviews"][0]["tested_hash"]);
            let restored = core
                .coding(
                    Restore {
                        proposal: proposal.clone(),
                        expected: text(&other, "digest")?.into(),
                        point: point.clone(),
                    },
                    Mock,
                )
                .await?;
            assert_eq!(restored["digest"], expected);
            assert_eq!(fs::read_to_string(path.join("main.rs"))?, "third");
            assert_eq!(
                core.coding(inspect, Mock).await?["directory"],
                restored["directory"]
            );
            let folder: String = sqlx::query_scalar("SELECT folder FROM coding_points WHERE id=?")
                .bind(&point)
                .fetch_one(&core.pool)
                .await?;
            fs::write(Path::new(&folder).join("main.rs"), "tampered")?;
            assert!(
                core.coding(
                    Restore {
                        proposal: proposal.clone(),
                        expected,
                        point
                    },
                    Mock
                )
                .await
                .is_err()
            );
            let d = core
                .execute(Role::Gateway, "local", gateway("digest.read", json!({})))
                .await?;
            assert!(
                d["results"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|x| x["state"] == "failed")
            );
            assert!(!d.to_string().contains("private findings"));
            assert!(
                !core
                    .execute(Role::Gateway, "local", gateway("gc.read", json!({})))
                    .await?
                    .to_string()
                    .contains("Engram-restored-")
            );
        }
        core.coding(
            Close {
                proposal,
                summary: "Checked copy".into(),
            },
            Mock,
        )
        .await?;
        assert_eq!(
            core.execute(Role::Gateway, "local", status).await?["result"],
            "Checked copy"
        );
    }
    Ok(())
}
