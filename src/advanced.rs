//! Opt-in, pinned editor color candidates and theme compatibility diagnostics.
//! Rules describe GPUI Kit 1.1.0 at 694c973, not arbitrary GPUI applications.
use super::{Check, Color, Kind, Mode, Status, Theme, ThemeSet, parse_color_with_note};
use serde::{Deserialize, Deserializer, Serialize, de};
use serde_json::{Map, Number, Value};
use std::{collections::BTreeSet, fmt};

/// Additional, opt-in checks. The original Options and audit_json API keep their defaults.
#[derive(Debug, Default, Clone, Copy)]
pub struct AdvancedOptions {
    pub editor: bool,
    pub compatibility: bool,
}

/// Additional check categories are kept separate from the 0.1.0 Kind enum,
/// so existing exhaustive component-kind matches continue to compile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum AdvancedKind {
    Text,
    BoundaryCandidate,
    EditorText,
    EditorActiveLine,
}

impl From<Kind> for AdvancedKind {
    fn from(value: Kind) -> Self {
        match value {
            Kind::Text => Self::Text,
            Kind::BoundaryCandidate => Self::BoundaryCandidate,
        }
    }
}

/// Advanced report checks preserve the legacy JSON field names and may include
/// editor-specific kinds. The original Check type is unchanged.
#[derive(Debug, Serialize)]
#[non_exhaustive]
pub struct AdvancedCheck {
    pub foreground: &'static str,
    pub background: &'static str,
    pub foreground_value: Option<String>,
    pub background_value: Option<String>,
    pub minimum: f64,
    pub kind: AdvancedKind,
    pub status: Status,
    pub ratio: Option<f64>,
    pub note: Option<String>,
}
impl From<Check> for AdvancedCheck {
    fn from(value: Check) -> Self {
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
        } = value;
        Self {
            foreground,
            background,
            foreground_value,
            background_value,
            minimum,
            kind: kind.into(),
            status,
            ratio,
            note,
        }
    }
}

/// Opt-in result for one theme variant, including compatibility diagnostics.
#[derive(Debug, Serialize)]
#[non_exhaustive]
pub struct AdvancedThemeReport {
    pub name: String,
    pub mode: Mode,
    pub checks: Vec<AdvancedCheck>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub diagnostics: Vec<Diagnostic>,
}
impl AdvancedThemeReport {
    pub fn failures(&self) -> usize {
        self.checks
            .iter()
            .filter(|c| c.status == Status::Fail)
            .count()
    }
    pub fn evaluated(&self) -> usize {
        self.checks
            .iter()
            .filter(|c| c.status != Status::NotEvaluated)
            .count()
    }
    pub fn not_evaluated(&self) -> usize {
        self.checks.len() - self.evaluated()
    }
}

/// Result of audit_json_with_options. Ordinary audit_json still returns Report.
#[derive(Debug, Serialize)]
#[non_exhaustive]
pub struct AdvancedReport {
    pub theme_set: String,
    pub themes: Vec<AdvancedThemeReport>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    Info,
    Warning,
    Error,
}

/// A compatibility finding with an RFC 6901 JSON Pointer, relative to the input file.
#[derive(Debug, Serialize)]
pub struct Diagnostic {
    pub code: &'static str,
    pub severity: Severity,
    pub path: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub suggestion: Option<&'static str>,
}

#[derive(Clone, Copy)]
struct ColorSpec {
    key: &'static str,
    gradient: bool,
    in_schema: bool,
    applied: bool,
}
impl ColorSpec {
    const fn new(key: &'static str, gradient: bool, in_schema: bool, applied: bool) -> Self {
        Self {
            key,
            gradient,
            in_schema,
            applied,
        }
    }
}

