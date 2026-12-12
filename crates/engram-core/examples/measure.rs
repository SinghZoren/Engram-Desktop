use engram_core::Core;
use engram_protocol::{Command, Role};
use std::time::Instant;

#[tokio::main(flavor = "current_thread")]
async fn main() -> anyhow::Result<()> {
    let dir = tempfile::tempdir()?;
    let start = Instant::now();
    let core = Core::open(&dir.path().join("bench.sqlite")).await?;
    println!("Fresh open and migrate {:?}", start.elapsed());
    let start = Instant::now();
    for i in 0..100 {
        core.execute(
            Role::Owner,
            "local",
            Command::Remember {
                content: format!("Synthetic note {i}"),
                kind: "observation".into(),
                private: false,
                propose: false,
            },
        )
        .await?;
    }
    println!("100 committed records {:?}", start.elapsed());
    let start = Instant::now();
    for _ in 0..100 {
        let result = core
            .execute(
                Role::Owner,
                "local",
                Command::Search {
                    query: "note 97".into(),
                    source: "user".into(),
                },
            )
            .await?;
        assert_eq!(result.as_array().unwrap().len(), 1);
    }
    println!("100 FTS5 queries {:?}", start.elapsed());
    Ok(())
}
