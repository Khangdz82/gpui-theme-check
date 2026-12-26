use gpui_theme_check::{
    AdvancedCheck as Check, AdvancedKind as Kind, AdvancedOptions, AdvancedReport as Report, Mode,
    Options, Severity, Status, audit_json_with_options,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
    process::ExitCode,
};

const REPORT_SCHEMA: u32 = 1;
const ADVANCED_REPORT_SCHEMA: u32 = 2;
fn report_schema(options: AdvancedOptions) -> u32 {
    if options.editor || options.compatibility {
        ADVANCED_REPORT_SCHEMA
    } else {
        REPORT_SCHEMA
    }
}
// Human output may contain untrusted theme/file/baseline data. Escape terminal
// controls only at presentation boundaries; JSON and baseline identity stay raw.
fn terminal_text(value: &str) -> String {
    let mut safe = String::with_capacity(value.len());
    for ch in value.chars() {
        if ch.is_control()
            || matches!(ch, '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        {
            safe.extend(ch.escape_default());
        } else {
            safe.push(ch);
        }
    }
    safe
}
fn terminal_path(path: &Path) -> String {
    terminal_text(&path.to_string_lossy())
}
fn is_false(value: &bool) -> bool {
    !*value
}
const PALETTE_REVISION: &str = "gpui-kit/1.1.0@694c9733ec2b6d28ca06ad2b436ef51ffa0cef98";
const USAGE: &str = "Usage: gpui-theme-check [--boundaries] [--editor] [--compatibility | --strict-compatibility] [--strict-incomplete] [--json] [--baseline <report.json>] <theme.json>...\n\
Exit 0: no failed evaluated pairs (with baseline: no newly low pairs); 1: contrast below threshold; 2: invalid/incomplete input, compatibility errors (or strict warnings), or new coverage gap.\n\
Missing tokens are not evaluated. --boundaries opts into advisory non-text color pairs.\n\
--editor adds explicit editor and syntax candidates; --compatibility reports pinned parser/keys, --strict-compatibility gates warnings.\n\
A baseline is a prior --json report from the same schema, audit flags, and relative file paths.";

#[derive(Default, Serialize)]
struct Summary {
    evaluated: usize,
    low: usize,
    not_evaluated: usize,
}
impl Summary {
    fn add(&mut self, check: &Check) {
        match check.status {
            Status::Pass => self.evaluated += 1,
            Status::Fail => {
                self.evaluated += 1;
                self.low += 1;
            }
            Status::NotEvaluated => self.not_evaluated += 1,
        }
    }
}
#[derive(Default, Serialize)]
struct DiagnosticSummary {
    error: usize,
    warning: usize,
    info: usize,
}
impl DiagnosticSummary {
    fn add(&mut self, severity: Severity) {
        match severity {
            Severity::Error => self.error += 1,
            Severity::Warning => self.warning += 1,
            Severity::Info => self.info += 1,
        }
    }
}
fn is_editor(kind: Kind) -> bool {
    matches!(kind, Kind::EditorText | Kind::EditorActiveLine)
}

#[derive(Serialize)]
struct FileReport {
    schema_version: u32,
    palette_revision: &'static str,
    boundaries: bool,
    #[serde(skip_serializing_if = "is_false")]
    editor: bool,
    #[serde(skip_serializing_if = "is_false")]
    compatibility: bool,
    file: PathBuf,
    summary: Summary,
    #[serde(skip_serializing_if = "Option::is_none")]
    editor_summary: Option<Summary>,
    #[serde(skip_serializing_if = "Option::is_none")]
    diagnostic_summary: Option<DiagnosticSummary>,
    report: Report,
}

#[derive(Deserialize)]
struct PreviousFile {
    schema_version: u32,
    palette_revision: String,
    boundaries: bool,
    #[serde(default)]
    editor: bool,
    #[serde(default)]
    compatibility: bool,
    file: PathBuf,
    report: PreviousReport,
}

#[derive(Deserialize)]
struct PreviousReport {
    themes: Vec<PreviousTheme>,
}

