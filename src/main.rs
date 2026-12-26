use gpui_theme_check::{Kind, Mode, Options, Report, Status, audit_json};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
    process::ExitCode,
};

const REPORT_SCHEMA: u32 = 1;
const PALETTE_REVISION: &str = "gpui-kit/1.1.0@694c9733ec2b6d28ca06ad2b436ef51ffa0cef98";
const USAGE: &str = "Usage: gpui-theme-check [--boundaries] [--strict-incomplete] [--json] [--baseline <report.json>] <theme.json>...\n\
Exit 0: no failed evaluated pairs (with baseline: no newly low pairs); 1: contrast below threshold; 2: invalid/incomplete input or new coverage gap.\n\
Missing tokens are not evaluated. --boundaries opts into advisory non-text color pairs.\n\
A baseline is a prior --json report from the same version, flags, and relative file paths.";

#[derive(Serialize)]
struct Summary {
    evaluated: usize,
    low: usize,
    not_evaluated: usize,
}

#[derive(Serialize)]
struct FileReport {
    schema_version: u32,
    palette_revision: &'static str,
    boundaries: bool,
    file: PathBuf,
    summary: Summary,
    report: Report,
}

#[derive(Deserialize)]
struct PreviousFile {
    schema_version: u32,
    palette_revision: String,
    boundaries: bool,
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
            self.file.display(),
            self.theme,
            self.mode,
            self.foreground,
            self.background,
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
) -> Result<Changes, String> {
    let input = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let previous: Vec<PreviousFile> = serde_json::from_str(input.trim_start_matches('\u{feff}'))
        .map_err(|e| format!("{}: invalid baseline JSON: {e}", path.display()))?;
    if previous.is_empty() {
        return Err("baseline has no reports".into());
    }
    let mut pairs = BTreeMap::new();
    let mut file_names = BTreeSet::new();
    let mut variant_names = BTreeSet::new();
    for file in previous {
        if file.schema_version != REPORT_SCHEMA
            || file.palette_revision != PALETTE_REVISION
            || file.boundaries != boundaries
        {
            return Err(
                "baseline version, palette, or --boundaries option differs; regenerate baseline"
                    .into(),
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
                return Err(format!("unknown option {s:?}\n{USAGE}"));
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
        let source = fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
        let report =
            audit_json(&source, options).map_err(|e| format!("{}: {e}", file.display()))?;
        let mut summary = Summary {
            evaluated: 0,
            low: 0,
            not_evaluated: 0,
        };
        for theme in &report.themes {
            if let Some(existing) = names.insert(theme.name.clone(), file.clone()) {
                return Err(format!(
                    "duplicate variant name {:?} in {} and {} (GPUI Kit registry keeps the first)",
                    theme.name,
                    existing.display(),
                    file.display()
                ));
            }
            summary.evaluated += theme.evaluated();
            summary.low += theme.failures();
            summary.not_evaluated += theme.not_evaluated();
        }
        reports.push(FileReport {
            schema_version: REPORT_SCHEMA,
            palette_revision: PALETTE_REVISION,
            boundaries: options.boundaries,
            file,
            summary,
            report,
        });
    }
    let mut failed = false;
    let mut incomplete = false;
    for file in &reports {
        if !json_mode {
            println!("{} - {}", file.file.display(), file.report.theme_set);
        }
        for theme in &file.report.themes {
            failed |= theme.failures() > 0;
            incomplete |= theme.evaluated() == 0 || (strict && theme.not_evaluated() > 0);
            if json_mode {
                continue;
            }
            println!(
                "  {} ({:?}): {} evaluated, {} below threshold, {} not evaluated",
                theme.name,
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
                        .map(|n| format!("; {n}"))
                        .unwrap_or_default()
                );
            }
        }
    }
    if let Some(baseline_path) = baseline {
        let changes = compare_baseline(&baseline_path, &reports, options.boundaries)?;
        failed = changes.new_lows > 0;
        incomplete |= changes.coverage_gaps > 0;
    }
    if json_mode {
        println!(
            "{}",
            serde_json::to_string_pretty(&reports).map_err(|e| e.to_string())?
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
