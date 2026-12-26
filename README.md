# Struxis Debugger

Struxis Debugger is a desktop application for inspecting, visualizing, and replaying market-structure processing in **Struxis**, built with **Rust**, **Tauri 2**, **Vue 3**, and **Bun**.

The application brings market data, derived structures, replay state, and diagnostic information into an interactive charting workspace. It is intended for developing, verifying, and troubleshooting Struxis behavior—not for live order execution.

> **Repository status:** Struxis Debugger owns its own Cargo workspace, lockfile, and desktop build workflow. It is a local engineering tool that consumes the current Capitus checkout through sibling-directory path dependencies. See [Build and dependency model](#build-and-dependency-model).

## What it provides

- **Market-structure visualization:** inspect the SBar, CBar, Swing, and Trend layers and their relationships.
- **Replay and inspection:** step through processing and inspect structure state at replay positions.
- **Snapshots:** save and restore replay/inspection state for debugging workflows.
- **Chart drawing tools:** annotate charts with lines and shapes while analyzing structure behavior.
- **Desktop diagnostics:** inspect application state through the Tauri desktop interface.

Some features require local market data and Capitus/Struxis integration. Availability depends on the checked-out project revision and test data.

## Technology

| Layer | Technology |
| --- | --- |
| Desktop application | Tauri 2 |
| Backend and domain integration | Rust |
| Frontend | Vue 3, TypeScript, Vite |
| Charts | Lightweight Charts |
| Frontend package manager | Bun 1.4.3 |
| Frontend tests | Vitest, Playwright |

## Replay preview

![Replay screenshot](snapshot/replay.png)

## Repository layout

```text
struxis-debugger/
├── src/                 # Rust application, replay and diagnostic integration
├── frontend/            # Vue frontend and browser E2E tests
├── desktop-e2e/         # Desktop E2E test harness
├── Cargo.toml           # Standalone Rust package and Cargo workspace
├── Cargo.lock           # Locked dependency graph
├── package.json         # Root-level frontend command wrappers
├── tauri.conf.json      # Tauri desktop configuration
└── README.md
```

The application owns its desktop UI, IPC interactions, replay worker lifecycle, and snapshot storage. It does not require `capitus-terminal` or `capitus-node` as application entry points.

## Related projects

- [Capitus](https://github.com/ligl/capitus) — trading intelligence and market-structure analysis system, including the Struxis and Strategy crates consumed by this debugger. Access to its private source requires authorization.

## Build and dependency model

Struxis Debugger is the application source of truth and is maintained independently of the Capitus repository. It is not a Capitus workspace member or Git submodule. Build, test, and commit changes from this repository's root.

Keep both existing repositories as sibling directories:

```text
workspace/
├── capitus/
└── struxis-debugger/
```

The Debugger consumes the local working tree through Cargo path dependencies:

- `capitus-struxis`: `../capitus/crates/struxis`
- `capitus-strategy`: `../capitus/crates/strategy`

This allows debugging the latest local Capitus code, including uncommitted changes, without a Git revision bump or fetching the private source through Cargo. The application owns its separate `Cargo.lock` and target directory. The lockfile fixes the external dependency graph, not the contents of local path dependencies. If Capitus changes its dependency graph, update the Debugger lockfile deliberately. When Capitus upgrades NautilusTrader, align the Debugger's direct NautilusTrader pins with the same revision before rebuilding, so both share the same runtime types.

Every Cargo build checks the current sibling Capitus and Debugger `Cargo.toml` and `Cargo.lock` files before running the Tauri build script. The check compares the declared Nautilus dependency versions and source selectors, and verifies that every resolved Nautilus package used by the Debugger matches Capitus by name, version, and exact source (including the Git revision). Capitus may contain additional Nautilus packages. A mismatch, missing file, or unverifiable/duplicate package identity fails the build with a diagnostic. The check does not change either lockfile or hard-code a particular revision, and Cargo re-runs it when any of the four files changes. Run the focused regression suite with `cargo test --locked --offline --test nautilus_version_consistency` from the Debugger repository root.

The Capitus checkout must already be available locally and authorized for use. Do not copy Capitus source or market data into this repository.

## Prerequisites

For development in the standalone repository:

- Rust 1.100.1 or newer, supporting **edition 2024**.
- **Bun 1.4.3**, as declared in `package.json`.
- **Tauri 2 CLI** (`cargo tauri`) and the platform's Tauri 2 system prerequisites.
- An authorized local Capitus checkout at `../capitus`, plus access to the locked third-party dependencies.

On Linux, follow the [Tauri 2 prerequisites](https://v2.tauri.app/start/prerequisites/) for required WebKit/GTK development packages. These system dependencies do not need reinstalling when the Git repository is reorganized.

## Development

### 1. Prepare the standalone workspace and Catalog

```bash
# From the directory that already contains the local capitus checkout:
git clone https://github.com/ligl/struxis-debugger.git
cd struxis-debugger
cargo fetch --locked
```

Configure the Nautilus Parquet Catalog using an absolute directory path. For a Catalog already maintained by Capitus:

```bash
export CAPITUS_STRUXIS_DEBUGGER_CATALOG_DIR="$(cd ../capitus/test_data/catalog && pwd)"
```

Alternatively, select **Choose Catalog directory…** in the **DATASET** dropdown. The native folder picker accepts a local Nautilus Parquet Catalog with discoverable Bar streams and matching Instrument metadata. The Debugger remembers the selected absolute path in its per-user application configuration (`catalog.json`) and restores it at startup. The saved selection takes precedence over the environment variable; if no selection has been saved and the environment variable is not set, the development build uses `test_data/catalog` in the Debugger project.

A successful directory change clears the previous Origin and Test Dataset and refreshes the stream list. Reset any existing Replay before switching. Canceling or selecting an invalid directory leaves the previous state and saved selection unchanged. If a saved directory is moved or deleted, select a replacement; discovery reports the missing Catalog. Snapshot files are retained; use the corresponding Catalog when viewing their historical market data. The application does not copy or modify the Catalog during discovery. Real-Catalog tests, including the discovery test in the default test suite, use the same configured directory. The Catalog is not distributed with this repository.

### 2. Install frontend dependencies

```bash
cd frontend
bun install --frozen-lockfile
cd ..
```

This restores project-local dependencies from `frontend/bun.lock`; it does not reinstall Bun itself.

### 3. Start the desktop application

```bash
cargo tauri dev
```

`tauri.conf.json` automatically runs the frontend development command before launching Tauri. There is normally no need to start Vite in a second terminal. The Vite development server uses **http://localhost:1421**.

For frontend-only work (without the desktop shell):

```bash
bun run dev
```

Run these commands from the `struxis-debugger` project root unless stated otherwise. The root `package.json` forwards frontend scripts to `frontend/`.

## Validation

From the **struxis-debugger project root**, after fetching the lockfile dependencies and configuring the test Catalog:

```bash
cargo fmt --all -- --check
cargo clippy --locked --offline --all-targets -- -D warnings
cargo check --locked --offline
cargo test --locked --offline
cargo test --locked --offline --features high-precision
cargo test --locked --offline --features catalog-integration-tests
```

From the **struxis-debugger project root**:

```bash
bun run check
bun run test:e2e
bun run test:e2e:desktop
```

- `bun run check` runs frontend unit tests, TypeScript type checking, and a production frontend build.
- `bun run test:e2e` runs the browser end-to-end suite and may require Playwright browser installation.
- `bun run test:e2e:desktop` uses the separate desktop E2E harness; additional local desktop test prerequisites may apply.

These are available commands, **not a claim that all tests currently pass**. See [validation records](docs/validation.md) for executed results and environment limitations.

## Using the debugger

The primary workflow is to load or prepare a market-data replay, navigate the chart, inspect structures and their lifecycle, and compare the observed result against the expected Struxis domain behavior. Drawing tools can annotate key locations without changing the underlying structure calculations. Replay snapshots support returning to captured states during debugging.

For UI diagnostics, right-click in the Debugger window and select **复制文档 HTML** to copy the rendered document markup. The copied markup excludes the context menu itself.

## Design boundaries

- **Struxis** owns market-structure semantics and calculations.
- **Struxis Debugger** owns visualization, replay controls, inspection, snapshots, and desktop interaction.
- **NautilusTrader and local Capitus crates** supply the relevant runtime, integration, and data model.
- The debugger is a diagnostic and development tool, not a separate trading execution engine.

Detailed implementation behavior should be checked against the source and tests. Architecture documents previously referenced under `capitus/docs/architecture/struxis/` are not included in this repository by those old relative paths; do not treat the former README links as valid public documentation.

## Contributing and development workflow

Debugger changes are committed and pushed in this repository only. Capitus does not record a Debugger submodule pointer. Local Capitus changes are picked up on the next build. Update the lockfile and direct NautilusTrader dependencies only when the underlying dependency graph changes, and validate the affected application behavior.

## Project status

The standalone workspace and independent source repository define the build boundary. Rust/Tauri builds and Catalog/native desktop tests still require the dependencies and local prerequisites described above. The commands are validation entry points, not a claim that all tests currently pass.
