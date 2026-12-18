use std::{collections::BTreeSet, fmt};

use crate::config::DependConfig;

/// The list of a rule a name appears in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuleField {
    Namespaces,
    AllowImports,
}

impl fmt::Display for RuleField {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            RuleField::Namespaces => "namespaces",
            RuleField::AllowImports => "allowImports",
        })
    }
}

/// Something about a rule that deserves attention, though the rule is used
/// exactly as written (`docs/doc.design.md`, *Configuration Validity*).
/// `rule` is the rule's index in `rules`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RuleWarning {
    /// The rule names the namespace `""`. It stays an ordinary namespace.
    EmptyNamespace { rule: usize, field: RuleField },
    /// The rule names a namespace that no declaration has, so it allows
    /// nothing for that name (`docs/doc.design.md`, *Rule Evaluation*).
    UndeclaredNamespace {
        rule: usize,
        field: RuleField,
        namespace: String,
    },
}

impl fmt::Display for RuleWarning {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RuleWarning::EmptyNamespace { rule, field } => write!(
                formatter,
                "rule {} has an empty namespace name \"\" in {field}",
                rule + 1
            ),
            RuleWarning::UndeclaredNamespace {
                rule,
                field,
                namespace,
            } => write!(
                formatter,
                "rule {} names namespace \"{namespace}\" in {field}, which no declaration has; it allows nothing for that name",
                rule + 1
            ),
        }
    }
}

/// Checks the rules' names against the declarations, without looking at any
/// file. A declaration in `folders` or `files` declares its namespace, with or
/// without patterns. One warning per name as written, in rule order.
pub fn check_rules(config: &DependConfig) -> Vec<RuleWarning> {
    let declared: BTreeSet<&str> = config
        .folders
        .iter()
        .chain(&config.files)
        .map(|declaration| declaration.namespace.as_str())
        .collect();

    let mut warnings = Vec::new();

    for (index, rule) in config.rules.iter().enumerate() {
        let fields = [
            (RuleField::Namespaces, &rule.namespaces),
            (RuleField::AllowImports, &rule.allow_imports),
        ];

        for (field, names) in fields {
            for name in names {
                if name.is_empty() {
                    warnings.push(RuleWarning::EmptyNamespace { rule: index, field });
                }
                if !declared.contains(name.as_str()) {
                    warnings.push(RuleWarning::UndeclaredNamespace {
                        rule: index,
                        field,
                        namespace: name.clone(),
                    });
                }
            }
        }
    }

    warnings
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(json: &str) -> Vec<RuleWarning> {
        check_rules(&serde_json::from_str(json).unwrap())
    }

    #[test]
    fn names_every_declaration_has_give_no_warnings() {
        // `db` is declared only in `files`, and `api` by a declaration
        // without patterns.
        let warnings = check(
            r#"{
                "folders": [
                    { "namespace": "app", "patterns": ["src/**"] },
                    { "namespace": "api", "patterns": [] }
                ],
                "files": [{ "namespace": "db", "patterns": ["src/db.ts"] }],
                "rules": [{ "namespaces": ["app", "api"], "allowImports": ["db"] }]
            }"#,
        );

        assert_eq!(warnings, []);
    }

    #[test]
    fn an_undeclared_name_is_a_warning_in_either_list() {
        let warnings = check(
            r#"{
                "folders": [{ "namespace": "app", "patterns": ["src/**"] }],
                "rules": [
                    { "namespaces": ["app"], "allowImports": ["app"] },
                    { "namespaces": ["ui"], "allowImports": ["ap"] }
                ]
            }"#,
        );

        assert_eq!(
            warnings,
            [
                RuleWarning::UndeclaredNamespace {
                    rule: 1,
                    field: RuleField::Namespaces,
                    namespace: "ui".into(),
                },
                RuleWarning::UndeclaredNamespace {
                    rule: 1,
                    field: RuleField::AllowImports,
                    namespace: "ap".into(),
                },
            ]
        );
    }

    /// Names are compared exactly as written: `" app"` isn't `app`, and
    /// `" "` isn't empty.
    #[test]
    fn names_are_compared_as_written() {
        let warnings = check(
            r#"{
                "folders": [
                    { "namespace": "app", "patterns": ["src/**"] },
                    { "namespace": " ", "patterns": ["lib/**"] }
                ],
                "rules": [{ "namespaces": [" "], "allowImports": [" app"] }]
            }"#,
        );

        assert_eq!(
            warnings,
            [RuleWarning::UndeclaredNamespace {
                rule: 0,
                field: RuleField::AllowImports,
                namespace: " app".into(),
            }]
        );
    }

    #[test]
    fn an_empty_name_is_a_warning_even_when_declared() {
        let warnings = check(
            r#"{
                "folders": [{ "namespace": "", "patterns": ["src/**"] }],
                "rules": [{ "namespaces": [""], "allowImports": [""] }]
            }"#,
        );

        assert_eq!(
            warnings,
            [
                RuleWarning::EmptyNamespace {
                    rule: 0,
                    field: RuleField::Namespaces,
                },
                RuleWarning::EmptyNamespace {
                    rule: 0,
                    field: RuleField::AllowImports,
                },
            ]
        );
    }
}
