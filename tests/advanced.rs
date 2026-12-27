use std::{path::PathBuf, process::Command};

fn example() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("examples/editor.json")
}

fn report(flags: &[&str]) -> (i32, serde_json::Value) {
    let output = Command::new(env!("CARGO_BIN_EXE_gpui-theme-check"))
        .args(flags)
        .arg("--json")
        .arg(example())
        .output()
        .unwrap();
    let value = serde_json::from_slice(&output.stdout)
        .unwrap_or_else(|e| panic!("{e}: {}", String::from_utf8_lossy(&output.stderr)));
    (output.status.code().unwrap(), value)
}

#[test]
fn advanced_flags_are_opt_in_and_editor_catches_active_line_regression() {
    let (status, original) = report(&[]);
    assert_eq!(status, 0);
    assert_eq!(original[0]["schema_version"], 1);
    assert_eq!(
        original[0]["report"]["themes"][0]["checks"]
            .as_array()
            .unwrap()
            .len(),
        17
    );
    assert!(
        original[0]["report"]["themes"][0]
            .get("diagnostics")
            .is_none()
    );

    let (status, advanced) = report(&["--editor"]);
    assert_eq!(status, 1);
    assert_eq!(advanced[0]["schema_version"], 2);
    let checks = advanced[0]["report"]["themes"][0]["checks"]
        .as_array()
        .unwrap();
    let plain = checks
        .iter()
        .find(|x| {
            x["foreground"] == "highlight.syntax.link_uri.color" && x["kind"] == "editor_text"
        })
        .unwrap();
    let active = checks
        .iter()
        .find(|x| {
            x["foreground"] == "highlight.syntax.link_uri.color"
                && x["kind"] == "editor_active_line"
        })
        .unwrap();
    assert_eq!(plain["status"], "pass");
    assert_eq!(active["status"], "fail");
    assert!((plain["ratio"].as_f64().unwrap() - 4.729).abs() < 0.001);
    assert!((active["ratio"].as_f64().unwrap() - 4.337).abs() < 0.001);
    assert!(
        !checks
            .iter()
            .any(|x| x["foreground"] == "highlight.syntax.comment.doc.color")
    );
    assert!(
        checks
            .iter()
            .any(|x| x["foreground"] == "highlight.syntax.comment_doc.color"
                && x["status"] == "pass")
    );
    assert!(
        checks
            .iter()
            .any(|x| x["foreground"] == "highlight.syntax.emphasis.color"
                && x["status"] == "not_evaluated")
    );
}

#[test]
fn compatibility_distinguishes_schema_drift_ignored_keys_and_strict_policy() {
    let (status, audit) = report(&["--compatibility"]);
    assert_eq!(status, 0);
    let diagnostics = audit[0]["report"]["themes"][0]["diagnostics"]
        .as_array()
        .unwrap();
    assert!(diagnostics.iter().any(|d| d["code"] == "syntax_comment_doc"
        && d["path"] == "/themes/0/highlight/syntax/comment.doc"
        && d["severity"] == "warning"
        && d["suggestion"] == "comment_doc"));
    assert!(diagnostics.iter().any(|d| d["code"] == "schema_only_key"
        && d["path"] == "/themes/0/colors/accordion.hover.background"));
    assert!(
        diagnostics
            .iter()
            .any(|d| d["code"] == "runtime_key_missing_from_schema"
                && d["path"] == "/themes/0/colors/button.primary.background"
                && d["severity"] == "info")
    );
    assert_eq!(report(&["--strict-compatibility"]).0, 2);
    assert_eq!(report(&["--editor", "--strict-compatibility"]).0, 2);
}

