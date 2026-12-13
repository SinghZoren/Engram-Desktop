# Development

Work from the repository root. The pinned Rust toolchain builds the desktop, Core, command line client and both MCP processes. Install the [platform prerequisites](install.md) first.

```sh
cargo build --locked
cargo run --locked -p engram-desktop
```

The [GPUI](https://gpui.rs/) window lives under `apps/native`. The desktop locates the daemon next to itself. Stop a running copy before replacing its executable on Windows. Set `ENGRAM_HOME` to a temporary directory to test a fresh workspace. For the interactive shell, run `cargo run --locked -p engram-cli` after building the workspace. The shell and desktop can each start the same Core binary. The desktop, CLI, Core and MCP services are written in Rust. Node is used for integration checks, release packaging and the macOS build adapter.

## macOS builds

To match the distributed app, run the following on a Mac.

```sh
node scripts/mac-cargo.mjs build --locked
node scripts/check-mac.mjs
target/debug/engram-desktop
```

GPUI 0.3 selects its Metal renderer at compile time. The script copies the pinned macOS backend under `target/engram-mac`, installs the renderer adapter from `apps/native/macos/renderer.rs` and passes a Cargo path override for this invocation. It leaves the registry, global Cargo configuration and dependency graph alone. Use the same wrapper for `run` or `build --release`. Plain Cargo uses upstream GPUI and needs Metal.

The packaged Mac check verifies the bundle signature, executable architecture, app icon, Core handshake and software window startup in an isolated profile. The Intel package runs under Rosetta on an Apple silicon runner.

## Verification

```sh
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --locked
node scripts/check-headless.mjs
node scripts/check-gateway.mjs
```

Run the integration clients using Node 24. Add `--walkthrough` to the gateway test for an interactive desktop pass through onboarding, a running assignment and a completed handoff. Close each Engram window to advance.

### Visual checks on Windows

The render test replays the same walkthrough through hidden GPUI windows. It reads the GPU output directly into `target/visual`, checks for empty or undersized frames and uses the isolated gateway data. Run it on a machine with a graphics driver.

```sh
cargo build --locked --features engram-desktop/visual-tests
node scripts/check-gateway.mjs --render-test
node scripts/check-tray.mjs
```

Inspect those PNGs before replacing documentation images. The feature is disabled in normal builds.

### Integration coverage

The headless integration test uses a new temporary data directory. It exercises interactive vault search, private notes, profile selection and confirmation checks. It attempts an incorrect authentication proof and a duplicate daemon, exercises all nine MCP tools, verifies scope, exercises a simulated handoff, moves the vault and checks recovery after a disconnected drive and restart. A rejection warning is expected. Network tests use an ephemeral Axum server on loopback. No external provider requests are needed.

The [gateway demo](gateway.md#repeatable-acceptance-run) tests 13 additional tools through separate identities, loopback HTTP, scoped stdio, metadata, permissions, restart and revocation. It also checks that only the selected assistant receives a message sent from the interactive shell. The render test adds two simulated connections for the hub screenshots. The desktop uses bundled SVGs from [Lobe Icons](https://github.com/lobehub/lobe-icons) under the [MIT license](Lobe-Icons-LICENSE.txt). Brand marks belong to their respective owners.

For protocol changes, update the Rust command enum and the callers that use it. Append numbered migrations under `migrations/`. Existing databases validate checksums, so keep released migrations immutable. SQLx embeds migrations into Core. Use `ENGRAM_HOME` for a fresh test profile.

## Prepare a release

1. Set the workspace version in `Cargo.toml` and update `Cargo.lock`. Keep [release notes](release-notes.md) current. Use a new version for each published release.
2. Push to `main` and check [Build and test](https://github.com/SinghZoren/Engram-Desktop/actions/workflows/ci.yml). Normal builds run formatting, Clippy, Rust tests and the integration clients. Documentation-only pushes skip builds.
3. Select **Run workflow**, choose **main** and check **Prepare an unpublished release with all downloads**. The [workflow](../.github/workflows/ci.yml) builds optimized Windows x64, Linux x64, macOS arm64 and Intel macOS packages. The Intel build is cross-compiled. Each native runner exercises its binaries before packaging.
4. Review the **draft prerelease** in [Releases](https://github.com/SinghZoren/Engram-Desktop/releases). Confirm its target commit, version, four archives and `SHA256SUMS`. Extract the packages, check the checksums and run the appropriate platform smoke tests before deciding whether to publish. Running the workflow again for the same version replaces the draft’s downloads and notes. It refuses to update a published release. Publication is manual.

To produce the archive for your own system with Rust and Node 24, run

```sh
cargo build --locked --release
node scripts/package.mjs
```

The output is in `dist/`. All five executables must travel together. Native input adapts the [GPUI example](../apps/native/GPUI-LICENSE). Interface icons use [Lucide](../apps/native/LUCIDE-LICENSE).