#[derive(Deserialize)]
struct PreviousTheme {
    name: String,
    mode: Mode,
    checks: Vec<PreviousCheck>,
}

#[derive(Deserialize)]
struct PreviousCheck {
    foreground: String,
    background: String,
    kind: Kind,
    status: Status,
    minimum: f64,
    ratio: serde_json::Value,
}
impl PreviousCheck {
    fn validate(&self) -> Result<(), String> {
        let expected = if self.kind == Kind::BoundaryCandidate {
            3.0
        } else {
            4.5
        };
        if self.minimum != expected {
            return Err(
                "baseline check threshold does not match its rule kind; regenerate baseline".into(),
            );
        }
        let ratio = self.ratio.as_f64();
        // Serde JSON's f64 parsing may round a saved value by an ulp.
        // Tolerance here is only for integrity validation, never the actual audit threshold.
        const EPS: f64 = 1e-12;
        if (!self.ratio.is_null() && ratio.is_none())
            || ratio.is_some_and(|r| !r.is_finite() || !(1.0 - EPS..=21.0 + EPS).contains(&r))
        {
            return Err(
                "baseline check contains an invalid contrast ratio; regenerate baseline".into(),
            );
        }
        let consistent = match self.status {
            Status::Pass => ratio.is_some_and(|r| r + EPS >= expected),
            Status::Fail => ratio.is_some_and(|r| r <= expected + EPS),
            Status::NotEvaluated => true, // an estimate or null is legal
        };
        if !consistent {
            return Err(
                "baseline check has a contradictory status and ratio; regenerate baseline".into(),
            );
        }
        Ok(())
    }
}

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
struct PairKey {
    file: PathBuf,
    theme: String,
    mode: &'static str,
    foreground: String,
    background: String,
    kind: Kind,
}
impl PairKey {
    fn describe(&self) -> String {
        format!(
            "{} / {} ({}) / {} vs {} ({:?})",
            terminal_path(&self.file),
            terminal_text(&self.theme),
            self.mode,
            terminal_text(&self.foreground),
            terminal_text(&self.background),
            self.kind
        )
    }
}
fn mode_name(mode: Mode) -> &'static str {
    match mode {
        Mode::Light => "light",
        Mode::Dark => "dark",
    }
}

#[derive(Default)]
struct Changes {
    new_lows: usize,
    coverage_gaps: usize,
    recovered: usize,
}
fn compare_baseline(
    path: &Path,
    current: &[FileReport],
    boundaries: bool,
    advanced: AdvancedOptions,
) -> Result<Changes, String> {
    let input = fs::read_to_string(path)
        .map_err(|e| format!("{}: {}", terminal_path(path), terminal_text(&e.to_string())))?;
    let previous: Vec<PreviousFile> = serde_json::from_str(input.trim_start_matches('\u{feff}'))
        .map_err(|e| {
            format!(
                "{}: invalid baseline JSON: {}",
                terminal_path(path),
                terminal_text(&e.to_string())
            )
        })?;
    if previous.is_empty() {
        return Err("baseline has no reports".into());
    }
    let mut pairs = BTreeMap::new();
    let mut file_names = BTreeSet::new();
    let mut variant_names = BTreeSet::new();
    for file in previous {
        if file.schema_version != report_schema(advanced)
            || file.palette_revision != PALETTE_REVISION
            || file.boundaries != boundaries
            || file.editor != advanced.editor
            || file.compatibility != advanced.compatibility
        {
            return Err(
                "baseline version, palette, or audit flags differ; regenerate baseline".into(),
            );
        }
        if !file_names.insert(file.file.clone()) || file.report.themes.is_empty() {
            return Err("baseline contains a duplicate file or an empty theme set".into());
        }
        for theme in file.report.themes {
            if theme.name.is_empty()
                || !variant_names.insert(theme.name.clone())
                || theme.checks.is_empty()
            {
                return Err("baseline contains an empty or duplicate theme".into());
            }
            for check in theme.checks {
                check.validate()?;
                let key = PairKey {
                    file: file.file.clone(),
                    theme: theme.name.clone(),
                    mode: mode_name(theme.mode),
                    foreground: check.foreground,
                    background: check.background,
                    kind: check.kind,
                };
                if pairs.insert(key, check.status).is_some() {
                    return Err("baseline contains a duplicate pair".into());
                }
            }
        }
    }
    let mut changes = Changes::default();
    for file in current {
        for theme in &file.report.themes {
            for check in &theme.checks {
                let key = PairKey {
                    file: file.file.clone(),
                    theme: theme.name.clone(),
                    mode: mode_name(theme.mode),
                    foreground: check.foreground.to_string(),
                    background: check.background.to_string(),
                    kind: check.kind,
                };
                let before = pairs.remove(&key);
                if check.status == Status::Fail && before != Some(Status::Fail) {
                    changes.new_lows += 1;
                    eprintln!("NEW LOW: {}", key.describe());
                }
                if check.status == Status::NotEvaluated && before != Some(Status::NotEvaluated) {
                    changes.coverage_gaps += 1;
                    eprintln!("NEW COVERAGE GAP: {}", key.describe());
                }
                if check.status == Status::Pass && before == Some(Status::Fail) {
                    changes.recovered += 1;
                }
            }
        }
    }
    // Removed/renamed file, theme or pair cannot silently improve a report.
    for (key, _) in pairs {
        changes.coverage_gaps += 1;
        eprintln!(
            "REMOVED BASELINE PAIR (review or regenerate baseline): {}",
            key.describe()
        );
    }
    eprintln!(
        "Baseline: {} newly low, {} new coverage gaps, {} recovered",
        changes.new_lows, changes.coverage_gaps, changes.recovered
    );
    Ok(changes)
}

