use std::path::PathBuf;

use crate::{
    config::NamespaceRule,
    dependencies::Dependency,
    namespaces::{NamespaceEdge, NamespaceMembership},
    violations::allowed_pairs::{allowed_pairs, is_allowed_pair},
};

#[derive(Debug)]
pub struct Violation {
    pub source: PathBuf,
    pub dependency: Dependency,
    pub source_namespaces: Option<NamespaceMembership>,
    pub dependency_namespaces: Option<NamespaceMembership>,
    pub kind: ViolationKind,
}

#[derive(Debug)]
pub enum ViolationKind {
    UndefinedBothNamespaces,
    UndefinedSourceNamespace,
    UndefinedDependencyNamespace,
    DisallowedImport,
}

/// Evaluates `rules` against every namespace edge (`docs/doc.design.md`,
/// *Rule Evaluation*) and returns the violations in edge order. An import is
/// allowed when a namespace of its source and a namespace of its dependency
/// form one of the rules' `allowed_pairs`.
pub fn find_violations(
    rules: &[NamespaceRule],
    dependency_edges: &[NamespaceEdge],
) -> Vec<Violation> {
    let allowed = allowed_pairs(rules);
    let mut violations = Vec::new();

    for edge in dependency_edges {
        let kind = if edge.source_namespaces.is_none() && edge.dependency_namespaces.is_none() {
            Some(ViolationKind::UndefinedBothNamespaces)
        } else if edge.source_namespaces.is_none() {
            Some(ViolationKind::UndefinedSourceNamespace)
        } else if edge.dependency_namespaces.is_none() {
            Some(ViolationKind::UndefinedDependencyNamespace)
        } else {
            let is_allowed = edge.source_namespaces.iter().any(|source_namespace| {
                edge.dependency_namespaces
                    .iter()
                    .any(|dependency_namespace| {
                        is_allowed_pair(&allowed, source_namespace, dependency_namespace)
                    })
            });

            if is_allowed {
                None
            } else {
                Some(ViolationKind::DisallowedImport)
            }
        };

        if let Some(kind) = kind {
            violations.push(Violation {
                source: edge.source.clone(),
                dependency: edge.dependency.clone(),
                source_namespaces: edge.source_namespaces.non_empty(),
                dependency_namespaces: edge.dependency_namespaces.non_empty(),
                kind,
            });
        }
    }

    log::debug!("Violations: {:?}", violations);

    violations
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::dependencies::{DependencyKind, SourceExcerpt, SourceLocation, SourcePosition};

    /// A membership written as `(file, folder)`; `(None, None)` is a file
    /// with no namespace.
    type Slots<'a> = (Option<&'a str>, Option<&'a str>);

    fn rule(namespaces: &[&str], allow_imports: &[&str]) -> NamespaceRule {
        NamespaceRule {
            namespaces: namespaces.iter().map(|name| name.to_string()).collect(),
            allow_imports: allow_imports.iter().map(|name| name.to_string()).collect(),
        }
    }

    /// An import from `source` (a path, to tell edges apart) with the given
    /// memberships on each side.
    fn edge(
        source: &str,
        (file, folder): Slots,
        (target_file, target_folder): Slots,
    ) -> NamespaceEdge {
        let position = SourcePosition {
            offset: 0,
            line: 1,
            column: 1,
        };
        NamespaceEdge {
            source: PathBuf::from(source),
            dependency: Dependency {
                specifier: "./target".to_string(),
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
            source_namespaces: NamespaceMembership::new(file, folder),
            dependency_namespaces: NamespaceMembership::new(target_file, target_folder),
        }
    }

    /// Whether one import with these memberships is allowed by `rules`.
    fn allows(rules: &[NamespaceRule], source: Slots, target: Slots) -> bool {
        find_violations(rules, &[edge("a.ts", source, target)]).is_empty()
    }

    #[test]
    fn allowed_through_either_slot_on_either_side() {
        let rules = [rule(&["ui"], &["domain"])];

        // The source's file slot, and its folder slot.
        assert!(allows(&rules, (Some("ui"), None), (None, Some("domain"))));
        assert!(allows(&rules, (None, Some("ui")), (None, Some("domain"))));
        // Across slots: the source's folder slot, the target's file slot.
        assert!(allows(&rules, (None, Some("ui")), (Some("domain"), None)));
        // One permitted combination is enough, whatever the other slots hold.
        assert!(allows(
            &rules,
            (Some("forms"), Some("ui")),
            (Some("model"), Some("domain"))
        ));
    }

    #[test]
    fn a_rule_allows_only_its_own_direction() {
        let rules = [rule(&["domain"], &["ui"])];

        assert!(!allows(&rules, (None, Some("ui")), (None, Some("domain"))));
        assert!(allows(&rules, (None, Some("domain")), (None, Some("ui"))));
    }

    #[test]
    fn imports_within_a_namespace_need_a_rule() {
        let ui = (None, Some("ui"));

        assert!(!allows(&[], ui, ui));
        assert!(!allows(&[rule(&["ui"], &["domain"])], ui, ui));
        assert!(allows(&[rule(&["ui"], &["ui"])], ui, ui));
    }

    #[test]
    fn a_namespace_in_both_slots_is_evaluated_like_one() {
        let both = (Some("ui"), Some("ui"));

        assert!(allows(&[rule(&["ui"], &["ui"])], both, both));
        assert!(!allows(&[rule(&["ui"], &["domain"])], both, both));
    }

    /// Rule names aren't validated: `ap` matches no namespace, so it allows
    /// nothing. Names are compared exactly.
    #[test]
    fn unknown_or_differently_cased_names_allow_nothing() {
        let app = (None, Some("app"));
        let api = (None, Some("api"));

        assert!(!allows(&[rule(&["app"], &["ap"])], app, api));
        assert!(!allows(&[rule(&["App"], &["api"])], app, api));
        assert!(!allows(&[rule(&["app"], &["API"])], app, api));
    }

    #[test]
    fn grouped_and_repeated_rules_allow_every_combination_they_name() {
        let rules = [
            rule(&["ui", "api"], &["shared", "db"]),
            rule(&["ui", "api"], &["shared", "db"]),
            rule(&["cli"], &[]),
            rule(&[], &["shared"]),
        ];

        for source in ["ui", "api"] {
            for target in ["shared", "db"] {
                assert!(
                    allows(&rules, (None, Some(source)), (None, Some(target))),
                    "{source} → {target}"
                );
            }
        }
        assert!(!allows(&rules, (None, Some("cli")), (None, Some("shared"))));
        assert!(!allows(&rules, (None, Some("shared")), (None, Some("ui"))));
    }

    /// The kinds, in their order of precedence, and the violations in edge
    /// order.
    #[test]
    fn kinds_follow_their_precedence_in_edge_order() {
        let rules = [rule(&["ui"], &["domain"])];
        let none = (None, None);
        let ui = (None, Some("ui"));
        let db = (None, Some("db"));
        let domain = (None, Some("domain"));
        let edges = [
            edge("1.ts", ui, db),
            edge("2.ts", none, none),
            edge("3.ts", ui, domain),
            edge("4.ts", none, domain),
            edge("5.ts", ui, none),
        ];

        let found: Vec<_> = find_violations(&rules, &edges)
            .iter()
            .map(|violation| (violation.source.clone(), format!("{:?}", violation.kind)))
            .collect();

        assert_eq!(
            found,
            [
                (PathBuf::from("1.ts"), "DisallowedImport".to_string()),
                (PathBuf::from("2.ts"), "UndefinedBothNamespaces".to_string()),
                (
                    PathBuf::from("4.ts"),
                    "UndefinedSourceNamespace".to_string()
                ),
                (
                    PathBuf::from("5.ts"),
                    "UndefinedDependencyNamespace".to_string()
                ),
            ]
        );
    }
}