#[test]
fn editor_uses_actual_component_foreground_and_handles_alpha_conservatively() {
    use gpui_theme_check::{
        AdvancedKind, AdvancedOptions, Options, Status, audit_json_with_options,
    };
    let json = |background: &str, active: &str, syntax: serde_json::Value| {
        serde_json::json!({"name":"Test","themes":[{"name":"Light","mode":"light",
            "colors":{"foreground":"black","background":"white"},
            "highlight":{"editor.foreground":"#fff","editor.background":background,
                "editor.active_line.background":active,"syntax":syntax}
        }]})
        .to_string()
    };
    let options = AdvancedOptions {
        editor: true,
        compatibility: false,
    };
    let report = audit_json_with_options(
        &json(
            "#fff",
            "#0008",
            serde_json::json!({"comment":{"color":"#00000080"}}),
        ),
        Options::default(),
        options,
    )
    .unwrap();
    let checks = &report.themes[0].checks;
    let body = checks
        .iter()
        .find(|c| c.foreground == "colors.foreground" && c.kind == AdvancedKind::EditorText)
        .unwrap();
    assert_eq!(body.ratio, Some(21.));
    let active = checks
        .iter()
        .find(|c| c.foreground == "colors.foreground" && c.kind == AdvancedKind::EditorActiveLine)
        .unwrap();
    assert!((active.ratio.unwrap() - 4.6895).abs() < 0.001);
    assert!(
        active
            .note
            .as_ref()
            .unwrap()
            .contains("active-line fill composited")
    );
    let alpha_text = checks
        .iter()
        .find(|c| {
            c.foreground == "highlight.syntax.comment.color" && c.kind == AdvancedKind::EditorText
        })
        .unwrap();
    assert_eq!(alpha_text.status, Status::Fail);
    assert!(
        alpha_text
            .note
            .as_ref()
            .unwrap()
            .contains("foreground composited")
    );

    let unknown = audit_json_with_options(
        &json("#ffffff80", "#fff", serde_json::json!({})),
        Options::default(),
        options,
    )
    .unwrap();
    assert!(
        unknown.themes[0]
            .checks
            .iter()
            .filter(|c| matches!(
                c.kind,
                AdvancedKind::EditorText | AdvancedKind::EditorActiveLine
            ))
            .all(|c| c.status == Status::NotEvaluated && c.ratio.is_none())
    );
}

#[test]
fn compatibility_validates_known_values_without_misclassifying_unknown_zed_fields() {
    use gpui_theme_check::{AdvancedOptions, Options, Severity, audit_json_with_options};
    let input = serde_json::json!({"name":"Test","themes":[{"name":"Light","mode":"light",
        "colors":{"foreground":"black","background":"white",
            "primary.background":"linear-gradient(to right, #000 5%, white 95%)",
            "secondary.background":"linear-gradient(NaNdeg, black, white)",
            "input.border":"linear-gradient(black, white)",
            "future~key/path":"not-a-color", "ring":"red-999"},
        "highlight":{"editor.background":"#fff","syntax":{
            "keyword":{"color":"red-500"},
            "comment":{"color":"#abc","font_weight":450},
            "variable.parameter":{"color":"not-a-color"},
            "string":{"font_style":"oblique","new_style":true}
        }}
    }]});
    let r = audit_json_with_options(
        &input.to_string(),
        Options::default(),
        AdvancedOptions {
            editor: true,
            compatibility: true,
        },
    )
    .unwrap();
    let d = &r.themes[0].diagnostics;
    let has = |path, severity, code| {
        d.iter()
            .any(|x| x.path == path && x.severity == severity && x.code == code)
    };
    assert!(
        !d.iter()
            .any(|x| x.path.ends_with("/primary.background") && x.severity == Severity::Error)
    );
    assert!(has(
        "/themes/0/colors/secondary.background",
        Severity::Error,
        "invalid_component_color"
    ));
    assert!(has(
        "/themes/0/colors/input.border",
        Severity::Error,
        "invalid_component_color"
    ));
    assert!(has(
        "/themes/0/colors/future~0key~1path",
        Severity::Warning,
        "unknown_color_key"
    ));
    assert!(has(
        "/themes/0/colors/ring",
        Severity::Warning,
        "palette_resolution"
    ));
    assert!(has(
        "/themes/0/highlight/syntax/keyword/color",
        Severity::Error,
        "invalid_highlight_color"
    ));
    assert!(has(
        "/themes/0/highlight/syntax/comment/font_weight",
        Severity::Error,
        "invalid_syntax_font_weight"
    ));
    assert!(has(
        "/themes/0/highlight/syntax/variable.parameter",
        Severity::Warning,
        "unknown_syntax_key"
    ));
    assert!(has(
        "/themes/0/highlight/syntax/string/font_style",
        Severity::Error,
        "invalid_syntax_font_style"
    ));
    assert!(has(
        "/themes/0/highlight/syntax/string/new_style",
        Severity::Warning,
        "unknown_syntax_style_key"
    ));
    assert!(
        r.themes[0]
            .checks
            .iter()
            .filter(|c| matches!(
                c.kind,
                gpui_theme_check::AdvancedKind::EditorText
                    | gpui_theme_check::AdvancedKind::EditorActiveLine
            ))
            .all(|c| c.ratio.is_none())
    );
}