fn run() -> Result<ExitCode, String> {
    let mut options = Options::default();
    let mut advanced = AdvancedOptions::default();
    let mut strict_compatibility = false;
    let mut strict = false;
    let mut json_mode = false;
    let mut baseline = None;
    let mut filenames = Vec::new();
    let mut positional = false;
    let mut args = std::env::args_os().skip(1);
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--help" | "-h") if !positional => {
                println!("{USAGE}");
                return Ok(ExitCode::SUCCESS);
            }
            Some("--version" | "-V") if !positional => {
                println!("gpui-theme-check {}", env!("CARGO_PKG_VERSION"));
                return Ok(ExitCode::SUCCESS);
            }
            Some("--boundaries") if !positional => options.boundaries = true,
            Some("--editor") if !positional => advanced.editor = true,
            Some("--compatibility") if !positional => advanced.compatibility = true,
            Some("--strict-compatibility") if !positional => {
                advanced.compatibility = true;
                strict_compatibility = true;
            }
            Some("--strict-incomplete") if !positional => strict = true,
            Some("--json") if !positional => json_mode = true,
            Some("--baseline") if !positional => {
                if baseline.is_some() {
                    return Err("--baseline must be provided only once".into());
                }
                baseline = Some(PathBuf::from(
                    args.next().ok_or("--baseline requires a report path")?,
                ));
            }
            Some("--") if !positional => positional = true,
            Some(s) if !positional && s.starts_with('-') => {
                return Err(format!("unknown option {:?}\n{USAGE}", terminal_text(s)));
            }
            _ => filenames.push(PathBuf::from(arg)),
        }
    }
    if filenames.is_empty() {
        return Err(USAGE.into());
    }
    let mut reports = Vec::new();
    // GPUI Kit's registry names are global. A single CLI invocation assumes
    // these files will be loaded into the same registry; conflicting names
    // are an input error, not two independently usable themes.
    let mut names = BTreeMap::new();
    for file in filenames {
        let source = fs::read_to_string(&file).map_err(|e| {
            format!(
                "{}: {}",
                terminal_path(&file),
                terminal_text(&e.to_string())
            )
        })?;
        let report = audit_json_with_options(&source, options, advanced).map_err(|e| {
            format!(
                "{}: {}",
                terminal_path(&file),
                terminal_text(&e.to_string())
            )
        })?;
        let mut summary = Summary::default();
        let mut editor_summary = advanced.editor.then(Summary::default);
        let mut diagnostic_summary =
            (advanced.editor || advanced.compatibility).then(DiagnosticSummary::default);
        for theme in &report.themes {
            if let Some(existing) = names.insert(theme.name.clone(), file.clone()) {
                return Err(format!(
                    "duplicate variant name {:?} in {} and {} (GPUI Kit registry keeps the first)",
                    terminal_text(&theme.name),
                    terminal_path(&existing),
                    terminal_path(&file)
                ));
            }
            for check in &theme.checks {
                summary.add(check);
                if is_editor(check.kind) {
                    if let Some(ref mut editor) = editor_summary {
                        editor.add(check);
                    }
                }
            }
            if let Some(ref mut diagnostics) = diagnostic_summary {
                for diagnostic in &theme.diagnostics {
                    diagnostics.add(diagnostic.severity);
                }
            }
        }
        reports.push(FileReport {
            schema_version: report_schema(advanced),
            palette_revision: PALETTE_REVISION,
            boundaries: options.boundaries,
            editor: advanced.editor,
            compatibility: advanced.compatibility,
            file,
            summary,
            editor_summary,
            diagnostic_summary,
            report,
        });
    }
    let mut failed = false;
    let mut incomplete = false;
    for file in &reports {
        if !json_mode {
            println!(
                "{} - {}",
                terminal_path(&file.file),
                terminal_text(&file.report.theme_set)
            );
        }
        for theme in &file.report.themes {
            failed |= theme.failures() > 0;
            incomplete |= !theme
                .checks
                .iter()
                .any(|c| !is_editor(c.kind) && c.status != Status::NotEvaluated)
                || (strict && theme.not_evaluated() > 0);
            incomplete |= advanced.editor
                && !theme
                    .checks
                    .iter()
                    .any(|c| is_editor(c.kind) && c.status != Status::NotEvaluated);
            incomplete |= theme.diagnostics.iter().any(|d| {
                d.severity == Severity::Error
                    || (strict_compatibility && d.severity == Severity::Warning)
            });
            if json_mode {
                continue;
            }
            println!(
                "  {} ({:?}): {} evaluated, {} below threshold, {} not evaluated",
                terminal_text(&theme.name),
                theme.mode,
                theme.evaluated(),
                theme.failures(),
                theme.not_evaluated()
            );
            for c in &theme.checks {
                let verdict = match c.status {
                    Status::Pass => "PASS",
                    Status::Fail => "LOW",
                    Status::NotEvaluated => "SKIP",
                };
                let ratio = c
                    .ratio
                    .map(|v| format!("{v:.3}:1"))
                    .unwrap_or_else(|| "--".into());
                println!(
                    "    {verdict:4} {} / {}  {ratio} (target {:.1}:1, {:?}){}",
                    c.foreground,
                    c.background,
                    c.minimum,
                    c.kind,
                    c.note
                        .as_ref()
                        .map(|n| format!("; {}", terminal_text(n)))
                        .unwrap_or_default()
                );
            }
            for diagnostic in &theme.diagnostics {
                println!(
                    "    {:?} [{}] {}: {}",
                    diagnostic.severity,
                    diagnostic.code,
                    terminal_text(&diagnostic.path),
                    terminal_text(&diagnostic.message)
                );
            }
        }
    }
    if let Some(baseline_path) = baseline {
        let changes = compare_baseline(&baseline_path, &reports, options.boundaries, advanced)?;
        failed = changes.new_lows > 0;
        incomplete |= changes.coverage_gaps > 0;
    }
    if json_mode {
        println!(
            "{}",
            serde_json::to_string_pretty(&reports).map_err(|e| terminal_text(&e.to_string()))?
        );
    }
    // A file which could not be evaluated must not return a misleading success.
    Ok(ExitCode::from(if incomplete {
        2
    } else if failed {
        1
    } else {
        0
    }))
}

fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(error) => {
            eprintln!("gpui-theme-check: {error}");
            ExitCode::from(2)
        }
    }
}
