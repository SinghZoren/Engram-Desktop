fn main() {
    std::fs::write(
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../apps/desktop/src/commands.ts"
        ),
        engram_protocol::contract(),
    )
    .unwrap()
}
