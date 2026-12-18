use std::{fmt, fs, io, marker::PhantomData, path::Path};

use serde::{
    Deserialize, Deserializer, Serialize,
    de::{MapAccess, Visitor, value::MapAccessDeserializer},
};

use crate::config::CONFIG_FILE_NAME;

/// A project's `depend.json`. It is read strictly (`docs/doc.design.md`,
/// *Configuration Validity*): the file and every declaration and rule in it
/// must be a JSON object, and a key the format doesn't define is an error at
/// every level.
// Reading goes through `DependConfigFields`; this type defines how the
// configuration is written, and the API's generated type.
#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "DependConfig"))]
pub struct DependConfig {
    /// Absent means `"any"`: it is read as `any` when missing, and left out
    /// when written as `any`.
    // `default` makes the generated TypeScript field optional, with
    // `skip_serializing_if`.
    #[serde(
        default,
        rename = "specifierPolicy",
        skip_serializing_if = "SpecifierPolicy::is_any"
    )]
    pub specifier_policy: SpecifierPolicy,

    pub folders: Vec<NamespaceDeclaration>,

    pub files: Vec<NamespaceDeclaration>,

    pub rules: Vec<NamespaceRule>,
}

impl<'de> Deserialize<'de> for DependConfig {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let Object(fields) = Object::<DependConfigFields>::deserialize(deserializer)?;

        Ok(DependConfig {
            specifier_policy: fields.specifier_policy,
            folders: objects(fields.folders),
            files: objects(fields.files),
            rules: objects(fields.rules),
        })
    }
}

/// `DependConfig` as it is read, with every declaration and rule required to
/// be an object. Its keys must match `DependConfig`'s: a round-trip test
/// checks it. Kept apart so that `ts-rs`, which doesn't understand
/// `deserialize_with`, never sees a reading-only attribute.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DependConfigFields {
    #[serde(default, rename = "specifierPolicy")]
    specifier_policy: SpecifierPolicy,

    #[serde(default)]
    folders: Vec<Object<NamespaceDeclaration>>,

    #[serde(default)]
    files: Vec<Object<NamespaceDeclaration>>,

    #[serde(default)]
    rules: Vec<Object<NamespaceRule>>,
}

fn objects<T>(objects: Vec<Object<T>>) -> Vec<T> {
    objects.into_iter().map(|object| object.0).collect()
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
#[serde(deny_unknown_fields)]
pub struct NamespaceDeclaration {
    pub namespace: String,
    pub patterns: Vec<String>,
}
#[derive(Debug, Deserialize, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "NamespaceRule"))]
#[serde(deny_unknown_fields)]
pub struct NamespaceRule {
    pub namespaces: Vec<String>,
    #[serde(rename = "allowImports")]
    pub allow_imports: Vec<String>,
}

/// Why a `depend.json` couldn't be loaded. The messages never contain a
/// path: callers name the project themselves.
#[derive(Debug)]
pub enum LoadError {
    /// The file couldn't be read. The `io::Error` keeps its kind.
    Unreadable(io::Error),
    /// The file isn't valid UTF-8.
    NotUtf8(std::str::Utf8Error),
    /// The file starts with a UTF-8 byte-order mark.
    ByteOrderMark,
    /// The text isn't valid JSON, or doesn't have the shape of a
    /// configuration. The error keeps its category, line and column.
    Invalid(serde_json::Error),
}

impl fmt::Display for LoadError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LoadError::Unreadable(error) => {
                write!(formatter, "could not read {CONFIG_FILE_NAME}: {error}")
            }
            LoadError::NotUtf8(error) => {
                write!(formatter, "{CONFIG_FILE_NAME} is not valid UTF-8: {error}")
            }
            LoadError::ByteOrderMark => write!(
                formatter,
                "{CONFIG_FILE_NAME} starts with a UTF-8 byte-order mark"
            ),
            LoadError::Invalid(error) => {
                write!(formatter, "{CONFIG_FILE_NAME} is invalid: {error}")
            }
        }
    }
}