// The 141 serde names in ThemeConfigColors and actual apply_config dispatch:
// https://github.com/longbridge/gpui-kit/blob/694c9733ec2b6d28ca06ad2b436ef51ffa0cef98/crates/component/src/theme/schema.rs
// The generated .theme-schema.json at that exact commit is older than the runtime.
const COLOR_SPECS: &[ColorSpec] = &[
    ColorSpec::new("accent.background", true, true, true),
    ColorSpec::new("accent.foreground", false, true, true),
    ColorSpec::new("accordion.background", true, true, true),
    ColorSpec::new("background", true, true, true),
    ColorSpec::new("base.blue", false, true, true),
    ColorSpec::new("base.blue.light", false, true, true),
    ColorSpec::new("base.cyan", false, true, true),
    ColorSpec::new("base.cyan.light", false, true, true),
    ColorSpec::new("base.green", false, true, true),
    ColorSpec::new("base.green.light", false, true, true),
    ColorSpec::new("base.magenta", false, true, true),
    ColorSpec::new("base.magenta.light", false, true, true),
    ColorSpec::new("base.red", false, true, true),
    ColorSpec::new("base.red.light", false, true, true),
    ColorSpec::new("base.yellow", false, true, true),
    ColorSpec::new("base.yellow.light", false, true, true),
    ColorSpec::new("border", false, true, true),
    ColorSpec::new("button.active.background", true, false, true),
    ColorSpec::new("button.background", true, false, true),
    ColorSpec::new("button.danger.active.background", true, false, true),
    ColorSpec::new("button.danger.background", true, false, true),
    ColorSpec::new("button.danger.foreground", false, false, true),
    ColorSpec::new("button.danger.hover.background", true, false, true),
    ColorSpec::new("button.foreground", false, false, true),
    ColorSpec::new("button.hover.background", true, false, true),
    ColorSpec::new("button.info.active.background", true, false, true),
    ColorSpec::new("button.info.background", true, false, true),
    ColorSpec::new("button.info.foreground", false, false, true),
    ColorSpec::new("button.info.hover.background", true, false, true),
    ColorSpec::new("button.primary.active.background", true, false, true),
    ColorSpec::new("button.primary.background", true, false, true),
    ColorSpec::new("button.primary.foreground", false, false, true),
    ColorSpec::new("button.primary.hover.background", true, false, true),
    ColorSpec::new("button.secondary.active.background", true, false, true),
    ColorSpec::new("button.secondary.background", true, false, true),
    ColorSpec::new("button.secondary.foreground", false, false, true),
    ColorSpec::new("button.secondary.hover.background", true, false, true),
    ColorSpec::new("button.success.active.background", true, false, true),
    ColorSpec::new("button.success.background", true, false, true),
    ColorSpec::new("button.success.foreground", false, false, true),
    ColorSpec::new("button.success.hover.background", true, false, true),
    ColorSpec::new("button.warning.active.background", true, false, true),
    ColorSpec::new("button.warning.background", true, false, true),
    ColorSpec::new("button.warning.foreground", false, false, true),
    ColorSpec::new("button.warning.hover.background", true, false, true),
    ColorSpec::new("caret", false, true, true),
    ColorSpec::new("chart.1", false, true, true),
    ColorSpec::new("chart.2", false, true, true),
    ColorSpec::new("chart.3", false, true, true),
    ColorSpec::new("chart.4", false, true, true),
    ColorSpec::new("chart.5", false, true, true),
    ColorSpec::new("chart.bearish", false, true, true),
    ColorSpec::new("chart.bullish", false, true, true),
    ColorSpec::new("chart.grid", false, true, true),
    ColorSpec::new("danger.active.background", true, true, true),
    ColorSpec::new("danger.background", true, true, true),
    ColorSpec::new("danger.foreground", false, true, true),
    ColorSpec::new("danger.hover.background", true, true, true),
    ColorSpec::new("description_list.label.background", true, true, true),
    ColorSpec::new("description_list.label.foreground", false, true, true),
    ColorSpec::new("drag.border", false, true, true),
    ColorSpec::new("drop_target.background", true, true, true),
    ColorSpec::new("foreground", false, true, true),
    ColorSpec::new("group_box.background", true, true, true),
    ColorSpec::new("group_box.foreground", false, true, true),
    ColorSpec::new("group_box.title.foreground", false, true, false),
    ColorSpec::new("info.active.background", true, true, true),
    ColorSpec::new("info.background", true, true, true),
    ColorSpec::new("info.foreground", false, true, true),
    ColorSpec::new("info.hover.background", true, true, true),
    ColorSpec::new("input.border", false, true, true),
    ColorSpec::new("link", false, true, true),
    ColorSpec::new("link.active", false, true, true),
    ColorSpec::new("link.hover", false, true, true),
    ColorSpec::new("list.active.background", true, true, true),
    ColorSpec::new("list.active.border", false, true, true),
    ColorSpec::new("list.background", true, true, true),
    ColorSpec::new("list.even.background", true, true, true),
    ColorSpec::new("list.head.background", true, true, true),
    ColorSpec::new("list.highlight.foreground", false, true, true),
    ColorSpec::new("list.hover.background", true, true, true),
    ColorSpec::new("muted.background", true, true, true),
    ColorSpec::new("muted.foreground", false, true, true),
    ColorSpec::new("overlay", true, true, true),
    ColorSpec::new("popover.background", true, true, true),
    ColorSpec::new("popover.foreground", false, true, true),
    ColorSpec::new("primary.active.background", true, true, true),
    ColorSpec::new("primary.background", true, true, true),
    ColorSpec::new("primary.foreground", false, true, true),
    ColorSpec::new("primary.hover.background", true, true, true),
    ColorSpec::new("progress.bar.background", true, true, true),
    ColorSpec::new("ring", false, true, true),
    ColorSpec::new("scrollbar.background", true, true, true),
    ColorSpec::new("scrollbar.thumb.background", true, true, true),
    ColorSpec::new("scrollbar.thumb.hover.background", true, true, true),
    ColorSpec::new("secondary.active.background", true, true, true),
    ColorSpec::new("secondary.background", true, true, true),
    ColorSpec::new("secondary.foreground", false, true, true),
    ColorSpec::new("secondary.hover.background", true, true, true),
    ColorSpec::new("selection.background", true, true, true),
    ColorSpec::new("sidebar.accent.background", true, true, true),
    ColorSpec::new("sidebar.accent.foreground", false, true, true),
    ColorSpec::new("sidebar.background", true, true, true),
    ColorSpec::new("sidebar.border", false, true, true),
    ColorSpec::new("sidebar.foreground", false, true, true),
    ColorSpec::new("sidebar.primary.background", true, true, true),
    ColorSpec::new("sidebar.primary.foreground", false, true, true),
    ColorSpec::new("skeleton.background", true, true, true),
    ColorSpec::new("slider.background", true, true, true),
    ColorSpec::new("slider.thumb.background", true, true, true),
    ColorSpec::new("status_bar.background", true, false, true),
    ColorSpec::new("status_bar.border", false, false, true),
    ColorSpec::new("success.active.background", true, true, true),
    ColorSpec::new("success.background", true, true, true),
    ColorSpec::new("success.foreground", false, true, true),
    ColorSpec::new("success.hover.background", true, true, true),
    ColorSpec::new("switch.background", true, true, true),
    ColorSpec::new("switch.thumb.background", true, true, true),
    ColorSpec::new("tab_bar.background", true, true, true),
    ColorSpec::new("tab_bar.segmented.background", true, true, true),
    ColorSpec::new("tab.active.background", true, true, true),
    ColorSpec::new("tab.active.foreground", false, true, true),
    ColorSpec::new("tab.background", true, true, true),
    ColorSpec::new("tab.foreground", false, true, true),
    ColorSpec::new("table.active.background", true, true, true),
    ColorSpec::new("table.active.border", false, true, true),
    ColorSpec::new("table.background", true, true, true),
    ColorSpec::new("table.even.background", true, true, true),
    ColorSpec::new("table.foot.background", true, true, true),
    ColorSpec::new("table.foot.foreground", false, true, true),
    ColorSpec::new("table.head.background", true, true, true),
    ColorSpec::new("table.head.foreground", false, true, true),
    ColorSpec::new("table.hover.background", true, true, true),
    ColorSpec::new("table.row.border", false, true, true),
    ColorSpec::new("title_bar.background", true, true, true),
    ColorSpec::new("title_bar.border", false, true, true),
    ColorSpec::new("warning.active.background", true, true, true),
    ColorSpec::new("warning.background", true, true, true),
    ColorSpec::new("warning.foreground", false, true, true),
    ColorSpec::new("warning.hover.background", true, true, true),
    ColorSpec::new("window.border", false, true, true),
];

