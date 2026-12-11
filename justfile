# Lists the recipes.
default:
    @just --list

# Formats the code.
fmt:
    cargo fmt --all

# Checks formatting, lints and docs, treating warnings as errors.
lint:
    cargo fmt --all --check
    cargo clippy --workspace --all-targets -- -D warnings
    RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps

# Runs the tests.
test:
    cargo test --workspace

# Checks the library and the app build for browsers.
check-wasm:
    cargo check -p mkcursor -p mkcursor-web --target wasm32-unknown-unknown

# Runs the tests with coverage, failing under the minimum line coverage.
coverage minimum="85":
    cargo llvm-cov --workspace --exclude mkcursor-web --fail-under-lines {{minimum}}

# Checks dependencies' licences, advisories and sources.
deny:
    cargo deny check

# Checks the public API against the latest release for semver breaks.
semver:
    cargo semver-checks --workspace

# Packages each crate as crates.io would, without uploading.
package:
    cargo publish --workspace --dry-run

# Builds the example project into example/output.
example:
    cargo run -p mkcursor-cli -- --project example build

# Builds every set in a mkcursor-contrib checkout.
contrib path="../mkcursor-contrib":
    MKCURSOR_CONTRIB="$(cd {{path}} && pwd)" cargo test -p mkcursor --test contrib --release -- --ignored

# Builds the app for the web into app/web/dist.
web:
    cd app/web && trunk build --release

# Serves the app at http://localhost:8080, rebuilding on changes.
web-serve:
    cd app/web && trunk serve --port 8080 --open

# Runs the desktop app, rebuilding the web app on changes.
desktop:
    cd app/desktop && cargo tauri dev

# Bundles the desktop app for this system into app/desktop/target/release/bundle.
desktop-bundle:
    cd app/desktop && cargo tauri build

# Lints and tests the desktop shell, which builds on its own (see docs/development.md).
desktop-check: web
    cd app/desktop && cargo fmt --check
    cd app/desktop && cargo clippy --all-targets -- -D warnings
    cd app/desktop && cargo test

# Runs what CI requires before a merge.
check: lint test check-wasm
