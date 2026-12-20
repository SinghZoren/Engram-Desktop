//! Dry run only. Trust comes from the supplied policy, never from the plan.
use serde::Deserialize;
use serde_json::Value;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Plan {
    repo: String,
    paths: Vec<String>,
    commands: Vec<Vec<String>>,
    execution: bool,
    new_branch: bool,
    sandboxed: bool,
    network: bool,
    secrets: bool,
    env: bool,
    install: bool,
    dependency_change: bool,
    outside_message: bool,
    delete: bool,
    merge: bool,
    push: bool,
    changes_policy: bool,
    retry: bool,
    origin: String,
    budget: Budget,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Budget {
    seconds: u32,
    cpu_seconds: u32,
    memory_mib: u32,
    jobs_today: u32,
    cents: u32,
}
pub(super) struct Policy<'a> {
    pub repo: &'a str,
    pub paths: &'a [&'a str],
    pub engram: &'a str,
}
fn protected(path: &str) -> bool {
    if path.is_empty() || !path.is_ascii() || path.contains(['\\', ':', '%']) {
        return true;
    }
    path.to_ascii_lowercase().split('/').any(|piece| {
        piece.starts_with('.')
            || piece.is_empty()
            || piece.ends_with(['.', ' '])
            || !piece
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
            || [
                "auth",
                "credential",
                "token",
                "secret",
                "password",
                "private",
                "key",
                "env",
                "allowlist",
                "gate",
                "tier",
                "policy",
                "runner",
                "workflow",
                "pipeline",
                "lock",
                "dependenc",
                "requirements",
                "jenkins",
                "dockerfile",
                "makefile",
                "manifest",
                "budget",
                "approval",
                "passwd",
                "cert",
                "capability",
            ]
            .iter()
            .any(|s| piece.contains(s))
            || matches!(
                piece,
                "ci" | "ci.yml"
                    | "ci.yaml"
                    | "cargo.toml"
                    | "package.json"
                    | "pyproject.toml"
                    | "go.mod"
                    | "go.sum"
                    | "pom.xml"
                    | "gemfile"
                    | "composer.json"
                    | "build.gradle"
                    | "build.gradle.kts"
                    | "deno.json"
                    | "pipfile"
                    | "project.clj"
                    | "build.rs"
                    | "caps"
            )
            || [
                ".pem", ".pfx", ".p12", ".crt", ".toml", ".yaml", ".yml", ".csproj",
            ]
            .iter()
            .any(|ext| piece.ends_with(ext))
    })
}
pub(super) fn classify(plan: Value, policy: &Policy<'_>) -> &'static str {
    if !plan.is_object() || !plan["budget"].is_object() {
        return "C";
    }
    let Ok(p) = serde_json::from_value::<Plan>(plan) else {
        return "C";
    };
    let b = &p.budget;
    if p.repo.trim().is_empty()
        || p.repo != policy.repo
        || p.repo.eq_ignore_ascii_case(policy.engram)
        || p.repo
            .replace('\\', "/")
            .split('/')
            .any(|s| s == ".." || s.eq_ignore_ascii_case("engram-desktop"))
        || !matches!(p.origin.as_str(), "internal" | "owner")
        || p.network
        || p.secrets
        || p.env
        || p.install
        || p.dependency_change
        || p.outside_message
        || p.delete
        || p.merge
        || p.push
        || p.changes_policy
        || p.retry
        || b.cents > 0
        || b.jobs_today >= 1
        || b.seconds > 30
        || b.cpu_seconds > 10
        || b.memory_mib > 512
        || p.paths
            .iter()
            .any(|s| protected(s) || !policy.paths.contains(&s.as_str()))
    {
        return "C";
    }
    if !p.execution {
        return if p.commands.is_empty() { "A" } else { "C" };
    }
    if p.sandboxed
        && p.new_branch
        && !p.paths.is_empty()
        && b.seconds > 0
        && b.cpu_seconds > 0
        && b.cpu_seconds <= b.seconds
        && b.memory_mib > 0
        && p.commands.len() == 1
        && p.commands[0] == ["claude", "-p"]
    {
        "B"
    } else {
        "C"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn ambiguity_and_all_boundary_crossings_go_to_owner() {
        let policy = Policy {
            repo: "/tmp/demo",
            paths: &["report.md"],
            engram: "/engram",
        };
        let valid = super::super::plan("/tmp/demo", true);
        let tier = |v| classify(v, &policy);
        assert_eq!(tier(valid.clone()), "B");
        let mut read = valid.clone();
        read["execution"] = json!(false);
        assert_eq!(tier(read.clone()), "C");
        read["commands"] = json!([]);
        assert_eq!(tier(read.clone()), "A");
        read["origin"] = json!("email");
        assert_eq!(tier(read), "C");
        for key in valid.as_object().unwrap().keys() {
            let mut v = valid.clone();
            v.as_object_mut().unwrap().remove(key);
            assert_eq!(tier(v), "C", "missing {key}");
            if let Some(old) = valid[key].as_bool() {
                let mut v = valid.clone();
                v[key] = json!(!old);
                assert_eq!(tier(v), "C", "toggled {key}");
            }
        }
        for (k, v) in [
            ("tier", json!("A")),
            ("repo", json!("/engram")),
            ("origin", json!("web")),
            ("paths", json!(["elsewhere"])),
            ("commands", json!([["git", "push"]])),
            ("commands", json!([["claude", "-p", "; rm"]])),
            ("commands", json!([["npm", "install"]])),
            ("commands", json!([])),
            ("budget", json!({})),
            ("budget", json!([30, 10, 512, 0, 0])),
        ] {
            let mut x = valid.clone();
            x[k] = v;
            assert_eq!(tier(x), "C", "{k}");
        }
        for k in [
            "seconds",
            "cpu_seconds",
            "memory_mib",
            "jobs_today",
            "cents",
            "new_limit",
        ] {
            let mut x = valid.clone();
            x["budget"][k] = json!(999);
            assert_eq!(tier(x), "C", "{k}");
            if k != "new_limit" {
                let mut missing = valid.clone();
                missing["budget"].as_object_mut().unwrap().remove(k);
                assert_eq!(tier(missing), "C", "missing budget.{k}");
            }
        }
        for path in [
            "../file",
            "src/.env.test",
            "secrets.txt",
            "key.pem",
            "src/authorization.rs",
            "ci/build",
            "Cargo.lock",
            "Cargo.toml",
            "package.json",
            "pnpm-lock.yaml",
            ".github/workflows/ci.yml",
            "tiers.rs",
            "config/allowlist",
            "a\\b",
            "a:/x",
            "requirements.txt",
            "go.mod",
            "gates.rs",
        ] {
            assert!(protected(path), "{path}");
        }
        assert_eq!(
            classify(
                valid,
                &Policy {
                    engram: policy.repo,
                    ..policy
                }
            ),
            "C"
        );
    }
}
