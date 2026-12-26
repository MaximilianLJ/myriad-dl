use serde::{Deserialize, Serialize};

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Theme {
    mode: String,
    opacity: u8,
    transparent: bool,
    accent: Option<String>,
    background: Option<String>,
}

fn validate(raw: &str) -> Result<Theme, String> {
    let theme: Theme = serde_json::from_str(raw).map_err(|_| "Invalid theme JSON.")?;
    if !matches!(theme.mode.as_str(), "light" | "dark")
        || !(30..=100).contains(&theme.opacity)
        || [&theme.accent, &theme.background]
            .into_iter()
            .flatten()
            .any(|c| {
                c.len() != 7
                    || !c.starts_with('#')
                    || !c[1..].bytes().all(|b| b.is_ascii_hexdigit())
            })
    {
        return Err("Invalid theme properties.".into());
    }
    Ok(theme)
}

pub fn theme(raw: Option<String>) -> Result<Option<Theme>, String> {
    if let Some(raw) = raw {
        let theme = validate(&raw)?;
        crate::history::save_setting("theme", &raw)?;
        return Ok(Some(theme));
    }
    Ok(validate(&crate::history::setting("theme")).ok())
}

#[test]
fn validates_theme() {
    assert!(
        validate(r##"{"mode":"dark","opacity":85,"transparent":true,"accent":"#22ab90"}"##).is_ok()
    );
    assert!(
        validate(r#"{"mode":"dark","opacity":90,"transparent":true,"accent":"url(x)"}"#).is_err()
    );
    assert!(validate(r#"{"mode":"dark","opacity":90,"transparent":false,"script":"x"}"#).is_err());
}