struct TestFiles {
    dir: PathBuf,
}
impl TestFiles {
    fn new() -> Self {
        use std::{
            fs,
            time::{SystemTime, UNIX_EPOCH},
        };
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir =
            std::env::temp_dir().join(format!("gpui-theme-editor-{}-{stamp}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        Self { dir }
    }
    fn theme(&self) -> PathBuf {
        self.dir.join("theme.json")
    }
    fn baseline(&self) -> PathBuf {
        self.dir.join("baseline.json")
    }
    fn write(&self, data: &str) {
        std::fs::write(self.theme(), data).unwrap();
    }
    fn run(&self, flags: &[&str]) -> std::process::Output {
        Command::new(env!("CARGO_BIN_EXE_gpui-theme-check"))
            .args(flags)
            .arg(self.theme())
            .output()
            .unwrap()
    }
    fn compare(&self, flags: &[&str]) -> std::process::Output {
        Command::new(env!("CARGO_BIN_EXE_gpui-theme-check"))
            .args(flags)
            .arg("--json")
            .arg("--baseline")
            .arg(self.baseline())
            .arg(self.theme())
            .output()
            .unwrap()
    }
}
impl Drop for TestFiles {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(self.theme());
        let _ = std::fs::remove_file(self.baseline());
        let _ = std::fs::remove_dir(&self.dir);
    }
}

#[test]
fn baseline_tracks_editor_states_and_rejects_changed_mode_or_removed_pair() {
    let files = TestFiles::new();
    let config = |active: &str, syntax: serde_json::Value| {
        serde_json::json!({"name":"Set","themes":[
        {"name":"Light","mode":"light","colors":{"foreground":"black","background":"white"},
         "highlight":{"editor.background":"#fff","editor.active_line.background":active,"syntax":syntax}}
    ]}).to_string()
    };
    let syntax = serde_json::json!({"link_uri":{"color":"#6a7293"}});
    files.write(&config("#fff", syntax.clone()));
    let prior = files.run(&["--editor", "--json"]);
    assert_eq!(prior.status.code(), Some(0));
    std::fs::write(files.baseline(), prior.stdout).unwrap();
    let stable = files.compare(&["--editor"]);
    assert_eq!(stable.status.code(), Some(0));
    assert_eq!(stable.stdout, files.run(&["--editor", "--json"]).stdout);
    files.write(&config("#f5f5f5", syntax.clone()));
    let lower = files.compare(&["--editor"]);
    assert_eq!(lower.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&lower.stderr).contains("EditorActiveLine"));
    files.write(&config("#fff", serde_json::json!({})));
    let removed = files.compare(&["--editor"]);
    assert_eq!(removed.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&removed.stderr).contains("REMOVED BASELINE PAIR"));
    assert_eq!(files.compare(&[]).status.code(), Some(2));
    assert_eq!(
        files
            .compare(&["--editor", "--compatibility"])
            .status
            .code(),
        Some(2)
    );

    // A legacy schema-1 baseline from an ordinary no-flags report is still accepted.
    let original = files.run(&["--json"]);
    assert_eq!(original.status.code(), Some(0));
    let original_json: serde_json::Value = serde_json::from_slice(&original.stdout).unwrap();
    assert_eq!(original_json[0]["schema_version"], 1);
    assert!(original_json[0].get("editor").is_none());
    assert!(original_json[0].get("compatibility").is_none());
    // Exact old shape (no added metadata) used as baseline.
    std::fs::write(files.baseline(), original.stdout).unwrap();
    assert_eq!(files.compare(&[]).status.code(), Some(0));
    assert_eq!(files.compare(&["--editor"]).status.code(), Some(2));
    // Mutating the compatibility policy never suppresses a severe error.
    files.write(&config(
        "#fff",
        serde_json::json!({"comment":{"color":"white"}}),
    ));
    let invalid = files.run(&["--editor", "--json"]);
    assert_eq!(invalid.status.code(), Some(2));
    let report: serde_json::Value = serde_json::from_slice(&invalid.stdout).unwrap();
    assert_eq!(report[0]["diagnostic_summary"]["error"], 1);
}