// Actual keys deserialized by SyntaxColors in registry.rs and wasm_stub.rs.
// comment_doc is deliberately NOT comment.doc: capture lookup and serde name differ.
const SYNTAX_KEYS: &[(&str, &str)] = &[
    ("attribute", "highlight.syntax.attribute.color"),
    ("boolean", "highlight.syntax.boolean.color"),
    ("comment", "highlight.syntax.comment.color"),
    ("comment_doc", "highlight.syntax.comment_doc.color"),
    ("constant", "highlight.syntax.constant.color"),
    ("constructor", "highlight.syntax.constructor.color"),
    ("embedded", "highlight.syntax.embedded.color"),
    ("emphasis", "highlight.syntax.emphasis.color"),
    ("emphasis.strong", "highlight.syntax.emphasis.strong.color"),
    ("enum", "highlight.syntax.enum.color"),
    ("function", "highlight.syntax.function.color"),
    ("hint", "highlight.syntax.hint.color"),
    ("keyword", "highlight.syntax.keyword.color"),
    ("label", "highlight.syntax.label.color"),
    ("link_text", "highlight.syntax.link_text.color"),
    ("link_uri", "highlight.syntax.link_uri.color"),
    ("number", "highlight.syntax.number.color"),
    ("operator", "highlight.syntax.operator.color"),
    ("predictive", "highlight.syntax.predictive.color"),
    ("preproc", "highlight.syntax.preproc.color"),
    ("primary", "highlight.syntax.primary.color"),
    ("property", "highlight.syntax.property.color"),
    ("punctuation", "highlight.syntax.punctuation.color"),
    (
        "punctuation.bracket",
        "highlight.syntax.punctuation.bracket.color",
    ),
    (
        "punctuation.delimiter",
        "highlight.syntax.punctuation.delimiter.color",
    ),
    (
        "punctuation.list_marker",
        "highlight.syntax.punctuation.list_marker.color",
    ),
    (
        "punctuation.special",
        "highlight.syntax.punctuation.special.color",
    ),
    ("string", "highlight.syntax.string.color"),
    ("string.escape", "highlight.syntax.string.escape.color"),
    ("string.regex", "highlight.syntax.string.regex.color"),
    ("string.special", "highlight.syntax.string.special.color"),
    (
        "string.special.symbol",
        "highlight.syntax.string.special.symbol.color",
    ),
    ("tag", "highlight.syntax.tag.color"),
    ("tag.doctype", "highlight.syntax.tag.doctype.color"),
    ("text.code.span", "highlight.syntax.text.code.span.color"),
    ("text.literal", "highlight.syntax.text.literal.color"),
    ("title", "highlight.syntax.title.color"),
    ("type", "highlight.syntax.type.color"),
    ("variable", "highlight.syntax.variable.color"),
    (
        "variable.special",
        "highlight.syntax.variable.special.color",
    ),
    ("variant", "highlight.syntax.variant.color"),
];

