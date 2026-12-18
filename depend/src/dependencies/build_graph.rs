use std::{collections::HashSet, path::PathBuf};

use crate::dependencies::{
    describe_source_tree_problem::{SourceTreeProblem, SourceTreeProblemKind},
    project_source::ProjectSources,
    resolve_dependencies::{DependencyEdge, OutOfScopeImport},
};

/// Ordered: `edges` and `out_of_scope` by source path, then by position in
/// the source file; `nodes` by path, followed by any targets the walk missed;
/// `problems` by path. The CLI's output order depends on this
/// (`docs/doc.design.md`, *Diagnostics Output*).
#[derive(Debug)]
pub struct DependencyGraph {
    pub nodes: Vec<PathBuf>,
    pub edges: Vec<DependencyEdge>,
    /// Imports that leave the project. They are not edges.
    pub out_of_scope: Vec<OutOfScopeImport>,
    /// What the source tree couldn't process. A node that couldn't be read,
    /// or that the walk missed, is marked here, not by its empty imports.
    pub problems: Vec<SourceTreeProblem>,
}

/// Every resolved edge target is a node. The resolver has already dropped
/// imports that are out of scope, excluded or of non-source files, so a
/// resolved target the source walk did not find (for example in a directory
/// that could not be listed) is an in-scope file. It becomes a node without
/// imports, so it is classified by its path like any other file, and it is
/// recorded as missed by the walk.
pub(super) fn build_graph(
    project_data: ProjectSources,
    edges: Vec<DependencyEdge>,
    out_of_scope: Vec<OutOfScopeImport>,
) -> DependencyGraph {
    let ProjectSources {
        files,
        mut problems,
    } = project_data;
    let mut nodes: Vec<PathBuf> = files.keys().cloned().collect();
    let mut added: HashSet<&PathBuf> = HashSet::new();

    for target in edges.iter().filter_map(|edge| edge.target.as_ref()) {
        if !files.contains_key(&target.path) && added.insert(&target.path) {
            nodes.push(target.path.clone());
            problems.push(SourceTreeProblem {
                path: target.path.clone(),
                kind: SourceTreeProblemKind::MissedByWalk,
            });
        }
    }

    // Stable: the records of one path keep the steps' order (walk, read,
    // missed), so the order never depends on the filesystem's.
    problems.sort_by(|a, b| a.path.cmp(&b.path));

    DependencyGraph {
        nodes,
        edges,
        out_of_scope,
        problems,
    }
}

#[cfg(test)]
mod tests {
    use std::{collections::BTreeMap, io};

    use super::*;
    use crate::dependencies::{
        Dependency, SourceLocation, SourcePosition,
        classify_specifier::SpecifierForm,
        describe_source_tree_problem::summarise,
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

        let project_data = ProjectSources {
            files,
            problems: Vec::new(),
        };

        let source = PathBuf::from("src/main.ts");

        let edges = vec![create_edge("src/main.ts", "./utils", "src/utils.ts")];

        let graph = build_graph(project_data, edges, Vec::new());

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

        let project_data = ProjectSources {
            files,
            problems: Vec::new(),
        };

        let graph = build_graph(project_data, Vec::new(), Vec::new());

        assert_eq!(graph.nodes.len(), 1);
        assert!(graph.edges.is_empty());
    }

    fn problem(path: &str, kind: SourceTreeProblemKind) -> SourceTreeProblem {
        SourceTreeProblem {
            path: PathBuf::from(path),
            kind,
        }
    }

    /// A missed target becomes a node and one record, however many imports
    /// reach it. The records come out sorted by path, whatever order the
    /// steps produced them in; records of one path keep the steps' order.
    #[test]
    fn adds_resolved_targets_missing_from_the_source_walk_as_nodes() {
        let denied = || io::Error::from(io::ErrorKind::PermissionDenied);
        let mut files = BTreeMap::new();
        files.insert(PathBuf::from("src/main.ts"), ParsedFile::default());
        files.insert(PathBuf::from("src/utils.ts"), ParsedFile::default());
        files.insert(PathBuf::from("src/z.ts"), ParsedFile::default());

        let project_data = ProjectSources {
            files,
            problems: vec![
                problem(
                    "src/locked/x.ts",
                    SourceTreeProblemKind::EntryNotInspected(denied()),
                ),
                problem("src/a", SourceTreeProblemKind::DirectoryNotListed(denied())),
                problem("src/z.ts", SourceTreeProblemKind::FileNotRead(denied())),
            ],
        };

        let mut unresolved = create_edge("src/main.ts", "./missing", "unused");
        unresolved.target = None;

        let edges = vec![
            create_edge("src/main.ts", "./utils", "src/utils.ts"),
            create_edge("src/main.ts", "./locked/x", "src/locked/x.ts"),
            create_edge("src/main.ts", "./locked/x.js", "src/locked/x.ts"),
            unresolved,
        ];

        let graph = build_graph(project_data, edges, Vec::new());

        let mut nodes = graph.nodes.clone();
        nodes.sort();
        assert_eq!(
            nodes,
            ["src/locked/x.ts", "src/main.ts", "src/utils.ts", "src/z.ts"].map(PathBuf::from)
        );
        assert_eq!(graph.edges.len(), 4);

        let denied = Some(io::ErrorKind::PermissionDenied);
        assert_eq!(
            summarise(&graph.problems),
            [
                ("src/a".to_string(), "DirectoryNotListed", denied),
                ("src/locked/x.ts".to_string(), "EntryNotInspected", denied),
                ("src/locked/x.ts".to_string(), "MissedByWalk", None),
                ("src/z.ts".to_string(), "FileNotRead", denied),
            ]
        );
    }
}
