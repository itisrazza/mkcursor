# Development

## Tools

- The latest stable Rust, with the `wasm32-unknown-unknown` target for `just check-wasm`.
- [`just`](https://github.com/casey/just) runs everything below; `just` alone lists the recipes.
- For the apps: [`trunk`](https://trunkrs.dev) builds `app/web`, and the [Tauri CLI](https://tauri.app/reference/cli/) (`cargo install tauri-cli --version '^2'`) runs and bundles `app/desktop`. The desktop app also needs the system's web view libraries; on Linux, see [Tauri's prerequisites](https://tauri.app/start/prerequisites/) (`libwebkit2gtk-4.1-dev` and friends).
- Optional, for the checks CI runs: [`cargo-llvm-cov`](https://github.com/taiki-e/cargo-llvm-cov), [`cargo-deny`](https://github.com/EmbarkStudios/cargo-deny) and [`cargo-semver-checks`](https://github.com/obi1kenobi/cargo-semver-checks).

## Recipes

| Recipe | Does |
| --- | --- |
| `just check` | Lint, test and the browser build: what a change needs before review. |
| `just fmt` | Formats the code. |
| `just lint` | Checks formatting, Clippy and rustdoc, with warnings as errors. |
| `just test` | Runs the tests. |
| `just check-wasm` | Checks `mkcursor` and the app build for `wasm32-unknown-unknown`. |
| `just coverage` | Runs the tests with coverage, failing under 85% of lines. The app is left out: most of it is UI. |
| `just deny` | Checks dependencies' licences, advisories and sources (`deny.toml`). |
| `just semver` | Checks the public API against the latest crates.io release. |
| `just package` | Packages and verifies each crate as `cargo publish` would, without uploading. |
| `just example` | Builds `example/` into `example/output`. |
| `just contrib [path]` | Builds every set in a [mkcursor-contrib](https://github.com/itisrazza/mkcursor-contrib) checkout (default `../mkcursor-contrib`). |
| `just web` | Builds the app into `app/web/dist`. |
| `just web-serve` | Serves the app at `http://localhost:8080`, rebuilding on changes. |
| `just desktop` | Runs the desktop app, rebuilding the web app on changes. |
| `just desktop-bundle` | Bundles the desktop app for this system (installers under `app/desktop/target/release/bundle`). |
| `just desktop-check` | Builds the web app, then formats, lints and tests the desktop shell. |

## Apps

`app/web` is an ordinary workspace member, so `just lint` and `just test` cover it natively; its tests stick to logic that doesn't need a browser. `just check-wasm` checks it for the browser and `just web` builds it.

`app/desktop` builds on its own, with its own `Cargo.lock`, because Tauri needs the system's web view libraries and the web app's `dist` folder to compile. Keeping it out of the workspace keeps `just test` working on machines without them. Its commands only move files; anything about cursors belongs in `app/web` or the library.

Dependencies are optimised even in debug builds (`[profile.dev.package."*"]` in both `Cargo.toml`s): decoding and rendering images unoptimised is slow enough to make the app lag. The workspace's own crates stay unoptimised, so they rebuild quickly.

To try a change in the browser, `just web-serve`. Folder access needs a Chromium-based browser; others fall back to uploads and zip downloads. `Try the example` on the start screen opens `example/` from inside the app.

## CI

`.github/workflows/ci.yml` runs on pushes to `main`, on pull requests and weekly. Every job calls a recipe, so CI and local runs can't drift.

| Job | Recipe |
| --- | --- |
| Format, lint and docs | `just lint` |
| Test, on Linux, Windows and macOS | `just test`, `just example` |
| Check for browsers | `just check-wasm` |
| Web app | `just web`, keeping `dist` as an artifact of the run |
| Desktop app, on Linux, Windows and macOS | `just desktop-check` |
| Coverage | `just coverage`, with the summary on the run's page |
| Dependencies | `just deny`, for the workspace (the desktop shell's Tauri dependencies aren't checked) |
| Release readiness | `just semver`, `just package` |
| Build mkcursor-contrib | `just contrib`, against contrib's `main` |

CI uses the latest stable toolchain with `RUSTFLAGS=-D warnings`, so a new Clippy lint can fail a build that passed locally; update your toolchain first.

A change that alters the project file format also needs mkcursor-contrib's manifests updated. Merge that first, or the contrib job fails.

## Tests

- Table-driven where it fits: a list of cases and one loop, with each case's description in the assertion message.
- Encoders are tested at the byte level against the format's documentation. Decoders round-trip through their encoder and are tested on malformed input; add hand-built samples for variants mkcursor never writes, like paletted Windows cursors.
- `app/cli/tests/cli.rs` runs the real `mkcursor` binary in temporary folders under `target/`, checking its output and exit codes. Use it for anything users see on the command line.
- `lib/mkcursor/tests/example.rs` builds `example/` for every target end to end, and `target_roles.rs` covers role filling across targets.
- `lib/mkcursor/tests/round_trip.rs` builds `example/` for each target mkcursor imports, imports the output, builds that again and checks both builds decode to the same frames and hotspots. A difference means import or rendering loses something: fix the cause rather than loosening the comparison.
- `lib/mkcursor/tests/contrib.rs` builds real-world sets from mkcursor-contrib, and round-trips them as `round_trip.rs` does `example/`. It's ignored by default because the sets' licences keep them out of this repository; `just contrib` runs it.

## Releasing

1. Bump `version` in `[workspace.package]` and the `mkcursor` and `mkcursor-core` entries in `[workspace.dependencies]`. Before 1.0, breaking changes bump the minor version; `just semver` says whether a release breaks the API.
2. Run `just check`, `just deny`, `just semver` and `just package`.
3. Publish with `cargo publish --workspace`, which uploads the crates in dependency order.
4. At 1.0, pin the project file format: set `ProjectFile::VERSION` to 1, and update `example/`, mkcursor-contrib and the README.
