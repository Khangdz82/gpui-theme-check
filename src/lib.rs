//! Headless contrast checks for explicitly declared GPUI Kit theme colors.
//! A report is not a WCAG conformance claim: layout and resolved fallbacks matter.
use serde::{Deserialize, Serialize};

mod advanced;
pub use advanced::{
    AdvancedCheck, AdvancedKind, AdvancedOptions, AdvancedReport, AdvancedThemeReport, Diagnostic,
    Severity,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    fmt,
    sync::OnceLock,
};

#[derive(Debug, Clone, Copy, PartialEq)]
struct Color {
    rgb: [f64; 3],
    alpha: f64,
}

impl Color {
    fn parse_hex(value: &str) -> Option<Self> {
        let digits = value.trim_end().strip_prefix('#')?;
        if !matches!(digits.len(), 3 | 4 | 6 | 8) || !digits.bytes().all(|b| b.is_ascii_hexdigit())
        {
            return None;
        }
        let width = if digits.len() <= 4 { 1 } else { 2 };
        let channel = |i: usize| {
            let start = i * width;
            let raw = u8::from_str_radix(&digits[start..start + width], 16).ok()?;
            let byte = if width == 1 { raw * 17 } else { raw };
            Some(f64::from(byte) / 255.)
        };
        Some(Self {
            rgb: [channel(0)?, channel(1)?, channel(2)?],
            alpha: if digits.len() == width * 4 {
                channel(3)?
            } else {
                1.
            },
        })
    }

    fn from_hsl(h: f64, s: f64, l: f64) -> Self {
        let h = h.rem_euclid(360.) / 60.;
        let c = (1. - (2. * l - 1.).abs()) * s;
        let x = c * (1. - (h.rem_euclid(2.) - 1.).abs());
        let m = l - c / 2.;
        let rgb = match h as usize {
            0 => [c, x, 0.],
            1 => [x, c, 0.],
            2 => [0., c, x],
            3 => [0., x, c],
            4 => [x, 0., c],
            _ => [c, 0., x],
        };
        Self {
            rgb: rgb.map(|v| (v + m).clamp(0., 1.)),
            alpha: 1.,
        }
    }

    // The caller supplies an opaque backdrop. This is an sRGB source-over
    // estimate, not a claim about a particular GPU or a screenshot pixel.
    fn over(self, backdrop: Self) -> Self {
        debug_assert_eq!(backdrop.alpha, 1.);
        Self {
            rgb: std::array::from_fn(|i| {
                self.rgb[i] * self.alpha + backdrop.rgb[i] * (1. - self.alpha)
            }),
            alpha: 1.,
        }
    }

    fn luminance(self) -> f64 {
        debug_assert_eq!(self.alpha, 1.);
        let linear = self.rgb.map(|c| {
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        });
        linear[0] * 0.2126 + linear[1] * 0.7152 + linear[2] * 0.0722
    }

    fn contrast(self, other: Self) -> f64 {
        let (a, b) = (self.luminance(), other.luminance());
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }
}

fn palette() -> &'static BTreeMap<String, [f64; 3]> {
    static PALETTE: OnceLock<BTreeMap<String, [f64; 3]>> = OnceLock::new();
    PALETTE.get_or_init(|| {
        serde_json::from_str(include_str!("palette.json")).expect("validated embedded palette")
    })
}