#[test]
fn malformed_highlight_and_duplicate_keys_are_not_a_success() {
    let files = TestFiles::new();
    files.write(r##"{"name":"set","themes":[{"name":"Light","mode":"light","colors":{"foreground":"black","background":"white"},"highlight":{"editor.background":"#fff"}}]}"##);
    assert_eq!(files.run(&[]).status.code(), Some(0));
    let malformed = files.run(&["--compatibility", "--json"]);
    assert_eq!(malformed.status.code(), Some(2));
    let parsed: serde_json::Value = serde_json::from_slice(&malformed.stdout).unwrap();
    assert_eq!(
        parsed[0]["report"]["themes"][0]["diagnostics"][0]["code"],
        "invalid_syntax"
    );

    files.write(r##"{"name":"set","themes":[{"name":"Light","mode":"light","colors":{"foreground":"black","background":"white"},"highlight":{"editor.background":"#fff","syntax":{"comment":{"color":"#fff","color":"#000"}}}}]}"##);
    assert_eq!(files.run(&[]).status.code(), Some(0));
    let duplicate = files.run(&["--editor"]);
    assert_eq!(duplicate.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&duplicate.stderr).contains("duplicate theme JSON object key"));
    files.write(r##"{"name":"set","themes":[{"name":"Light","mode":"light","colors":{"foreground":"black","background":"white"}}]}"##);
    let missing = files.run(&["--editor", "--json"]);
    assert_eq!(missing.status.code(), Some(2));
    let parsed: serde_json::Value = serde_json::from_slice(&missing.stdout).unwrap();
    assert_eq!(parsed[0]["editor_summary"]["evaluated"], 0);
}

#[test]
fn advanced_lint_distinguishes_wrong_typed_known_key_from_ignored_unknown_key() {
    let files = TestFiles::new();
    files.write(r#"{"name":"set","themes":[{"name":"Light","mode":"light",
        "colors":{"foreground":"black","background":"white","app~extra/object":{"a":1},"primary.background":42}
    }]}"#);
    // The original parser remains conservative about non-string color values.
    assert_eq!(files.run(&[]).status.code(), Some(2));
    let output = files.run(&["--compatibility", "--json"]);
    assert_eq!(output.status.code(), Some(2));
    let v: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let d = v[0]["report"]["themes"][0]["diagnostics"]
        .as_array()
        .unwrap();
    assert!(
        d.iter()
            .any(|x| x["path"] == "/themes/0/colors/app~0extra~1object"
                && x["code"] == "unknown_color_key"
                && x["severity"] == "warning")
    );
    assert!(
        d.iter()
            .any(|x| x["path"] == "/themes/0/colors/primary.background"
                && x["code"] == "invalid_component_color_type"
                && x["severity"] == "error")
    );
}