impl std::error::Error for LoadError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            LoadError::Unreadable(error) => Some(error),
            LoadError::NotUtf8(error) => Some(error),
            LoadError::ByteOrderMark => None,
            LoadError::Invalid(error) => Some(error),
        }
    }
}

/// Reads and parses `<root>/depend.json`. It doesn't check glob patterns or
/// produce warnings: entry points load a project's configuration through
/// `project::load_project_config`, which does, never through this.
pub fn load_depend_config(root: &Path) -> Result<DependConfig, LoadError> {
    let bytes = fs::read(root.join(CONFIG_FILE_NAME)).map_err(LoadError::Unreadable)?;

    if bytes.starts_with(b"\xEF\xBB\xBF") {
        return Err(LoadError::ByteOrderMark);
    }

    let text = std::str::from_utf8(&bytes).map_err(LoadError::NotUtf8)?;

    parse_depend_config(text).map_err(LoadError::Invalid)
}

/// Parses `depend.json`'s text strictly.
fn parse_depend_config(text: &str) -> Result<DependConfig, serde_json::Error> {
    serde_json::from_str(text)
}

/// A `T` that was written as a JSON object: `serde_json` would otherwise read
/// a struct from an array, by position. Going through `deserialize_map` keeps
/// `serde_json`'s positions and its checks for duplicate and unknown keys,
/// where parsing to a `serde_json::Value` first would lose them.
struct Object<T>(T);

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Object<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct ObjectVisitor<T>(PhantomData<T>);

        impl<'de, T: Deserialize<'de>> Visitor<'de> for ObjectVisitor<T> {
            type Value = T;

            fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
                formatter.write_str("a JSON object")
            }

            fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<T, A::Error> {
                T::deserialize(MapAccessDeserializer::new(map))
            }
        }

        deserializer
            .deserialize_map(ObjectVisitor(PhantomData))
            .map(Object)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(json: &str) -> Result<DependConfig, serde_json::Error> {
        parse_depend_config(json)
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

    /// `DependConfigFields` reads exactly the keys `DependConfig` writes.
    #[test]
    fn a_written_configuration_reads_back_unchanged() {
        let config = parse(
            r#"{
                "specifierPolicy": "source",
                "folders": [{ "namespace": "app", "patterns": ["src/**"] }],
                "files": [{ "namespace": "main", "patterns": ["src/main.ts"] }],
                "rules": [{ "namespaces": ["main"], "allowImports": ["app"] }]
            }"#,
        )
        .unwrap();

        let written = serde_json::to_string(&config).unwrap();
        let read_back = parse(&written).unwrap();

        assert_eq!(serde_json::to_string(&read_back).unwrap(), written);
        assert_eq!(read_back.specifier_policy, SpecifierPolicy::Source);
    }

    fn load_bytes(bytes: &[u8]) -> Result<DependConfig, LoadError> {
        let temp = tempfile::tempdir().unwrap();
        fs::write(temp.path().join(CONFIG_FILE_NAME), bytes).unwrap();
        load_depend_config(temp.path())
    }

    /// The category, line and column of a JSON error.
    fn invalid(json: &str) -> (serde_json::error::Category, usize, usize, String) {
        match load_bytes(json.as_bytes()) {
            Err(LoadError::Invalid(error)) => (
                error.classify(),
                error.line(),
                error.column(),
                error.to_string(),
            ),
            other => panic!("{json}: expected an invalid configuration, got {other:?}"),
        }
    }

    #[test]
    fn loads_a_valid_configuration() {
        let config = load_bytes(
            br#"{
                "specifierPolicy": "explicit",
                "folders": [{ "namespace": "app", "patterns": ["src/**"] }],
                "files": [{ "namespace": "main", "patterns": ["src/main.ts"] }],
                "rules": [{ "namespaces": ["main"], "allowImports": ["app"] }]
            }"#,
        )
        .unwrap();

        assert_eq!(config.specifier_policy, SpecifierPolicy::Explicit);
        assert_eq!(config.folders[0].namespace, "app");
        assert_eq!(config.files[0].patterns, ["src/main.ts"]);
        assert_eq!(config.rules[0].allow_imports, ["app"]);
    }

    #[test]
    fn a_missing_file_is_unreadable_with_its_kind() {
        let temp = tempfile::tempdir().unwrap();

        match load_depend_config(temp.path()) {
            Err(LoadError::Unreadable(error)) => {
                assert_eq!(error.kind(), io::ErrorKind::NotFound)
            }
            other => panic!("expected Unreadable, got {other:?}"),
        }
    }

    #[test]
    fn text_that_is_not_utf8_is_its_own_failure() {
        assert!(matches!(
            load_bytes(b"{ \"folders\": [\xFF] }"),
            Err(LoadError::NotUtf8(_))
        ));
    }

    #[test]
    fn a_byte_order_mark_is_its_own_failure() {
        assert!(matches!(
            load_bytes(b"\xEF\xBB\xBF{}"),
            Err(LoadError::ByteOrderMark)
        ));
    }

    #[test]
    fn malformed_json_is_a_syntax_or_eof_error_with_its_position() {
        use serde_json::error::Category::{Eof, Syntax};

        assert_eq!(invalid("").0, Eof);
        let (category, line, column, _) = invalid("{\n  // comment\n}");
        assert_eq!((category, line, column), (Syntax, 2, 3));
        assert_eq!(invalid(r#"{ "rules": [], }"#).0, Syntax);
        assert_eq!(invalid("{} trailing").0, Syntax);
    }

    /// A struct would otherwise be read from an array, by position.
    #[test]
    fn every_declaration_rule_and_the_file_itself_must_be_an_object() {
        use serde_json::error::Category::Data;

        for json in [
            "[]",
            r#"["source", [{ "namespace": "app", "patterns": ["src/**"] }]]"#,
            r#"{ "folders": [["app", ["src/**"]]] }"#,
            r#"{ "files": [["app", ["src/**"]]] }"#,
            r#"{ "rules": [[["app"], ["app"]]] }"#,
        ] {
            let (category, _, _, message) = invalid(json);
            assert_eq!(category, Data, "{json}");
            assert!(message.contains("expected a JSON object"), "{message}");
        }
    }

    #[test]
    fn unknown_keys_are_rejected_at_every_level() {
        for (json, key) in [
            (r#"{ "rule": [] }"#, "rule"),
            (r#"{ "$schema": "x" }"#, "$schema"),
            (
                r#"{ "folders": [{ "namespace": "a", "pattern": [] }] }"#,
                "pattern",
            ),
            (
                r#"{ "rules": [{ "namespaces": [], "allowImports": [], "note": "" }] }"#,
                "note",
            ),
        ] {
            let message = invalid(json).3;
            assert!(
                message.contains(&format!("unknown field `{key}`")),
                "{message}"
            );
        }
    }

    #[test]
    fn missing_fields_wrong_types_and_duplicate_keys_are_rejected() {
        for (json, expected) in [
            (
                r#"{ "folders": [{ "namespace": "a" }] }"#,
                "missing field `patterns`",
            ),
            (
                r#"{ "rules": [{ "namespaces": [], "allowImport": [] }] }"#,
                "unknown field `allowImport`",
            ),
            (
                r#"{ "folders": [{ "namespace": "a", "patterns": "src/**" }] }"#,
                "invalid type",
            ),
            (r#"{ "folders": null }"#, "invalid type: null"),
            (r#"{ "rules": [], "rules": [] }"#, "duplicate field `rules`"),
            (
                r#"{ "files": [{ "namespace": "a", "namespace": "b", "patterns": [] }] }"#,
                "duplicate field `namespace`",
            ),
            (
                r#"{ "specifierPolicy": "strict" }"#,
                "unknown variant `strict`",
            ),
        ] {
            let message = invalid(json).3;
            assert!(message.contains(expected), "{json}: {message}");
        }
    }

    /// Nothing here checks glob patterns or names: they load as written.
    #[test]
    fn patterns_and_names_are_not_checked_when_parsing() {
        let config =
            load_bytes(br#"{ "folders": [{ "namespace": "", "patterns": ["src/[", "/x/**"] }] }"#)
                .unwrap();

        assert_eq!(config.folders[0].patterns, ["src/[", "/x/**"]);
    }
}