fn parse_color_with_note(value: &str) -> Result<(Color, Option<String>), String> {
    if value.starts_with('#') {
        return Color::parse_hex(value)
            .map(|color| (color, None))
            .ok_or_else(|| format!("unsupported hexadecimal color {value:?}"));
    }
    if value
        .trim_start()
        .to_ascii_lowercase()
        .starts_with("linear-gradient(")
    {
        return Err("gradient requires rendered/composited sampling".into());
    }
    let (base, opacity) = match value.split_once('/') {
        Some((base, opacity)) => {
            let n = opacity
                .parse::<f32>()
                .ok()
                .filter(|v| (0. ..=100.).contains(v))
                .ok_or_else(|| format!("invalid opacity {opacity:?}"))?;
            (base, f64::from(n / 100.))
        }
        None => (value, 1.),
    };
    let (name, scale) = match base.split_once('-') {
        Some((name, scale)) => (
            name,
            Some(
                scale
                    .parse::<usize>()
                    .map_err(|_| format!("invalid palette scale {scale:?}"))?,
            ),
        ),
        None => (base, None),
    };
    let lowercase = name.to_lowercase();
    // Pinned GPUI Kit special-cases these three names before its
    // case-insensitive ColorName parser (which excludes the three variants).
    if matches!(lowercase.as_str(), "slate" | "zinc" | "stone") && name != lowercase {
        return Err(format!(
            "palette name {name:?} is case-sensitive in GPUI Kit 1.1"
        ));
    }
    let mut note = None;
    let resolved = if matches!(lowercase.as_str(), "black" | "white") {
        if let Some(scale) = scale {
            note = Some(format!(
                "GPUI Kit ignores numeric shade {scale} for {lowercase}"
            ));
        }
        lowercase
    } else {
        let requested = format!("{lowercase}-{}", scale.unwrap_or(500));
        let fallback = format!("{lowercase}-500");
        if palette().contains_key(&requested) {
            requested
        } else if palette().contains_key(&fallback) {
            note = Some(format!(
                "GPUI Kit resolves unsupported numeric shade {requested} to {fallback}"
            ));
            fallback
        } else {
            return Err(format!(
                "unknown or unsupported palette color {requested:?}"
            ));
        }
    };
    let [h, s, l] = palette()
        .get(&resolved)
        .copied()
        .ok_or_else(|| format!("unknown or unsupported palette color {resolved:?}"))?;
    let mut color = Color::from_hsl(h, s / 100., l / 100.);
    color.alpha = opacity;
    Ok((color, note))
}

#[cfg(test)]
fn parse_color(value: &str) -> Result<Color, String> {
    parse_color_with_note(value).map(|(color, _)| color)
}

// Defaults and derived colors are deliberately not invented here. A missing
// token is a coverage gap, not a failure and not a pass.
#[derive(Debug, Deserialize)]
struct ThemeSet {
    name: String,
    themes: Vec<Theme>,
}

#[derive(Debug, Deserialize)]
struct Theme {
    name: String,
    #[serde(default = "default_theme_mode")]
    mode: Mode,
    #[serde(default, deserialize_with = "unique_colors")]
    colors: BTreeMap<String, Option<String>>,
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Light,
    Dark,
}

// GPUI Kit 1.1 ThemeConfig defaults omitted fields; ThemeMode defaults to Light.
// Keep wire defaults private and keep invalid explicit values on the error path.
fn default_theme_mode() -> Mode {
    Mode::Light
}

fn unique_colors<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<BTreeMap<String, Option<String>>, D::Error> {
    use serde::de::{Error as _, MapAccess, Visitor};
    struct Unique;
    impl<'de> Visitor<'de> for Unique {
        type Value = BTreeMap<String, Option<String>>;
        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("a theme color map with unique keys")
        }
        fn visit_map<A: MapAccess<'de>>(self, mut a: A) -> Result<Self::Value, A::Error> {
            let mut result = BTreeMap::new();
            while let Some((key, value)) = a.next_entry::<String, Option<String>>()? {
                if result.insert(key.clone(), value).is_some() {
                    return Err(A::Error::custom(format!("duplicate theme color: {key}")));
                }
            }
            Ok(result)
        }
    }
    deserializer.deserialize_map(Unique)
}

#[derive(Debug, Default, Clone, Copy)]
pub struct Options {
    /// Include advisory checks for input borders and focus rings. Whether a
    /// boundary must satisfy WCAG depends on the rendered control.
    pub boundaries: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Pass,
    Fail,
    NotEvaluated,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Text,
    BoundaryCandidate,
}

