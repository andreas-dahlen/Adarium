use std::{collections::HashMap, path::PathBuf};

use crate::{
    dependencies::{Dependency, DependencyEdge},
    namespaces::resolve_memberships::NamespaceMembership,
};

pub struct NamespaceDependencyEdge {
    pub source: PathBuf,
    pub source_namespaces: NamespaceMembership,
    pub dependency_namespaces: NamespaceMembership,
    pub dependency_metadata: Dependency,
}

pub(super) fn resolve_dependencies(
    edges: &[DependencyEdge],
    namespace_files: &HashMap<PathBuf, NamespaceMembership>,
) -> Vec<NamespaceDependencyEdge> {
    let mut dependency_edges = Vec::new();

    for edge in edges {
        let source_namespace = namespace_files
            .get(&edge.source)
            .cloned()
            .unwrap_or_default();

        // An unresolved import has no path to classify, so it never gets a
        // namespace and is reported as an undefined dependency.
        let dependency_namespace = edge
            .dependency
            .resolved
            .as_ref()
            .and_then(|target| namespace_files.get(&target.path))
            .cloned()
            .unwrap_or_default();

        dependency_edges.push(NamespaceDependencyEdge {
            source: edge.source.clone(),
            source_namespaces: source_namespace,
            dependency_namespaces: dependency_namespace,
            dependency_metadata: edge.dependency.dependency.clone(),
        });
    }

    dependency_edges
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::{
        config::NamespacePattern,
        dependencies::{
            DependencyKind, ResolvedDependency, ResolvedTarget, SourceExcerpt, SourceLocation,
            SourcePosition,
        },
        namespaces::resolve_memberships::resolve_memberships,
    };

    fn edge(source: &str, resolved_path: Option<&str>) -> DependencyEdge {
        let position = SourcePosition {
            offset: 0,
            line: 1,
            column: 1,
        };

        DependencyEdge {
            source: PathBuf::from(source),
            dependency: ResolvedDependency {
                dependency: Dependency {
                    source: "./missing.js".to_owned(),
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
                resolved: resolved_path.map(|path| ResolvedTarget {
                    path: PathBuf::from(path),
                    form: None,
                }),
            },
        }
    }

    #[test]
    fn unresolved_dependencies_have_no_namespace() {
        // `src/**` would match any path synthesized under `src/`.
        let folders = vec![NamespacePattern {
            namespace: "app".to_owned(),
            patterns: vec!["src/**".to_owned()],
        }];
        let file_paths = vec![PathBuf::from("src/main.ts"), PathBuf::from("src/utils.ts")];
        let memberships = resolve_memberships(&folders, &[], &file_paths).unwrap();

        let edges = resolve_dependencies(
            &[
                edge("src/main.ts", None),
                edge("src/main.ts", Some("src/utils.ts")),
            ],
            &memberships.files,
        );

        assert!(edges[0].dependency_namespaces.is_none());
        assert_eq!(edges[0].source_namespaces.folder(), Some("app"));

        assert_eq!(edges[1].dependency_namespaces.folder(), Some("app"));
    }
}
