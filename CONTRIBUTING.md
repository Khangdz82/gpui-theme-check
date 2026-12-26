# Contributing

This project checks a focused subset of explicit GPUI Kit 1.1 theme color pairs. It does not certify WCAG compliance or inspect a running UI. Please read the README before suggesting broader rules.

## Report useful bugs

Prefer a minimal synthetic theme JSON that reproduces your issue. Share:

- Rust/tool version, operating system and GPUI Kit version.
- Exact CLI command and exit status (include `--boundaries` or baseline settings).
- Expected and observed token values, ratio and coverage status. A renderer issue needs evidence from the pinned Kit/GPUI source or a rendered example.
- If an upstream implementation is responsible, link the relevant public issue. Do not send credentials, personal theme paths, private application data or an entire large project.

Unsupported gradients, derived/default values and unknown underlying surfaces intentionally remain unevaluated. Improvements to coverage are welcome if the resolution can be established from versioned source semantics.

## Local development

Use Rustup and the checked-in lockfile. Test both the minimum compiler (1.85.0) and stable:

```sh
rustup toolchain install 1.85.0 --profile minimal
rustup component add --toolchain stable rustfmt clippy
cargo +1.85.0 test --locked --all-targets
cargo +stable test --locked --all-targets
cargo +stable test --locked --doc
cargo +stable fmt --all -- --check
cargo +stable clippy --locked --all-targets -- -D warnings
bash scripts/ci-smoke.sh stable
bash scripts/check-package.sh stable
```

If dependencies are already cached, add `--offline` to Cargo commands or as the last argument to the scripts. The package script builds a local archive only; it does not publish.

The workflow tests Windows, Linux and macOS with stable and Rust 1.85.0. Consult the [hosted CI results](https://github.com/Khangdz82/gpui-theme-check/actions/workflows/ci.yml) for verified matrix runs; local results are separately described in the README.

## Pull requests

Keep changes scoped to one behavior. Add a regression test that fails before the fix, then verify the complete test suite and the real CLI command. For parser or palette changes, cite the exact upstream source revision and describe any divergences. Avoid false passes when resolution is uncertain. Preserve original attribution, source references and license notices if importing any data.

For changes to JSON/report semantics, baseline comparison or rule thresholds, explain compatibility/migration and update the schema/palette revision where needed. Do not change a baseline solely to hide a regression. Keep the existing public API unless a justified, documented versioned change is needed.

The author must understand and independently review all changes, including AI-assisted code. Disclose substantial AI assistance and do not post unverified claims about WCAG or renderer behavior. Treat reviews as a conversation between accountable people. Be respectful of other contributors' time and do not generate duplicate or trivial changes simply to increase metrics.

A good PR includes rationale, before/after test evidence, limitations and a concise changelog entry where appropriate.