#[derive(Debug, Serialize)]
pub struct Check {
    pub foreground: &'static str,
    pub background: &'static str,
    pub foreground_value: Option<String>,
    pub background_value: Option<String>,
    pub minimum: f64,
    pub kind: Kind,
    pub status: Status,
    /// Unrounded ratio; human formatting must not affect the verdict.
    pub ratio: Option<f64>,
    pub note: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct ThemeReport {
    pub name: String,
    pub mode: Mode,
    pub checks: Vec<Check>,
}

impl ThemeReport {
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

#[derive(Debug, Serialize)]
pub struct Report {
    pub theme_set: String,
    pub themes: Vec<ThemeReport>,
}

#[derive(Debug)]
pub enum AuditError {
    Json(serde_json::Error),
    EmptyThemes,
    EmptyName,
    DuplicateVariantName(String),
}

impl fmt::Display for AuditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Json(e) => write!(f, "invalid GPUI Kit theme JSON: {e}"),
            Self::EmptyThemes => f.write_str("theme set contains no variants"),
            Self::EmptyName => f.write_str("theme set or variant name is empty"),
            Self::DuplicateVariantName(name) => write!(
                f,
                "duplicate variant name {name:?} (GPUI Kit registry keeps the first)"
            ),
        }
    }
}
impl Error for AuditError {}

const TEXT_PAIRS: &[(&str, &str)] = &[
    ("foreground", "background"),
    ("accent.foreground", "accent.background"),
    ("muted.foreground", "muted.background"),
    ("muted.foreground", "background"),
    ("primary.foreground", "primary.background"),
    ("secondary.foreground", "secondary.background"),
    ("danger.foreground", "danger.background"),
    ("warning.foreground", "warning.background"),
    ("success.foreground", "success.background"),
    ("info.foreground", "info.background"),
    ("popover.foreground", "popover.background"),
    ("sidebar.foreground", "sidebar.background"),
    ("sidebar.accent.foreground", "sidebar.accent.background"),
    ("sidebar.primary.foreground", "sidebar.primary.background"),
    ("group_box.foreground", "group_box.background"),
    ("table.head.foreground", "table.head.background"),
    ("tab.active.foreground", "tab.active.background"),
];

const BOUNDARY_PAIRS: &[(&str, &str)] = &[
    ("input.border", "background"),
    ("muted.foreground", "background"),
    ("ring", "background"),
];

fn color_for(theme: &Theme, token: &str) -> Result<(Color, Option<String>), String> {
    let value = theme
        .colors
        .get(token)
        .and_then(Option::as_ref)
        .ok_or_else(|| format!("{token} is not explicitly declared (fallback not audited)"))?;
    let (color, note) = parse_color_with_note(value).map_err(|err| format!("{token}: {err}"))?;
    Ok((color, note.map(|note| format!("{token}: {note}"))))
}

fn evaluate(theme: &Theme, fg: &'static str, bg: &'static str, kind: Kind) -> Check {
    let minimum = if kind == Kind::Text { 4.5 } else { 3. };
    let evaluate = || -> Result<(f64, Option<String>, bool), String> {
        let (mut fg_color, fg_note) = color_for(theme, fg)?;
        let (mut bg_color, bg_note) = color_for(theme, bg)?;
        let mut notes = [fg_note, bg_note].into_iter().flatten().collect::<Vec<_>>();
        let mut assumed_backdrop = false;
        if bg_color.alpha < 1. {
            // A translucent root has no known opaque canvas. Do not infer one
            // using the theme mode or composite the root onto itself.
            if bg == "background" {
                return Err("translucent root background has no known backdrop".into());
            }
            let (root, root_note) = color_for(theme, "background")?;
            if root.alpha < 1. {
                return Err("translucent root background has no known backdrop".into());
            }
            notes.extend(root_note);
            bg_color = bg_color.over(root);
            assumed_backdrop = true;
        }
        let translucent_foreground = fg_color.alpha < 1.;
        if translucent_foreground {
            fg_color = fg_color.over(bg_color);
        }
        if assumed_backdrop {
            notes.push("estimate only: composited over assumed root background; actual parent surface is unknown".into());
        } else if translucent_foreground {
            notes.push("sRGB source-over estimate using the explicitly declared background".into());
        }
        let note = (!notes.is_empty()).then(|| notes.join("; "));
        Ok((fg_color.contrast(bg_color), note, assumed_backdrop))
    };
    let (status, ratio, note) = match evaluate() {
        Ok((ratio, note, true)) => (Status::NotEvaluated, Some(ratio), note),
        Ok((ratio, note, false)) => (
            if ratio >= minimum {
                Status::Pass
            } else {
                Status::Fail
            },
            Some(ratio),
            note,
        ),
        Err(note) => (Status::NotEvaluated, None, Some(note)),
    };
    Check {
        foreground: fg,
        background: bg,
        foreground_value: theme.colors.get(fg).cloned().flatten(),
        background_value: theme.colors.get(bg).cloned().flatten(),
        minimum,
        kind,
        status,
        ratio,
        note,
    }
}

