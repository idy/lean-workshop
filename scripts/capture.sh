#!/bin/sh
# scripts/capture.sh [OUT] [SIZE...]: screenshots of every scene (src/capture.rs) in English and
# Chinese at each window size, into OUT (shots/ by default). Sizes default to 640x480, 1280x720
# and 1920x1080. Needs a display; CI runs it under xvfb-run.
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"
out=${1:-shots}
[ $# -gt 0 ] && shift
[ $# -gt 0 ] || set -- 640x480 1280x720 1920x1080
mkdir -p "$out"
out=$(cd "$out" && pwd)
cargo build --locked --release -q
bin=target/release/lean-workshop
[ -x "$bin.exe" ] && bin=$bin.exe
scenes=$(grep -A3 '^pub const SCENES' src/capture.rs | grep -o '"[a-z-]*"' | tr -d '"')
for size in "$@"; do
    for lang in en zh-CN; do
        for scene in $scenes; do
            shot="$out/$size-$lang-$scene.png"
            # perl's alarm stands in for timeout(1), which macOS lacks.
            RAYUI_WINDOW=$size GIZLET_LANG=$lang LW_CAPTURE=$scene LW_SHOT=$shot \
                perl -e 'alarm shift; exec @ARGV' 60 "$bin" >/dev/null 2>&1 || {
                echo "capture failed: $scene at $size ($lang)" >&2
                exit 1
            }
            [ -f "$shot" ] || { echo "no screenshot: $shot" >&2; exit 1; }
        done
    done
    echo "captured $size"
done