#[test]
fn compatibility_reports_numeric_palette_resolution_inside_each_gradient_stop() {
    let files = TestFiles::new();
    files.write(r#"{"name":"set","themes":[{"name":"Light","mode":"light","colors":{
        "foreground":"black","background":"white","primary.background":"linear-gradient(red-999, white-800)"
    }}]}"#);
    let output = files.run(&["--compatibility", "--json"]);
    assert_eq!(output.status.code(), Some(0));
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let d = report[0]["report"]["themes"][0]["diagnostics"]
        .as_array()
        .unwrap();
    assert!(
        d.iter()
            .any(|x| x["path"] == "/themes/0/colors/primary.background"
                && x["code"] == "palette_resolution"
                && x["severity"] == "warning"
                && x["message"].as_str().unwrap().contains("stop 1")
                && x["message"].as_str().unwrap().contains("red-500"))
    );
    assert!(
        d.iter()
            .any(|x| x["path"] == "/themes/0/colors/primary.background"
                && x["code"] == "palette_resolution"
                && x["severity"] == "warning"
                && x["message"].as_str().unwrap().contains("stop 2")
                && x["message"].as_str().unwrap().contains("800"))
    );
    assert_eq!(
        files.run(&["--strict-compatibility"]).status.code(),
        Some(2)
    );
    assert_eq!(files.run(&[]).status.code(), Some(0));
}

#[test]
fn human_output_escapes_untrusted_terminal_controls_without_changing_json_or_baseline_identity() {
    let files = TestFiles::new();
    let raw_name = "Set\nFORGED_SET_LINE\u{1b}[2J";
    let theme_name = "Theme\nFORGED_THEME_LINE";
    let unknown = "app\nFORGED_POINTER_LINE";
    let config = |fg: &str| {
        serde_json::json!({"name":raw_name,"themes":[{"name":theme_name,
            "mode":"light","colors":{"foreground":fg,"background":"white",(unknown):"white"}
        }]})
        .to_string()
    };
    files.write(&config("black"));
    let out = files.run(&["--compatibility"]);
    assert_eq!(out.status.code(), Some(0));
    let human = String::from_utf8(out.stdout).unwrap();
    assert!(!human.contains('\u{1b}'));
    assert!(!human.lines().any(|line| line.starts_with("FORGED_")));
    for expected in [
        r"Set\nFORGED_SET_LINE",
        r"Theme\nFORGED_THEME_LINE",
        r"/themes/0/colors/app\nFORGED_POINTER_LINE",
    ] {
        assert!(human.contains(expected));
    }
    let original = files.run(&["--compatibility", "--json"]);
    let json: serde_json::Value = serde_json::from_slice(&original.stdout).unwrap();
    assert_eq!(json[0]["report"]["theme_set"], raw_name);
    assert_eq!(json[0]["report"]["themes"][0]["name"], theme_name);
    assert_eq!(
        json[0]["report"]["themes"][0]["diagnostics"][0]["path"],
        format!("/themes/0/colors/{unknown}")
    );
    std::fs::write(files.baseline(), original.stdout).unwrap();
    files.write(&config("white"));
    let changed = files.compare(&["--compatibility"]);
    assert_eq!(changed.status.code(), Some(1));
    let errors = String::from_utf8(changed.stderr).unwrap();
    assert!(errors.contains(r"Theme\nFORGED_THEME_LINE"));
    assert!(!errors.lines().any(|l| l.starts_with("FORGED_")));
    assert!(!errors.contains('\u{1b}'));
}

