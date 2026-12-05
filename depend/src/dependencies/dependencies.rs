mod build_graph;
mod classify_specifier;
mod gather_paths;
mod is_excluded;
mod lexical_target;
mod parse_dependencies;
mod project_source;
mod resolve_dependencies;

pub use build_graph::DependencyGraph;

pub use classify_specifier::SpecifierForm;
#[cfg(test)]
pub use resolve_dependencies::ResolvedTarget;
pub use resolve_dependencies::{DependencyEdge, OutOfScopeImport, OutOfScopeReason};

pub use parse_dependencies::{Dependency, SourceLocation, SourcePosition};
#[cfg(test)]
pub use parse_dependencies::{DependencyKind, SourceExcerpt};

use std::path::{Path, PathBuf};

use parse_dependencies::parse_dependencies;
use project_source::build_project_source_data;
use resolve_dependencies::resolve_file_dependencies;

use build_graph::build_graph;
use is_excluded::has_excluded_component;
pub use is_excluded::nested_root_containing;
use resolve_dependencies::resolve_dependencies;

/// `exclusions` are folder or file names skipped anywhere in the tree.
/// Excluded files are outside the analysis: they are not nodes, and imports
/// into them are neither edges nor `out_of_scope` entries.
/// `excluded_paths` are paths relative to `root` whose whole subtree is
/// skipped; imports into them are reported in `out_of_scope`, like imports
/// that leave `root`, and never become edges.
///
/// Every resolved edge target is a node.
pub fn create_dependency_graph(
    root: &Path,
    exclusions: &[String],
    excluded_paths: &[PathBuf],
) -> Result<DependencyGraph, Box<dyn std::error::Error + Send + Sync>> {
    let project_data = build_project_source_data(root, exclusions, excluded_paths)?;

    let resolution = resolve_dependencies(root, &project_data, exclusions, excluded_paths);

    Ok(build_graph(
        &project_data,
        resolution.edges,
        resolution.out_of_scope,
    ))
}

pub struct FileGraph {
    pub source: PathBuf,
    /// The file's relative dependencies; each edge's `source` is `source`.
    pub edges: Vec<DependencyEdge>,
    /// Imports that leave the project. They are not in `edges`.
    pub out_of_scope: Vec<OutOfScopeImport>,
}

