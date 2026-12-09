set shell := ["bash", "-euo", "pipefail", "-c"]

default:
    @just --list

# Everything CI checks.
check:
    cargo fmt --all --check
    cargo clippy --workspace --all-targets --all-features -- -D warnings
    cargo test --workspace --all-features
    cargo build --target wasm32-unknown-unknown -p leekwars-engine -p leekwars-controller -p leekwars-ls -p leekwars-scenario -p leekwars-wasm
    RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --all-features
    cargo deny check

# Replay over the private fight corpus.
test-private:
    test -n "${LEEKWARS_PRIVATE:-}" || { echo "set LEEKWARS_PRIVATE"; exit 1; }
    cargo test --release -p leekwars-replay --test private_corpus -- --nocapture

# Serve the book.
book:
    mdbook serve --open
