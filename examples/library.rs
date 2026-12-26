use gpui_theme_check::{Options, audit_json};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let report = audit_json(include_str!("readable.json"), Options::default())?;
    println!(
        "{}: {} evaluated, {} failed",
        report.theme_set,
        report.themes[0].evaluated(),
        report.themes[0].failures()
    );
    assert_eq!(report.themes[0].evaluated(), 1);
    assert_eq!(report.themes[0].failures(), 0);
    Ok(())
}
