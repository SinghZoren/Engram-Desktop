# Local performance observations

These measurements cover the original foundation build before the personal inbox and gateway were added.

Measured December 11, 2026 in a Windows x64 development environment reporting Windows NT 10.0.26300, AMD Ryzen AI 9 365 and 20 logical processors. Builds used Rust 1.90 MSVC release optimization, SQLite on a local Windows filesystem and fresh synthetic data. Other development processes could run concurrently. No WebView was attached to the sampled daemon. MCP, provider calls, schedules and login launch were disabled.

| Measurement | Final sample |
| --- | ---: |
| Process launch through session-file publication, including empty database creation | 650 ms |
| Resident working set after idle interval | 11.49 MiB |
| OS-reported process CPU time in 12.01 s of idle time | 0 ms |
| Time between a mock task's stored creation and start timestamps | 5 ms |
| In-process database open and migrations | 48.29 ms |
| 100 individually committed memory additions with audit records | 373.28 ms |
| 100 single-result FTS5 prefix queries across 100 records | 44.12 ms |

These are individual observations. A prior build measured 11.43 MiB, 303 ms to session publication and 8 ms to dispatch. The idle observation is under the 50 MiB engineering target for this machine. CPU time below the accounting resolution can appear as zero. No percentiles, cold boot guarantee or cross-platform claims are implied.

## Reproduction

Build with `cargo build --locked --release`. From a PowerShell prompt at the root run `./scripts/measure.ps1`. The script launches an isolated daemon, times startup with a stopwatch, samples Windows process counters and dispatches one mock task. The short session-publication wait uses 5 ms sleeps. It leaves the synthetic database under target/measurement-* for inspection and stops the benchmark daemon. The launch metric excludes the subsequent CLI status round trip.

For the cross-platform storage check run `cargo run --release -p engram-core --example measure`. This uses a temporary local database, one connection and the real Core permission and query paths. Timings exclude IPC and compilation.
