use std::{collections::HashSet, path::PathBuf};

use crate::dependencies::{
    project_source::ProjectSources,
    resolve_dependencies::{DependencyEdge, OutOfScopeImport},
};

/// Ordered: `edges` and `out_of_scope` by source path, then by position in
/// the source file; `nodes` by path, followed by any targets the walk missed.
/// The CLI's output order depends on this (`docs/doc.design.md`, *Diagnostics
/// Output*).
#[derive(Debug)]
pub struct DependencyGraph {
    pub nodes: Vec<PathBuf>,
    pub edges: Vec<DependencyEdge>,
    /// Imports that leave the project. They are not edges.
    pub out_of_scope: Vec<OutOfScopeImport>,
}

/// Every resolved edge target is a node. The resolver has already dropped
/// imports that are out of scope, excluded or of non-source files, so a
/// resolved target the source walk did not find (for example in a directory
/// that could not be listed) is an in-scope file. It becomes a node without
/// imports, so it is classified by its path like any other file.
pub(super) fn build_graph(
    project_data: &ProjectSources,
    edges: Vec<DependencyEdge>,
    out_of_scope: Vec<OutOfScopeImport>,
) -> DependencyGraph {
    let mut nodes: Vec<PathBuf> = project_data.files.keys().cloned().collect();
    let mut added: HashSet<&PathBuf> = HashSet::new();

    for target in edges.iter().filter_map(|edge| edge.target.as_ref()) {
        if !project_data.files.contains_key(&target.path) && added.insert(&target.path) {
            log::warn!(
                "{} was not found by the source walk but is imported; it is added to the graph without its imports.",
                target.path.display()
            );
            nodes.push(target.path.clone());
        }
    }

    DependencyGraph {
        nodes,
        edges,
        out_of_scope,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::dependencies::{
        Dependency, SourceLocation, SourcePosition,
        classify_specifier::SpecifierForm,
        parse_dependencies::{DependencyKind, ParsedFile, SourceExcerpt},
        resolve_dependencies::ResolvedTarget,
    };

    fn create_edge(source: &str, specifier: &str, resolved_path: &str) -> DependencyEdge {
        DependencyEdge {
            source: PathBuf::from(source),
            dependency: Dependency {
                specifier: specifier.to_owned(),
                kind: DependencyKind::Import,
                location: SourceLocation {
                    start: SourcePosition {
                        offset: 0,
                        line: 1,
                        column: 1,
                    },
                    end: SourcePosition {
                        offset: 0,
                        line: 1,
                        column: 1,
                    },
                },
                excerpt: SourceExcerpt {
                    before: None,
                    line: String::new(),
                    after: None,
                },
            },
            target: Some(ResolvedTarget {
                path: PathBuf::from(resolved_path),
                form: Some(SpecifierForm::Inferred),
            }),
        }
    }

    #[test]
    fn builds_graph_with_all_project_data_files_and_dependencies() {
        let mut files = BTreeMap::new();

        files.insert(PathBuf::from("src/main.ts"), ParsedFile::default());

        files.insert(PathBuf::from("src/utils.ts"), ParsedFile::default());

        files.insert(PathBuf::from("src/config.ts"), ParsedFile::default());

        let project_data = ProjectSources { files };

        let source = PathBuf::from("src/main.ts");

        let edges = vec![create_edge("src/main.ts", "./utils", "src/utils.ts")];

        let graph = build_graph(&project_data, edges, Vec::new());

        // All project_data files should become nodes.
        assert_eq!(graph.nodes.len(), 3);

        for path in ["src/main.ts", "src/utils.ts", "src/config.ts"] {
            assert!(graph.nodes.contains(&PathBuf::from(path)));
        }

        // The resolved dependency should become an edge.
        assert_eq!(graph.edges.len(), 1);

        let edge = &graph.edges[0];

        assert_eq!(edge.source, source);
        assert_eq!(edge.dependency.specifier, "./utils");
    }

    #[test]
    fn builds_graph_without_dependencies() {
        let mut files = BTreeMap::new();

        files.insert(PathBuf::from("src/main.ts"), ParsedFile::default());

        let project_data = ProjectSources { files };

        let graph = build_graph(&project_data, Vec::new(), Vec::new());

        assert_eq!(graph.nodes.len(), 1);
        assert!(graph.edges.is_empty());
    }

    #[test]
    fn adds_resolved_targets_missing_from_the_source_walk_as_nodes() {
        let mut files = BTreeMap::new();
        files.insert(PathBuf::from("src/main.ts"), ParsedFile::default());
        files.insert(PathBuf::from("src/utils.ts"), ParsedFile::default());

        let project_data = ProjectSources { files };

        let mut unresolved = create_edge("src/main.ts", "./missing", "unused");
        unresolved.target = None;

        let edges = vec![
            create_edge("src/main.ts", "./utils", "src/utils.ts"),
            create_edge("src/main.ts", "./locked/x", "src/locked/x.ts"),
            create_edge("src/main.ts", "./locked/x.js", "src/locked/x.ts"),
            unresolved,
        ];

        let graph = build_graph(&project_data, edges, Vec::new());

        let mut nodes = graph.nodes.clone();
        nodes.sort();
        assert_eq!(
            nodes,
            ["src/locked/x.ts", "src/main.ts", "src/utils.ts"].map(PathBuf::from)
        );
        assert_eq!(graph.edges.len(), 4);
    }
}
