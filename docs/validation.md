# Validation record

## 2026-12-26: Nautilus revision alignment

Source: [Debugger 8bee16a4](https://github.com/ligl/struxis-debugger/commit/8bee16a4582707742ae76c0e25f16f576bf82ce3), sibling [Capitus 6520e04e](https://github.com/ligl/capitus/commit/6520e04e362b12d786f30d70200d83f8d9bcfb12), Nautilus 0.71.0 / [a9acb694](https://github.com/nautechsystems/nautilus_trader/commit/a9acb69496241fb96051cbfdc0b40ffe04cdb16c). Linux x86-64 cloud, Rust 1.100.1, locked offline Cargo dependencies, warnings denied, no broker connections. The real-BTC 5-minute and ETH daily Parquet streams and both Instrument records (74 files) were retrieved from the fixed Capitus commit and checked against their Git blob hashes. The Catalog remained read-only and outside the Debugger repository.

| Command | Result |
| --- | --- |
| `cargo metadata --locked --offline --format-version 1 --filter-platform x86_64-unknown-linux-gnu` | Passed; all 14 upstream Nautilus packages use the same revision as Capitus. |
| `cargo test --locked --offline --all-targets --no-fail-fast` | 199 binary + 11 version-consistency tests passed with the real Catalog configured. |
| `cargo test --locked --offline --all-targets --features high-precision --no-fail-fast` | 199 binary + 11 version-consistency tests passed with the real Catalog configured. |
| `cargo test --locked --offline --profile dev --features catalog-integration-tests --all-targets --no-fail-fast` | 201 binary + 170 integration + 11 version-consistency tests passed; zero failures. |
| `cd frontend && bun install --frozen-lockfile && bun run check` | 490/490 Vitest tests, TypeScript check and production build passed. Vite reported a chunk-size advisory. |
| Browser E2E with installed Debian Chromium Headless Shell 156.0.8078.159 | 72/72 passed on a serial run. The first two-worker run passed 71/72; the dock-menu click was intercepted by the standalone browser's missing-Tauri-IPC error toast, and the same case passed all three isolated repeats. The locked Playwright browser download returned HTTP 403; the replacement executable and worker count were supplied via a temporary external-run configuration, with no committed test changes. |

Set `CAPITUS_STRUXIS_DEBUGGER_CATALOG_DIR` to the authorized real Catalog for the Rust commands. Without a configured Catalog, the default and high-precision test runs each had one expected environment-related discovery failure; both complete reruns above passed. Counts exclude nested subprocess test-harness output that duplicates an outer test.

### Full-history Origin Load cost

The default test profile's real-Catalog binary suite completed **201/201** in 3069.64 seconds; the integration target completed 169 distinct test instances successfully before the duplicate full-history BTC Origin Load was interrupted after more than an hour of overall execution. The command did not exit successfully and is not a complete default test-profile integration pass. The same exact Origin Load test passed in the project's existing dev profile in 344.94 seconds (two full loads), and the complete dev-profile Catalog suite passed as shown above. The existing profiles differ in optimization and debug assertions: the test profile enables debug assertions and the dev profile disables them; neither test source nor its explicit assertions were changed. The test reads the full BTC 5-minute stream, not a substitute.

Diagnostic runs on contiguous subsets of the original Parquet files, using the same exact test, passed on 1, 2 and 10 files (1.67 s, 1.98 s, 53.64 s in the test profile). Both the test and dev profiles exceeded the diagnostic timeout on 20 files (180 s and 120 s respectively). These are diagnostic observations under concurrent cloud load, not a controlled benchmark or a demonstrated dependency-upgrade regression. Struxis Debug validation revisits retained Swing/Trend sequences, and Origin Load deliberately retains the full input structure; growing history also affects the ordinary Trend replay path. Large full-history research should be profiled separately before changing domain semantics or retention.

A real physical desktop session, GPU/IME behavior, and the native Tauri desktop E2E harness were not verified by the cloud browser suite. This record is not production trading acceptance.
