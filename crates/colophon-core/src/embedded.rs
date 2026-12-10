use rust_embed::RustEmbed;

/// Embedded fallback copy of the built-in `default` theme (`themes/default`).
/// Disk files under `state.theme_dir/default/` always take precedence when present.
#[derive(RustEmbed)]
#[folder = "../../themes/default"]
pub struct EmbeddedDefaultTheme;

/// Embedded fallback copy of global static assets (`static/`).
/// Disk files under `state.static_dir/` always take precedence when present.
#[derive(RustEmbed)]
#[folder = "../../static"]
pub struct EmbeddedGlobalStatic;

fn is_safe_relative_path(path: &str) -> bool {
    if path.is_empty() || path.starts_with('/') || path.starts_with('\\') {
        return false;
    }
    !path
        .split(['/', '\\'])
        .any(|seg| seg.is_empty() || seg == "..")
}

/// Read a template string from the embedded `default` theme (`templates/<name>`).
#[must_use]
pub fn get_default_theme_template(name: &str) -> Option<String> {
    if !is_safe_relative_path(name) {
        return None;
    }
    let key = format!("templates/{name}");
    let file = EmbeddedDefaultTheme::get(&key)?;
    String::from_utf8(file.data.into_owned()).ok()
}

/// List the embedded default theme's templates by their loader names.
#[must_use]
pub fn list_default_theme_templates() -> Vec<(String, String)> {
    EmbeddedDefaultTheme::iter()
        .filter_map(|path| {
            let rel = if path.starts_with("sections/") && path.ends_with(".html") {
                path.as_ref()
            } else {
                path.strip_prefix("templates/")?
            };
            let file = EmbeddedDefaultTheme::get(path.as_ref())?;
            let content = String::from_utf8(file.data.into_owned()).ok()?;
            Some((rel.to_string(), content))
        })
        .collect()
}

/// Read a static asset byte slice from the embedded `default` theme (`static/<path>`).
#[must_use]
pub fn get_default_theme_static(path: &str) -> Option<Vec<u8>> {
    if !is_safe_relative_path(path) {
        return None;
    }
    let key = format!("static/{path}");
    EmbeddedDefaultTheme::get(&key).map(|file| file.data.into_owned())
}

/// Read the `theme.toml` manifest string from the embedded `default` theme.
#[must_use]
pub fn get_default_theme_manifest_str() -> Option<String> {
    let file = EmbeddedDefaultTheme::get("theme.toml")?;
    String::from_utf8(file.data.into_owned()).ok()
}

/// Read a global static asset from the embedded `static/` directory.
#[must_use]
pub fn get_global_static(path: &str) -> Option<Vec<u8>> {
    if !is_safe_relative_path(path) {
        return None;
    }
    EmbeddedGlobalStatic::get(path).map(|file| file.data.into_owned())
}

#[cfg(test)]
mod tests {
    use super::{
        get_default_theme_manifest_str, get_default_theme_static, get_default_theme_template,
        get_global_static,
    };

    #[test]
    fn embedded_default_theme_contains_manifest_templates_and_static() {
        let manifest = get_default_theme_manifest_str().expect("theme.toml should be embedded");
        assert!(manifest.contains("slug = \"default\""));

        let index =
            get_default_theme_template("index.html").expect("templates/index.html should exist");
        assert!(index.contains("site_title"));

        let css = get_default_theme_static("css/theme.css")
            .expect("static/css/theme.css should be embedded");
        assert!(!css.is_empty());
    }

    #[test]
    fn embedded_global_static_contains_logo_and_rejects_traversal() {
        let logo = get_global_static("logo-icon.svg").expect("logo-icon.svg should be embedded");
        assert!(!logo.is_empty());

        assert!(get_default_theme_template("../theme.toml").is_none());
        assert!(get_default_theme_static("../../Cargo.toml").is_none());
        assert!(get_global_static("/etc/passwd").is_none());
        assert!(get_global_static("..\\secret").is_none());
    }
}