fn validate_theme_set(input: &ThemeSet) -> Result<(), AuditError> {
    if input.themes.is_empty() {
        return Err(AuditError::EmptyThemes);
    }
    if input.name.trim().is_empty() || input.themes.iter().any(|t| t.name.trim().is_empty()) {
        return Err(AuditError::EmptyName);
    }
    let mut names = BTreeSet::new();
    for theme in &input.themes {
        if !names.insert(theme.name.as_str()) {
            return Err(AuditError::DuplicateVariantName(theme.name.clone()));
        }
    }
    Ok(())
}

fn component_checks(theme: &Theme, options: Options) -> Vec<Check> {
    let mut checks = TEXT_PAIRS
        .iter()
        .map(|&(fg, bg)| evaluate(theme, fg, bg, Kind::Text))
        .collect::<Vec<_>>();
    if options.boundaries {
        checks.extend(
            BOUNDARY_PAIRS
                .iter()
                .map(|&(fg, bg)| evaluate(theme, fg, bg, Kind::BoundaryCandidate)),
        );
    }
    checks
}

/// Check the explicitly declared semantic pairs in a GPUI Kit JSON theme set.
/// This does not expand derived/default theme values or certify an entire UI.
/// The original 0.1.0 public types and signature are preserved.
pub fn audit_json(json: &str, options: Options) -> Result<Report, AuditError> {
    let input: ThemeSet = serde_json::from_str(json).map_err(AuditError::Json)?;
    validate_theme_set(&input)?;
    let themes = input
        .themes
        .into_iter()
        .map(|theme| {
            let checks = component_checks(&theme, options);
            ThemeReport {
                name: theme.name,
                mode: theme.mode,
                checks,
            }
        })
        .collect();
    Ok(Report {
        theme_set: input.name,
        themes,
    })
}

