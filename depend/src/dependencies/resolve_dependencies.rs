use std::path::{Path, PathBuf};

use oxc_resolver::{ResolveOptions, Resolver};

use crate::dependencies::{
    classify_specifier::{SpecifierForm, classify_specifier},
    is_excluded::{has_excluded_component, nested_root_containing},
    lexical_target::lexical_target,
    parse_dependencies::{Dependency, is_source_file},
    project_source::ProjectSources,
};

/// One relative dependency of a project file: an edge of the graph.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DependencyEdge {
    /// Project-relative path of the file that has the dependency.
    pub source: PathBuf,
    /// The dependency as it is written in `source`.
    pub dependency: Dependency,
    /// The file the dependency resolves to, or `None` when the relative
    /// import could not be resolved to any file.
    pub target: Option<ResolvedTarget>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedTarget {
    /// Project-relative path of the resolved source file.
    pub path: PathBuf,
    /// How the specifier was written relative to `path`. `None` when the
    /// resolution matches none of the known forms (for example because the
    /// resolver followed a symlink).
    pub form: Option<SpecifierForm>,
}

/// A relative import that leaves the project being analysed. It is not a
/// graph edge and takes no part in namespace analysis. Callers present it as
/// a scope warning; the name states the fact, because `dependencies/` knows
/// nothing about warnings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutOfScopeImport {
    pub source: PathBuf,
    pub dependency: Dependency,
    pub reason: OutOfScopeReason,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OutOfScopeReason {
    OutsideRoot,
    /// The import points into this excluded path (relative to the root).
    ExcludedPath(PathBuf),
}

pub(super) struct FileResolution {
    pub edges: Vec<DependencyEdge>,
    pub out_of_scope: Vec<OutOfScopeImport>,
}

pub(super) struct ProjectResolution {
    pub edges: Vec<DependencyEdge>,
    pub out_of_scope: Vec<OutOfScopeImport>,
}

/// Extensions appended to extensionless specifiers, in priority order.
pub(super) const EXTENSIONS: &[&str] =
    &[".ts", ".tsx", ".js", ".jsx", ".mts", ".cts", ".mjs", ".cjs"];

/// TypeScript-style substitution: a specifier naming the emitted JavaScript
/// file resolves to its TypeScript source. The original extension comes last
/// so plain JavaScript files still resolve.
pub(super) const EXTENSION_ALIASES: &[(&str, &[&str])] = &[
    (".js", &[".ts", ".tsx", ".js", ".jsx"]),
    (".jsx", &[".tsx", ".jsx"]),
    (".mjs", &[".mts", ".mjs"]),
    (".cjs", &[".cts", ".cjs"]),
];

/// Extensions of files that are never graph nodes. An unresolved import with
/// one of these extensions is ignored, like a resolved one would be.
const KNOWN_NON_SOURCE_EXTENSIONS: &[&str] = &[
    "css", "scss", "sass", "less", "styl", //
    "json", "json5", "yaml", "yml", "toml", "csv", "xml", "txt", "md", "mdx", "graphql",
    "gql", //
    "svg", "png", "jpg", "jpeg", "gif", "webp", "avif", "ico", "bmp", //
    "woff", "woff2", "ttf", "otf", "eot", //
    "mp3", "mp4", "wav", "webm", "ogg", //
    "wasm", "html", "vue", "svelte", "astro",
];

fn create_resolver() -> Resolver {
    let options = ResolveOptions {
        extensions: EXTENSIONS
            .iter()
            .map(|extension| extension.to_string())
            .collect(),
        extension_alias: EXTENSION_ALIASES
            .iter()
            .map(|(extension, candidates)| {
                (
                    extension.to_string(),
                    candidates
                        .iter()
                        .map(|candidate| candidate.to_string())
                        .collect(),
                )
            })
            .collect(),
        ..ResolveOptions::default()
    };

    Resolver::new(options)
}

