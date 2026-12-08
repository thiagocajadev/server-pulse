#!/usr/bin/env bash
# Format, lint and tests: the same command for the agent and for the CI.
set -euo pipefail

cargo fmt --all --check
cargo clippy --locked --all-targets --features ssr -- -D warnings
cargo test --locked --features ssr
