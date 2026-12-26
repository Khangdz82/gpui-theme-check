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

status=0
editor="$(cargo +"$toolchain" run --locked --quiet "$@" -- --editor --compatibility examples/editor.json)" || status=$?
printf '%s\n' "$editor"
if [[ "$status" -ne 1 ]]; then
    echo "Expected exit 1 for editor contrast candidates; got $status" >&2
    exit 1
fi
if ! grep -Eq 'LOW +highlight\.syntax\.link_uri\.color / highlight\.editor\.active_line\.background +4\.337:1' <<<"$editor"; then
    echo "Editor active-line fixture did not report the expected regression" >&2
    exit 1
fi
if ! grep -Fq 'Warning [syntax_comment_doc] /themes/0/highlight/syntax/comment.doc:' <<<"$editor"; then
    echo "Compatibility fixture did not report the expected ignored syntax key" >&2
    exit 1
fi
status=0
strict="$(cargo +"$toolchain" run --locked --quiet "$@" -- --strict-compatibility examples/editor.json)" || status=$?
printf '%s\n' "$strict"
if [[ "$status" -ne 2 ]]; then
    echo "Expected exit 2 for strict compatibility warning; got $status" >&2
    exit 1
fi
echo "Editor and compatibility smoke passed (exit 1 and strict exit 2)."
