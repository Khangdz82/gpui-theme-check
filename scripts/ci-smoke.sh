#!/usr/bin/env bash
# Drive the actual shipped CLI, not just the contrast helper. Extra arguments
# are forwarded to cargo run (e.g. --offline for a hydrated local cache).
set -euo pipefail
toolchain="${1:?Usage: bash scripts/ci-smoke.sh TOOLCHAIN [cargo flags]}"
shift
good="$(cargo +"$toolchain" run --locked --quiet "$@" -- examples/readable.json)"
printf '%s\n' "$good"
if ! grep -Eq 'PASS +foreground / background +21\.000:1' <<<"$good"; then
    echo "Readable fixture did not report the expected 21:1 passing pair" >&2
    exit 1
fi
status=0
bad="$(cargo +"$toolchain" run --locked --quiet "$@" -- examples/broken-readable.json)" || status=$?
printf '%s\n' "$bad"
if [[ "$status" -ne 1 ]]; then
    echo "Expected exit 1 for deliberate contrast regression; got $status" >&2
    exit 1
fi
if ! grep -Eq 'LOW +foreground / background +1\.000:1' <<<"$bad"; then
    echo "Expected deliberate contrast regression to report the 1:1 text pair" >&2
    exit 1
fi
echo "Contrast regression smoke passed (readable exit 0; low contrast exit 1)."
