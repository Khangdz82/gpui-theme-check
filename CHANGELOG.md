# Changelog

## 0.2.0

- Opt-in `--editor` audit for explicit editor background, active-line fill and recognized syntax colors with sRGB alpha estimates and unknown coverage.
- Opt-in `--compatibility` / `--strict-compatibility` diagnostics for the pinned runtime’s accepted and ignored keys, generated schema drift and invalid color/style values. Findings include JSON Pointers; no auto-rewrite.
- The original no-flag schema-1 report and baselines remain compatible. Advanced reports are schema 2 and require matching audit flags. Compatibility severity remains independent of baseline comparison.
- Library source compatibility for 0.2.0: new public `Kind` variants require updating exhaustive matches, and `ThemeReport::diagnostics` requires updating struct literals. Existing `Options` and ordinary `audit_json` behavior stay the same.

- Hardened human CLI output against terminal control characters in untrusted values, matched the pinned renderer's Unicode palette case mapping, and validated baseline ratio/threshold/status consistency.
- Strengthened deterministic WCAG invariants, threshold-boundary, alpha, gradient, malformed input and CI regression tests. Preserve all six OS/toolchain combinations while using one macOS runner; add locked dependency and rustdoc warning gates, plus editor/compatibility smoke tests.

## 0.1.0

- Headless library/CLI for explicit GPUI Kit 1.1.0 theme contrast pairs with optional boundary candidates, raw values, ratio provenance and coverage reporting.
- Baseline CI comparison: fail new low pairs or coverage gaps without silently accepting historical deficiencies.
- Pinned renderer parity checks for shorthand hex colors and palette aliases; guard duplicate theme variant names.
- Reproducible lockfile, local Rust 1.85.0 and stable-toolchain tests on Windows, and a cross-platform CI workflow. Hosted results are tracked in Actions.
- Documentation, test fixtures, package checks and third-party attribution. The Cargo manifest restricts publication to the official crates.io registry.
