# Changelog

## 0.1.0

- Headless library/CLI for explicit GPUI Kit 1.1.0 theme contrast pairs with optional boundary candidates, raw values, ratio provenance and coverage reporting.
- Baseline CI comparison: fail new low pairs or coverage gaps without silently accepting historical deficiencies.
- Pinned renderer parity checks for shorthand hex colors and palette aliases; guard duplicate theme variant names.
- Reproducible lockfile, local Rust 1.85.0 and stable-toolchain tests on Windows, and a cross-platform CI workflow. Hosted results are tracked in Actions.
- Documentation, test fixtures, package checks and third-party attribution. The Cargo manifest restricts publication to the official crates.io registry.
