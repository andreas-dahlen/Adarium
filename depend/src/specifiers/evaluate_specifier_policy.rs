use std::path::{Path, PathBuf};

use crate::{
    config::SpecifierPolicy,
    dependencies::{Dependency, ResolvedDependency, SpecifierForm},
};

/// A resolved import written in a form the project's policy rejects. It is a
/// warning, not a rule violation.
#[derive(Debug)]
pub struct SpecifierWarning {
    pub source_file: PathBuf,
    pub form: SpecifierForm,
    pub metadata: Dependency,
}

/// Checks already-resolved imports against `policy`. Unresolved and
/// unclassified imports are not subject to the policy.
pub fn evaluate_specifier_policy<'a>(
    policy: SpecifierPolicy,
    dependencies: impl IntoIterator<Item = (&'a Path, &'a ResolvedDependency)>,
) -> Vec<SpecifierWarning> {
    if policy == SpecifierPolicy::Any {
        return Vec::new();
    }

    dependencies
        .into_iter()
        .filter_map(|(source, dependency)| {
            let form = dependency.resolved.as_ref()?.form?;

            (!accepts(policy, form)).then(|| SpecifierWarning {
                source_file: source.to_path_buf(),
                form,
                metadata: dependency.dependency.clone(),
            })
        })
        .collect()
}

fn accepts(policy: SpecifierPolicy, form: SpecifierForm) -> bool {
    match policy {
        SpecifierPolicy::Any => true,
        SpecifierPolicy::Explicit => {
            matches!(form, SpecifierForm::Exact | SpecifierForm::Substituted)
        }
        SpecifierPolicy::Source => form == SpecifierForm::Exact,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dependencies::{
        DependencyKind, ResolvedTarget, SourceExcerpt, SourceLocation, SourcePosition,
    };

    const FORMS: [SpecifierForm; 4] = [
        SpecifierForm::Exact,
        SpecifierForm::Substituted,
        SpecifierForm::Inferred,
        SpecifierForm::DirectoryIndex,
    ];

    fn dependency(resolved: Option<Option<SpecifierForm>>) -> ResolvedDependency {
        let position = SourcePosition {
            offset: 0,
            line: 1,
            column: 1,
        };

        ResolvedDependency {
            dependency: Dependency {
                source: "./foo".to_owned(),
                kind: DependencyKind::Import,
                location: SourceLocation {
                    start: position,
                    end: position,
                },
                excerpt: SourceExcerpt {
                    before: None,
                    line: String::new(),
                    after: None,
                },
            },
            resolved: resolved.map(|form| ResolvedTarget {
                path: PathBuf::from("src/foo.ts"),
                form,
            }),
        }
    }

    fn rejected(policy: SpecifierPolicy) -> Vec<SpecifierForm> {
        let dependencies: Vec<_> = FORMS
            .iter()
            .map(|form| dependency(Some(Some(*form))))
            .collect();
        let source = Path::new("src/main.ts");

        evaluate_specifier_policy(policy, dependencies.iter().map(|d| (source, d)))
            .into_iter()
            .map(|warning| {
                assert_eq!(warning.source_file, source);
                warning.form
            })
            .collect()
    }

    #[test]
    fn any_accepts_every_form() {
        assert!(rejected(SpecifierPolicy::Any).is_empty());
    }

    #[test]
    fn explicit_accepts_exact_and_substituted() {
        assert_eq!(
            rejected(SpecifierPolicy::Explicit),
            vec![SpecifierForm::Inferred, SpecifierForm::DirectoryIndex]
        );
    }

    #[test]
    fn source_accepts_only_exact() {
        assert_eq!(
            rejected(SpecifierPolicy::Source),
            vec![
                SpecifierForm::Substituted,
                SpecifierForm::Inferred,
                SpecifierForm::DirectoryIndex
            ]
        );
    }

    #[test]
    fn skips_unresolved_and_unclassified_imports() {
        let dependencies = [dependency(None), dependency(Some(None))];
        let source = Path::new("src/main.ts");

        let warnings = evaluate_specifier_policy(
            SpecifierPolicy::Source,
            dependencies.iter().map(|d| (source, d)),
        );

        assert!(warnings.is_empty());
    }
}
