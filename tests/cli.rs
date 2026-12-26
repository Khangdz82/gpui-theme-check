use std::{path::PathBuf, process::Command};

fn example(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("examples")
        .join(name)
}

#[test]
fn cli_reports_failure_json_and_advisories() {
    let out = Command::new(env!("CARGO_BIN_EXE_gpui-theme-check"))
        .args(["--boundaries", "--json"])
        .arg(example("contrast.json"))
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(
        json[0]["report"]["themes"][1]["checks"][0]["status"],
        "fail"
    );
    let checks = json[0]["report"]["themes"][0]["checks"].as_array().unwrap();
    assert!(checks.iter().any(|c| c["foreground"] == "input.border"
        && c["status"] == "fail"
        && c["kind"] == "boundary_candidate"));
}

#[test]
fn coverage_is_visible_and_strict_exit_code_is_distinct() {
    let exe = env!("CARGO_BIN_EXE_gpui-theme-check");
    let out = Command::new(exe)
        .arg(example("readable.json"))
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&out.stdout).contains("16 not evaluated"));
    let strict = Command::new(exe)
        .arg("--strict-incomplete")
        .arg(example("readable.json"))
        .output()
        .unwrap();
    assert_eq!(strict.status.code(), Some(2));
    let missing = Command::new(exe)
        .arg(example("nonexistent.json"))
        .output()
        .unwrap();
    assert_eq!(missing.status.code(), Some(2));
}

#[test]
fn deliberately_breaking_only_one_color_changes_exit_status() {
    let exe = env!("CARGO_BIN_EXE_gpui-theme-check");
    let baseline = Command::new(exe)
        .arg("--json")
        .arg(example("readable.json"))
        .output()
        .unwrap();
    let changed = Command::new(exe)
        .arg("--json")
        .arg(example("broken-readable.json"))
        .output()
        .unwrap();
    assert_eq!(baseline.status.code(), Some(0));
    assert_eq!(changed.status.code(), Some(1));
    let before: serde_json::Value = serde_json::from_slice(&baseline.stdout).unwrap();
    let after: serde_json::Value = serde_json::from_slice(&changed.stdout).unwrap();
    assert_eq!(before[0]["report"]["themes"][0]["checks"][0]["ratio"], 21.);
    assert_eq!(after[0]["report"]["themes"][0]["checks"][0]["ratio"], 1.);
    assert_eq!(
        after[0]["report"]["themes"][0]["checks"][0]["status"],
        "fail"
    );
}

#[test]
fn duplicate_variant_names_across_cli_inputs_are_rejected() {
    let out = Command::new(env!("CARGO_BIN_EXE_gpui-theme-check"))
        .arg(example("readable.json"))
        .arg(example("broken-readable.json"))
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("duplicate variant name"));
}

#[test]
fn baseline_gates_new_regressions_and_coverage_not_known_low_values() {
    use std::{
        fs,
        time::{SystemTime, UNIX_EPOCH},
    };
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let directory = std::env::temp_dir().join(format!(
        "gpui-theme-check-test-{}-{stamp}",
        std::process::id()
    ));
    fs::create_dir(&directory).unwrap();
    struct Cleanup(PathBuf);
    impl Drop for Cleanup {
        fn drop(&mut self) {
            let _ = fs::remove_file(self.0.join("theme.json"));
            let _ = fs::remove_file(self.0.join("baseline.json"));
            let _ = fs::remove_dir(&self.0);
        }
    }
    let _cleanup = Cleanup(directory.clone());
    let theme = directory.join("theme.json");
    let baseline = directory.join("baseline.json");
    let exe = env!("CARGO_BIN_EXE_gpui-theme-check");
    let config = |body: &str, primary: Option<&str>| {
        serde_json::json!({
            "name":"Example",
            "themes":[{"name":"Test", "mode":"light", "colors":{
                "background":"white", "foreground": body,
                "primary.foreground":primary, "primary.background":"white"
            }}]
        })
    };
    let write_theme = |body, primary| fs::write(&theme, config(body, primary).to_string()).unwrap();
    write_theme("white", Some("black"));
    let report = Command::new(exe)
        .arg("--json")
        .arg(&theme)
        .output()
        .unwrap();
    assert_eq!(report.status.code(), Some(1));
    fs::write(&baseline, &report.stdout).unwrap();
    let compare = |extra: &[&str]| {
        Command::new(exe)
            .args(extra)
            .arg("--baseline")
            .arg(&baseline)
            .arg(&theme)
            .output()
            .unwrap()
    };
    let unchanged = compare(&["--json"]);
    assert_eq!(unchanged.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&unchanged.stderr).contains("0 newly low"));
    let json: serde_json::Value = serde_json::from_slice(&unchanged.stdout).unwrap();
    assert_eq!(json[0]["summary"]["low"], 1);
    assert_eq!(json[0]["schema_version"], 1);

    write_theme("white", Some("white"));
    let regression = compare(&[]);
    assert_eq!(regression.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&regression.stderr).contains("NEW LOW"));

    write_theme("white", None);
    let new_gap = compare(&[]);
    assert_eq!(new_gap.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&new_gap.stderr).contains("NEW COVERAGE GAP"));

    write_theme("black", Some("black"));
    let recovered = compare(&[]);
    assert_eq!(recovered.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&recovered.stderr).contains("1 recovered"));
    assert_eq!(compare(&["--boundaries"]).status.code(), Some(2));
    assert_eq!(compare(&["--strict-incomplete"]).status.code(), Some(2));
}
