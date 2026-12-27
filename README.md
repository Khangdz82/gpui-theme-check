# GPUI Theme Check

A small Rust library and command-line checker for explicitly declared semantic color pairs in [GPUI Kit](https://github.com/longbridge/gpui-kit) JSON theme sets. It runs headlessly without GPUI, wgpu, a window server, or GPU drivers, which makes it useful in a normal theme repository's CI.

## Why

Users and maintainers have found that colors which look reasonable in individual themes can miss accessibility contrast targets. For example, [GPUI Kit #4286](https://github.com/longbridge/gpui-kit/issues/4286) shows a comparison of 36 bundled variants and the gaps in the earlier Checkbox/Radio border token. [#4384](https://github.com/longbridge/gpui-kit/pull/4384) addressed that widget bug; this tool does **not** reopen or duplicate it. Current unchecked Checkbox/Radio uses `muted.foreground`, not `input.border`. GPUI Kit's distinct [design guidance](https://github.com/longbridge/gpui-kit/blob/main/website/docs/design-guides.md) calls for checking contrast both in light/dark themes and in custom themes.

GPUI-RSX also offers a theme audit for RSX projects. This tool instead accepts plain GPUI Kit JSON files, without requiring RSX, Rust GUI compilation, or a running application.

## Usage

Using Windows, macOS or Linux with Rust installed, install a released crate version from crates.io (when available):

```sh
cargo install gpui-theme-check --version 0.1.2 --locked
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
| 2 | Invalid input/option (including duplicate variant names), no evaluated pairs for a variant, strict incomplete audit, baseline mismatch, new coverage gap, or enabled compatibility error (including strict warnings). Takes precedence over exit 1. |

Since 0.1.2, an omitted variant `mode` means `light`, as in GPUI Kit. An omitted `colors` map is treated as empty: no component colors are inferred and the CLI exits 2 for missing coverage. An explicit `null` is not an omission. The [pinned generated schema](https://github.com/longbridge/gpui-kit/blob/694c9733ec2b6d28ca06ad2b436ef51ffa0cef98/.theme-schema.json) lists both fields as required; this checker follows the pinned runtime rather than promising JSON Schema validation.

Pass one or more individual JSON theme paths for the same registry. Duplicate variant names are input errors because GPUI Kit keeps the first matching name. Audit unrelated projects separately. `--json` emits per-file summary counts, report schema and palette revision, raw token values, stable per-pair status, unrounded ratio and notes. `--boundaries` adds **advisory candidates** at 3:1: input border, muted foreground and ring against the root background. A low candidate is not a claim about any specific rendered control. By default, the 17 selected text pairs use the conservative normal-text 4.5:1 threshold. The muted foreground/root pair has a text rule because Kit uses it for some text labels; when boundary checking is enabled it also has a separate boundary candidate with a different threshold.

## Editor and theme compatibility

These opt-in features were added in 0.1.1; 0.1.0 only supports the original component contrast checks. They still use GPUI Kit 1.1.0 at commit [694c973](https://github.com/longbridge/gpui-kit/tree/694c9733ec2b6d28ca06ad2b436ef51ffa0cef98) and GPUI 0.3.0.

```sh
cargo run -- --editor --compatibility --json examples/editor.json
cargo run -- --strict-compatibility examples/editor.json
```

The editor example deliberately includes low contrast and incompatible keys. The first command exits 1; the second exits 2 because strict compatibility treats warnings as errors.

- **--editor** adds 4.5:1 candidates for the component foreground (the actual default in [Input::render](https://github.com/longbridge/gpui-kit/blob/694c9733ec2b6d28ca06ad2b436ef51ffa0cef98/crates/component/src/input/input.rs#L709-L727)) and explicitly declared, recognized syntax colors on an explicitly declared opaque editor background. It also checks those colors against the active-line fill. A translucent active-line fill or foreground is composited over the known editor surface using an sRGB estimate with an explanatory note. A missing, invalid or translucent editor base cannot be assumed opaque: the pair is not evaluated. Missing active-line color and inherited/style-only syntax colors are not evaluated; undeclared capture styles are not enumerated. No default palette or language-specific capture inheritance is invented. The component's plain editor text uses colors.foreground; highlight.editor.foreground is a declaration, not a guarantee that Input uses it.
- **--compatibility** reports known malformed component colors, invalid highlight value types and fields, and tokens the pinned runtime would ignore. It also distinguishes a valid runtime key absent from the generated .theme-schema.json (information) from a schema-only ignored key (warning). For example, GPUI Kit's [SyntaxColors serde fields and lookup](https://github.com/longbridge/gpui-kit/blob/694c9733ec2b6d28ca06ad2b436ef51ffa0cef98/crates/component/src/highlighter/registry.rs#L118-L178) use the JSON key comment_doc for the comment.doc capture. Imported themes often specify comment.doc instead; it is ignored and the capture may inherit ordinary comment. The checker points to the exact JSON Pointer and suggests the accepted key, but never changes a file. [The WASM stub](https://github.com/longbridge/gpui-kit/blob/694c9733ec2b6d28ca06ad2b436ef51ffa0cef98/crates/component/src/highlighter/wasm_stub.rs#L192-L250) has the same syntax field naming; unlike the native/tree-sitter registry, its status-color struct has no fields. This is a compatibility lint for the pinned native/tree-sitter theme schema, not a guarantee of highlighting in every build configuration.
- Compatibility errors exit 2 (even with a baseline). Warnings and informational findings do not themselves fail an ordinary compatibility audit. **--strict-compatibility** implies compatibility checking and gates warnings with exit 2; information remains non-failing. Extra Zed-only syntax/highlight declarations may be intentionally ignored, so review warning output before enabling strict mode. Known color aliases and two-stop background gradients are validated for the supported pinned parser syntax, but gradients still have no evaluated contrast. Highlight colors use GPUI's hex RGBA deserializer, not Kit's named palette or gradients. Null component colors are legal fallbacks. Numeric shade resolutions are warnings, including the indexed stop inside a valid two-stop gradient; no gradient contrast is claimed. This is not a complete validator of application-specific metadata or all runtime/parser behavior.

Known malformed highlighter fields and wrong-typed known component-color fields are errors in either advanced mode; duplicate color/highlight object keys are rejected instead of silently overwritten. Unknown object-valued keys within the color map are ignored by the runtime and generate a compatibility warning at an escaped JSON Pointer; the legacy mode retains its prior parser behavior. As in the original audit, a variant with no evaluated component pair exits 2; when editor mode is enabled, at least one editor candidate must also be evaluated. The strict incomplete option requires all emitted checks to be evaluated. The checker has not resolved actual rendered text size, fonts, parent surfaces, selection/diff decorations, interaction states or runtime overrides; these candidates do not certify WCAG conformance.

A source-based numerical survey of the 24 [gpui-starter theme files](https://github.com/freeoxide/gpui-starter/tree/82d10361699babad8f0009d431cf56a48cce7a96/themes) (40 variants) and the two [Kit defaults](https://github.com/longbridge/gpui-kit/blob/694c9733ec2b6d28ca06ad2b436ef51ffa0cef98/crates/component/src/theme/default-theme.json) calculated 974 explicitly declared recognized syntax-color candidates against editor backgrounds. 249 were below 4.5:1; using the declared active-line fill found another 71 low candidates. A concrete example is Default Light's link_uri: #6A7293 on #FFFFFF is 4.729:1, on #F5F5F5 is 4.337:1. These are reproducible file-color calculations, not confirmed rendered bugs, user counts, or adoption. The existing CodeEditor report [#2290](https://github.com/longbridge/gpui-kit/issues/2290) was withdrawn after the reporter rechecked the default behavior; the numbers above are separate evidence.

## Baseline CI for existing themes

Existing theme sets may already have low-contrast pairs and missing explicit tokens. Review that initial report before saving it, rather than ignoring an arbitrary failing exit code in CI. For example (Bash or PowerShell 7; report file must be UTF-8):

```sh
gpui-theme-check --boundaries --json themes/default.json > theme-baseline.json
# Inspect the report: the initial absolute audit may exit 1.
gpui-theme-check --boundaries --baseline theme-baseline.json themes/default.json
```

Version the baseline in your project only after reviewing its warnings and coverage. Use the same relative theme paths, report schema, palette revision and audit flags (`--boundaries`, `--editor`, `--compatibility`). Reports without advanced flags retain schema version 1 and accept existing matching schema-1 baselines. Advanced reports use schema version 2, include separate editor/diagnostic summaries, and require the same advanced mode flags. Compatibility errors/warnings are checked using the requested current policy, not waived by previous contrast findings. The comparison matches file, variant name, mode, token pair and rule kind. It fails for newly low pairs and separately fails with exit 2 when evaluated pairs become unresolvable, a new unknown pair appears, a baseline pair disappears, or the baseline cannot be parsed/matched. A previously low pair now passing is reported as recovered. `--strict-incomplete` additionally requires every current rule to be evaluated even with a baseline. Summary of changes is printed to stderr; the `--json` report remains machine-readable.

Each prior pair's threshold, ratio and status must be internally consistent. Malformed or contradictory reports require regeneration; this is a corruption check, not protection against deliberate edits to a baseline. A baseline only gates new low pairs/coverage regressions: it deliberately does not detect worsening ratios within already-low pairs or certify historical findings as acceptable. Use the absolute audit for full current status. Review and regenerate the baseline intentionally when changing the set of files/variants or upgrading the rule schema/palette. Never automate rewriting it just to get green CI.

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

### Library compatibility with 0.1.0

The 0.1.0 `audit_json` signature, `Options`, `Kind` (only `Text` and `BoundaryCandidate`), `Check`, `ThemeReport`, `Report`, `Mode`, `Status` and `AuditError` public APIs are unchanged; exhaustive matches and existing struct literals remain valid. Ordinary CLI schema-1 baselines also remain compatible. To opt in, call `audit_json_with_options(json, Options::default(), AdvancedOptions { editor: true, compatibility: true })`. This function returns a separate `AdvancedReport` with `AdvancedThemeReport`, `AdvancedCheck`, `AdvancedKind` (including editor categories), and optional diagnostics. Advanced CLI reports use schema 2. Existing callers do not need to migrate; opting in requires using the new report types.

## Scope and limitations

- Targets GPUI Kit 1.1.0's ThemeSet JSON shape (`themes[*].colors`), as documented by [.theme-schema.json](https://github.com/longbridge/gpui-kit/blob/694c9733ec2b6d28ca06ad2b436ef51ffa0cef98/.theme-schema.json). That Kit version uses GPUI 0.3.0. This is a file-format integration, not an extension of either GUI API.
- Supports `#RGB`, `#RGBA`, `#RRGGBB`, `#RRGGBBAA` and the pinned Kit palette's named aliases (including opacity suffixes). Matches Kit's numeric shade semantics: white/black ignore numeric scale, an unsupported numeric scale for a known palette family resolves to 500, and slate/zinc/stone names are case-sensitive. Resolutions are reported in notes. Unknown/unsupported values and gradients are reported as not evaluated. No network access during checking.
- Computes WCAG relative luminance and contrast per [WCAG 2.2](https://www.w3.org/TR/WCAG22/#dfn-relative-luminance). The thresholds are [4.5:1 for normal text](https://www.w3.org/TR/WCAG22/#contrast-minimum) and an opt-in [3:1 non-text candidate](https://www.w3.org/TR/WCAG22/#non-text-contrast). Passing a pair does not certify WCAG conformance. There are exceptions depending on actual component state, font sizes, context, etc.
- Source-over alpha compositing is an **estimate** in sRGB. Foreground alpha over an explicit opaque background is checked with an estimate note. If a translucent nested surface must be composited over the assumed root, the estimated ratio is shown but the pair is **not evaluated**. A translucent root is unknown and skipped where relevant. The real rendered parent surface, alpha blending/color space, gradients, inactive components and interaction states may differ.
- A missing/null token may receive a default or a derived color inside Kit. This checker cannot infer every runtime fallback reliably, so it never marks such a missing pair as a pass. A theme-specific report must be followed by a rendered audit for full UI accessibility. It is not a complete JSON schema validator or runtime accessibility inspector.
- The embedded palette is pinned; update it and run the regression/fixture tests when supporting newer Kit releases. The project targets Rust's 2024 edition and declares Rust 1.85.0 as MSRV. The release checks cover 39 unit/integration tests plus a runnable library doctest, and actual Rust 1.85.0 and 1.100.0 on Windows are local validation targets. Verify hosted CI on the exact commit you intend to release. The [hosted CI workflow](https://github.com/Khangdz82/gpui-theme-check/actions/workflows/ci.yml) runs Linux/macOS/Windows; check its actual results for the current commit rather than inferring cross-platform support from the local Windows tests.

## Contributing and maintenance

See [CONTRIBUTING.md](CONTRIBUTING.md) for bug-report and test instructions, [MAINTAINING.md](MAINTAINING.md) for triage, upstream/versioning and manual-release checks, [CHANGELOG.md](CHANGELOG.md) for current changes, and [SECURITY.md](SECURITY.md) for reporting sensitive problems. The GitHub Actions matrix covers stable and 1.85.0 on Windows/Linux/macOS, using one standard macOS 15 ARM64 runner with independent checks for both toolchains (not a current macOS 26 test). Windows and Linux keep parallel toolchain jobs. It is test-only, read-only and does not publish/upload packages. To reproduce the CLI and package smoke checks locally in Bash:

```sh
bash scripts/ci-smoke.sh stable
bash scripts/check-package.sh stable
```

Add `--offline` as the last argument if the Cargo dependency cache is already hydrated.

## License and reproducibility

Project code is [Apache-2.0](LICENSE). The [Apache](LICENSE-APACHE) and [MIT](LICENSE-SHADCN-MIT) notices for upstream palette data are retained; see [THIRD_PARTY.md](THIRD_PARTY.md). The initial implementation was developed with Codex assistance; contributions and future releases require accountable maintainer review. Test results are evidence for the behavior exercised, not certification or evidence of adoption. Publication is manual and the manifest permits only the official crates.io registry; CI never publishes. There is not yet evidence of independent adoption; useful human-maintained releases and user feedback are the next steps.
