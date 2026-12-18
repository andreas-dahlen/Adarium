//! The problem, warning and failure records that several responses share,
//! and their mapping from the domain's records (`docs/doc.config-server-api.md`,
//! *Outcomes*). Named after its contents, like `api_returns.rs`.
//!
//! Every record is typed: a `kind` and the data that kind needs. A message is
//! sent only where the detail has no structured form: serde_json's
//! explanation, globset's error and a later-stage failure.

use std::io;

use serde::Serialize;

use crate::config::LoadError;
use crate::namespaces::{Collection, DeclarationWarning, InvalidPattern, UnmatchableForm};
use crate::project::{ConfigFailure, ConfigWarning};
use crate::violations::{RuleField, RuleWarning};

/// Why a filesystem operation failed: a small, closed set of names for
/// `io::ErrorKind`. `not-found` is a path that disappeared while it was
/// being read.
#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "Cause"))]
#[serde(rename_all = "kebab-case")]
pub(super) enum ApiCause {
    PermissionDenied,
    NotFound,
    Other,
}

pub(super) fn cause(error: &io::Error) -> ApiCause {
    match error.kind() {
        io::ErrorKind::PermissionDenied => ApiCause::PermissionDenied,
        io::ErrorKind::NotFound => ApiCause::NotFound,
        _ => ApiCause::Other,
    }
}

/// `namespaces::Collection`: the `depend.json` key of a declaration's
/// collection, spelt as in the file.
#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "Collection"))]
#[serde(rename_all = "camelCase")]
pub(super) enum ApiCollection {
    Folders,
    Files,
}

/// `violations::RuleField`: the `depend.json` key of a rule's list, spelt as
/// in the file.
#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "RuleField"))]
#[serde(rename_all = "camelCase")]
pub(super) enum ApiRuleField {
    Namespaces,
    AllowImports,
}

/// `namespaces::UnmatchableForm`: why a pattern can never match.
#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "UnmatchableForm"))]
#[serde(rename_all = "kebab-case")]
pub(super) enum ApiUnmatchableForm {
    Empty,
    LeadingSlash,
    DotComponent,
    DotDotComponent,
    EmptyComponent,
    TrailingSlash,
}

/// A configuration warning (`docs/doc.design.md`, *Configuration Validity*):
/// the configuration is used exactly as written. `declaration` and `rule` are
/// 0-based indices into `folders`, `files` or `rules` of the reading that
/// produced the warning; the namespace and pattern text identify it as well.
#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "ConfigWarning"))]
#[serde(
    tag = "kind",
    rename_all = "kebab-case",
    rename_all_fields = "camelCase"
)]
pub(super) enum ApiConfigWarning {
    /// A declaration's namespace is `""`.
    EmptyDeclarationNamespace {
        collection: ApiCollection,
        declaration: usize,
    },
    /// `pattern` appears again in the later declaration `laterDeclaration` of
    /// the same collection, so this copy never decides a path.
    DeadCopy {
        collection: ApiCollection,
        declaration: usize,
        namespace: String,
        pattern: String,
        later_declaration: usize,
        later_namespace: String,
    },
    /// `pattern` can never match the paths depend supplies.
    NeverMatches {
        collection: ApiCollection,
        declaration: usize,
        namespace: String,
        pattern: String,
        form: ApiUnmatchableForm,
    },
    /// A rule names the namespace `""`.
    EmptyRuleNamespace { rule: usize, field: ApiRuleField },
    /// A rule names a namespace no declaration has.
    UndeclaredNamespace {
        rule: usize,
        field: ApiRuleField,
        namespace: String,
    },
}

/// What kind of JSON error made `depend.json` invalid, from serde_json's
/// classification.
#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "JsonErrorCategory"))]
#[serde(rename_all = "kebab-case")]
pub(super) enum ApiJsonCategory {
    /// Not valid JSON.
    Syntax,
    /// Valid JSON without the shape of a configuration: an unknown key, a
    /// missing field, a value of the wrong type.
    Data,
    /// The text ends too early.
    Eof,
}