// Actual native/tree-sitter HighlightThemeStyle and flattened StatusColors serde names; second column
// records whether the same name is in the pinned generated schema.
const HIGHLIGHT_KEYS: &[(&str, bool)] = &[
    ("created", false),
    ("deleted", false),
    ("editor.active_line.background", true),
    ("editor.active_line_number", true),
    ("editor.background", true),
    ("editor.foreground", true),
    ("editor.gutter.background", false),
    ("editor.invisible", false),
    ("editor.line_number", true),
    ("error", true),
    ("error.background", true),
    ("error.border", true),
    ("hint", true),
    ("hint.background", true),
    ("hint.border", true),
    ("info", true),
    ("info.background", true),
    ("info.border", true),
    ("modified", false),
    ("success", true),
    ("success.background", true),
    ("success.border", true),
    ("warning", true),
    ("warning.background", true),
    ("warning.border", true),
];

const EDITOR_BG: &str = "highlight.editor.background";
const ACTIVE_BG: &str = "highlight.editor.active_line.background";

#[derive(Deserialize)]
struct AdvancedInput {
    name: String,
    themes: Vec<AdvancedVariant>,
}

#[derive(Deserialize)]
struct AdvancedVariant {
    name: String,
    #[serde(default = "super::default_theme_mode")]
    mode: Mode,
    #[serde(default = "empty_color_object")]
    colors: UniqueValue,
    #[serde(default)]
    highlight: Option<UniqueValue>,
}

fn empty_color_object() -> UniqueValue {
    UniqueValue(Value::Object(Map::new()))
}

pub(super) struct RawVariant {
    pub(super) colors: Value,
    pub(super) highlight: Option<Value>,
}

/// Preserve the original parser in ordinary mode. Advanced mode keeps unknown
/// raw values so an ignored runtime key does not turn into an unrelated type
/// error in the checker, and it can issue an exact pointer for known bad types.
pub(super) fn parse_input(json: &str) -> Result<(ThemeSet, Vec<RawVariant>), serde_json::Error> {
    let input: AdvancedInput = serde_json::from_str(json)?;
    let mut themes = Vec::with_capacity(input.themes.len());
    let mut raw = Vec::with_capacity(input.themes.len());
    for variant in input.themes {
        let colors = variant
            .colors
            .0
            .as_object()
            .into_iter()
            .flatten()
            .filter_map(|(key, value)| match value {
                Value::String(value) => Some((key.clone(), Some(value.clone()))),
                Value::Null => Some((key.clone(), None)),
                _ => None,
            })
            .collect();
        themes.push(Theme {
            name: variant.name,
            mode: variant.mode,
            colors,
        });
        raw.push(RawVariant {
            colors: variant.colors.0,
            highlight: variant.highlight.map(|value| value.0),
        });
    }
    Ok((
        ThemeSet {
            name: input.name,
            themes,
        },
        raw,
    ))
}

// serde_json::Value silently overwrites duplicate keys. In opt-in modes detect
// duplicates within colors and highlight, including nested styles, rather than audit a value
// the user may not have intended. The original non-opt-in parser remains unchanged.
pub(super) struct UniqueValue(pub(super) Value);

