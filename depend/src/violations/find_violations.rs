use std::path::PathBuf;

use crate::{
    config::NamespaceRule,
    dependencies::Dependency,
    namespaces::{NamespaceEdge, NamespaceMembership},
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

/// Evaluates `rules` against every namespace edge (`docs/design.md`,
/// *Rule Evaluation*) and returns the violations in edge order.
pub fn find_violations(
    rules: &[NamespaceRule],
    dependency_edges: &[NamespaceEdge],
) -> Vec<Violation> {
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
                let found_rules = rules.iter().filter(|rule| {
                    rule.namespaces
                        .iter()
                        .any(|namespace| namespace == source_namespace)
                });

                edge.dependency_namespaces
                    .iter()
                    .any(|dependency_namespace| {
                        found_rules.clone().any(|rule| {
                            rule.allow_imports
                                .iter()
                                .any(|allowed| allowed == dependency_namespace)
                        })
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
