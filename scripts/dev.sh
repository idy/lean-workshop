#!/usr/bin/env bash
# The project's entry point: run, build, test and package. See README.md.
set -euo pipefail

cd "$(dirname "$0")/.."
mode=${1:-}
if [[ $# -gt 0 ]]; then
    shift
fi

case "$mode" in
    run) exec cargo run --locked "$@" ;;
    build) exec cargo build --locked "$@" ;;
    test) exec cargo test --locked "$@" ;;
    package) exec bash scripts/package.sh "$@" ;;
    lean) exec "${PYTHON:-python3}" scripts/lean-gen.py "$@" ;;
    capture) exec bash scripts/capture.sh "$@" ;;
    *)
        printf '%s\n' 'Usage: scripts/dev.sh {run|build|test|package|lean|capture} [arguments]' >&2
        exit 2
        ;;
esac
