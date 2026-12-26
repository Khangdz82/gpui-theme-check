# Maintaining GPUI Theme Check

The maintainer's job is to solve actual user problems over time: triage reports, review changes, verify upstream semantic changes, test releases and document compatibility. Publishing a package by itself does not establish adoption or guarantee eligibility for any external program.

## Triage and maintenance

Classify incoming reports by parser parity, misleading pass/fail, unsupported runtime resolution, baseline/CLI behavior, platform/MSRV compatibility, documentation or supply-chain concerns. Request the minimal reproduction when needed. Prioritize false passes and broken exit semantics over cosmetic changes.

1. Reproduce the behavior on the reported version; record input and output without personal data.
2. Verify the pinned renderer/Kit source rather than guessing. Existing contrast rules apply to explicitly declared semantic/editor pairs only; compatibility findings are separate from render observations.
3. Add a regression test that fails first, fix narrowly, then run real CLI and the full matrix.
4. Have a human review the rationale, tests, source attribution, limitations and compatibility. Do not mark someone's personal review on their behalf.
5. Record the outcome and known limitations in a changelog entry; explain migration if needed.

When updating GPUI Kit support:
- Pin the actual Kit revision and its GPUI version. Review both generated schema and actual runtime serde names, theme registry, parser, color transformations, tree-sitter feature variants, and each role's real usage at that revision.
- Regenerate compact palette values only from the versioned source; retain applicable original notices and record the source revision. Compare representative values against independent WCAG math.
- Never blindly expand missing/default/derived colors; document unknown coverage. Gradients and real parent surfaces need separate evidence.
- Validate legitimate themes from different sources locally with their provenance. Do not redistribute assets without license/permission.
- Change the report schema version whenever pair identity, threshold, report/coverage or baseline semantics change incompatibly. Update the palette revision for palette/source-semantic changes. A mismatched baseline must be regenerated after human review.

## Compatibility and versioning

Version according to SemVer. At 0.x, patch releases preserve published API source compatibility and existing CLI/report defaults, including fixes and opt-in additions that do not break consumers. Minor releases signal larger feature additions or intentional incompatible pre-1.0 API/CLI/report changes with explicit migration notes. Maintain Rust 1.85.0 until a genuine need requires a documented MSRV change. Keep the lockfile current only through deliberate dependency changes and re-test MSRV after updating it. Avoid unnecessary dependencies and GUI runtime coupling.

The CI workflow retains six Windows/Linux/macOS × stable/1.85.0 test combinations across five hosted jobs. Windows/Linux keep four parallel jobs; one standard macOS 15 ARM64 job runs both toolchains with separately logged install, locked dependency, all-targets, doctest and CLI smoke steps. Stable formatting/Clippy remain on each OS; Linux stable also builds API documentation with warnings denied and verifies the local crate package. A failed stable check must fail the whole macOS job, but it does not suppress the independent MSRV checks if their own setup succeeds. Only obsolete runs of the same PR are cancelled; main pushes and manual runs have unique run-ID groups. GitHub's [initial run](https://github.com/Khangdz82/gpui-theme-check/actions/runs/51956913902) recorded 302–303 s macOS queue waits versus 28–30 s execution, while Windows/Linux waited 2–7 s. The [first release-check attempt](https://github.com/Khangdz82/gpui-theme-check/actions/runs/51958091525/job/160644878454) could not acquire a macOS stable runner and was cancelled after 15 minutes; the successful rerun waited 303 s and executed in 34 s. Reducing macOS runner requests targets that bottleneck; it increases serial execution on that runner and cannot guarantee shorter queues. Two [macos-latest attempts](https://github.com/Khangdz82/gpui-theme-check/actions/runs/51965155703) and one [explicit macos-26 attempt](https://github.com/Khangdz82/gpui-theme-check/actions/runs/51975268455) for the 0.1.1 candidate were cancelled after about 15 minutes without executing a step. The pinned macos-26 label did not resolve runner acquisition. The workflow deliberately uses the supported standard macos-15 ARM64 label instead and logs and asserts the actual OS major version and architecture; this changes the macOS version tested, not the toolchain/test coverage, and is not evidence of faster runner acquisition until hosted CI completes. No new dependency cache is added because successful job execution was already under a minute. The repository must actually run the workflow before claiming cross-platform support. PR CI has read-only permission and no release credentials or artifact-upload step.

## Release readiness (human-controlled)

Before any release:
- [ ] Confirm a concrete use case or issue addressed, and human review of the diff.
- [ ] All relevant hosted jobs pass on the commit being released (including 1.85.0).
- [ ] Run the CLI smoke, package-list and package-verify scripts; review file list, license notices and examples. Test all targets and doctests from the verified unpacked archive at `target/package/gpui-theme-check-X.Y.Z/Cargo.toml` before publishing the exact release commit.
- [ ] Inspect the changelog, compatibility and baseline/coverage migration instructions.
- [ ] Recheck that no personal paths/data, verification corpora, downloaded toolchains, target files, credentials or tokens are included in the package/repository. Ensure the repository's private-vulnerability reporting/contact is usable before directing people to it.
- [ ] Verify repository metadata points to the actual public project and recheck the intended package name on crates.io before any release.
- [ ] Obtain explicit maintainer approval before pushing a release, changing registry restrictions, creating a tag/release, or uploading to crates.io. The manifest permits only the official crates.io registry and publication is manual. Run `cargo publish --locked --dry-run --registry crates-io` before an approved upload.
- [ ] Configure any distribution account and credentials privately; never commit credentials or add automated publish/release workflows without separate review and authorization.

After an authorized release, monitor real bug reports, reviews and adoption signals. Keep a reasonable support cadence that the maintainer actually can sustain, do not promise time commitments not agreed by the maintainer, and do not ask for artificial stars/downloads or manufactured contributions. External program eligibility must be assessed honestly using actual role, usage and maintenance evidence at the time of application.
