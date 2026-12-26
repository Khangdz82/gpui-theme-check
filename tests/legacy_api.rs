//! Consumer compatibility contract based on the published 0.1.0 public API
//! (source 19d71a2; registry archive SHA256
//! CEEA4CDCFF22E0D3837F75218B804B8A834CEB120B8D4D6CADC9A9EAEF99A64C).
//! Deliberately use exhaustive matches and struct literals rather than '..'
//! so adding legacy enum variants or struct fields fails compilation.

use gpui_theme_check::{
    AuditError, Check, Kind, Mode, Options, Report, Status, ThemeReport, audit_json,
};

fn old_kind(kind: Kind) -> &'static str {
    match kind {
        Kind::Text => "text",
        Kind::BoundaryCandidate => "boundary_candidate",
    }
}

fn old_status(status: Status) -> &'static str {
    match status {
        Status::Pass => "pass",
        Status::Fail => "fail",
        Status::NotEvaluated => "not_evaluated",
    }
}

fn old_mode(mode: Mode) -> &'static str {
    match mode {
        Mode::Light => "light",
        Mode::Dark => "dark",
    }
}

fn old_error(error: AuditError) -> &'static str {
    match error {
        AuditError::Json(_) => "json",
        AuditError::EmptyThemes => "empty_themes",
        AuditError::EmptyName => "empty_name",
        AuditError::DuplicateVariantName(_) => "duplicate",
    }
}

#[test]
fn previous_public_types_struct_literals_and_signatures_compile_unchanged() {
    let options = Options { boundaries: true };
    let Options { boundaries } = options;
    assert!(boundaries);

    let check = Check {
        foreground: "foreground",
        background: "background",
        foreground_value: Some("black".into()),
        background_value: Some("white".into()),
        minimum: 4.5,
        kind: Kind::Text,
        status: Status::Pass,
        ratio: Some(21.),
        note: None,
    };
    let theme = ThemeReport {
        name: "Light".to_owned(),
        mode: Mode::Light,
        checks: vec![check],
    };
    let report = Report {
        theme_set: "Example".into(),
        themes: vec![theme],
    };
    let Report { theme_set, themes } = report;
    assert_eq!(theme_set, "Example");
    let ThemeReport { name, mode, checks } = themes.into_iter().next().unwrap();
    assert_eq!(name, "Light");
    assert_eq!(old_mode(mode), "light");
    let Check {
        foreground,
        background,
        foreground_value,
        background_value,
        minimum,
        kind,
        status,
        ratio,
        note,
    } = checks.into_iter().next().unwrap();
    assert_eq!((foreground, background), ("foreground", "background"));
    assert_eq!(foreground_value.as_deref(), Some("black"));
    assert_eq!(background_value.as_deref(), Some("white"));
    assert_eq!(minimum, 4.5);
    assert_eq!(old_kind(kind), "text");
    assert_eq!(old_status(status), "pass");
    assert_eq!(ratio, Some(21.));
    assert_eq!(note, None);

    let f: fn(&str, Options) -> Result<Report, AuditError> = audit_json;
    let evaluated: fn(&ThemeReport) -> usize = ThemeReport::evaluated;
    let failures: fn(&ThemeReport) -> usize = ThemeReport::failures;
    let not_evaluated: fn(&ThemeReport) -> usize = ThemeReport::not_evaluated;
    let report=f(r#"{"name":"Example","themes":[{"name":"Light","mode":"light","colors":{"foreground":"black","background":"white"}}]}"#, Options::default()).unwrap();
    assert_eq!(evaluated(&report.themes[0]), 1);
    assert_eq!(failures(&report.themes[0]), 0);
    assert_eq!(not_evaluated(&report.themes[0]), 16);
    assert_eq!(old_error(f("{", Options::default()).unwrap_err()), "json");
}

#[test]
fn previous_serde_representation_and_unit_enum_variants_stay_compatible() {
    assert_eq!(old_kind(Kind::BoundaryCandidate), "boundary_candidate");
    assert_eq!(old_status(Status::Fail), "fail");
    assert_eq!(old_status(Status::NotEvaluated), "not_evaluated");
    assert_eq!(old_mode(Mode::Dark), "dark");
    assert_eq!(
        serde_json::from_str::<Kind>("\"text\"").unwrap(),
        Kind::Text
    );
    assert!(serde_json::from_str::<Kind>("\"editor_text\"").is_err());
    let report=audit_json(r#"{"name":"Example","themes":[{"name":"Light","mode":"light","colors":{"foreground":"black","background":"white"}}]}"#,Options::default()).unwrap();
    let json = serde_json::to_value(report).unwrap();
    assert_eq!(json.as_object().unwrap().len(), 2);
    assert_eq!(json["themes"][0].as_object().unwrap().len(), 3);
    assert_eq!(
        json["themes"][0]["checks"][0],
        serde_json::json!({
            "foreground":"foreground","background":"background","foreground_value":"black","background_value":"white",
            "minimum":4.5,"kind":"text","status":"pass","ratio":21.,"note":null
        })
    );
}
