use std::path::{Path, PathBuf};

use anyhow::{Result, bail};

pub(crate) fn has_extension(path: &Path, expected: &str) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case(expected))
}

pub(crate) fn portable_path(name: &str) -> Result<PathBuf> {
    if name.is_empty() || name.starts_with('/') || name.ends_with('/') || name.contains('\\') {
        bail!("path must be a non-empty relative path using '/' separators");
    }

    let mut path = PathBuf::new();
    for component in name.split('/') {
        validate_component(component)?;
        path.push(component);
    }
    Ok(path)
}

pub(crate) fn portable_relative_name(path: &Path) -> Result<String> {
    let mut parts = Vec::new();
    for component in path.components() {
        let std::path::Component::Normal(value) = component else {
            bail!("frame path is not a safe relative path: {}", path.display());
        };
        let value = value
            .to_str()
            .ok_or_else(|| anyhow::anyhow!("frame path is not valid UTF-8: {}", path.display()))?;
        validate_component(value)?;
        parts.push(value);
    }
    if parts.is_empty() {
        bail!("frame path is empty");
    }
    Ok(parts.join("/"))
}

pub(crate) fn validate_component(component: &str) -> Result<()> {
    if component.is_empty() || component == "." || component == ".." {
        bail!("path component must not be empty, '.' or '..'");
    }
    if component.contains(['/', '\\'])
        || component.ends_with(' ')
        || component.ends_with('.')
        || component
            .chars()
            .any(|character| character.is_control() || ":*?\"<>|".contains(character))
    {
        bail!("path component {component:?} is not portable");
    }

    let stem = component.split('.').next().unwrap_or(component);
    let upper = stem.to_ascii_uppercase();
    let reserved = matches!(upper.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || upper
            .strip_prefix("COM")
            .or_else(|| upper.strip_prefix("LPT"))
            .is_some_and(|number| {
                matches!(number, "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9")
            });
    if reserved {
        bail!("path component {component:?} is reserved on Windows");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_portable_paths_and_rejects_unsafe_components() {
        assert_eq!(
            portable_path("characters/hero idle").unwrap(),
            Path::new("characters/hero idle")
        );
        for name in [
            "",
            "/sprite",
            "../sprite",
            "a//b",
            "a\\b",
            "CON",
            "a:stream",
        ] {
            assert!(portable_path(name).is_err(), "accepted {name:?}");
        }
    }

    #[test]
    fn compares_extensions_case_insensitively() {
        assert!(has_extension(Path::new("atlas.JSON"), "json"));
        assert!(!has_extension(Path::new("atlas.webp"), "json"));
    }
}
