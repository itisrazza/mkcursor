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

# Checks the library builds for browsers.
check-wasm:
    cargo check -p mkcursor --target wasm32-unknown-unknown

# Runs the tests with coverage, failing under the minimum line coverage.
coverage minimum="85":
    cargo llvm-cov --workspace --fail-under-lines {{minimum}}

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

# Runs what CI requires before a merge.
check: lint test check-wasm