#[test]
fn unicode_palette_alias_matches_pinned_renderer_case_mapping() {
    let files = TestFiles::new();
    files.write(r#"{"name":"Set","themes":[{"name":"Light","mode":"light","colors":{"foreground":"blac\u212A","background":"white"}}]}"#);
    let output = files.run(&["--compatibility", "--json"]);
    assert_eq!(output.status.code(), Some(0));
    let parsed: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(parsed[0]["report"]["themes"][0]["checks"][0]["ratio"], 21.);
}

#[test]
fn inconsistent_or_invalid_baseline_ratio_cannot_hide_a_new_regression() {
    let files = TestFiles::new();
    let config = |fg: &str| {
        serde_json::json!({"name":"Set","themes":[{"name":"Light","mode":"light",
            "colors":{"foreground":fg,"background":"white"}
        }]})
        .to_string()
    };
    files.write(&config("black"));
    let prior = files.run(&["--json"]);
    assert_eq!(prior.status.code(), Some(0));
    let json: serde_json::Value = serde_json::from_slice(&prior.stdout).unwrap();
    for (field, value) in [
        ("status", serde_json::json!("fail")),
        ("minimum", serde_json::json!(1.)),
        ("ratio", serde_json::json!(99.)),
        ("ratio", serde_json::Value::Null),
    ] {
        let mut corrupted = json.clone();
        corrupted[0]["report"]["themes"][0]["checks"][0][field] = value;
        std::fs::write(files.baseline(), corrupted.to_string()).unwrap();
        files.write(&config("white"));
        let result = files.compare(&[]);
        assert_eq!(
            result.status.code(),
            Some(2),
            "contradictory field: {field}"
        );
    }
    std::fs::write(files.baseline(), prior.stdout).unwrap();
    assert_eq!(files.compare(&[]).status.code(), Some(1));
}

#[test]
fn json_reports_are_deterministic_per_mode_and_no_flag_report_stays_schema_one() {
    for flags in [
        &[][..],
        &["--boundaries"][..],
        &["--editor"][..],
        &["--compatibility"][..],
        &["--editor", "--compatibility"][..],
        &["--editor", "--strict-compatibility"][..],
    ] {
        let run = || {
            Command::new(env!("CARGO_BIN_EXE_gpui-theme-check"))
                .args(flags)
                .arg("--json")
                .arg(example())
                .output()
                .unwrap()
        };
        let a = run();
        let b = run();
        assert_eq!(a.status, b.status);
        assert_eq!(a.stdout, b.stdout);
        let parsed: serde_json::Value = serde_json::from_slice(&a.stdout).unwrap();
        let advanced = flags.iter().any(|f| {
            matches!(
                *f,
                "--editor" | "--compatibility" | "--strict-compatibility"
            )
        });
        assert_eq!(parsed[0]["schema_version"], if advanced { 2 } else { 1 });
    }
}

#[test]
fn malformed_baseline_cannot_hide_duplicate_checks_or_coverage_loss() {
    let files = TestFiles::new();
    files.write(r#"{"name":"Set","themes":[{"name":"Light","mode":"light","colors":{"foreground":"black","background":"white"}}]}"#);
    let prior = files.run(&["--json"]);
    assert_eq!(prior.status.code(), Some(0));
    let json: serde_json::Value = serde_json::from_slice(&prior.stdout).unwrap();
    let mut duplicated = json.clone();
    let checks = duplicated[0]["report"]["themes"][0]["checks"]
        .as_array_mut()
        .unwrap();
    checks.push(checks[0].clone());
    std::fs::write(files.baseline(), duplicated.to_string()).unwrap();
    assert_eq!(files.compare(&[]).status.code(), Some(2));
    let mut missing = json.clone();
    missing[0]["report"]["themes"][0]["checks"][0]
        .as_object_mut()
        .unwrap()
        .remove("ratio");
    std::fs::write(files.baseline(), missing.to_string()).unwrap();
    assert_eq!(files.compare(&[]).status.code(), Some(2));
    std::fs::write(files.baseline(), prior.stdout).unwrap();
    files.write(r#"{"name":"Set","themes":[{"name":"Light","mode":"light","colors":{"foreground":null,"background":"white","primary.foreground":"black","primary.background":"white"}}]}"#);
    let gap = files.compare(&[]);
    assert_eq!(gap.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&gap.stderr).contains("NEW COVERAGE GAP"));
}

#[test]
fn omitted_variant_mode_matches_explicit_light_across_cli_and_library() {
    use gpui_theme_check::{Options, audit_json};
    let files = TestFiles::new();
    let mut input = serde_json::json!({"name":"Set","themes":[{"name":"Variant",
      "colors":{"foreground":"black","background":"white"},
      "highlight":{"editor.background":"#fff","editor.active_line.background":"#eee","syntax":{}}
    }]});
    let implicit = input.to_string();
    input["themes"][0]["mode"] = "light".into();
    let explicit = input.to_string();
    let ordinary =
        |s: &str| serde_json::to_value(audit_json(s, Options::default()).unwrap()).unwrap();
    assert_eq!(ordinary(&implicit), ordinary(&explicit));
    for flags in [
        &["--json"][..],
        &["--json", "--strict-compatibility"][..],
        &["--json", "--editor"][..],
    ] {
        files.write(&explicit);
        let before = files.run(flags);
        files.write(&implicit);
        let after = files.run(flags);
        assert_eq!(before.status.code(), Some(0));
        assert_eq!(
            after.status.code(),
            Some(0),
            "{}",
            String::from_utf8_lossy(&after.stderr)
        );
        assert_eq!(before.stdout, after.stdout);
        std::fs::write(files.baseline(), before.stdout).unwrap();
        assert_eq!(files.compare(flags).status.code(), Some(0));
    }
}

#[test]
fn omitted_component_colors_report_unknown_coverage_not_a_pass() {
    use gpui_theme_check::{Options, audit_json};
    let files = TestFiles::new();
    let implicit = r#"{"name":"Set","themes":[{"name":"Variant","mode":"dark"}]}"#;
    let explicit = r#"{"name":"Set","themes":[{"name":"Variant","mode":"dark","colors":{}}]}"#;
    let report = audit_json(implicit, Options::default()).unwrap();
    assert_eq!(report.themes[0].evaluated(), 0);
    assert_eq!(report.themes[0].not_evaluated(), 17);
    for flags in [
        &["--json"][..],
        &["--json", "--compatibility"][..],
        &["--json", "--editor"][..],
    ] {
        files.write(explicit);
        let before = files.run(flags);
        files.write(implicit);
        let after = files.run(flags);
        assert_eq!(after.status.code(), Some(2));
        assert_eq!(before.stdout, after.stdout);
        let report: serde_json::Value = serde_json::from_slice(&after.stdout).unwrap();
        assert_eq!(report[0]["summary"]["evaluated"], 0);
    }
    files.write(r#"{"name":"Set","themes":[{"name":"Variant","mode":"dark","colors":{"foreground":"white","background":"black"}}]}"#);
    let prior = files.run(&["--json"]);
    assert_eq!(prior.status.code(), Some(0));
    std::fs::write(files.baseline(), prior.stdout).unwrap();
    files.write(implicit);
    let gap = files.compare(&[]);
    assert_eq!(gap.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&gap.stderr).contains("NEW COVERAGE GAP"));
}

#[test]
fn invalid_explicit_mode_or_colors_do_not_receive_omission_defaults() {
    let files = TestFiles::new();
    for (key, invalid) in [
        ("mode", serde_json::Value::Null),
        ("mode", "night".into()),
        ("colors", serde_json::Value::Null),
        ("colors", serde_json::json!([])),
    ] {
        let mut input = serde_json::json!({"name":"Set","themes":[{"name":"Variant","mode":"light","colors":{"foreground":"black","background":"white"}}]});
        input["themes"][0][key] = invalid;
        files.write(&input.to_string());
        for flags in [&["--json"][..], &["--json", "--compatibility"][..]] {
            let output = files.run(flags);
            assert_eq!(output.status.code(), Some(2));
            if key == "colors" && flags.len() > 1 {
                let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
                let diagnostics = report[0]["report"]["themes"][0]["diagnostics"]
                    .as_array()
                    .unwrap();
                assert!(
                    diagnostics
                        .iter()
                        .any(|d| d["code"] == "invalid_colors" && d["severity"] == "error")
                );
            } else {
                assert!(output.stdout.is_empty());
            }
        }
    }
}
