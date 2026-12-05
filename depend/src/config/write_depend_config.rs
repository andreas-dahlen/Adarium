use std::fs::OpenOptions;
use std::io::Write;
use std::path::Path;

use crate::config::{CONFIG_FILE_NAME, DependConfig};

/// Writes `config` to `root/depend.json`. Never overwrites: if the file
/// already exists this fails with an `io::ErrorKind::AlreadyExists` error.
pub fn write_depend_config(
    root: &Path,
    config: &DependConfig,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    // Serialize first so a serialization failure never leaves an empty file.
    let mut contents = serde_json::to_string_pretty(config)?;
    contents.push('\n');

    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(root.join(CONFIG_FILE_NAME))?;

    file.write_all(contents.as_bytes())?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{NamespaceDeclaration, NamespaceRule, SpecifierPolicy, load_depend_config};
    use std::fs;

    fn sample_config() -> DependConfig {
        DependConfig {
            specifier_policy: SpecifierPolicy::default(),
            folders: vec![],
            files: vec![NamespaceDeclaration {
                namespace: "src/a.ts".into(),
                patterns: vec!["src/a.ts".into()],
            }],
            rules: vec![NamespaceRule {
                namespaces: vec!["src/a.ts".into()],
                allow_imports: vec!["src/b.ts".into()],
            }],
        }
    }

    #[test]
    fn writes_config_in_depend_json_format() {
        let temp = tempfile::tempdir().unwrap();

        write_depend_config(temp.path(), &sample_config()).unwrap();

        let contents = fs::read_to_string(temp.path().join(CONFIG_FILE_NAME)).unwrap();
        let written: serde_json::Value = serde_json::from_str(&contents).unwrap();

        assert_eq!(
            written,
            serde_json::json!({
                "folders": [],
                "files": [{ "namespace": "src/a.ts", "patterns": ["src/a.ts"] }],
                "rules": [{ "namespaces": ["src/a.ts"], "allowImports": ["src/b.ts"] }]
            })
        );

        let loaded = load_depend_config(temp.path()).unwrap();
        assert_eq!(loaded.files[0].namespace, "src/a.ts");
        assert_eq!(loaded.rules[0].allow_imports, vec!["src/b.ts"]);
    }

    #[test]
    fn does_not_overwrite_existing_config() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join(CONFIG_FILE_NAME);
        fs::write(&path, "existing").unwrap();

        let error = write_depend_config(temp.path(), &sample_config()).unwrap_err();

        assert_eq!(
            error.downcast_ref::<std::io::Error>().unwrap().kind(),
            std::io::ErrorKind::AlreadyExists
        );
        assert_eq!(fs::read_to_string(&path).unwrap(), "existing");
    }
}