/// A pattern that isn't valid glob syntax, with its declaration.
#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "InvalidPattern"))]
pub(super) struct ApiInvalidPattern {
    collection: ApiCollection,
    declaration: usize,
    namespace: String,
    pattern: String,
    /// globset's explanation, such as `unclosed character class; missing ']'`.
    message: String,
}

/// Why a project's configuration can't be used. Nothing of it is used.
#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "ConfigFailure"))]
#[serde(
    tag = "kind",
    rename_all = "kebab-case",
    rename_all_fields = "camelCase"
)]
pub(super) enum ApiConfigFailure {
    /// `depend.json` couldn't be read.
    Unreadable { cause: ApiCause },
    /// It isn't valid UTF-8.
    NotUtf8,
    /// It starts with a UTF-8 byte-order mark.
    ByteOrderMark,
    /// It isn't valid JSON or doesn't have the shape of a configuration.
    /// `line` and `column` are 1-based; `message` is serde_json's explanation
    /// without the position.
    Invalid {
        category: ApiJsonCategory,
        line: usize,
        column: usize,
        message: String,
    },
    /// Every pattern that isn't valid glob syntax, in declaration order,
    /// `folders` first. Never empty.
    InvalidPatterns { patterns: Vec<ApiInvalidPattern> },
}

fn collection(collection: Collection) -> ApiCollection {
    match collection {
        Collection::Folders => ApiCollection::Folders,
        Collection::Files => ApiCollection::Files,
    }
}

fn rule_field(field: RuleField) -> ApiRuleField {
    match field {
        RuleField::Namespaces => ApiRuleField::Namespaces,
        RuleField::AllowImports => ApiRuleField::AllowImports,
    }
}

fn unmatchable_form(form: UnmatchableForm) -> ApiUnmatchableForm {
    match form {
        UnmatchableForm::Empty => ApiUnmatchableForm::Empty,
        UnmatchableForm::LeadingSlash => ApiUnmatchableForm::LeadingSlash,
        UnmatchableForm::DotComponent => ApiUnmatchableForm::DotComponent,
        UnmatchableForm::DotDotComponent => ApiUnmatchableForm::DotDotComponent,
        UnmatchableForm::EmptyComponent => ApiUnmatchableForm::EmptyComponent,
        UnmatchableForm::TrailingSlash => ApiUnmatchableForm::TrailingSlash,
    }
}

pub(super) fn config_warnings(warnings: &[ConfigWarning]) -> Vec<ApiConfigWarning> {
    warnings.iter().map(config_warning).collect()
}

fn config_warning(warning: &ConfigWarning) -> ApiConfigWarning {
    match warning {
        ConfigWarning::Declaration(DeclarationWarning::EmptyNamespace {
            collection: owner,
            declaration,
        }) => ApiConfigWarning::EmptyDeclarationNamespace {
            collection: collection(*owner),
            declaration: *declaration,
        },
        ConfigWarning::Declaration(DeclarationWarning::DeadCopy {
            collection: owner,
            declaration,
            namespace,
            pattern,
            later_declaration,
            later_namespace,
        }) => ApiConfigWarning::DeadCopy {
            collection: collection(*owner),
            declaration: *declaration,
            namespace: namespace.clone(),
            pattern: pattern.clone(),
            later_declaration: *later_declaration,
            later_namespace: later_namespace.clone(),
        },
        ConfigWarning::Declaration(DeclarationWarning::NeverMatches {
            collection: owner,
            declaration,
            namespace,
            pattern,
            form,
        }) => ApiConfigWarning::NeverMatches {
            collection: collection(*owner),
            declaration: *declaration,
            namespace: namespace.clone(),
            pattern: pattern.clone(),
            form: unmatchable_form(*form),
        },
        ConfigWarning::Rule(RuleWarning::EmptyNamespace { rule, field }) => {
            ApiConfigWarning::EmptyRuleNamespace {
                rule: *rule,
                field: rule_field(*field),
            }
        }
        ConfigWarning::Rule(RuleWarning::UndeclaredNamespace {
            rule,
            field,
            namespace,
        }) => ApiConfigWarning::UndeclaredNamespace {
            rule: *rule,
            field: rule_field(*field),
            namespace: namespace.clone(),
        },
    }
}