impl<'de> Deserialize<'de> for UniqueValue {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Unique;
        impl<'de> de::Visitor<'de> for Unique {
            type Value = UniqueValue;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a JSON value with unique object keys")
            }
            fn visit_bool<E: de::Error>(self, value: bool) -> Result<Self::Value, E> {
                Ok(UniqueValue(Value::Bool(value)))
            }
            fn visit_i64<E: de::Error>(self, value: i64) -> Result<Self::Value, E> {
                Ok(UniqueValue(Value::Number(value.into())))
            }
            fn visit_u64<E: de::Error>(self, value: u64) -> Result<Self::Value, E> {
                Ok(UniqueValue(Value::Number(value.into())))
            }
            fn visit_f64<E: de::Error>(self, value: f64) -> Result<Self::Value, E> {
                Number::from_f64(value)
                    .map(|n| UniqueValue(Value::Number(n)))
                    .ok_or_else(|| E::custom("non-finite JSON number"))
            }
            fn visit_str<E: de::Error>(self, value: &str) -> Result<Self::Value, E> {
                Ok(UniqueValue(Value::String(value.to_owned())))
            }
            fn visit_unit<E: de::Error>(self) -> Result<Self::Value, E> {
                Ok(UniqueValue(Value::Null))
            }
            fn visit_seq<A: de::SeqAccess<'de>>(
                self,
                mut access: A,
            ) -> Result<Self::Value, A::Error> {
                let mut result = Vec::new();
                while let Some(value) = access.next_element::<UniqueValue>()? {
                    result.push(value.0);
                }
                Ok(UniqueValue(Value::Array(result)))
            }
            fn visit_map<A: de::MapAccess<'de>>(
                self,
                mut access: A,
            ) -> Result<Self::Value, A::Error> {
                use de::Error as _;
                let mut result = Map::new();
                while let Some((key, value)) = access.next_entry::<String, UniqueValue>()? {
                    if result.insert(key.clone(), value.0).is_some() {
                        return Err(A::Error::custom(format!(
                            "duplicate theme JSON object key: {key}"
                        )));
                    }
                }
                Ok(UniqueValue(Value::Object(result)))
            }
        }
        deserializer.deserialize_any(Unique)
    }
}

fn child_path(parent: &str, key: &str) -> String {
    format!("{parent}/{}", key.replace('~', "~0").replace('/', "~1"))
}

fn diagnostic(
    code: &'static str,
    severity: Severity,
    path: String,
    message: impl Into<String>,
    suggestion: Option<&'static str>,
) -> Diagnostic {
    Diagnostic {
        code,
        severity,
        path,
        message: message.into(),
        suggestion,
    }
}

// Compatibility syntax validation only; this deliberately never renders or
// computes contrast for gradients. The pinned grammar allows two color stops,
// optionally an angle/direction and a percentage position on each stop.
fn gradient_notes(value: &str) -> Option<Vec<String>> {
    let value = value.trim();
    let prefix = "linear-gradient(";
    if !value.to_ascii_lowercase().starts_with(prefix) || !value.ends_with(')') {
        return None;
    }
    let inner = &value[prefix.len()..value.len() - 1];
    let parts: Vec<_> = inner.split(',').map(str::trim).collect();
    let stops = match parts.as_slice() {
        [a, b] => [*a, *b],
        [angle, a, b] if valid_angle(angle) => [*a, *b],
        _ => return None,
    };
    let mut notes = Vec::new();
    for (index, stop) in stops.into_iter().enumerate() {
        let mut words: Vec<_> = stop.split_whitespace().collect();
        if let Some(pos) = words.last().and_then(|last| last.strip_suffix('%')) {
            if !pos.parse::<f32>().is_ok_and(f32::is_finite) {
                return None;
            }
            words.pop();
        }
        let (_, note) = parse_color_with_note(&words.join(" ")).ok()?;
        if let Some(note) = note {
            notes.push(format!("gradient stop {}: {note}", index + 1));
        }
    }
    Some(notes)
}

fn valid_angle(angle: &str) -> bool {
    let angle = angle.to_ascii_lowercase();
    if let Some(degrees) = angle.strip_suffix("deg") {
        return degrees.trim().parse::<f32>().is_ok_and(f32::is_finite);
    }
    let Some(direction) = angle.strip_prefix("to ") else {
        return false;
    };
    let directions: BTreeSet<_> = direction.split_whitespace().collect();
    !directions.is_empty()
        && directions.len() <= 2
        && directions
            .iter()
            .all(|d| matches!(*d, "top" | "right" | "bottom" | "left"))
        && !(directions.contains("top") && directions.contains("bottom"))
        && !(directions.contains("left") && directions.contains("right"))
}

