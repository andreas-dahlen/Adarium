use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Component, Path},
};

use crate::{
    config::{DependConfig, NamespaceDeclaration, NamespaceRule, SpecifierPolicy},
    dependencies::DependencyGraph,
};

/// Builds a configuration that declares every file taking part in at least
/// one edge of the graph (which only contains project-internal source files)
/// as its own file namespace, with one rule per importing file allowing
/// exactly the files it imports today.
///
/// Namespaces are the `/`-separated project-relative paths; patterns are the
/// same paths with glob meta-characters escaped. Output is sorted.
pub fn generate_file_declarations(graph: &DependencyGraph) -> DependConfig {
    let mut included: BTreeSet<String> = BTreeSet::new();
    let mut imports: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();

    for edge in &graph.edges {
        // Unresolved imports have no file to declare or allow.
        let Some(dependency) = edge.target.as_ref().map(|target| &target.path) else {
            continue;
        };

        let (Some(source), Some(dependency)) =
            (normalize_path(&edge.source), normalize_path(dependency))
        else {
            log::warn!(
                "Skipping import from '{}' to '{}': path is not valid UTF-8",
                edge.source.display(),
                dependency.display()
            );
            continue;
        };

        included.insert(source.clone());
        included.insert(dependency.clone());
        imports.entry(source).or_default().insert(dependency);
    }

    let files = included
        .into_iter()
        .map(|path| NamespaceDeclaration {
            patterns: vec![globset::escape(&path)],
            namespace: path,
        })
        .collect();

    let rules = imports
        .into_iter()
        .map(|(source, dependencies)| NamespaceRule {
            namespaces: vec![source],
            allow_imports: dependencies.into_iter().collect(),
        })
        .collect();

    DependConfig {
        specifier_policy: SpecifierPolicy::default(),
        folders: Vec::new(),
        files,
        rules,
    }
}