/// `exclusions` are the names skipped anywhere in the tree (see
/// `has_excluded_component`). Imports into them are ignored: they are not
/// edges and not scope warnings. `excluded_paths` are nested project roots;
/// imports into them are scope warnings.
pub(super) fn resolve_file_dependencies(
    root: &Path,
    source_path: &Path,
    dependencies: &[Dependency],
    exclusions: &[String],
    excluded_paths: &[PathBuf],
) -> FileResolution {
    let resolver = create_resolver();
    resolve_dependencies_for_file(
        root,
        source_path,
        dependencies,
        exclusions,
        excluded_paths,
        &resolver,
    )
}

pub(super) fn resolve_dependencies(
    root: &Path,
    project_data: &ProjectSources,
    exclusions: &[String],
    excluded_paths: &[PathBuf],
) -> ProjectResolution {
    let resolver = create_resolver();
    let mut resolution = ProjectResolution {
        edges: Vec::new(),
        out_of_scope: Vec::new(),
    };

    for (path, data) in &project_data.files {
        let mut file = resolve_dependencies_for_file(
            root,
            path,
            &data.dependencies,
            exclusions,
            excluded_paths,
            &resolver,
        );

        resolution.edges.append(&mut file.edges);
        resolution.out_of_scope.append(&mut file.out_of_scope);
    }

    resolution
}

fn resolve_dependencies_for_file(
    root: &Path,
    source_path: &Path,
    dependencies: &[Dependency],
    exclusions: &[String],
    excluded_paths: &[PathBuf],
    resolver: &Resolver,
) -> FileResolution {
    let mut resolution = FileResolution {
        edges: Vec::new(),
        out_of_scope: Vec::new(),
    };

    let Some(parent) = source_path.parent() else {
        return resolution;
    };

    let base_directory = root.join(parent);

    let mut out_of_scope = |dependency: &Dependency, reason: OutOfScopeReason| {
        resolution.out_of_scope.push(OutOfScopeImport {
            source: source_path.to_path_buf(),
            dependency: dependency.clone(),
            reason,
        });
    };

    let mut edges = Vec::new();

    for dependency in dependencies {
        if !dependency.specifier.starts_with('.') {
            continue;
        }

        match resolver.resolve(&base_directory, &dependency.specifier) {
            Ok(resolved) => {
                let absolute_path = resolved.path();

                // The graph only contains supported source files; other
                // files are ignored wherever they are.
                if !is_source_file(absolute_path) {
                    continue;
                }

                let Ok(relative_path) = absolute_path.strip_prefix(root) else {
                    out_of_scope(dependency, OutOfScopeReason::OutsideRoot);
                    continue;
                };

                // Excluded subtrees are outside the project, like paths
                // outside the root.
                if let Some(reason) = excluded_reason(relative_path, excluded_paths) {
                    out_of_scope(dependency, reason);
                    continue;
                }

                // Excluded files are outside the analysis altogether: the
                // import is neither an edge nor a scope warning.
                if has_excluded_component(relative_path, exclusions) {
                    log::debug!(
                        "Ignoring import '{}' from '{}': it resolves to excluded '{}'",
                        dependency.specifier,
                        source_path.display(),
                        relative_path.display()
                    );
                    continue;
                }

                let resolved_path = relative_path.to_path_buf();

                // A self-import crosses no boundary, so it is not analysed
                // (`docs/doc.design.md`, *Analysed Imports*). Both paths are real
                // paths, so a self-import through a symlink is caught too.
                if resolved_path == source_path {
                    log::debug!(
                        "Ignoring import '{}' from '{}': it resolves to the importing file itself",
                        dependency.specifier,
                        source_path.display()
                    );
                    continue;
                }

                if !absolute_path.is_file() {
                    continue;
                }

                let form = classify_specifier(parent, &dependency.specifier, &resolved_path);

                if form.is_none() {
                    log::debug!(
                        "Could not classify import '{}' from '{}' resolving to '{}'",
                        dependency.specifier,
                        source_path.display(),
                        resolved_path.display()
                    );
                }

                edges.push(DependencyEdge {
                    source: source_path.to_path_buf(),
                    dependency: dependency.clone(),
                    target: Some(ResolvedTarget {
                        path: resolved_path,
                        form,
                    }),
                });
            }
            Err(error) => {
                if has_known_non_source_extension(&dependency.specifier) {
                    log::debug!(
                        "Ignoring unresolved import '{}' from '{}': {}",
                        dependency.specifier,
                        source_path.display(),
                        error
                    );
                    continue;
                }

                let target = lexical_target(parent, &dependency.specifier);

                let reason = match &target {
                    None => Some(OutOfScopeReason::OutsideRoot),
                    Some(target) => excluded_reason(target, excluded_paths),
                };

                if let Some(reason) = reason {
                    out_of_scope(dependency, reason);
                    continue;
                }

                if target.is_some_and(|target| has_excluded_component(&target, exclusions)) {
                    log::debug!(
                        "Ignoring unresolved import '{}' from '{}': it points into an excluded path",
                        dependency.specifier,
                        source_path.display()
                    );
                    continue;
                }

                log::debug!(
                    "Could not resolve import '{}' from '{}': {}",
                    dependency.specifier,
                    source_path.display(),
                    error
                );

                edges.push(DependencyEdge {
                    source: source_path.to_path_buf(),
                    dependency: dependency.clone(),
                    target: None,
                });
            }
        }
    }

    resolution.edges = edges;
    resolution
}