fn lint_colors(raw: &Value, root: &str, compatibility: bool, findings: &mut Vec<Diagnostic>) {
    let parent = child_path(root, "colors");
    let Some(colors) = raw.as_object() else {
        findings.push(diagnostic(
            "invalid_colors",
            Severity::Error,
            parent,
            "The colors field must be an object.",
            None,
        ));
        return;
    };
    for (key, value) in colors {
        let path = child_path(&parent, key);
        let Some(spec) = COLOR_SPECS.iter().find(|s| s.key == key) else {
            if !compatibility {
                continue;
            }
            let schema_only = key == "accordion.hover.background";
            findings.push(diagnostic(
                if schema_only { "schema_only_key" } else { "unknown_color_key" },
                Severity::Warning, path,
                if schema_only {
                    "The pinned JSON schema lists this key, but GPUI Kit 1.1.0 does not deserialize it."
                } else {
                    "GPUI Kit 1.1.0 does not deserialize this color key; it is ignored."
                }, None));
            continue;
        };
        if !value.is_null() && !value.is_string() {
            findings.push(diagnostic("invalid_component_color_type", Severity::Error, path,
                "Known GPUI Kit color keys accept strings or null. This type can make the runtime reject the theme.", None));
            continue;
        }
        if !compatibility {
            continue;
        }
        if !spec.in_schema {
            findings.push(diagnostic("runtime_key_missing_from_schema", Severity::Info, path.clone(),
                "GPUI Kit 1.1.0 accepts this key; the pinned generated JSON schema has not caught up.", None));
        }
        if !spec.applied && !value.is_null() {
            findings.push(diagnostic("runtime_key_not_applied", Severity::Warning, path.clone(),
                "The pinned ThemeConfigColors deserializes this key but ThemeColor::apply_config does not apply it.", None));
        }
        let Some(value) = value.as_str() else {
            continue;
        }; // null is a legal fallback
        match parse_color_with_note(value) {
            Ok((_, Some(note))) => findings.push(diagnostic(
                "palette_resolution",
                Severity::Warning,
                path,
                note,
                None,
            )),
            Ok(_) => {}
            Err(note) => {
                let gradient = if spec.gradient {
                    gradient_notes(value)
                } else {
                    None
                };
                if let Some(notes) = gradient {
                    for note in notes {
                        findings.push(diagnostic(
                            "palette_resolution",
                            Severity::Warning,
                            path.clone(),
                            note,
                            None,
                        ));
                    }
                    continue;
                }
                findings.push(diagnostic(
                    "invalid_component_color",
                    Severity::Error,
                    path,
                    if value.trim_start().to_ascii_lowercase().starts_with("linear-gradient(") {
                        if spec.gradient {
                            "Malformed or unsupported two-stop gradient for the pinned GPUI Kit parser (runtime falls back).".into()
                        } else {
                            "This token accepts a solid color only, not a gradient (runtime falls back).".into()
                        }
                    } else { format!("Invalid value for the pinned GPUI Kit parser (runtime falls back): {note}") },
                    None,
                ));
            }
        }
    }
}

// Highlight fields use GPUI's Hsla serde implementation, which deserializes
// through Rgba, not GPUI Kit's named palette or gradient parser.
fn highlight_color(value: &Value) -> Option<Color> {
    value.as_str().and_then(|raw| Color::parse_hex(raw.trim()))
}

fn validate_hex(value: &Value, path: String, findings: &mut Vec<Diagnostic>) {
    if !value.is_null() && highlight_color(value).is_none() {
        findings.push(diagnostic("invalid_highlight_color", Severity::Error, path,
            "Highlight colors use GPUI 0.3.0 hex RGBA strings (#RGB, #RGBA, #RRGGBB, #RRGGBBAA), not palette names or gradients.", None));
    }
}

fn lint_highlight(highlight: Option<&Value>, root: &str, findings: &mut Vec<Diagnostic>) {
    let Some(highlight) = highlight else {
        return;
    };
    let path = child_path(root, "highlight");
    let Some(h) = highlight.as_object() else {
        findings.push(diagnostic(
            "invalid_highlight",
            Severity::Error,
            path,
            "A non-null highlight must be an object.",
            None,
        ));
        return;
    };
    for (key, value) in h {
        if key == "syntax" {
            continue;
        }
        let p = child_path(&path, key);
        if let Some((_, in_schema)) = HIGHLIGHT_KEYS.iter().find(|(k, _)| k == key) {
            if !in_schema {
                findings.push(diagnostic("runtime_key_missing_from_schema", Severity::Info, p.clone(),
                    "The runtime accepts this highlight key although the pinned generated schema omits it.", None));
            }
            if !key.starts_with("editor.") && !value.is_null() {
                findings.push(diagnostic("feature_dependent_highlight_key", Severity::Info, p.clone(),
                    "The native/tree-sitter StatusColors accepts this key; the pinned no-tree-sitter stub has no status color fields.", None));
            }
            validate_hex(value, p, findings);
        } else {
            findings.push(diagnostic("unknown_highlight_key", Severity::Warning, p,
                "This highlight key is not deserialized by the pinned GPUI Kit. Imported Zed-only keys may be intentional.", None));
        }
    }
    let syntax_path = child_path(&path, "syntax");
    let Some(syntax) = h.get("syntax").and_then(Value::as_object) else {
        findings.push(diagnostic(
            "invalid_syntax",
            Severity::Error,
            syntax_path,
            "An explicit highlight object must include a syntax object, even if empty.",
            None,
        ));
        return;
    };
    for (key, raw) in syntax {
        let p = child_path(&syntax_path, key);
        if key == "comment.doc" {
            let message = if syntax.contains_key("comment_doc") {
                "GPUI Kit 1.1.0 ignores comment.doc in JSON; it reads the already-declared comment_doc to resolve that capture. Review the two values; do not blindly rename."
            } else {
                "GPUI Kit 1.1.0 ignores comment.doc in JSON; comment_doc is the serde field used for the comment.doc capture."
            };
            findings.push(diagnostic(
                "syntax_comment_doc",
                Severity::Warning,
                p,
                message,
                Some("comment_doc"),
            ));
            continue;
        }
        if !SYNTAX_KEYS.iter().any(|(known, _)| known == key) {
            findings.push(diagnostic("unknown_syntax_key", Severity::Warning, p,
                "This syntax declaration is ignored by the pinned GPUI Kit; a dotted capture may resolve its parent style instead. Imported Zed-only keys may be intentional.", None));
            continue;
        }
        if key == "text.code.span" {
            findings.push(diagnostic(
                "runtime_key_missing_from_schema",
                Severity::Info,
                p.clone(),
                "The runtime accepts text.code.span although the pinned generated schema omits it.",
                None,
            ));
        }
        if raw.is_null() {
            continue;
        } // Option<ThemeStyle>
        let Some(style) = raw.as_object() else {
            findings.push(diagnostic(
                "invalid_syntax_style",
                Severity::Error,
                p,
                "A non-null syntax style must be an object.",
                None,
            ));
            continue;
        };
        for (field, value) in style {
            let field_path = child_path(&p, field);
            match field.as_str() {
                "color" => validate_hex(value, field_path, findings),
                "font_style" if !value.is_null() && !matches!(value.as_str(), Some("normal"|"italic"|"underline")) =>
                    findings.push(diagnostic("invalid_syntax_font_style", Severity::Error, field_path,
                        "Expected normal, italic, underline or null.", None)),
                "font_weight" if !value.is_null() && !value.as_u64().is_some_and(|w| (100..=900).contains(&w) && w % 100 == 0) =>
                    findings.push(diagnostic("invalid_syntax_font_weight", Severity::Error, field_path,
                        "Expected an integer font weight 100 through 900 in increments of 100, or null.", None)),
                "font_style" | "font_weight" => {}
                _ => findings.push(diagnostic("unknown_syntax_style_key", Severity::Warning, field_path,
                    "The pinned GPUI Kit ThemeStyle ignores this field.", None)),
            }
        }
    }
}

