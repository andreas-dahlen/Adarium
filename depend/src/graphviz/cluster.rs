use crate::{dependencies::DependencyGraph, graphviz::folder_cluster};

pub(super) fn create_cluster(graph: &DependencyGraph) -> String {
    let mut output = String::from("digraph Dependencies {\n");

    let mut cluster_id = 0;

    for folder in &graph.folders {
        if folder
            .parent()
            .is_some_and(|parent| parent.as_os_str().is_empty())
        {
            folder_cluster::write_folder_cluster(&mut output, folder, graph, 4, &mut cluster_id);
        }
    }

    for node in &graph.nodes {
        if node
            .parent()
            .is_some_and(|parent| parent.as_os_str().is_empty())
        {
            output.push_str(&format!("    \"{}\";\n", node.display()));
        }
    }

    for edge in &graph.edges {
        // Unresolved imports have no target node to draw.
        let Some(dependency) = edge.dependency.resolved.as_ref().map(|target| &target.path) else {
            continue;
        };

        output.push_str(&format!(
            "    \"{}\" -> \"{}\"[color=blue, style=dashed, rank=same];\n",
            edge.source.display(),
            dependency.display()
        ));
    }

    output.push_str("}\n");

    output
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::dependencies::{
        Dependency, DependencyEdge, DependencyKind, ResolvedDependency, ResolvedTarget,
        SourceExcerpt, SourceLocation, SourcePosition,
    };

    #[test]
    fn exports_nodes_and_edges() {
        // As `gather_paths` produces it: every parent folder of a node is listed.
        let graph = DependencyGraph {
            nodes: vec![
                PathBuf::from("index.ts"),
                PathBuf::from("src/main.ts"),
                PathBuf::from("src/utils.ts"),
            ],
            folders: vec![PathBuf::from("src")],
            out_of_scope: vec![],
            edges: vec![DependencyEdge {
                source: PathBuf::from("src/main.ts"),
                dependency: ResolvedDependency {
                    dependency: Dependency {
                        source: "./utils".to_owned(),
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
                    resolved: Some(ResolvedTarget {
                        path: PathBuf::from("src/utils.ts"),
                        form: None,
                    }),
                },
            }],
        };

        let output = create_cluster(&graph);

        assert_eq!(
            output,
            concat!(
                "digraph Dependencies {\n",
                "    subgraph cluster_0 {\n",
                "        label = \"src\";\n",
                "        \"src/main.ts\" [label=\"main.ts\"];\n",
                "        \"src/utils.ts\" [label=\"utils.ts\"];\n",
                "    }\n",
                "    \"index.ts\";\n",
                "    \"src/main.ts\" -> \"src/utils.ts\"[color=blue, style=dashed, rank=same];\n",
                "}\n",
            )
        );
    }

    #[test]
    fn skips_unresolved_edges() {
        let position = SourcePosition {
            offset: 0,
            line: 1,
            column: 1,
        };

        let graph = DependencyGraph {
            nodes: vec![PathBuf::from("main.ts")],
            folders: vec![],
            out_of_scope: vec![],
            edges: vec![DependencyEdge {
                source: PathBuf::from("main.ts"),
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
                    resolved: None,
                },
            }],
        };

        let output = create_cluster(&graph);

        assert!(!output.contains("->"), "unexpected edge in:\n{output}");
    }
}