/// Audit explicitly declared semantic colors plus optional editor and compatibility checks.
/// Returns a separate AdvancedReport; the original Report and Kind are unchanged.
/// The advanced modes are pinned to GPUI Kit 1.1.0; they do not certify rendered accessibility.
///
/// # Example
///
/// ```
/// use gpui_theme_check::{audit_json_with_options, AdvancedOptions, AdvancedKind, Options, Status};
/// let json = r##"{
///   "name": "Example",
///   "themes": [{ "name": "Light", "mode": "light",
///     "colors": { "foreground": "black", "background": "white" },
///     "highlight": { "editor.background": "#fff", "editor.active_line.background": "#f5f5f5",
///       "syntax": { "link_uri": { "color": "#6a7293" } } } }]
/// }"##;
/// let report = audit_json_with_options(json, Options::default(),
///     AdvancedOptions { editor: true, compatibility: true })?;
/// let checks = &report.themes[0].checks;
/// assert!(checks.iter().any(|c| c.foreground == "highlight.syntax.link_uri.color"
///     && c.kind == AdvancedKind::EditorText && c.status == Status::Pass));
/// assert!(checks.iter().any(|c| c.foreground == "highlight.syntax.link_uri.color"
///     && c.kind == AdvancedKind::EditorActiveLine && c.status == Status::Fail));
/// # Ok::<(), gpui_theme_check::AuditError>(())
/// ```
pub fn audit_json_with_options(
    json: &str,
    options: Options,
    advanced_options: AdvancedOptions,
) -> Result<AdvancedReport, AuditError> {
    let (input, raw) = if advanced_options.editor || advanced_options.compatibility {
        let (input, raw) = advanced::parse_input(json).map_err(AuditError::Json)?;
        (input, Some(raw))
    } else {
        (
            serde_json::from_str::<ThemeSet>(json).map_err(AuditError::Json)?,
            None,
        )
    };
    validate_theme_set(&input)?;
    let themes = input
        .themes
        .into_iter()
        .enumerate()
        .map(|(index, theme)| {
            let mut checks = component_checks(&theme, options)
                .into_iter()
                .map(AdvancedCheck::from)
                .collect::<Vec<_>>();
            let diagnostics = if let Some(ref raw) = raw {
                let (extra_checks, findings) =
                    advanced::inspect(&theme, &raw[index], index, advanced_options);
                checks.extend(extra_checks);
                findings
            } else {
                Vec::new()
            };
            AdvancedThemeReport {
                name: theme.name,
                mode: theme.mode,
                checks,
                diagnostics,
            }
        })
        .collect();
    Ok(AdvancedReport {
        theme_set: input.name,
        themes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn check(fg: &str, bg: &str) -> f64 {
        parse_color(fg).unwrap().contrast(parse_color(bg).unwrap())
    }
    #[test]
    fn wcag_reference_and_issue_colors() {
        assert_eq!(check("#000000", "#ffffff"), 21.);
        assert_eq!(check("white", "#ffffff"), 1.);
        assert!((check("neutral-200", "white") - 1.26).abs() < 0.015);
        assert!((check("#2f2f2f", "neutral-950") - 1.48).abs() < 0.015);
        assert!((check("neutral-500", "white") - 4.74).abs() < 0.015);
        assert_eq!(parse_color("neutral-500/50").unwrap().alpha, 0.5);
        assert_eq!(
            parse_color("neutral-999").unwrap(),
            parse_color("neutral-500").unwrap()
        );
        assert!(parse_color("white/NaN").is_err());
        assert!(parse_color("#ff😀00").is_err());
    }
    fn json(colors: &str) -> String {
        format!(r#"{{"name":"set","themes":[{{"name":"test","mode":"light","colors":{colors}}}]}}"#)
    }
    #[test]
    fn alpha_and_unknown_canvas() {
        let alpha = audit_json(
            &json(r##"{"foreground":"#00000080","background":"#ffffff"}"##),
            Options::default(),
        )
        .unwrap();
        let c = &alpha.themes[0].checks[0];
        assert_eq!(c.status, Status::Fail);
        assert!((c.ratio.unwrap() - 4.0).abs() < 0.1);
        assert!(c.note.is_some());
        let unknown = audit_json(
            &json(r##"{"foreground":"#ffffff","background":"#00000080"}"##),
            Options::default(),
        )
        .unwrap();
        assert_eq!(unknown.themes[0].checks[0].status, Status::NotEvaluated);
    }
    #[test]
    fn unresolved_does_not_pass_and_duplicate_is_error() {
        let partial = audit_json(
            &json(r##"{"foreground":"linear-gradient(white, black)","background":"white"}"##),
            Options::default(),
        )
        .unwrap();
        assert_eq!(partial.themes[0].evaluated(), 0);
        assert!(
            audit_json(
                &json(r#"{"foreground":"white","foreground":"black"}"#),
                Options::default()
            )
            .is_err()
        );
        let empty = audit_json(r#"{"name":"empty","themes":[]}"#, Options::default());
        assert!(matches!(empty, Err(AuditError::EmptyThemes)));
    }
    #[test]
    fn optional_boundary_checks_and_text_threshold() {
        let theme =
            json(r##"{"foreground":"#777777","background":"white","input.border":"neutral-200"}"##);
        let text = audit_json(&theme, Options::default()).unwrap();
        assert_eq!(text.themes[0].checks[0].status, Status::Fail);
        assert!(text.themes[0].checks[0].ratio.unwrap() < 4.5);
        let report = audit_json(&theme, Options { boundaries: true }).unwrap();
        let check = report.themes[0]
            .checks
            .iter()
            .find(|c| c.foreground == "input.border")
            .unwrap();
        assert_eq!(check.status, Status::Fail);
        assert_eq!(check.minimum, 3.);
        assert_eq!(check.kind, Kind::BoundaryCandidate);
    }

    #[test]
    fn unknown_translucent_surface_is_only_an_estimate() {
        let report = audit_json(
        &json(r##"{"foreground":"black","background":"white","accent.foreground":"white","accent.background":"#00000080"}"##),
        Options::default()
    ).unwrap();
        let check = report.themes[0]
            .checks
            .iter()
            .find(|c| c.foreground == "accent.foreground")
            .unwrap();
        assert_eq!(check.status, Status::NotEvaluated);
        assert!(check.ratio.is_some());
        assert!(check.note.as_ref().unwrap().contains("assumed root"));
    }

    #[test]
    fn pinned_renderer_white_black_ignore_numeric_scale() {
        assert_eq!(
            parse_color("white-800").unwrap(),
            parse_color("white").unwrap()
        );
        assert_eq!(
            parse_color("BLACK-100").unwrap(),
            parse_color("black").unwrap()
        );
        assert!(parse_color("white-bad").is_err());
    }
    #[test]
    fn pinned_renderer_numeric_scale_falls_back() {
        assert_eq!(
            parse_color("neutral-999").unwrap(),
            parse_color("neutral-500").unwrap()
        );
        assert!(parse_color("red-").is_err());
    }
    #[test]
    fn pinned_renderer_palette_case_rules() {
        assert_eq!(
            parse_color("NeUtRaL-500").unwrap(),
            parse_color("neutral-500").unwrap()
        );
        for invalid in ["SLATE-900", "Zinc-500", "Stone"] {
            assert!(
                parse_color(invalid).is_err(),
                "should not resolve {invalid}"
            );
        }
        assert!(parse_color("slate-900").is_ok());
        assert!(parse_color("zinc-500").is_ok());
        assert!(parse_color("stone").is_ok());
    }
    #[test]
    fn pinned_renderer_hex_shorthand() {
        assert_eq!(
            parse_color("#a4f").unwrap(),
            parse_color("#aa44ff").unwrap()
        );
        assert_eq!(
            parse_color("#0008").unwrap(),
            parse_color("#00000088").unwrap()
        );
        assert_eq!(
            parse_color("#a4f ").unwrap(),
            parse_color("#aa44ff").unwrap()
        );
    }

    #[test]
    fn duplicate_variant_names_are_rejected() {
        let duplicated = r#"{"name":"set","themes":[{"name":"Light","mode":"light","colors":{"foreground":"black","background":"white"}},{"name":"Light","mode":"dark","colors":{"foreground":"white","background":"black"}}]}"#;
        assert!(audit_json(duplicated, Options::default()).is_err());
    }

    #[test]
    fn report_contains_raw_colors_and_pinned_palette_resolution_note() {
        let report = audit_json(
            &json(r#"{"foreground":"neutral-999","background":"white-800"}"#),
            Options::default(),
        )
        .unwrap();
        let check = &report.themes[0].checks[0];
        assert_eq!(check.status, Status::Pass);
        assert_eq!(check.foreground_value.as_deref(), Some("neutral-999"));
        assert_eq!(check.background_value.as_deref(), Some("white-800"));
        let note = check.note.as_ref().unwrap();
        assert!(note.contains("neutral-999") && note.contains("neutral-500"));
        assert!(note.contains("ignores numeric shade 800"));
        let report = audit_json(
            &json(r#"{"foreground":"SLATE-900","background":"white"}"#),
            Options::default(),
        )
        .unwrap();
        assert_eq!(report.themes[0].checks[0].status, Status::NotEvaluated);
    }
}

#[cfg(test)]
mod contrast_invariants {
    use super::*;

    #[test]
    fn opaque_contrast_is_symmetric_bounded_and_reflexive() {
        let colors = [
            "#000000",
            "#ffffff",
            "#abcdef",
            "#123456",
            "#0a0b0c",
            "#777777",
            "#ffff00",
            "#00ff00",
            "#ff0000",
            "#0000ff",
            "neutral-500",
            "stone-950",
            "sky-50",
            "blac\u{212a}",
        ]
        .map(|value| parse_color(value).unwrap());
        for &a in &colors {
            assert_eq!(a.contrast(a), 1.);
            for &b in &colors {
                let ratio = a.contrast(b);
                assert!((1.0..=21.0).contains(&ratio));
                assert_eq!(ratio, b.contrast(a));
            }
        }
        assert_eq!(Color::from_hsl(360., 1., 0.5), Color::from_hsl(0., 1., 0.5));
    }

    #[test]
    fn source_over_respects_transparent_opaque_and_partial_alpha() {
        let background = parse_color("#abcdef").unwrap();
        assert_eq!(
            parse_color("#11223300").unwrap().over(background),
            background
        );
        assert_eq!(
            parse_color("#112233ff").unwrap().over(background),
            parse_color("#112233").unwrap()
        );
        let gray = parse_color("#00000080")
            .unwrap()
            .over(parse_color("#ffffff").unwrap());
        for channel in gray.rgb {
            assert!((channel - 127. / 255.).abs() < 1e-12);
        }
        assert_eq!(gray.alpha, 1.);
        let transparent = parse_color("#abc0")
            .unwrap()
            .over(parse_color("#abcdef").unwrap());
        assert_eq!(transparent, background);
    }

    #[test]
    fn thresholds_are_decided_before_display_rounding_for_text_and_boundary() {
        // Independent WCAG calculations on white, either side of each exact
        // threshold. All four format to the same respective three-decimal target.
        for (fg, input, expected_fg, expected_input) in [
            ("#006ffb", "#0099ff", Status::Fail, Status::Fail),
            ("#00829b", "#009de9", Status::Pass, Status::Pass),
        ] {
            let json =
                serde_json::json!({"name":"set","themes":[{"name":"theme","mode":"light","colors":{
                "background":"white","foreground":fg,"input.border":input}}]})
                .to_string();
            let report = audit_json(&json, Options { boundaries: true }).unwrap();
            let checks = &report.themes[0].checks;
            assert_eq!(checks[0].status, expected_fg);
            assert_eq!(format!("{:.3}", checks[0].ratio.unwrap()), "4.500");
            let boundary = checks
                .iter()
                .find(|c| c.foreground == "input.border")
                .unwrap();
            assert_eq!(boundary.status, expected_input);
            assert_eq!(format!("{:.3}", boundary.ratio.unwrap()), "3.000");
        }
    }

    #[test]
    fn malformed_required_fields_and_duplicate_variants_reject_in_both_modes() {
        for bad in [
            "{",
            r#"{"name":"set","themes":[]}"#,
            r#"{"name":"","themes":[{"name":"Light","mode":"light","colors":{}}]}"#,
            r#"{"name":"set","themes":[{"name":"Light","mode":"invalid","colors":{}}]}"#,
            r#"{"name":"set","themes":[{"name":"Light","mode":null,"colors":{}}]}"#,
            r#"{"name":"set","themes":[{"name":"Light","mode":"light","colors":{"foreground":"white","foreground":null}}]}"#,
            r#"{"name":"set","themes":[{"name":"Light","mode":"light","colors":{}},{"name":"Light","mode":"dark","colors":{}}]}"#,
        ] {
            assert!(audit_json(bad, Options::default()).is_err());
            assert!(
                audit_json_with_options(
                    bad,
                    Options::default(),
                    AdvancedOptions {
                        editor: true,
                        compatibility: true
                    }
                )
                .is_err()
            );
        }
    }
}