/// Joins the path's components with `/`, whatever the platform separator.
///
/// Strict on purpose: `None` for a component that isn't valid UTF-8 (or
/// isn't a plain name), because a namespace written from it would not match
/// the file. The API's `path_to_id` is total instead and percent-encodes such
/// bytes; the two are separate policies, not one rule twice.
fn normalize_path(path: &Path) -> Option<String> {
    let parts: Option<Vec<&str>> = path
        .components()
        .map(|component| match component {
            Component::Normal(part) => part.to_str(),
            _ => None,
        })
        .collect();

    Some(parts?.join("/"))
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use globset::Glob;

    use super::*;
    use crate::dependencies::{
        Dependency, DependencyEdge, DependencyKind, ResolvedTarget, SourceExcerpt, SourceLocation,
        SourcePosition,
    };

    fn edge(source: &str, dependency: &str) -> DependencyEdge {
        let mut edge = unresolved_edge(source, dependency);
        edge.target = Some(ResolvedTarget {
            path: PathBuf::from(dependency),
            form: None,
        });
        edge
    }

    fn unresolved_edge(source: &str, specifier: &str) -> DependencyEdge {
        let position = SourcePosition {
            offset: 0,
            line: 1,
            column: 1,
        };

        DependencyEdge {
            source: PathBuf::from(source),
            dependency: Dependency {
                specifier: format!("./{specifier}"),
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
            target: None,
        }
    }

    fn graph(nodes: &[&str], edges: Vec<DependencyEdge>) -> DependencyGraph {
        DependencyGraph {
            nodes: nodes.iter().map(PathBuf::from).collect(),
            edges,
            out_of_scope: vec![],
            problems: vec![],
        }
    }

    fn declared(config: &DependConfig) -> Vec<&str> {
        config
            .files
            .iter()
            .map(|file| file.namespace.as_str())
            .collect()
    }

    fn rules(config: &DependConfig) -> Vec<(&str, Vec<&str>)> {
        config
            .rules
            .iter()
            .map(|rule| {
                assert_eq!(rule.namespaces.len(), 1);
                (
                    rule.namespaces[0].as_str(),
                    rule.allow_imports.iter().map(String::as_str).collect(),
                )
            })
            .collect()
    }

    #[test]
    fn declares_participating_files_and_their_imports() {
        let config = generate_file_declarations(&graph(
            &["src/main.ts", "src/utils.ts"],
            vec![edge("src/main.ts", "src/utils.ts")],
        ));

        assert!(config.folders.is_empty());
        assert_eq!(declared(&config), vec!["src/main.ts", "src/utils.ts"]);
        assert_eq!(config.files[0].patterns, vec!["src/main.ts"]);
        assert_eq!(rules(&config), vec![("src/main.ts", vec!["src/utils.ts"])]);
    }

    #[test]
    fn declares_files_with_only_incoming_dependencies_without_a_rule() {
        let config =
            generate_file_declarations(&graph(&["a.ts", "leaf.ts"], vec![edge("a.ts", "leaf.ts")]));

        assert!(declared(&config).contains(&"leaf.ts"));
        assert!(
            rules(&config)
                .iter()
                .all(|(source, _)| *source != "leaf.ts")
        );
    }

    #[test]
    fn excludes_disconnected_files() {
        let config = generate_file_declarations(&graph(
            &["a.ts", "b.ts", "lonely.ts", "README.md"],
            vec![edge("a.ts", "b.ts")],
        ));

        assert_eq!(declared(&config), vec!["a.ts", "b.ts"]);
    }

    #[test]
    fn skips_unresolved_imports() {
        let config = generate_file_declarations(&graph(
            &["a.ts", "b.ts", "c.ts"],
            vec![
                edge("a.ts", "b.ts"),
                unresolved_edge("a.ts", "missing.js"),
                unresolved_edge("c.ts", "missing.js"),
            ],
        ));

        assert_eq!(declared(&config), vec!["a.ts", "b.ts"]);
        assert_eq!(rules(&config), vec![("a.ts", vec!["b.ts"])]);
    }

    #[test]
    fn removes_duplicate_dependencies() {
        let config = generate_file_declarations(&graph(
            &["a.ts", "b.ts"],
            vec![edge("a.ts", "b.ts"), edge("a.ts", "b.ts")],
        ));

        assert_eq!(declared(&config), vec!["a.ts", "b.ts"]);
        assert_eq!(rules(&config), vec![("a.ts", vec!["b.ts"])]);
    }

    #[test]
    fn orders_output_deterministically() {
        let edges = || {
            vec![
                edge("src/z.ts", "src/b.ts"),
                edge("src/a.ts", "src/z.ts"),
                edge("src/z.ts", "src/a.ts"),
                edge("src/a.ts", "src/b.ts"),
            ]
        };
        let mut reversed = edges();
        reversed.reverse();

        let forward = generate_file_declarations(&graph(&[], edges()));
        let backward = generate_file_declarations(&graph(&[], reversed));

        assert_eq!(declared(&forward), vec!["src/a.ts", "src/b.ts", "src/z.ts"]);
        assert_eq!(
            rules(&forward),
            vec![
                ("src/a.ts", vec!["src/b.ts", "src/z.ts"]),
                ("src/z.ts", vec!["src/a.ts", "src/b.ts"]),
            ]
        );
        assert_eq!(declared(&forward), declared(&backward));
        assert_eq!(rules(&forward), rules(&backward));
    }

    #[test]
    fn escapes_glob_meta_characters_in_patterns() {
        let path = "src/pages/[slug]/{id}*?.tsx";
        let config = generate_file_declarations(&graph(&[], vec![edge("src/main.ts", path)]));

        let file = config
            .files
            .iter()
            .find(|file| file.namespace == path)
            .unwrap();

        assert_eq!(
            file.patterns,
            vec!["src/pages/[[]slug[]]/[{]id[}][*][?].tsx"]
        );

        let matcher = Glob::new(&file.patterns[0]).unwrap().compile_matcher();
        assert!(matcher.is_match(path));
        assert!(!matcher.is_match("src/pages/s/{id}*?.tsx"));
        assert!(!matcher.is_match("src/pages/[slug]/{id}xy.tsx"));
    }
}