fn excluded_reason(relative_path: &Path, excluded_paths: &[PathBuf]) -> Option<OutOfScopeReason> {
    nested_root_containing(relative_path, excluded_paths)
        .map(|root| OutOfScopeReason::ExcludedPath(root.clone()))
}

fn has_known_non_source_extension(specifier: &str) -> bool {
    let path = specifier.split(['?', '#']).next().unwrap_or_default();

    Path::new(path)
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            KNOWN_NON_SOURCE_EXTENSIONS
                .iter()
                .any(|known| known.eq_ignore_ascii_case(extension))
        })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use crate::dependencies::{
        SourceLocation, SourcePosition,
        parse_dependencies::{DependencyKind, ParsedFile, SourceExcerpt},
    };

    use super::*;

    fn create_dependency(source: &str) -> Dependency {
        Dependency {
            specifier: source.to_owned(),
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
        }
    }

    fn create_project_source_data(root: &Path) -> ProjectSources {
        let src = root.join("src");

        std::fs::create_dir_all(src.join("utils")).unwrap();
        std::fs::create_dir_all(src.join("components")).unwrap();

        std::fs::write(src.join("main.ts"), "").unwrap();
        std::fs::write(src.join("utils/date.ts"), "").unwrap();
        std::fs::write(src.join("components/Button.tsx"), "").unwrap();

        let mut files = BTreeMap::new();

        files.insert(
            PathBuf::from("src/main.ts"),
            ParsedFile {
                dependencies: vec![
                    create_dependency("./utils/date"),
                    create_dependency("./components/Button"),
                    create_dependency("vue"),
                ],
            },
        );

        files.insert(PathBuf::from("src/utils/date.ts"), ParsedFile::default());

        files.insert(
            PathBuf::from("src/components/Button.tsx"),
            ParsedFile::default(),
        );

        ProjectSources {
            files,
            problems: Vec::new(),
        }
    }

    fn resolve(
        root: &Path,
        source: &str,
        specifiers: &[&str],
        excluded_paths: &[&str],
    ) -> FileResolution {
        resolve_excluding(root, source, specifiers, &[], excluded_paths)
    }

    fn resolve_excluding(
        root: &Path,
        source: &str,
        specifiers: &[&str],
        exclusions: &[String],
        excluded_paths: &[&str],
    ) -> FileResolution {
        let dependencies: Vec<_> = specifiers.iter().map(|s| create_dependency(s)).collect();
        let excluded_paths: Vec<_> = excluded_paths.iter().map(PathBuf::from).collect();

        resolve_file_dependencies(
            root,
            Path::new(source),
            &dependencies,
            exclusions,
            &excluded_paths,
        )
    }

    /// The edges whose source is `source`, in resolution order.
    fn from_source(edges: &[DependencyEdge], source: &str) -> Vec<DependencyEdge> {
        edges
            .iter()
            .filter(|edge| edge.source == Path::new(source))
            .cloned()
            .collect()
    }

    fn resolved_paths(edges: &[DependencyEdge]) -> Vec<(&str, Option<&Path>)> {
        edges
            .iter()
            .map(|edge| {
                (
                    edge.dependency.specifier.as_str(),
                    edge.target.as_ref().map(|target| target.path.as_path()),
                )
            })
            .collect()
    }

    fn resolved_forms(edges: &[DependencyEdge]) -> Vec<(&str, Option<SpecifierForm>)> {
        edges
            .iter()
            .map(|edge| {
                (
                    edge.dependency.specifier.as_str(),
                    edge.target.as_ref().and_then(|target| target.form),
                )
            })
            .collect()
    }

    fn out_of_scope(imports: &[OutOfScopeImport]) -> Vec<(&str, OutOfScopeReason)> {
        imports
            .iter()
            .map(|import| (import.dependency.specifier.as_str(), import.reason.clone()))
            .collect()
    }

    fn excluded(path: &str) -> OutOfScopeReason {
        OutOfScopeReason::ExcludedPath(PathBuf::from(path))
    }

    #[test]
    fn resolves_relative_imports() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let project_data = create_project_source_data(root);

        let resolution = resolve_dependencies(root, &project_data, &[], &[]);

        let resolved = from_source(&resolution.edges, "src/main.ts");

        assert_eq!(
            resolved_paths(&resolved),
            vec![
                ("./utils/date", Some(Path::new("src/utils/date.ts"))),
                (
                    "./components/Button",
                    Some(Path::new("src/components/Button.tsx"))
                ),
            ]
        );
        assert!(resolution.out_of_scope.is_empty());
    }

    #[test]
    fn resolves_single_file_dependencies() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        create_project_source_data(root);

        let resolution = resolve(
            root,
            "src/main.ts",
            &["./utils/date", "./components/Button", "vue"],
            &[],
        );

        assert_eq!(
            resolved_paths(&resolution.edges),
            vec![
                ("./utils/date", Some(Path::new("src/utils/date.ts"))),
                (
                    "./components/Button",
                    Some(Path::new("src/components/Button.tsx"))
                ),
            ]
        );
    }

    #[test]
    fn ignores_external_imports() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let mut project_data = create_project_source_data(root);

        project_data.files.insert(
            PathBuf::from("src/main.ts"),
            ParsedFile {
                dependencies: vec![create_dependency("vue")],
            },
        );

        let resolution = resolve_dependencies(root, &project_data, &[], &[]);

        assert!(resolution.edges.is_empty());
        assert!(resolution.out_of_scope.is_empty());
    }

    #[test]
    fn reports_resolved_imports_into_excluded_paths_as_out_of_scope() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let project_data = create_project_source_data(root);

        let resolution =
            resolve_dependencies(root, &project_data, &[], &[PathBuf::from("src/utils")]);

        let resolved = from_source(&resolution.edges, "src/main.ts");

        assert_eq!(
            resolved_paths(&resolved),
            vec![(
                "./components/Button",
                Some(Path::new("src/components/Button.tsx"))
            )]
        );
        assert_eq!(
            out_of_scope(&resolution.out_of_scope),
            vec![("./utils/date", excluded("src/utils"))]
        );
        assert_eq!(
            resolution.out_of_scope[0].source,
            PathBuf::from("src/main.ts")
        );
    }

    #[test]
    fn reports_resolved_imports_outside_the_project_root() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("project");
        create_project_source_data(&root);

        let shared = temp.path().join("shared");
        std::fs::create_dir_all(&shared).unwrap();
        std::fs::write(shared.join("x.ts"), "").unwrap();
        std::fs::write(shared.join("styles.css"), "").unwrap();

        let resolution = resolve(
            &root,
            "src/main.ts",
            &["../../shared/x.ts", "../../shared/styles.css"],
            &[],
        );

        assert!(resolution.edges.is_empty());
        // Non-source files are ignored wherever they are.
        assert_eq!(
            out_of_scope(&resolution.out_of_scope),
            vec![("../../shared/x.ts", OutOfScopeReason::OutsideRoot)]
        );
    }

    #[test]
    fn keeps_unresolved_imports() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let mut project_data = create_project_source_data(root);

        project_data.files.insert(
            PathBuf::from("src/main.ts"),
            ParsedFile {
                dependencies: vec![
                    create_dependency("./missing"),
                    create_dependency("./missing.js"),
                    create_dependency("./missing.service"),
                ],
            },
        );

        let resolution = resolve_dependencies(root, &project_data, &[], &[]);

        let resolved = from_source(&resolution.edges, "src/main.ts");

        assert_eq!(
            resolved_paths(&resolved),
            vec![
                ("./missing", None),
                ("./missing.js", None),
                ("./missing.service", None),
            ]
        );
        assert!(resolution.out_of_scope.is_empty());
    }

    #[test]
    fn ignores_unresolved_non_source_imports() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        create_project_source_data(root);

        let resolution = resolve(
            root,
            "src/main.ts",
            &[
                "./missing.css",
                "./icon.SVG?react",
                "./data.json#fragment",
                // Non-source is checked before scope.
                "../../outside/missing.css",
            ],
            &[],
        );

        assert!(resolution.edges.is_empty());
        assert!(resolution.out_of_scope.is_empty());
    }

    #[test]
    fn reports_unresolved_imports_outside_the_project_root() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        create_project_source_data(root);

        let resolution = resolve(
            root,
            "src/main.ts",
            &[
                // One level above the root.
                "../../missing.js",
                // Leaves the root, then re-enters a same-named folder lexically.
                "../../outside/src/missing.js",
            ],
            &[],
        );

        assert!(resolution.edges.is_empty());
        assert_eq!(
            out_of_scope(&resolution.out_of_scope),
            vec![
                ("../../missing.js", OutOfScopeReason::OutsideRoot),
                (
                    "../../outside/src/missing.js",
                    OutOfScopeReason::OutsideRoot
                ),
            ]
        );
    }

    #[test]
    fn reports_unresolved_imports_into_nested_projects() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        create_project_source_data(root);

        // `src/utils` is a nested project, passed as an excluded path.
        let resolution = resolve(
            root,
            "src/components/Button.tsx",
            &["../utils/missing.js", "../utils", "./missing.js"],
            &["src/utils"],
        );

        assert_eq!(
            resolved_paths(&resolution.edges),
            vec![("./missing.js", None)]
        );
        // `../utils` resolves (to nothing inside the excluded path) or not;
        // either way it points into the nested project.
        assert_eq!(
            out_of_scope(&resolution.out_of_scope),
            vec![
                ("../utils/missing.js", excluded("src/utils")),
                ("../utils", excluded("src/utils")),
            ]
        );
    }

    #[test]
    fn keeps_unresolved_parent_imports_inside_the_project() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        create_project_source_data(root);

        let resolution = resolve(
            root,
            "src/components/Button.tsx",
            &["../missing.js", "../../missing.js", "./../utils/./missing"],
            &[],
        );

        assert_eq!(
            resolved_paths(&resolution.edges),
            vec![
                ("../missing.js", None),
                ("../../missing.js", None),
                ("./../utils/./missing", None),
            ]
        );
        assert!(resolution.out_of_scope.is_empty());
    }

    #[test]
    fn substitutes_typescript_extensions() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        create_project_source_data(root);

        for file in ["a.ts", "b.tsx", "c.tsx", "d.mts", "e.cts", "plain.js"] {
            std::fs::write(root.join("src").join(file), "").unwrap();
        }

        let resolution = resolve(
            root,
            "src/main.ts",
            &[
                "./a.js",
                "./b.js",
                "./c.jsx",
                "./d.mjs",
                "./e.cjs",
                "./plain.js",
            ],
            &[],
        );

        assert_eq!(
            resolved_paths(&resolution.edges),
            vec![
                ("./a.js", Some(Path::new("src/a.ts"))),
                ("./b.js", Some(Path::new("src/b.tsx"))),
                ("./c.jsx", Some(Path::new("src/c.tsx"))),
                ("./d.mjs", Some(Path::new("src/d.mts"))),
                ("./e.cjs", Some(Path::new("src/e.cts"))),
                ("./plain.js", Some(Path::new("src/plain.js"))),
            ]
        );
        assert_eq!(
            resolved_forms(&resolution.edges),
            vec![
                ("./a.js", Some(SpecifierForm::Substituted)),
                ("./b.js", Some(SpecifierForm::Substituted)),
                ("./c.jsx", Some(SpecifierForm::Substituted)),
                ("./d.mjs", Some(SpecifierForm::Substituted)),
                ("./e.cjs", Some(SpecifierForm::Substituted)),
                ("./plain.js", Some(SpecifierForm::Exact)),
            ]
        );
    }

    #[test]
    fn classifies_resolved_imports() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        create_project_source_data(root);

        std::fs::write(root.join("src/utils/index.ts"), "").unwrap();

        let resolution = resolve(
            root,
            "src/main.ts",
            &[
                "./utils/date.ts",
                "./utils/date.js",
                "./utils/date",
                "./utils",
                "./components/Button.tsx",
                "./components/Button",
                "./missing",
            ],
            &[],
        );

        assert_eq!(
            resolved_forms(&resolution.edges),
            vec![
                ("./utils/date.ts", Some(SpecifierForm::Exact)),
                ("./utils/date.js", Some(SpecifierForm::Substituted)),
                ("./utils/date", Some(SpecifierForm::Inferred)),
                ("./utils", Some(SpecifierForm::DirectoryIndex)),
                ("./components/Button.tsx", Some(SpecifierForm::Exact)),
                ("./components/Button", Some(SpecifierForm::Inferred)),
                // Unresolved imports have no target, so no form.
                ("./missing", None),
            ]
        );
        assert!(resolution.edges[6].target.is_none());
    }

    #[test]
    fn ignores_self_imports() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        create_project_source_data(root);

        let resolution = resolve(
            root,
            "src/main.ts",
            &["./main.ts", "./main", "../src/main.js"],
            &[],
        );

        assert!(resolution.edges.is_empty());
        assert!(resolution.out_of_scope.is_empty());
    }

    /// `.` and `./index` from an `index.ts` resolve to that same file.
    #[test]
    fn ignores_self_imports_through_the_directory_index() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        create_project_source_data(root);
        std::fs::write(root.join("src/utils/index.ts"), "").unwrap();

        let resolution = resolve(
            root,
            "src/utils/index.ts",
            &[".", "./index", "../utils"],
            &[],
        );

        assert!(resolution.edges.is_empty());
        assert!(resolution.out_of_scope.is_empty());
    }

    /// The resolver follows the symlink to its real target, which is the
    /// importing file itself.
    #[cfg(unix)]
    #[test]
    fn ignores_self_imports_through_a_symlink() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        create_project_source_data(root);
        std::os::unix::fs::symlink("main.ts", root.join("src/alias.ts")).unwrap();

        let resolution = resolve(root, "src/main.ts", &["./alias.ts", "./alias"], &[]);

        assert!(resolution.edges.is_empty());
        assert!(resolution.out_of_scope.is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn leaves_symlinked_resolutions_unclassified() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        create_project_source_data(root);

        std::fs::write(root.join("src/real.ts"), "").unwrap();
        std::os::unix::fs::symlink("real.ts", root.join("src/link.ts")).unwrap();

        let resolution = resolve(root, "src/main.ts", &["./link.ts"], &[]);

        // The resolver follows the symlink, so the specifier names a different
        // file than the resolved one and matches no form. The policy then
        // exempts it (see `specifiers`).
        assert_eq!(
            resolution.edges[0].target,
            Some(ResolvedTarget {
                path: PathBuf::from("src/real.ts"),
                form: None,
            })
        );
        assert!(resolution.out_of_scope.is_empty());
    }

    #[test]
    fn prefers_typescript_source_over_javascript() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        create_project_source_data(root);

        std::fs::write(root.join("src/both.ts"), "").unwrap();
        std::fs::write(root.join("src/both.js"), "").unwrap();

        let resolution = resolve(root, "src/main.ts", &["./both.js"], &[]);

        assert_eq!(
            resolved_paths(&resolution.edges),
            vec![("./both.js", Some(Path::new("src/both.ts")))]
        );
    }

    #[test]
    fn ignores_imports_of_non_source_files() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        create_project_source_data(root);

        std::fs::write(root.join("src/styles.css"), "").unwrap();
        std::fs::write(root.join("src/data.json"), "{}").unwrap();

        let resolution = resolve(
            root,
            "src/main.ts",
            &["./styles.css", "./data.json", "./utils/date"],
            &[],
        );

        assert_eq!(
            resolved_paths(&resolution.edges),
            vec![("./utils/date", Some(Path::new("src/utils/date.ts")))]
        );
        assert!(resolution.out_of_scope.is_empty());
    }

    #[test]
    fn ignores_resolved_imports_into_excluded_folders_and_files() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        create_project_source_data(root);

        std::fs::create_dir_all(root.join("src/generated/deep")).unwrap();
        std::fs::write(root.join("src/generated/api.ts"), "").unwrap();
        std::fs::write(root.join("src/generated/deep/x.ts"), "").unwrap();
        std::fs::write(root.join("src/generated/index.ts"), "").unwrap();
        std::fs::write(root.join("src/fixture.ts"), "").unwrap();

        let resolution = resolve_excluding(
            root,
            "src/main.ts",
            &[
                "./generated/api",
                "./generated/deep/x.js",
                "./generated",
                "./fixture",
                "./utils/date",
            ],
            &["generated", "fixture.ts"].map(String::from),
            &[],
        );

        assert_eq!(
            resolved_paths(&resolution.edges),
            vec![("./utils/date", Some(Path::new("src/utils/date.ts")))]
        );
        assert!(resolution.out_of_scope.is_empty());
    }

    #[test]
    fn matches_unresolved_imports_against_exclusions_lexically() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        create_project_source_data(root);

        let resolution = resolve_excluding(
            root,
            "src/main.ts",
            &[
                // Ignored: they point into `src/generated`.
                "./generated/missing",
                "./generated",
                "./generated/x?raw",
                "./other/../generated/missing",
                // Folded out of the excluded folder: still unresolved edges.
                "./generated/../missing",
                "./generated-old/missing",
                // The project root itself.
                "..",
                // Leaving the root is a scope warning, checked first.
                "../../generated/missing",
            ],
            &["generated"].map(String::from),
            &[],
        );

        assert_eq!(
            resolved_paths(&resolution.edges),
            vec![
                ("./generated/../missing", None),
                ("./generated-old/missing", None),
                ("..", None),
            ]
        );
        assert_eq!(
            out_of_scope(&resolution.out_of_scope),
            vec![("../../generated/missing", OutOfScopeReason::OutsideRoot)]
        );
    }

    #[test]
    fn exclusions_apply_only_below_the_root() {
        let temp = tempfile::tempdir().unwrap();
        // The root itself lives inside a directory named like an exclusion.
        let root = temp.path().join("build/project");
        create_project_source_data(&root);

        let resolution = resolve_excluding(
            &root,
            "src/main.ts",
            &["./utils/date", "./missing"],
            &["build"].map(String::from),
            &[],
        );

        assert_eq!(
            resolved_paths(&resolution.edges),
            vec![
                ("./utils/date", Some(Path::new("src/utils/date.ts"))),
                ("./missing", None),
            ]
        );
    }

    #[test]
    fn nested_projects_take_precedence_over_exclusions() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        create_project_source_data(root);

        std::fs::create_dir_all(root.join("packages/child/dist")).unwrap();
        std::fs::write(root.join("packages/child/dist/x.ts"), "").unwrap();

        let resolution = resolve_excluding(
            root,
            "src/main.ts",
            &["../packages/child/dist/x", "../packages/child/dist/missing"],
            &["dist"].map(String::from),
            &["packages/child"],
        );

        assert!(resolution.edges.is_empty());
        assert_eq!(
            out_of_scope(&resolution.out_of_scope),
            vec![
                ("../packages/child/dist/x", excluded("packages/child")),
                ("../packages/child/dist/missing", excluded("packages/child")),
            ]
        );
    }
}
