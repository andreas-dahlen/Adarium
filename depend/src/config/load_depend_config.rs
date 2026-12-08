use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

use crate::config::CONFIG_FILE_NAME;

#[derive(Debug, Deserialize, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "DependConfig"))]
pub struct DependConfig {
    /// Absent means `"any"`: it is read as `any` when missing, and left out
    /// when written as `any`.
    #[serde(
        default,
        rename = "specifierPolicy",
        skip_serializing_if = "SpecifierPolicy::is_any"
    )]
    pub specifier_policy: SpecifierPolicy,

    #[serde(default)]
    pub folders: Vec<NamespaceDeclaration>,

    #[serde(default)]
    pub files: Vec<NamespaceDeclaration>,

    #[serde(default)]
    pub rules: Vec<NamespaceRule>,
}

/// Which specifier forms a project accepts for resolved relative imports.
/// Rejected forms produce warnings, not rule violations.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "SpecifierPolicy"))]
#[serde(rename_all = "lowercase")]
pub enum SpecifierPolicy {
    /// Every form.
    #[default]
    Any,
    /// Exact and substituted extensions.
    Explicit,
    /// Exact extensions only.
    Source,
}

impl SpecifierPolicy {
    fn is_any(&self) -> bool {
        *self == SpecifierPolicy::Any
    }
}

#[derive(Debug, Deserialize, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "NamespacePattern"))]
pub struct NamespaceDeclaration {
    pub namespace: String,
    pub patterns: Vec<String>,
}
#[derive(Debug, Deserialize, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "NamespaceRule"))]
pub struct NamespaceRule {
    pub namespaces: Vec<String>,
    #[serde(rename = "allowImports")]
    pub allow_imports: Vec<String>,
}

pub fn load_depend_config(
    root: &Path,
) -> Result<DependConfig, Box<dyn std::error::Error + Send + Sync>> {
    let config_path = root.join(CONFIG_FILE_NAME);
    let contents = fs::read_to_string(config_path)?;
    let config: DependConfig = serde_json::from_str(&contents)?;

    Ok(config)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(json: &str) -> Result<DependConfig, serde_json::Error> {
        serde_json::from_str(json)
    }

    #[test]
    fn specifier_policy_defaults_to_any() {
        assert_eq!(parse("{}").unwrap().specifier_policy, SpecifierPolicy::Any);
    }

    #[test]
    fn parses_specifier_policies() {
        for (value, policy) in [
            ("any", SpecifierPolicy::Any),
            ("explicit", SpecifierPolicy::Explicit),
            ("source", SpecifierPolicy::Source),
        ] {
            let config = parse(&format!(r#"{{ "specifierPolicy": "{value}" }}"#)).unwrap();
            assert_eq!(config.specifier_policy, policy);
        }
    }

    #[test]
    fn rejects_unknown_specifier_policies() {
        assert!(parse(r#"{ "specifierPolicy": "strict" }"#).is_err());
    }

    #[test]
    fn serializes_only_non_default_specifier_policies() {
        let mut config = parse("{}").unwrap();
        assert!(
            !serde_json::to_string(&config)
                .unwrap()
                .contains("specifierPolicy")
        );

        config.specifier_policy = SpecifierPolicy::Source;
        assert!(
            serde_json::to_string(&config)
                .unwrap()
                .contains(r#""specifierPolicy":"source""#)
        );
    }
}
