# Development

Work from the workspace root. Rust 1.90.0, Node 24.13.1 and pnpm 10.28.2 were used on Windows. Cargo's compatibility resolver selected Tauri 2.12.7 and SQLx 0.8.6. Commit both lockfiles. Development uses [Tauri with Vite](https://v2.tauri.app/start/frontend/vite/) and the [shadcn/ui Vite pattern](https://ui.shadcn.com/docs/installation/vite) with local components, Radix primitives, Tailwind 4 and Lucide.

```sh
pnpm install --frozen-lockfile
pnpm dev
```

Vite binds only to 127.0.0.1 port 1420. Launch through Tauri to enable native commands. A browser tab alone cannot connect. The root script builds the daemon, gateway and CLI first. A running daemon locks its binary on Windows, so stop it before rebuilding. For headless iteration use `pnpm daemon` and `pnpm cli status` in separate terminals.

## Verification

```sh
pnpm check
pnpm test
pnpm build
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
node tests/headless.mjs
node tests/gateway.mjs
```

The legacy Node integration client uses a new temporary data directory. It attempts an incorrect authentication proof and a duplicate daemon, exercises all nine MCP tools, verifies scope, runs a real simulated handoff and restarts Core. A rejection warning is expected. Network tests use an ephemeral Axum server on loopback. No external provider requests are needed.

The [gateway demo](gateway.md#repeatable-acceptance-run) tests 13 additional tools through separate identities, loopback HTTP, scoped stdio, metadata, permissions, restart and revocation. The desktop uses bundled SVGs from [Lobe Icons](https://github.com/lobehub/lobe-icons) under the [MIT license](Lobe-Icons-LICENSE.txt). Brand marks belong to their respective owners.

Run `pnpm --filter desktop format` and `cargo fmt --all` before submitting changes. For command changes, update the Rust enum, run `cargo run -p engram-protocol --example contracts` and commit the generated commands.ts. A Rust test checks it byte for byte after normalizing line endings. Snapshot view types are maintained in model.ts.

Append numbered migrations under migrations/. Existing databases validate checksums, so keep released migrations immutable. SQLx embeds them into Core. Use `ENGRAM_HOME` for a fresh test database and never check it in.

## Build variants

`pnpm build` embeds the UI in debug binaries and `pnpm release` produces optimized binaries under target/release. Keep the five executables together for a portable distribution. Plain `cargo build` without the custom-protocol feature expects a running Vite server for the dashboard. Native installers are not produced.