/// Analyses one file from its in-memory `source`, with the same `exclusions`
/// and `excluded_paths` as `create_dependency_graph`. A file that is itself
/// excluded is outside the analysis and has no dependencies or warnings.
pub fn create_file_graph(
    root: &Path,
    relative_path: &Path,
    source: &str,
    exclusions: &[String],
    excluded_paths: &[PathBuf],
) -> Result<FileGraph, Box<dyn std::error::Error + Send + Sync>> {
    if has_excluded_component(relative_path, exclusions) {
        return Ok(FileGraph {
            source: relative_path.to_path_buf(),
            edges: Vec::new(),
            out_of_scope: Vec::new(),
        });
    }

    let file_data = parse_dependencies(source, relative_path);

    let resolution = resolve_file_dependencies(
        root,
        relative_path,
        &file_data.dependencies,
        exclusions,
        excluded_paths,
    );

    Ok(FileGraph {
        source: relative_path.to_path_buf(),
        edges: resolution.edges,
        out_of_scope: resolution.out_of_scope,
    })
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    /// The CLI prints diagnostics in graph order, so it must not depend on
    /// the order of the walk or of a hash map.
    #[test]
    fn the_graph_is_ordered_by_source_path_then_position() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("project");
        fs::create_dir_all(root.join("src")).unwrap();
        fs::write(temp.path().join("outside.ts"), "").unwrap();
        fs::write(root.join("src/t.ts"), "").unwrap();
        fs::write(root.join("src/u.ts"), "").unwrap();

        // Written in reverse order, each with two edges and one import that
        // leaves the project.
        let sources = ["f", "e", "d", "c", "b", "a"];
        for name in sources {
            fs::write(
                root.join(format!("src/{name}.ts")),
                "import './u';\nimport '../../outside';\nimport './t';\n",
            )
            .unwrap();
        }

        let graph = create_dependency_graph(&root, &[], &[]).unwrap();

        let path = |name: &str| PathBuf::from(format!("src/{name}.ts"));
        let edges: Vec<_> = graph
            .edges
            .iter()
            .map(|edge| (edge.source.clone(), edge.dependency.specifier.as_str()))
            .collect();
        let expected_edges: Vec<_> = ["a", "b", "c", "d", "e", "f"]
            .iter()
            .flat_map(|name| [(path(name), "./u"), (path(name), "./t")])
            .collect();
        assert_eq!(edges, expected_edges);

        let out_of_scope: Vec<_> = graph
            .out_of_scope
            .iter()
            .map(|i| i.source.clone())
            .collect();
        assert_eq!(out_of_scope, ["a", "b", "c", "d", "e", "f"].map(path));

        assert_eq!(
            graph.nodes,
            ["a", "b", "c", "d", "e", "f", "t", "u"].map(path)
        );
    }

    #[test]
    fn excluded_documents_have_no_dependencies_or_warnings() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        fs::create_dir_all(root.join("src/generated")).unwrap();
        fs::write(root.join("src/util.ts"), "").unwrap();

        let source = "import { u } from \"../util\";\nimport { x } from \"../../../outside\";\n";

        let excluded = create_file_graph(
            root,
            Path::new("src/generated/api.ts"),
            source,
            &["generated"].map(String::from),
            &[],
        )
        .unwrap();

        assert!(excluded.edges.is_empty());
        assert!(excluded.out_of_scope.is_empty());

        // The same document is analysed when nothing excludes it.
        let included =
            create_file_graph(root, Path::new("src/generated/api.ts"), source, &[], &[]).unwrap();

        assert_eq!(included.edges.len(), 1);
        assert_eq!(included.out_of_scope.len(), 1);
    }

    /// Every resolved edge target is a node, and nothing excluded is a node
    /// or an edge target, whatever the walk skipped or failed to read.
    #[test]
    fn resolved_targets_are_nodes_and_excluded_files_are_neither() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let write = |path: &str, contents: &[u8]| {
            let path = root.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, contents).unwrap();
        };

        write(
            "src/main.ts",
            concat!(
                "import { a } from \"./generated/api\";\n",
                "import { m } from \"./generated/missing\";\n",
                "import { d } from \"./dist/bundle\";\n",
                "import { b } from \"./bad\";\n",
                "import { l } from \"./link\";\n",
                "import { r } from \"./linkdir/r\";\n",
                "import { c } from \"../packages/child/c\";\n",
                "import { x } from \"./locked/x\";\n",
                "import { u } from \"./util\";\n",
            )
            .as_bytes(),
        );
        write("src/util.ts", b"export const u = 1;");
        write("src/generated/api.ts", b"import { u } from \"../util\";");
        write("src/dist/bundle.ts", b"export const d = 1;");
        write("src/bad.ts", b"export const b = \"\xff\xfe\";");
        write("src/real/r.ts", b"export const r = 1;");
        write("src/locked/x.ts", b"export const x = 1;");
        write("packages/child/c.ts", b"export const c = 1;");

        #[cfg(unix)]
        {
            std::os::unix::fs::symlink("real/r.ts", root.join("src/link.ts")).unwrap();
            std::os::unix::fs::symlink("real", root.join("src/linkdir")).unwrap();
        }

        // A directory the walk can't list, though its files can be opened.
        #[cfg(unix)]
        let set_mode = |mode: u32| {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(root.join("src/locked"), fs::Permissions::from_mode(mode)).unwrap();
        };
        #[cfg(unix)]
        set_mode(0o311);

        let exclusions = ["generated", "dist"].map(String::from);
        let graph = create_dependency_graph(root, &exclusions, &[PathBuf::from("packages/child")]);

        // Restored before any assertion, so the tempdir can always be removed.
        #[cfg(unix)]
        set_mode(0o755);

        let graph = graph.unwrap();

        for edge in &graph.edges {
            if let Some(target) = &edge.target {
                assert!(
                    graph.nodes.contains(&target.path),
                    "resolved target {} is not a node",
                    target.path.display()
                );
                assert!(!has_excluded_component(&target.path, &exclusions));
            }
        }
        for node in &graph.nodes {
            assert!(
                !has_excluded_component(node, &exclusions),
                "excluded file {} is a node",
                node.display()
            );
        }

        let mut targets: Vec<_> = graph
            .edges
            .iter()
            .filter(|edge| edge.source == Path::new("src/main.ts"))
            .map(|edge| {
                edge.target
                    .as_ref()
                    .map(|target| target.path.display().to_string())
            })
            .collect();
        targets.sort();

        let mut expected = vec![
            Some("src/bad.ts".to_string()),
            Some("src/locked/x.ts".to_string()),
            Some("src/util.ts".to_string()),
        ];
        #[cfg(unix)]
        expected.extend([
            Some("src/real/r.ts".to_string()),
            Some("src/real/r.ts".to_string()),
        ]);
        expected.sort();

        assert_eq!(targets, expected);
        assert!(graph.nodes.contains(&PathBuf::from("src/bad.ts")));
        // The walk doesn't follow symlinks: only the real file is a node.
        #[cfg(unix)]
        for link in ["src/link.ts", "src/linkdir/r.ts"] {
            assert!(
                !graph.nodes.contains(&PathBuf::from(link)),
                "{link} is a node"
            );
        }
        assert_eq!(graph.out_of_scope.len(), 1);
        assert_eq!(
            graph.out_of_scope[0].reason,
            OutOfScopeReason::ExcludedPath(PathBuf::from("packages/child"))
        );
    }
}