struct CandidateColor<'a> {
    key: &'static str,
    value: Option<&'a str>,
    color: Option<Color>,
}
fn editor_candidate(
    foreground: CandidateColor<'_>,
    background: CandidateColor<'_>,
    kind: AdvancedKind,
    notes: Vec<String>,
) -> AdvancedCheck {
    let mut notes = notes;
    let ratio = match (foreground.color, background.color) {
        (Some(fg), Some(bg)) if bg.alpha == 1. => {
            if fg.alpha < 1. {
                notes.push(
                    "sRGB estimate: foreground composited over declared editor surface".into(),
                );
            }
            Some(fg.over(bg).contrast(bg))
        }
        (None, _) => {
            notes.push("foreground not resolved from a valid explicitly declared color; inherited styles are not audited".into());
            None
        }
        (_, _) => {
            notes.push("editor surface not resolved from explicit opaque background; runtime fallback/backdrop not audited".into());
            None
        }
    };
    let status = match ratio {
        Some(ratio) if ratio >= 4.5 => Status::Pass,
        Some(_) => Status::Fail,
        None => Status::NotEvaluated,
    };
    AdvancedCheck {
        foreground: foreground.key,
        background: background.key,
        foreground_value: foreground.value.map(str::to_owned),
        background_value: background.value.map(str::to_owned),
        minimum: 4.5,
        kind,
        status,
        ratio,
        note: (!notes.is_empty()).then(|| notes.join("; ")),
    }
}

