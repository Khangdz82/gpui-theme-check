#!/usr/bin/env bash
# Local archive verification only. This script does not call cargo publish.
set -euo pipefail
toolchain="${1:?Usage: bash scripts/check-package.sh TOOLCHAIN [cargo flags]}"
shift
files="$(cargo +"$toolchain" package --locked "$@" --list | tr '\\' '/')"
printf '%s\n' "$files"
for required in Cargo.toml Cargo.lock README.md LICENSE LICENSE-APACHE LICENSE-SHADCN-MIT THIRD_PARTY.md src/lib.rs src/main.rs src/advanced.rs src/palette.json examples/readable.json examples/broken-readable.json examples/contrast.json examples/editor.json examples/library.rs tests/cli.rs tests/advanced.rs tests/legacy_api.rs; do
    if ! grep -Fxq "$required" <<<"$files"; then
        echo "Required package file missing: $required" >&2
        exit 1
    fi
done
if grep -Eq '^(verification|target|\.github|scripts)/' <<<"$files"; then
    echo "Local-only verification, build or CI files leaked into package" >&2
    exit 1
fi
cargo +"$toolchain" package --locked "$@"
echo "Local package contents and verification build passed (no upload)."
