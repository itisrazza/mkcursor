# Development

## Tools

- The latest stable Rust, with the `wasm32-unknown-unknown` target for `just check-wasm`.
- [`just`](https://github.com/casey/just) runs everything below; `just` alone lists the recipes.
- Optional, for the checks CI runs: [`cargo-llvm-cov`](https://github.com/taiki-e/cargo-llvm-cov), [`cargo-deny`](https://github.com/EmbarkStudios/cargo-deny) and [`cargo-semver-checks`](https://github.com/obi1kenobi/cargo-semver-checks).

## Recipes

| Recipe | Does |
| --- | --- |
| `just check` | Lint, test and the browser build: what a change needs before review. |
| `just fmt` | Formats the code. |
| `just lint` | Checks formatting, Clippy and rustdoc, with warnings as errors. |
| `just test` | Runs the tests. |
| `just check-wasm` | Checks `mkcursor` builds for `wasm32-unknown-unknown`. |
| `just coverage` | Runs the tests with coverage, failing under 85% of lines. |
| `just deny` | Checks dependencies' licences, advisories and sources (`deny.toml`). |
| `just semver` | Checks the public API against the latest crates.io release. |
| `just package` | Packages and verifies each crate as `cargo publish` would, without uploading. |
| `just example` | Builds `example/` into `example/output`. |
| `just contrib [path]` | Builds every set in a [mkcursor-contrib](https://github.com/itisrazza/mkcursor-contrib) checkout (default `../mkcursor-contrib`). |

## CI

`.github/workflows/ci.yml` runs on pushes to `main`, on pull requests and weekly. Every job calls a recipe, so CI and local runs can't drift.

| Job | Recipe |
| --- | --- |
| Format, lint and docs | `just lint` |
| Test, on Linux, Windows and macOS | `just test`, `just example` |
| Check for browsers | `just check-wasm` |
| Coverage | `just coverage`, with the summary on the run's page |
| Dependencies | `just deny` |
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