fn editor_checks(
    theme: &Theme,
    highlight: Option<&Value>,
    invalid_highlight: bool,
) -> Vec<AdvancedCheck> {
    let ordinary_value = highlight
        .and_then(|h| h.get("editor.background"))
        .and_then(Value::as_str);
    let active_value = highlight
        .and_then(|h| h.get("editor.active_line.background"))
        .and_then(Value::as_str);
    let ordinary = (!invalid_highlight)
        .then(|| {
            highlight
                .and_then(|h| h.get("editor.background"))
                .and_then(highlight_color)
                .filter(|c| c.alpha == 1.)
        })
        .flatten();
    let active_color = highlight
        .and_then(|h| h.get("editor.active_line.background"))
        .and_then(highlight_color);
    let active = ordinary
        .zip(active_color)
        .map(|(bg, active)| active.over(bg));

    let mut checks = Vec::new();
    let mut add =
        |key: &'static str, raw: Option<&str>, color: Option<Color>, note: Option<String>| {
            let mut base_notes =
                vec!["selected semantic/editor candidate, not a rendered WCAG verdict".into()];
            base_notes.extend(note);
            if invalid_highlight {
                base_notes.push("known fields are malformed; runtime may reject the theme".into());
            }
            checks.push(editor_candidate(
                CandidateColor {
                    key,
                    value: raw,
                    color,
                },
                CandidateColor {
                    key: EDITOR_BG,
                    value: ordinary_value,
                    color: ordinary,
                },
                AdvancedKind::EditorText,
                base_notes.clone(),
            ));
            if active_color.is_some_and(|c| c.alpha < 1.) && active.is_some() {
                base_notes.push(
                    "sRGB estimate: active-line fill composited over explicit editor background"
                        .into(),
                );
            }
            if active_color.is_none() {
                base_notes.push(
                    "active-line color is missing or invalid; no active-line state inferred".into(),
                );
            }
            checks.push(editor_candidate(
                CandidateColor {
                    key,
                    value: raw,
                    color,
                },
                CandidateColor {
                    key: ACTIVE_BG,
                    value: active_value,
                    color: active,
                },
                AdvancedKind::EditorActiveLine,
                base_notes,
            ));
        };

    // Input::render passes cx.theme().foreground to InputEditorStyle; a JSON
    // declaration of editor.foreground is not evidence of that component using it.
    let body = theme.colors.get("foreground").and_then(Option::as_deref);
    let body_color = body.and_then(|raw| parse_color_with_note(raw).ok());
    add(
        "colors.foreground",
        body,
        body_color.as_ref().map(|(color, _)| *color),
        body_color.and_then(|(_, note)| note),
    );
    if let Some(syntax) = highlight
        .and_then(|h| h.get("syntax"))
        .and_then(Value::as_object)
    {
        for &(key, full_path) in SYNTAX_KEYS {
            // An undeclared capture has no explicit style to audit; if a prior
            // baseline did include it, removal is detected by the pair key.
            let Some(style) = syntax.get(key) else {
                continue;
            };
            let color = style.get("color");
            let note = (key == "comment_doc")
                .then(|| "GPUI Kit JSON comment_doc supplies the comment.doc capture".into());
            add(
                full_path,
                color.and_then(Value::as_str),
                color.and_then(highlight_color),
                note,
            );
        }
    }
    checks
}

pub(super) fn inspect(
    theme: &Theme,
    raw: &RawVariant,
    index: usize,
    options: AdvancedOptions,
) -> (Vec<AdvancedCheck>, Vec<Diagnostic>) {
    let root = format!("/themes/{index}");
    let highlight = raw.highlight.as_ref();
    let mut findings = Vec::new();
    lint_colors(&raw.colors, &root, options.compatibility, &mut findings);
    let invalid_colors = findings
        .iter()
        .any(|d| matches!(d.code, "invalid_component_color_type" | "invalid_colors"));
    let mut highlight_findings = Vec::new();
    // Known malformed highlight values may make Kit reject a file, so editor
    // mode alone also exposes these errors. Warnings/info require compatibility.
    lint_highlight(highlight, &root, &mut highlight_findings);
    let invalid_highlight = highlight_findings
        .iter()
        .any(|d| d.severity == Severity::Error);
    let checks = if options.editor {
        editor_checks(theme, highlight, invalid_highlight || invalid_colors)
    } else {
        Vec::new()
    };
    if options.compatibility {
        findings.extend(highlight_findings);
    } else {
        findings.extend(
            highlight_findings
                .into_iter()
                .filter(|d| d.severity == Severity::Error),
        );
    }
    findings.sort_by(|a, b| a.path.cmp(&b.path).then(a.code.cmp(b.code)));
    (checks, findings)
}

#[cfg(test)]
mod gradient_grammar_tests {
    use super::gradient_notes;

    #[test]
    fn pinned_two_stop_gradient_grammar_accepts_only_supported_finite_values() {
        for gradient in [
            "linear-gradient(black, white)",
            "linear-gradient(-45deg, black -10%, white 110%)",
            "LINEAR-GRADIENT(to left bottom, #0f0 0%, #0008 90%)",
            "linear-gradient(360deg, neutral-500/50, #fff)",
        ] {
            assert_eq!(gradient_notes(gradient), Some(vec![]), "{gradient}");
        }
        for invalid in [
            "linear-gradient(black)",
            "linear-gradient(black, white, red)",
            "linear-gradient(NaNdeg, black, white)",
            "linear-gradient(1e99deg, black, white)",
            "linear-gradient(0.5turn, black, white)",
            "linear-gradient(to left right, black, white)",
            "linear-gradient(black NaN%, white)",
            "linear-gradient(black, white inf%)",
            "linear-gradient(black, rgb(0,0,0))",
            "linear-gradient(black, unknown-500)",
            "linear-gradient(black, white/101)",
        ] {
            assert!(gradient_notes(invalid).is_none(), "{invalid}");
        }
        let notes = gradient_notes("linear-gradient(red-999, white-800)").unwrap();
        assert_eq!(notes.len(), 2);
        assert!(notes[0].contains("stop 1") && notes[1].contains("stop 2"));
    }
}
