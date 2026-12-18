use std::{fmt, path::Path};

use crate::{
    config::{DependConfig, LoadError, load_depend_config},
    namespaces::{DeclarationWarning, InvalidPattern, check_declarations},
    violations::{RuleWarning, check_rules},
};

/// A project's configuration, checked, with what deserves attention in it.
/// The configuration is used exactly as written, warnings or not.
#[derive(Debug)]
pub struct ProjectConfig {
    pub config: DependConfig,
    pub warnings: Vec<ConfigWarning>,
}

/// A configuration warning, owned by the stage that found it.
#[derive(Debug, Clone)]
pub enum ConfigWarning {
    Declaration(DeclarationWarning),
    Rule(RuleWarning),
}

impl fmt::Display for ConfigWarning {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ConfigWarning::Declaration(warning) => warning.fmt(formatter),
            ConfigWarning::Rule(warning) => warning.fmt(formatter),
        }
    }
}

/// Why a project's configuration can't be used. Nothing of it is used. The
/// message never contains a path: callers name the project themselves.
#[derive(Debug)]
pub enum ConfigFailure {
    /// `depend.json` couldn't be read or parsed.
    Load(LoadError),
    /// Every pattern that isn't valid glob syntax, in declaration order,
    /// `folders` first. Never empty.
    InvalidPatterns(Vec<InvalidPattern>),
}

impl fmt::Display for ConfigFailure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ConfigFailure::Load(error) => error.fmt(formatter),
            ConfigFailure::InvalidPatterns(invalid) => {
                let plural = if invalid.len() == 1 { "" } else { "s" };
                write!(formatter, "invalid glob pattern{plural} in depend.json: ")?;
                for (index, pattern) in invalid.iter().enumerate() {
                    if index > 0 {
                        formatter.write_str("; ")?;
                    }
                    pattern.fmt(formatter)?;
                }
                Ok(())
            }
        }
    }
}

impl std::error::Error for ConfigFailure {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            ConfigFailure::Load(error) => Some(error),
            ConfigFailure::InvalidPatterns(_) => None,
        }
    }
}

/// Loads and checks the configuration of the project at `root`: the one way
/// every entry point loads `depend.json` (`docs/doc.design.md`, *Configuration
/// Validity*). The checks look only at the configuration, never at the
/// project's files. Each warning is logged once, naming the project; a
/// configuration that fails has no warnings.
pub fn load_project_config(root: &Path) -> Result<ProjectConfig, ConfigFailure> {
    let config = load_depend_config(root).map_err(ConfigFailure::Load)?;

    let declaration_warnings = check_declarations(&config.folders, &config.files)
        .map_err(ConfigFailure::InvalidPatterns)?;

    let warnings: Vec<ConfigWarning> = declaration_warnings
        .into_iter()
        .map(ConfigWarning::Declaration)
        .chain(check_rules(&config).into_iter().map(ConfigWarning::Rule))
        .collect();

    for warning in &warnings {
        log::warn!(
            "Configuration warning in the project at {}: {warning}",
            root.display()
        );
    }

    Ok(ProjectConfig { config, warnings })
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::config::CONFIG_FILE_NAME;

    fn load(json: &str) -> Result<ProjectConfig, ConfigFailure> {
        let temp = tempfile::tempdir().unwrap();
        fs::write(temp.path().join(CONFIG_FILE_NAME), json).unwrap();
        load_project_config(temp.path())
    }

    #[test]
    fn a_valid_configuration_loads_without_warnings() {
        let loaded = load(
            r#"{
                "folders": [{ "namespace": "app", "patterns": ["src/**"] }],
                "rules": [{ "namespaces": ["app"], "allowImports": ["app"] }]
            }"#,
        )
        .unwrap();

        assert_eq!(loaded.config.folders.len(), 1);
        assert!(loaded.warnings.is_empty(), "{:?}", loaded.warnings);
    }

    #[test]
    fn a_load_error_stays_typed() {
        match load(r#"{ "rule": [] }"#) {
            Err(ConfigFailure::Load(LoadError::Invalid(error))) => {
                assert_eq!(error.classify(), serde_json::error::Category::Data)
            }
            other => panic!("expected an invalid configuration, got {other:?}"),
        }
    }

    #[test]
    fn every_invalid_pattern_fails_the_configuration_together() {
        let failure = load(
            r#"{
                "folders": [{ "namespace": "app", "patterns": ["src/["] }],
                "files": [{ "namespace": "x", "patterns": ["x/{"] }],
                "rules": [{ "namespaces": ["ap"], "allowImports": [] }]
            }"#,
        )
        .unwrap_err();

        let ConfigFailure::InvalidPatterns(invalid) = &failure else {
            panic!("expected invalid patterns, got {failure:?}");
        };
        assert_eq!(invalid.len(), 2);

        let message = failure.to_string();
        assert!(
            message.starts_with(
                "invalid glob patterns in depend.json: in folders, namespace \"app\": "
            ),
            "{message}"
        );
        assert!(
            message.contains("; in files, namespace \"x\": "),
            "{message}"
        );
    }

    #[test]
    fn warnings_of_declarations_come_before_those_of_rules() {
        let loaded = load(
            r#"{
                "folders": [{ "namespace": "app", "patterns": ["/src/**"] }],
                "rules": [{ "namespaces": ["app"], "allowImports": ["ap"] }]
            }"#,
        )
        .unwrap();

        let messages: Vec<String> = loaded.warnings.iter().map(ToString::to_string).collect();
        assert_eq!(
            messages,
            [
                "pattern \"/src/**\" of namespace \"app\" in folders can never match: it starts with `/`",
                "rule 1 names namespace \"ap\" in allowImports, which no declaration has; it allows nothing for that name",
            ]
        );
    }
}
