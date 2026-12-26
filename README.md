# GPUI Theme Check

A small Rust library and command-line checker for explicitly declared semantic color pairs in [GPUI Kit](https://github.com/longbridge/gpui-kit) JSON theme sets. It runs headlessly without GPUI, wgpu, a window server, or GPU drivers, which makes it useful in a normal theme repository's CI.

## Why

Users and maintainers have found that colors which look reasonable in individual themes can miss accessibility contrast targets. For example, [GPUI Kit #4286](https://github.com/longbridge/gpui-kit/issues/4286) shows a comparison of 36 bundled variants and the gaps in the earlier Checkbox/Radio border token. [#4384](https://github.com/longbridge/gpui-kit/pull/4384) addressed that widget bug; this tool does **not** reopen or duplicate it. Current unchecked Checkbox/Radio uses `muted.foreground`, not `input.border`. GPUI Kit's distinct [design guidance](https://github.com/longbridge/gpui-kit/blob/main/website/docs/design-guides.md) calls for checking contrast both in light/dark themes and in custom themes.

GPUI-RSX also offers a theme audit for RSX projects. This tool instead accepts plain GPUI Kit JSON files, without requiring RSX, Rust GUI compilation, or a running application.

## Usage

Using Windows, macOS or Linux with Rust installed, install a released crate version from crates.io (when available):

```sh
cargo install gpui-theme-check --version 0.1.0 --locked
```

To install directly from a checkout instead, use `cargo install --path . --locked`. Use the checkout to try the included examples and run the tests:

```sh
cargo run -- examples/readable.json
cargo run -- --boundaries examples/contrast.json
cargo run -- --json --strict-incomplete examples/readable.json
cargo run --example library
cargo test
cargo clippy --all-targets -- -D warnings
```

The deliberately low-contrast second example exits 1. The strict example exits 2 because most semantic token pairs are not explicitly supplied. A CI job can invoke the installed binary on each checked-in theme file.

| Exit | Meaning |
|---|---|
| 0 | Absolute mode: every *evaluated* pair met the target. Baseline mode: no newly low pairs or new coverage gaps. Examine the coverage counts. |
| 1 | Absolute mode: at least one evaluated pair missed its target (including an enabled advisory boundary pair). Baseline mode: a newly low evaluated pair. |
| 2 | Invalid input/option (including duplicate variant names), no evaluated pairs for a variant, strict incomplete audit, baseline mismatch, or new coverage gap. Takes precedence over exit 1. |

Pass one or more individual JSON theme paths for the same registry. Duplicate variant names are input errors because GPUI Kit keeps the first matching name. Audit unrelated projects separately. `--json` emits per-file summary counts, report schema and palette revision, raw token values, stable per-pair status, unrounded ratio and notes. `--boundaries` adds **advisory candidates** at 3:1: input border, muted foreground and ring against the root background. A low candidate is not a claim about any specific rendered control. By default, the 17 selected text pairs use the conservative normal-text 4.5:1 threshold. The muted foreground/root pair has a text rule because Kit uses it for some text labels; when boundary checking is enabled it also has a separate boundary candidate with a different threshold.

## Baseline CI for existing themes

Existing theme sets may already have low-contrast pairs and missing explicit tokens. Review that initial report before saving it, rather than ignoring an arbitrary failing exit code in CI. For example (Bash or PowerShell 7; report file must be UTF-8):

```sh
gpui-theme-check --boundaries --json themes/default.json > theme-baseline.json
# Inspect the report: the initial absolute audit may exit 1.
gpui-theme-check --boundaries --baseline theme-baseline.json themes/default.json
```

Version the baseline in your project only after reviewing its warnings and coverage. Use the same relative theme paths, report schema, palette revision and `--boundaries` setting. The comparison matches file, variant name, mode, token pair and rule kind. It fails for newly low pairs and separately fails with exit 2 when evaluated pairs become unresolvable, a new unknown pair appears, a baseline pair disappears, or the baseline cannot be parsed/matched. A previously low pair now passing is reported as recovered. `--strict-incomplete` additionally requires every current rule to be evaluated even with a baseline. Summary of changes is printed to stderr; the `--json` report remains machine-readable.

A baseline only gates new low pairs/coverage regressions: it deliberately does not detect worsening ratios within already-low pairs or certify historical findings as acceptable. Use the absolute audit for full current status. Review and regenerate the baseline intentionally when changing the set of files/variants or upgrading the rule schema/palette. Never automate rewriting it just to get green CI.

## Use as a library

```rust
use gpui_theme_check::{audit_json, Options};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let theme = r#"{
      "name":"Example",
      "themes":[{"name":"Light","mode":"light","colors":{
        "background":"white","foreground":"black"
      }}]
    }"#;
    let report = audit_json(theme, Options::default())?;
    assert_eq!(report.themes[0].evaluated(), 1);
    assert_eq!(report.themes[0].failures(), 0);
    Ok(())
}
```

## Scope and limitations

- Targets GPUI Kit 1.1.0's ThemeSet JSON shape (`themes[*].colors`), as documented by [.theme-schema.json](https://github.com/longbridge/gpui-kit/blob/694c9733ec2b6d28ca06ad2b436ef51ffa0cef98/.theme-schema.json). That Kit version uses GPUI 0.3.0. This is a file-format integration, not an extension of either GUI API.
- Supports `#RGB`, `#RGBA`, `#RRGGBB`, `#RRGGBBAA` and the pinned Kit palette's named aliases (including opacity suffixes). Matches Kit's numeric shade semantics: white/black ignore numeric scale, an unsupported numeric scale for a known palette family resolves to 500, and slate/zinc/stone names are case-sensitive. Resolutions are reported in notes. Unknown/unsupported values and gradients are reported as not evaluated. No network access during checking.
- Computes WCAG relative luminance and contrast per [WCAG 2.2](https://www.w3.org/TR/WCAG22/#dfn-relative-luminance). The thresholds are [4.5:1 for normal text](https://www.w3.org/TR/WCAG22/#contrast-minimum) and an opt-in [3:1 non-text candidate](https://www.w3.org/TR/WCAG22/#non-text-contrast). Passing a pair does not certify WCAG conformance. There are exceptions depending on actual component state, font sizes, context, etc.
- Source-over alpha compositing is an **estimate** in sRGB. Foreground alpha over an explicit opaque background is checked with an estimate note. If a translucent nested surface must be composited over the assumed root, the estimated ratio is shown but the pair is **not evaluated**. A translucent root is unknown and skipped where relevant. The real rendered parent surface, alpha blending/color space, gradients, inactive components and interaction states may differ.
- A missing/null token may receive a default or a derived color inside Kit. This prototype cannot infer every runtime fallback reliably, so it never marks such a missing pair as a pass. A theme-specific report must be followed by a rendered audit for full UI accessibility. It is not a complete JSON schema validator or runtime accessibility inspector.
- The embedded palette is pinned; update it and run the regression/fixture tests when supporting newer Kit releases. The project targets Rust's 2024 edition and declares Rust 1.85.0 as MSRV. All 16 tests have been run successfully with actual Rust 1.85.0 and 1.100.0 on Windows. The [hosted CI workflow](https://github.com/Khangdz82/gpui-theme-check/actions/workflows/ci.yml) runs Linux/macOS/Windows; check its actual results for the current commit rather than inferring cross-platform support from the local Windows tests.

## Contributing and maintenance

See [CONTRIBUTING.md](CONTRIBUTING.md) for bug-report and test instructions, [MAINTAINING.md](MAINTAINING.md) for triage, upstream/versioning and manual-release checks, [CHANGELOG.md](CHANGELOG.md) for current changes, and [SECURITY.md](SECURITY.md) for reporting sensitive problems. The versioned GitHub Actions CI matrix runs stable and 1.85.0 on Windows/Linux/macOS on this repository. It is test-only, read-only and does not publish/upload packages. To reproduce the CLI and package smoke checks locally in Bash:

```sh
bash scripts/ci-smoke.sh stable
bash scripts/check-package.sh stable
```

Add `--offline` as the last argument if the Cargo dependency cache is already hydrated.

## License and reproducibility

Project code is [Apache-2.0](LICENSE). The [Apache](LICENSE-APACHE) and [MIT](LICENSE-SHADCN-MIT) notices for upstream palette data are retained; see [THIRD_PARTY.md](THIRD_PARTY.md). The initial implementation was developed with Codex assistance; contributions and future releases require accountable maintainer review. Test results are evidence for the behavior exercised, not certification or evidence of adoption. Publication is manual and the manifest permits only the official crates.io registry; CI never publishes. There is not yet evidence of independent adoption; useful human-maintained releases and user feedback are the next steps.
