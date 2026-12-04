use std::path::PathBuf;

use crate::{
    config::SpecifierPolicy,
    dependencies::{Dependency, DependencyEdge, SpecifierForm},
};

/// A resolved import written in a form the project's policy rejects. It is a
/// warning, not a rule violation.
#[derive(Debug)]
pub struct SpecifierWarning {
    pub source: PathBuf,
    pub dependency: Dependency,
    pub form: SpecifierForm,
}

/// Checks already-resolved imports against `policy`. Unresolved and
/// unclassified imports are not subject to the policy.
pub fn evaluate_specifier_policy(
    policy: SpecifierPolicy,
    edges: &[DependencyEdge],
) -> Vec<SpecifierWarning> {
    if policy == SpecifierPolicy::Any {
        return Vec::new();
    }

    edges
        .iter()
        .filter_map(|edge| {
            let form = edge.target.as_ref()?.form?;

            (!accepts(policy, form)).then(|| SpecifierWarning {
                source: edge.source.clone(),
                dependency: edge.dependency.clone(),
                form,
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
    use std::path::Path;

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

    fn edge(resolved: Option<Option<SpecifierForm>>) -> DependencyEdge {
        let position = SourcePosition {
            offset: 0,
            line: 1,
            column: 1,
        };

        DependencyEdge {
            source: PathBuf::from("src/main.ts"),
            dependency: Dependency {
                specifier: "./foo".to_owned(),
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
            target: resolved.map(|form| ResolvedTarget {
                path: PathBuf::from("src/foo.ts"),
                form,
            }),
        }
    }

    fn rejected(policy: SpecifierPolicy) -> Vec<SpecifierForm> {
        let edges: Vec<_> = FORMS.iter().map(|form| edge(Some(Some(*form)))).collect();

        evaluate_specifier_policy(policy, &edges)
            .into_iter()
            .map(|warning| {
                assert_eq!(warning.source, Path::new("src/main.ts"));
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
        let edges = [edge(None), edge(Some(None))];

        let warnings = evaluate_specifier_policy(SpecifierPolicy::Source, &edges);

        assert!(warnings.is_empty());
    }
}
