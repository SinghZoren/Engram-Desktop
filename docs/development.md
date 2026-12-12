# Development

Work from the repository root. The pinned Rust toolchain builds the desktop, Core, command line client and both MCP processes. Install the [platform prerequisites](install.md) first.

```sh
cargo build --locked
cargo run --locked -p engram-desktop
```

The [GPUI](https://gpui.rs/) window lives under `apps/native`. The desktop locates the daemon next to itself. Stop a running copy before replacing its executable on Windows. Set `ENGRAM_HOME` to a temporary directory to test a fresh workspace. For headless development run `cargo run -p engram-daemon` and `cargo run -p engram-cli -- status` in separate terminals.

## Verification

```sh
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --locked
node tests/headless.mjs
node tests/gateway.mjs
```

Run the integration clients using Node 24. Add `--walkthrough` to the gateway test for an interactive desktop pass through onboarding, a running assignment and a completed handoff. Check the inspector in each window and close it to advance.

### Visual checks on Windows

The render test replays the same walkthrough through hidden GPUI windows. It reads the GPU output directly into `target/visual`, checks for empty or undersized frames and uses the isolated gateway data. Run it on a machine with a graphics driver.

```sh
cargo build --locked --features engram-desktop/visual-tests
node tests/gateway.mjs --render-test
```

Inspect those PNGs before replacing documentation images. The feature is disabled in normal builds.

### Integration coverage

The legacy Node integration client uses a new temporary data directory. It attempts an incorrect authentication proof and a duplicate daemon, exercises all nine MCP tools, verifies scope, runs a real simulated handoff and restarts Core. A rejection warning is expected. Network tests use an ephemeral Axum server on loopback. No external provider requests are needed.

The [gateway demo](gateway.md#repeatable-acceptance-run) tests 13 additional tools through separate identities, loopback HTTP, scoped stdio, metadata, permissions, restart and revocation. The desktop uses bundled SVGs from [Lobe Icons](https://github.com/lobehub/lobe-icons) under the [MIT license](Lobe-Icons-LICENSE.txt). Brand marks belong to their respective owners.

Run `pnpm --filter desktop format` and `cargo fmt --all` before submitting changes. For command changes, update the Rust enum, run `cargo run -p engram-protocol --example contracts` and commit the generated commands.ts. A Rust test checks it byte for byte after normalizing line endings. Snapshot view types are maintained in model.ts.

Append numbered migrations under migrations/. Existing databases validate checksums, so keep released migrations immutable. SQLx embeds them into Core. Use `ENGRAM_HOME` for a fresh test database and never check it in.

## Build variants

`cargo build --locked --release` produces five portable executables under `target/release`. Keep them together. Native input adapts the [GPUI example](../apps/native/GPUI-LICENSE). Interface icons use [Lucide](../apps/native/LUCIDE-LICENSE).

The older React and Tauri client is optional. Install Node 24, pnpm 10.28.2 and the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/), then run `pnpm install --frozen-lockfile`. Use `pnpm dev:tauri` for development, `pnpm test:tauri` for frontend checks and `pnpm build:tauri` for the alternate `engram-tauri` executable. It uses the same authenticated Core protocol and data directory.