pub(super) fn config_failure(failure: &ConfigFailure) -> ApiConfigFailure {
    match failure {
        ConfigFailure::Load(LoadError::Unreadable(error)) => ApiConfigFailure::Unreadable {
            cause: cause(error),
        },
        ConfigFailure::Load(LoadError::NotUtf8(_)) => ApiConfigFailure::NotUtf8,
        ConfigFailure::Load(LoadError::ByteOrderMark) => ApiConfigFailure::ByteOrderMark,
        ConfigFailure::Load(LoadError::Invalid(error)) => ApiConfigFailure::Invalid {
            category: json_category(error),
            line: error.line(),
            column: error.column(),
            message: json_explanation(error),
        },
        ConfigFailure::InvalidPatterns(patterns) => ApiConfigFailure::InvalidPatterns {
            patterns: patterns.iter().map(invalid_pattern).collect(),
        },
    }
}

fn invalid_pattern(invalid: &InvalidPattern) -> ApiInvalidPattern {
    ApiInvalidPattern {
        collection: collection(invalid.collection),
        declaration: invalid.declaration,
        namespace: invalid.namespace.clone(),
        pattern: invalid.pattern.clone(),
        message: invalid.error.kind().to_string(),
    }
}

fn json_category(error: &serde_json::Error) -> ApiJsonCategory {
    match error.classify() {
        serde_json::error::Category::Data => ApiJsonCategory::Data,
        serde_json::error::Category::Eof => ApiJsonCategory::Eof,
        // `load_depend_config` parses a string, which reads no I/O, so
        // `Io` can't occur.
        serde_json::error::Category::Syntax | serde_json::error::Category::Io => {
            ApiJsonCategory::Syntax
        }
    }
}

/// serde_json's explanation without the position it appends
/// (` at line L column C`), which the response carries as numbers.
fn json_explanation(error: &serde_json::Error) -> String {
    let message = error.to_string();
    let position = format!(" at line {} column {}", error.line(), error.column());
    match message.strip_suffix(&position) {
        Some(explanation) => explanation.to_string(),
        None => message,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_error(json: &str) -> serde_json::Error {
        serde_json::from_str::<crate::config::DependConfig>(json).unwrap_err()
    }

    #[test]
    fn the_explanation_leaves_out_the_position() {
        let error = parse_error(r#"{ "rule": [] }"#);

        let explanation = json_explanation(&error);

        assert!(
            explanation.starts_with("unknown field `rule`"),
            "{explanation}"
        );
        assert!(!explanation.contains("at line"), "{explanation}");
    }

    #[test]
    fn json_errors_are_classified() {
        let syntax = parse_error("not json");
        let data = parse_error(r#"{ "rules": 1 }"#);
        let eof = parse_error("{");

        assert!(matches!(json_category(&syntax), ApiJsonCategory::Syntax));
        assert!(matches!(json_category(&data), ApiJsonCategory::Data));
        assert!(matches!(json_category(&eof), ApiJsonCategory::Eof));
    }

    #[test]
    fn filesystem_errors_have_a_closed_set_of_causes() {
        let of = |kind| cause(&io::Error::from(kind));

        assert!(matches!(
            of(io::ErrorKind::PermissionDenied),
            ApiCause::PermissionDenied
        ));
        assert!(matches!(of(io::ErrorKind::NotFound), ApiCause::NotFound));
        assert!(matches!(of(io::ErrorKind::InvalidData), ApiCause::Other));
    }
}
