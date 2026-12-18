mod build_tree;
mod link_to_edges;
mod stage_parts;

use std::path::Path;
use std::sync::Arc;

use axum::Json;
use axum::extract::rejection::QueryRejection;
use axum::extract::{Query, State};
use serde::Serialize;

use super::project_id::{path_to_id, project_name};
use crate::api::api_problems::{ApiCause, ApiConfigFailure, ApiConfigWarning};
use crate::api::api_returns::{ApiFailure, internal_error};
use crate::api::api_router::ApiState;
use crate::api::project_query::{ApiProjectQuery, find_requested_project, project_id_from};
use crate::project::{
    DiscoveredProject, Outcome, ProjectSnapshot, analyze_project_snapshot,
    resolve_folder_memberships,
};
use crate::violations::describe_violation;
use build_tree::{EntryKind, NodeIndex, build_tree, tree_node};
use link_to_edges::{
    EdgeKeys, api_specifier_form, edge_id, import_site, link_to_edges, map_scope_warnings,
    site_key, sorted_edges,
};
use stage_parts::stage_parts;

// Response types: `docs/doc.config-server-api.md`, *The generated TypeScript types*. Every type serialised to
// JSON is prefixed `Api`, so it never shadows the domain type it is built from.

/// The outcome of the project's findings: `ok` and `partial` carry the
/// analysis, `failed` only the stages' parts. Decided in `project/`
/// (`ProjectSnapshot::findings_outcome`).
#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, rename = "AnalysisResult"))]
#[serde(tag = "status", rename_all = "kebab-case")]
pub(super) enum ApiAnalysisResult {
    Ok(ApiAnalysis),
    Partial(ApiPartialAnalysis),
    Failed(ApiFailedAnalysis),
}

/// A complete analysis: every field is available.
#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "Analysis"))]
#[serde(rename_all = "camelCase")]
pub(super) struct ApiAnalysis {
    project_id: String,
    #[serde(flatten)]
    parts: ApiStageParts,
    nodes: Vec<ApiTreeNode>,
    edges: Vec<ApiDependencyEdge>,
    scope_warnings: Vec<ApiScopeWarning>,
    file_memberships: Vec<ApiFileMembership>,
    folder_memberships: Vec<ApiFolderMembership>,
    violations: Vec<ApiViolation>,
    specifier_warnings: Vec<ApiSpecifierWarning>,
    allowed_pairs: Vec<ApiAllowedPair>,
}

/// An analysis that may be incomplete: the stages' parts say what couldn't
/// be processed. The fields that come from the configuration are `null` when
/// they couldn't be produced, never an empty list; the others are always
/// available.
#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "PartialAnalysis"))]
#[serde(rename_all = "camelCase")]
pub(super) struct ApiPartialAnalysis {
    project_id: String,
    #[serde(flatten)]
    parts: ApiStageParts,
    nodes: Vec<ApiTreeNode>,
    edges: Vec<ApiDependencyEdge>,
    scope_warnings: Vec<ApiScopeWarning>,
    file_memberships: Option<Vec<ApiFileMembership>>,
    folder_memberships: Option<Vec<ApiFolderMembership>>,
    violations: Option<Vec<ApiViolation>>,
    specifier_warnings: Option<Vec<ApiSpecifierWarning>>,
    allowed_pairs: Option<Vec<ApiAllowedPair>>,
}

/// An analysis that couldn't be produced: only the stages' parts, which say
/// why.
#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "FailedAnalysis"))]
#[serde(rename_all = "camelCase")]
pub(super) struct ApiFailedAnalysis {
    project_id: String,
    #[serde(flatten)]
    parts: ApiStageParts,
}

/// Each stage's own result, kept apart as `ProjectSnapshot` keeps them.
#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "StageParts"))]
#[serde(rename_all = "camelCase")]
struct ApiStageParts {
    configuration: ApiConfigurationPart,
    source_tree: ApiSourceTreePart,
    /// The namespace, rule and specifier stages. `null` when they didn't
    /// run, because the configuration or the source tree failed.
    analysis: Option<ApiAnalysisPart>,
}

/// The configuration's warnings, or why it can't be used.
#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "ConfigurationPart"))]
#[serde(
    tag = "status",
    rename_all = "kebab-case",
    rename_all_fields = "camelCase"
)]
enum ApiConfigurationPart {
    Ok { warnings: Vec<ApiConfigWarning> },
    Failed { failure: ApiConfigFailure },
}

/// What the source tree couldn't process, or why it couldn't be built.
#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "SourceTreePart"))]
#[serde(
    tag = "status",
    rename_all = "kebab-case",
    rename_all_fields = "camelCase"
)]
enum ApiSourceTreePart {
    /// `problems` is `[]` exactly when the source tree is complete.
    Ok {
        problems: Vec<ApiSourceTreeProblem>,
    },
    Failed {
        failure: ApiSourceTreeFailure,
    },
}

/// `dependencies::SourceTreeProblem`: a path the source tree couldn't
/// process.
#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "SourceTreeProblem"))]
struct ApiSourceTreeProblem {
    /// Relative to the project, in the node-id encoding; `.` is the project
    /// root. For a file's problem it names a file node.
    path: String,
    #[serde(flatten)]
    kind: ApiSourceTreeProblemKind,
}

/// `dependencies::SourceTreeProblemKind`, as the API names it.
#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "SourceTreeProblemKind"))]
#[serde(
    tag = "kind",
    rename_all = "kebab-case",
    rename_all_fields = "camelCase"
)]
enum ApiSourceTreeProblemKind {
    /// A directory couldn't be listed: the files below it aren't analysed.
    DirectoryNotListed { cause: ApiCause },
    /// A directory's listing stopped partway: some files below it may not be
    /// analysed.
    ListingInterrupted { cause: ApiCause },
    /// An entry's type couldn't be determined, so it was skipped.
    EntryNotInspected { cause: ApiCause },
    /// A source file couldn't be read. It is a node without its imports.
    FileNotRead { cause: ApiCause },
    /// A source file no longer existed when it was read. It is a node
    /// without its imports.
    FileDisappeared,
    /// A source file isn't valid UTF-8. It is a node without its imports.
    FileNotUtf8,
    /// An import resolved to a file the walk didn't find. It is a node, but
    /// it was never read.
    MissedByWalk,
}

/// Why the source tree couldn't be built.
#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "SourceTreeFailure"))]
#[serde(
    tag = "kind",
    rename_all = "kebab-case",
    rename_all_fields = "camelCase"
)]
enum ApiSourceTreeFailure {
    /// The project root couldn't be listed.
    RootNotListed { cause: ApiCause },
}

/// Whether the namespace, rule and specifier stages succeeded.
#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "AnalysisPart"))]
#[serde(
    tag = "status",
    rename_all = "kebab-case",
    rename_all_fields = "camelCase"
)]
enum ApiAnalysisPart {
    Ok,
    Failed { failure: ApiAnalysisFailure },
}

/// Why the later stages failed. With a checked configuration, only when a
/// declaration's patterns are too large to compile together.
#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "AnalysisFailure"))]
#[serde(
    tag = "kind",
    rename_all = "kebab-case",
    rename_all_fields = "camelCase"
)]
enum ApiAnalysisFailure {
    AnalysisError { message: String },
}

/// `violations::AllowedPair`: namespace `source` may import namespace
/// `target`. Names, not ids.
#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "AllowedPair"))]
struct ApiAllowedPair {
    source: String,
    target: String,
}

#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "TreeNode"))]
#[serde(
    tag = "kind",
    rename_all = "kebab-case",
    rename_all_fields = "camelCase"
)]
enum ApiTreeNode {
    Folder {
        id: String,
        name: String,
        /// `None` only for the root, `"."`.
        parent_id: Option<String>,
    },
    File {
        id: String,
        name: String,
        parent_id: String,
    },
    /// A nested project's root. Its contents are never listed.
    Project {
        id: String,
        name: String,
        parent_id: String,
        /// Relative to the server's directory, unlike `id`.
        project_id: String,
    },
}

/// The namespaces a file node's own path is in: `file` from the `files`
/// declarations, `folder` from the `folders` declarations, each `None` when
/// none matches. A file in no namespace has no entry.
#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "FileMembership"))]
#[serde(rename_all = "camelCase")]
struct ApiFileMembership {
    node_id: String,
    file: Option<String>,
    folder: Option<String>,
}

/// The folder namespace of a folder node's own path. Presentation only: not
/// used by rules, says nothing about the folder's contents. A folder without
/// one, and the root, have no entry.
#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "FolderMembership"))]
#[serde(rename_all = "camelCase")]
struct ApiFolderMembership {
    node_id: String,
    namespace: String,
}

#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "Position"))]
struct ApiPosition {
    line: u32,
    column: u32,
}

#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "SourceLocation"))]
struct ApiSourceLocation {
    start: ApiPosition,
    end: ApiPosition,
}

#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "SourceExcerpt"))]
struct ApiSourceExcerpt {
    before: Option<String>,
    line: String,
    after: Option<String>,
}

#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "ImportSite"))]
#[serde(rename_all = "camelCase")]
struct ApiImportSite {
    source_id: String,
    specifier: String,
    location: ApiSourceLocation,
    excerpt: ApiSourceExcerpt,
}

#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "DependencyEdge"))]
#[serde(rename_all = "camelCase")]
struct ApiDependencyEdge {
    id: String,
    target_id: Option<String>,
    #[serde(flatten)]
    site: ApiImportSite,
}

#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "Violation"))]
#[serde(rename_all = "camelCase")]
struct ApiViolation {
    edge_id: String,
    /// The CLI's violation code (`describe_violation`), the one source of
    /// these strings. The TypeScript union below is checked against it by
    /// `violation_kind_type_lists_every_violation_code`.
    #[cfg_attr(
        test,
        ts(
            type = "\"undefined-both-namespaces\" | \"undefined-source-namespace\" | \"undefined-dependency-namespace\" | \"disallowed-import\""
        )
    )]
    kind: &'static str,
}

#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "SpecifierWarning"))]
#[serde(rename_all = "camelCase")]
struct ApiSpecifierWarning {
    edge_id: String,
    form: ApiSpecifierForm,
}

/// `dependencies::SpecifierForm`, as the API names it.
#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "SpecifierForm"))]
#[serde(rename_all = "kebab-case")]
enum ApiSpecifierForm {
    Exact,
    Substituted,
    Inferred,
    DirectoryIndex,
}

#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "ScopeWarning"))]
#[serde(rename_all = "camelCase")]
struct ApiScopeWarning {
    #[serde(flatten)]
    site: ApiImportSite,
    #[serde(flatten)]
    target: ApiScopeTarget,
}

/// Why an import leaves the project, and its target: `reason` decides
/// whether there is a `targetId`.
#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "ScopeTarget"))]
#[serde(
    tag = "reason",
    rename_all = "kebab-case",
    rename_all_fields = "camelCase"
)]
enum ApiScopeTarget {
    /// Resolves outside the analysed project's root. There is no target:
    /// `()` serialises as `null`.
    OutsideRoot { target_id: () },
    /// Resolves into a nested project: its project node.
    NestedProject { target_id: String },
}

/// `GET /api/analysis?project=<id>`: one project's tree, dependency edges and
/// diagnostics (`docs/doc.config-server-api.md`, *`GET /api/analysis`*). The project is analysed
/// like `depend lint` analyses it.
pub(super) async fn get_analysis(
    State(state): State<Arc<ApiState>>,
    query: Result<Query<ApiProjectQuery>, QueryRejection>,
) -> Result<Json<ApiAnalysisResult>, ApiFailure> {
    // Taking the rejection ourselves keeps a malformed query in the JSON
    // error shape instead of axum's plain-text 400.
    let project_id = project_id_from(query)?;

    // Discovery and analysis walk the filesystem and use rayon. A panic in
    // the task is a 500, never a `failed` analysis.
    let result = tokio::task::spawn_blocking(move || analysis_result(&state, project_id))
        .await
        .map_err(|error| internal_error(error.to_string()))??;

    Ok(Json(result))
}

/// Discovery failure → 500, unknown id → 404. A failed analysis (for example
/// an invalid `depend.json`) is a state of the project: `Ok(Failed)`.
fn analysis_result(state: &ApiState, project_id: String) -> Result<ApiAnalysisResult, ApiFailure> {
    let project = find_requested_project(state, &project_id)?;

    let snapshot =
        analyze_project_snapshot(&project.root, &state.exclusions, &project.nested_roots);

    snapshot_result(&project, project_id, &snapshot)
}

/// The response for one analysis: its outcome, as `project/` decides it, and
/// every stage's part, whatever the outcome.
fn snapshot_result(
    project: &DiscoveredProject,
    project_id: String,
    snapshot: &ProjectSnapshot,
) -> Result<ApiAnalysisResult, ApiFailure> {
    let parts = stage_parts(snapshot);

    Ok(match snapshot.findings_outcome() {
        Outcome::Complete => ApiAnalysisResult::Ok(
            build_analysis(project, &project_id, snapshot)?.complete(project_id, parts),
        ),
        Outcome::Partial => ApiAnalysisResult::Partial(
            build_analysis(project, &project_id, snapshot)?.partial(project_id, parts),
        ),
        Outcome::Failed => {
            log_failures(&project_id, snapshot);
            ApiAnalysisResult::Failed(ApiFailedAnalysis { project_id, parts })
        }
    })
}

fn log_failures(project_id: &str, snapshot: &ProjectSnapshot) {
    if let Err(failure) = &snapshot.config {
        log::warn!("the configuration of project {project_id} can't be used: {failure}");
    }
    if let Err(error) = &snapshot.graph {
        log::warn!("the source tree of project {project_id} couldn't be built: {error}");
    }
    if let Some(Err(error)) = &snapshot.analysis {
        log::warn!("the analysis of project {project_id} failed: {error}");
    }
}

/// What an `ok` or `partial` response holds beside the stages' parts.
struct BuiltAnalysis {
    nodes: Vec<ApiTreeNode>,
    edges: Vec<ApiDependencyEdge>,
    scope_warnings: Vec<ApiScopeWarning>,
    file_memberships: Vec<ApiFileMembership>,
    folder_memberships: Vec<ApiFolderMembership>,
    violations: Vec<ApiViolation>,
    specifier_warnings: Vec<ApiSpecifierWarning>,
    allowed_pairs: Vec<ApiAllowedPair>,
}

impl BuiltAnalysis {
    fn complete(self, project_id: String, parts: ApiStageParts) -> ApiAnalysis {
        ApiAnalysis {
            project_id,
            parts,
            nodes: self.nodes,
            edges: self.edges,
            scope_warnings: self.scope_warnings,
            file_memberships: self.file_memberships,
            folder_memberships: self.folder_memberships,
            violations: self.violations,
            specifier_warnings: self.specifier_warnings,
            allowed_pairs: self.allowed_pairs,
        }
    }

    fn partial(self, project_id: String, parts: ApiStageParts) -> ApiPartialAnalysis {
        ApiPartialAnalysis {
            project_id,
            parts,
            nodes: self.nodes,
            edges: self.edges,
            scope_warnings: self.scope_warnings,
            file_memberships: Some(self.file_memberships),
            folder_memberships: Some(self.folder_memberships),
            violations: Some(self.violations),
            specifier_warnings: Some(self.specifier_warnings),
            allowed_pairs: Some(self.allowed_pairs),
        }
    }
}

/// The tree, the edges and everything derived from the configuration. Only
/// for an outcome that isn't failed, which guarantees every part succeeded:
/// anything missing is a bug, a 500.
fn build_analysis(
    project: &DiscoveredProject,
    project_id: &str,
    snapshot: &ProjectSnapshot,
) -> Result<BuiltAnalysis, ApiFailure> {
    let (Ok(graph), Ok(config), Some(Ok(analysis)), Some(allowed_pairs)) = (
        &snapshot.graph,
        &snapshot.config,
        &snapshot.analysis,
        snapshot.allowed_pairs.as_deref(),
    ) else {
        return Err(internal_error(
            "the analysis is incomplete although it didn't fail".to_string(),
        ));
    };

    let tree = build_tree(&graph.nodes, &project.nested_roots);

    // Exactly the folder nodes of the response, except the root: its
    // namespace is always absent.
    let folders: Vec<&Path> = tree
        .iter()
        .filter(|&&(path, kind)| kind == EntryKind::Folder && !path.as_os_str().is_empty())
        .map(|&(path, _)| path)
        .collect();
    // The configuration was checked when it was loaded, so its folder
    // patterns compile: a failure here is a bug.
    let folder_memberships =
        resolve_folder_memberships(&config.config.folders, &folders).map_err(|error| {
            internal_error(format!("matching the folder declarations failed: {error}"))
        })?;

    let node_index: NodeIndex = tree
        .iter()
        .enumerate()
        .map(|(index, &(path, _))| (path, index))
        .collect();

    let edges = sorted_edges(&graph.edges, &node_index);
    let edge_keys: EdgeKeys = edges
        .iter()
        .enumerate()
        .map(|(index, edge)| (site_key(&edge.source, &edge.dependency), index))
        .collect();

    let root_name = project_name(project, project_id);

    Ok(BuiltAnalysis {
        nodes: tree
            .iter()
            .map(|&(path, kind)| tree_node(path, kind, &root_name, project_id))
            .collect(),
        edges: edges
            .iter()
            .enumerate()
            .map(|(index, edge)| ApiDependencyEdge {
                id: edge_id(index),
                target_id: edge.target.as_ref().map(|target| path_to_id(&target.path)),
                site: import_site(&edge.source, &edge.dependency),
            })
            .collect(),
        scope_warnings: map_scope_warnings(&analysis.findings.scope_warnings, &node_index),
        file_memberships: tree
            .iter()
            .filter(|&&(_, kind)| kind == EntryKind::File)
            .filter_map(|&(path, _)| {
                analysis
                    .memberships
                    .get(path)
                    .map(|membership| ApiFileMembership {
                        node_id: path_to_id(path),
                        file: membership.file().map(String::from),
                        folder: membership.folder().map(String::from),
                    })
            })
            .collect(),
        folder_memberships: folders
            .iter()
            .filter_map(|&path| {
                folder_memberships
                    .get(path)
                    .map(|namespace| ApiFolderMembership {
                        node_id: path_to_id(path),
                        namespace: namespace.clone(),
                    })
            })
            .collect(),
        violations: link_to_edges(
            &analysis.findings.violations,
            &edge_keys,
            |violation| (&violation.source, &violation.dependency),
            |edge_id, violation| ApiViolation {
                edge_id,
                kind: describe_violation(violation).kind,
            },
        ),
        specifier_warnings: link_to_edges(
            &analysis.findings.specifier_warnings,
            &edge_keys,
            |warning| (&warning.source, &warning.dependency),
            |edge_id, warning| ApiSpecifierWarning {
                edge_id,
                form: api_specifier_form(warning.form),
            },
        ),
        allowed_pairs: allowed_pairs
            .iter()
            .map(|pair| ApiAllowedPair {
                source: pair.source.clone(),
                target: pair.target.clone(),
            })
            .collect(),
    })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::fs;
    use std::path::{Path, PathBuf};

    use serde_json::{Value, json};
    use ts_rs::TS;

    use crate::dependencies::{
        Dependency, DependencyKind, SourceExcerpt, SourceLocation, SourcePosition,
    };
    use crate::violations::{Violation, ViolationKind};

    use crate::api::api_router::api_router;
    use crate::config::CONFIG_FILE_NAME;
    use crate::test_http::{TestResponse, request};

    use super::*;

    fn write(root: &Path, path: &str, contents: &str) {
        let path = root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, contents).unwrap();
    }

    fn write_config(root: &Path, dir: &str, contents: &str) {
        write(root, &format!("{dir}/{CONFIG_FILE_NAME}"), contents);
    }

    async fn get(root: &Path, exclusions: &[&str], query: &str) -> TestResponse {
        let state = Arc::new(ApiState {
            root: root.to_path_buf(),
            exclusions: exclusions.iter().map(|value| value.to_string()).collect(),
        });

        request(api_router(state), "GET", &format!("/analysis{query}")).await
    }

    fn json_body(response: &TestResponse, status: u16) -> Value {
        assert_eq!(response.status, status, "{}", response.body);
        assert_eq!(response.header("content-type"), Some("application/json"));
        serde_json::from_str(&response.body).unwrap()
    }

    /// The body of a successful analysis.
    async fn analysis(root: &Path, exclusions: &[&str], query: &str) -> Value {
        let body = json_body(&get(root, exclusions, query).await, 200);
        assert_eq!(body["status"], "ok", "{body}");
        body
    }

    fn node_ids(analysis: &Value) -> Vec<&str> {
        analysis["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|node| node["id"].as_str().unwrap())
            .collect()
    }

    fn node<'a>(analysis: &'a Value, id: &str) -> &'a Value {
        analysis["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|node| node["id"] == id)
            .unwrap_or_else(|| panic!("no node {id}"))
    }

    fn root_name(root: &Path) -> String {
        root.file_name().unwrap().to_string_lossy().into_owned()
    }

    /// The `fileMemberships` entry of a file node, without its `nodeId`;
    /// `null` when the file has none.
    fn file_membership(analysis: &Value, id: &str) -> Value {
        assert_eq!(node(analysis, id)["kind"], "file");
        analysis["fileMemberships"]
            .as_array()
            .unwrap()
            .iter()
            .find(|entry| entry["nodeId"] == id)
            .map_or(
                Value::Null,
                |entry| json!({ "file": entry["file"], "folder": entry["folder"] }),
            )
    }

    #[cfg(unix)]
    fn set_mode(path: &Path, mode: u32) {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
    }

    #[tokio::test]
    async fn a_missing_or_empty_project_is_a_json_400() {
        let temp = tempfile::tempdir().unwrap();
        write_config(temp.path(), ".", "{}");

        for query in ["", "?project=", "?other=x"] {
            let body = json_body(&get(temp.path(), &[], query).await, 400);
            assert!(body["error"].is_string(), "{query}: {body}");
        }
    }

    /// Ids are compared with the discovered projects, never joined onto a
    /// path, so path-like ids match nothing.
    #[tokio::test]
    async fn an_unknown_project_is_a_json_404() {
        let temp = tempfile::tempdir().unwrap();
        write_config(temp.path(), ".", "{}");
        write_config(temp.path(), "packages/a", "{}");

        for query in [
            "?project=nope",
            "?project=packages",
            "?project=..%2F..",
            "?project=%2Fetc",
            "?project=.%2Fpackages%2Fa",
            "?project=packages%2Fa%2F",
        ] {
            let body = json_body(&get(temp.path(), &[], query).await, 404);
            assert_eq!(body, json!({ "error": "unknown project" }), "{query}");
        }
    }

    /// A complete analysis has every stage's part, each `ok` and empty.
    #[tokio::test]
    async fn a_complete_analysis_reports_every_stage_as_ok() {
        let temp = tempfile::tempdir().unwrap();
        write_config(temp.path(), ".", "{}");
        write(temp.path(), "src/main.ts", "");

        let body = analysis(temp.path(), &[], "?project=.").await;

        assert_eq!(
            body["configuration"],
            json!({ "status": "ok", "warnings": [] })
        );
        assert_eq!(
            body["sourceTree"],
            json!({ "status": "ok", "problems": [] })
        );
        assert_eq!(body["analysis"], json!({ "status": "ok" }));
    }

    /// The configuration's warnings come with the result, typed, and don't
    /// make it partial: the configuration is used as written.
    #[tokio::test]
    async fn configuration_warnings_leave_the_analysis_ok() {
        let temp = tempfile::tempdir().unwrap();
        write_config(
            temp.path(),
            ".",
            r#"{
                "folders": [{ "namespace": "ui", "patterns": ["/src/**"] }],
                "rules": [{ "namespaces": ["ui"], "allowImports": ["dbb"] }]
            }"#,
        );
        write(temp.path(), "src/main.ts", "");

        let body = analysis(temp.path(), &[], "?project=.").await;

        assert_eq!(
            body["configuration"]["warnings"],
            json!([
                {
                    "kind": "never-matches",
                    "collection": "folders",
                    "declaration": 0,
                    "namespace": "ui",
                    "pattern": "/src/**",
                    "form": "leading-slash",
                },
                {
                    "kind": "undeclared-namespace",
                    "rule": 0,
                    "field": "allowImports",
                    "namespace": "dbb",
                },
            ])
        );
    }

    /// A source file that couldn't be read makes the analysis partial: the
    /// tree and the findings are there, and the problem names the file node.
    #[tokio::test]
    async fn a_file_that_isnt_utf8_makes_the_analysis_partial() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        write_config(
            root,
            ".",
            r#"{ "files": [{ "namespace": "app", "patterns": ["**"] }] }"#,
        );
        write(root, "src/main.ts", "import { l } from './latin';\n");
        fs::write(
            root.join("src/latin.ts"),
            b"// caf\xe9\nimport { m } from './main';\n",
        )
        .unwrap();

        let body = json_body(&get(root, &[], "?project=.").await, 200);

        assert_eq!(body["status"], "partial", "{body}");
        assert_eq!(
            body["sourceTree"],
            json!({
                "status": "ok",
                "problems": [{ "path": "src/latin.ts", "kind": "file-not-utf8" }],
            })
        );
        assert_eq!(node(&body, "src/latin.ts")["kind"], "file");
        assert_eq!(body["analysis"], json!({ "status": "ok" }));
        assert_eq!(body["edges"].as_array().unwrap().len(), 1);
        assert_eq!(
            body["violations"],
            json!([{ "edgeId": "e1", "kind": "disallowed-import" }]),
            "the findings are there, though partial"
        );
        assert_eq!(
            file_membership(&body, "src/latin.ts"),
            json!({ "file": "app", "folder": null })
        );
        assert_eq!(body["allowedPairs"], json!([]), "available, though partial");
    }

    /// A directory the walk couldn't list, and a file it couldn't read, are
    /// problems with their causes.
    #[cfg(unix)]
    #[tokio::test]
    async fn unreadable_paths_are_problems_with_their_cause() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        write_config(root, ".", "{}");
        write(root, "src/main.ts", "");
        write(root, "src/locked/hidden.ts", "");
        write(root, "src/secret.ts", "");
        set_mode(&root.join("src/locked"), 0o000);
        set_mode(&root.join("src/secret.ts"), 0o000);
        let readable = fs::read_dir(root.join("src/locked")).is_ok();

        let body = json_body(&get(root, &[], "?project=.").await, 200);
        set_mode(&root.join("src/locked"), 0o755);
        set_mode(&root.join("src/secret.ts"), 0o644);
        if readable {
            eprintln!("skipped: permissions don't prevent reading here (running as root?)");
            return;
        }

        assert_eq!(body["status"], "partial", "{body}");
        assert_eq!(
            body["sourceTree"]["problems"],
            json!([
                { "path": "src/locked", "kind": "directory-not-listed", "cause": "permission-denied" },
                { "path": "src/secret.ts", "kind": "file-not-read", "cause": "permission-denied" },
            ])
        );
        assert_eq!(node(&body, "src/secret.ts")["kind"], "file");
    }

    /// A configuration that can't be used fails the analysis, with its
    /// typed reason. The source tree's part is still reported, and the
    /// later stages didn't run.
    #[tokio::test]
    async fn an_invalid_config_is_a_failed_analysis() {
        let temp = tempfile::tempdir().unwrap();
        write_config(temp.path(), ".", "{}");
        write_config(temp.path(), "packages/a", "not json");

        let body = json_body(&get(temp.path(), &[], "?project=packages%2Fa").await, 200);

        assert_eq!(
            body,
            json!({
                "status": "failed",
                "projectId": "packages/a",
                "configuration": {
                    "status": "failed",
                    "failure": {
                        "kind": "invalid",
                        "category": "syntax",
                        "line": 1,
                        "column": 2,
                        "message": "expected ident",
                    },
                },
                "sourceTree": { "status": "ok", "problems": [] },
                "analysis": null,
            })
        );
    }

    /// When both stages fail, both failures are reported. A project whose
    /// root can't be listed can't be discovered, so this builds the result
    /// from a snapshot directly.
    #[cfg(unix)]
    #[test]
    fn with_both_stages_failed_both_failures_are_reported() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        write_config(root, ".", "not json");
        set_mode(root, 0o311);
        if fs::read_dir(root).is_ok() {
            set_mode(root, 0o755);
            eprintln!("skipped: permissions don't prevent listing here (running as root?)");
            return;
        }

        let snapshot = crate::project::analyze_project_snapshot(root, &[], &[]);
        set_mode(root, 0o755);
        let project = DiscoveredProject {
            root: root.to_path_buf(),
            nested_roots: Vec::new(),
            parent: None,
        };

        let Ok(result) = snapshot_result(&project, ".".to_string(), &snapshot) else {
            panic!("a failed analysis is a response, not an error");
        };
        let body = serde_json::to_value(result).unwrap();

        assert_eq!(body["status"], "failed");
        assert_eq!(body["configuration"]["status"], "failed");
        assert_eq!(
            body["sourceTree"],
            json!({
                "status": "failed",
                "failure": { "kind": "root-not-listed", "cause": "permission-denied" },
            })
        );
        assert_eq!(body["analysis"], Value::Null);
    }

    /// `/api/config` fails these too: both endpoints apply the same checks.
    #[tokio::test]
    async fn a_configuration_that_fails_its_checks_is_a_failed_analysis() {
        for (contents, expected) in [
            (r#"{ "rule": [] }"#, "invalid"),
            (
                r#"{ "folders": [{ "namespace": "app", "patterns": ["src/[", "x/{"] }] }"#,
                "invalid-patterns",
            ),
        ] {
            let temp = tempfile::tempdir().unwrap();
            write_config(temp.path(), ".", contents);

            let body = json_body(&get(temp.path(), &[], "?project=.").await, 200);

            assert_eq!(body["status"], "failed", "{contents}");
            assert_eq!(body["configuration"]["failure"]["kind"], expected, "{body}");
        }
    }

    /// Every pair the rules define, sorted and unique: unused pairs, a
    /// namespace's pair with itself and names no file has are included. The
    /// violations are evaluated with the same pairs.
    #[tokio::test]
    async fn allowed_pairs_are_the_rules_expanded() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        write_config(
            root,
            ".",
            r#"{
                "folders": [
                    { "namespace": "ui", "patterns": ["src/ui/**"] },
                    { "namespace": "domain", "patterns": ["src/domain/**"] },
                    { "namespace": "shared", "patterns": ["src/shared/**"] }
                ],
                "rules": [
                    { "namespaces": ["ui"], "allowImports": ["domain", "shared", "ui"] },
                    { "namespaces": ["ui"], "allowImports": ["domain"] },
                    { "namespaces": ["domain"], "allowImports": ["shraed"] },
                    { "namespaces": ["shared"], "allowImports": [] }
                ]
            }"#,
        );
        write(
            root,
            "src/ui/view.ts",
            "import { user } from '../domain/user';\n",
        );
        write(
            root,
            "src/domain/user.ts",
            "import { format } from '../shared/format';\n",
        );
        write(root, "src/shared/format.ts", "");

        let body = analysis(root, &[], "?project=.").await;

        assert_eq!(
            body["allowedPairs"],
            json!([
                { "source": "domain", "target": "shraed" },
                { "source": "ui", "target": "domain" },
                { "source": "ui", "target": "shared" },
                { "source": "ui", "target": "ui" },
            ])
        );
        assert_eq!(body["edges"][0]["sourceId"], "src/domain/user.ts");
        assert_eq!(
            body["violations"],
            json!([{ "edgeId": "e1", "kind": "disallowed-import" }])
        );
    }

    #[tokio::test]
    async fn a_project_without_rules_has_no_allowed_pairs() {
        let temp = tempfile::tempdir().unwrap();
        write_config(temp.path(), ".", "{}");
        write(temp.path(), "src/main.ts", "");

        let body = analysis(temp.path(), &[], "?project=.").await;

        assert_eq!(body["allowedPairs"], json!([]));
    }

    /// The pairs come from the configuration, not from the files.
    #[tokio::test]
    async fn allowed_pairs_need_no_source_files() {
        let temp = tempfile::tempdir().unwrap();
        write_config(
            temp.path(),
            ".",
            r#"{ "rules": [{ "namespaces": ["app"], "allowImports": ["ui"] }] }"#,
        );

        let body = analysis(temp.path(), &[], "?project=.").await;

        assert_eq!(node_ids(&body), ["."]);
        assert_eq!(
            body["allowedPairs"],
            json!([{ "source": "app", "target": "ui" }])
        );
    }

    /// Files (with or without imports) and their ancestor folders are nodes,
    /// depth-first, folders before files, each by name. Folders with only
    /// non-source files are not.
    #[tokio::test]
    async fn nodes_are_the_source_tree_in_order() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        write_config(root, ".", "{}");
        write(root, "src/main.ts", "import { v } from './ui/view';\n");
        write(
            root,
            "src/ui/view.ts",
            "import { db } from '../db/client';\n",
        );
        write(root, "src/db/client.ts", "export const db = 1;\n");
        write(root, "src/lonely.ts", "export const lonely = 1;\n");
        write(root, "styles/app.css", "body {}\n");
        write(root, "index.ts", "export {};\n");

        let body = analysis(root, &[], "?project=.").await;

        assert_eq!(body["projectId"], ".");
        assert_eq!(
            node_ids(&body),
            [
                ".",
                "src",
                "src/db",
                "src/db/client.ts",
                "src/ui",
                "src/ui/view.ts",
                "src/lonely.ts",
                "src/main.ts",
                "index.ts",
            ]
        );
        assert_eq!(
            body["nodes"][0],
            json!({
                "kind": "folder",
                "id": ".",
                "name": root_name(root),
                "parentId": null,
            })
        );
        assert_eq!(
            node(&body, "src/ui"),
            &json!({
                "kind": "folder",
                "id": "src/ui",
                "name": "ui",
                "parentId": "src",
            })
        );
        assert_eq!(
            node(&body, "src/main.ts"),
            &json!({
                "kind": "file",
                "id": "src/main.ts",
                "name": "main.ts",
                "parentId": "src",
            })
        );
    }

    /// Each file in a namespace has one entry, in node order; a file in none
    /// has no entry.
    #[tokio::test]
    async fn file_memberships_are_listed_by_node() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        write_config(
            root,
            ".",
            r#"{
                "files": [{ "namespace": "app", "patterns": ["src/main.ts"] }],
                "folders": [{ "namespace": "ui", "patterns": ["src/**"] }]
            }"#,
        );
        write(root, "src/main.ts", "");
        write(root, "src/ui/view.ts", "");
        write(root, "other.ts", "");

        let body = analysis(root, &[], "?project=.").await;

        assert_eq!(
            body["fileMemberships"],
            json!([
                { "nodeId": "src/ui/view.ts", "file": null, "folder": "ui" },
                { "nodeId": "src/main.ts", "file": "app", "folder": "ui" },
            ])
        );
        assert_eq!(file_membership(&body, "other.ts"), Value::Null);
    }

    /// The `folderMemberships` namespace of a folder node; `null` when it
    /// has none.
    fn folder_namespace(analysis: &Value, id: &str) -> Value {
        let node = node(analysis, id);
        assert_eq!(node["kind"], "folder", "{node}");
        analysis["folderMemberships"]
            .as_array()
            .unwrap()
            .iter()
            .find(|entry| entry["nodeId"] == id)
            .map_or(Value::Null, |entry| entry["namespace"].clone())
    }

    /// A folder is matched by its own path, like a file: `src/ui/**` matches
    /// the folders below `src/ui`, not `src/ui`; a literal matches only itself.
    #[tokio::test]
    async fn folder_nodes_carry_the_namespace_of_their_own_path() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        write_config(
            root,
            ".",
            r#"{
                "folders": [
                    { "namespace": "ui", "patterns": ["src/ui/**"] },
                    { "namespace": "db", "patterns": ["src/db"] }
                ]
            }"#,
        );
        write(root, "src/ui/components/button.ts", "");
        write(root, "src/db/client.ts", "");

        let body = analysis(root, &[], "?project=.").await;

        assert_eq!(folder_namespace(&body, "src"), Value::Null);
        assert_eq!(folder_namespace(&body, "src/ui"), Value::Null);
        assert_eq!(folder_namespace(&body, "src/ui/components"), "ui");
        assert_eq!(folder_namespace(&body, "src/db"), "db");
    }

    #[tokio::test]
    async fn the_last_matching_folder_declaration_wins() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        write_config(
            root,
            ".",
            r#"{
                "folders": [
                    { "namespace": "a", "patterns": ["src/*"] },
                    { "namespace": "b", "patterns": ["src/ui"] }
                ]
            }"#,
        );
        write(root, "src/ui/view.ts", "");
        write(root, "src/db/client.ts", "");

        let body = analysis(root, &[], "?project=.").await;

        assert_eq!(folder_namespace(&body, "src/ui"), "b");
        assert_eq!(folder_namespace(&body, "src/db"), "a");
    }

    /// The root is never matched, even by catch-all patterns.
    #[tokio::test]
    async fn the_root_folder_has_no_namespace() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        write_config(
            root,
            ".",
            r#"{ "folders": [{ "namespace": "all", "patterns": ["**", "*"] }] }"#,
        );
        write(root, "src/main.ts", "");

        let body = analysis(root, &[], "?project=.").await;

        assert_eq!(folder_namespace(&body, "."), Value::Null);
        assert_eq!(folder_namespace(&body, "src"), "all");
    }

    /// `files` declarations never apply to folders.
    #[tokio::test]
    async fn file_declarations_do_not_label_folders() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        write_config(
            root,
            ".",
            r#"{ "files": [{ "namespace": "app", "patterns": ["src/**"] }] }"#,
        );
        write(root, "src/ui/view.ts", "");

        let body = analysis(root, &[], "?project=.").await;

        assert_eq!(folder_namespace(&body, "src/ui"), Value::Null);
        assert_eq!(
            file_membership(&body, "src/ui/view.ts"),
            json!({ "file": "app", "folder": null })
        );
    }

    /// A folder's namespace is presentation only: its files don't inherit
    /// it, and the edges and diagnostics are the same with or without it.
    #[tokio::test]
    async fn a_folder_namespace_changes_neither_files_nor_diagnostics() {
        let files = [
            ("src/main.ts", "import { v } from './ui/view';\n"),
            ("src/ui/view.ts", "import { m } from '../main';\n"),
        ];

        let mut bodies = Vec::new();
        for config in [
            r#"{ "rules": [] }"#,
            r#"{ "folders": [{ "namespace": "ui", "patterns": ["src/ui"] }], "rules": [] }"#,
        ] {
            let temp = tempfile::tempdir().unwrap();
            write_config(temp.path(), ".", config);
            for (path, contents) in files {
                write(temp.path(), path, contents);
            }
            bodies.push(analysis(temp.path(), &[], "?project=.").await);
        }
        let (without, with) = (&bodies[0], &bodies[1]);

        assert_eq!(folder_namespace(with, "src/ui"), "ui");
        assert_eq!(file_membership(with, "src/ui/view.ts"), Value::Null);
        assert_eq!(with["edges"], without["edges"]);
        assert_eq!(with["violations"], without["violations"]);
        assert_eq!(
            with["violations"],
            json!([
                { "edgeId": "e1", "kind": "undefined-both-namespaces" },
                { "edgeId": "e2", "kind": "undefined-both-namespaces" },
            ])
        );
        assert_eq!(with["scopeWarnings"], without["scopeWarnings"]);
        assert_eq!(with["specifierWarnings"], without["specifierWarnings"]);
    }

    /// Memberships cover exactly the folder nodes: a folder that is only the
    /// parent of a nested project is matched, the project node and its
    /// contents are not, and folders that aren't nodes (non-source only,
    /// excluded) get nothing.
    #[tokio::test]
    async fn folder_memberships_cover_exactly_the_folder_nodes() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        write_config(
            root,
            ".",
            r#"{ "folders": [{ "namespace": "all", "patterns": ["**"] }] }"#,
        );
        write_config(root, "packages/a", "{}");
        write(root, "packages/a/src/x.ts", "");
        write(root, "src/main.ts", "");
        write(root, "styles/app.css", "body {}\n");
        write(root, "src/generated/api.ts", "");

        let body = analysis(root, &["generated"], "?project=.").await;

        assert_eq!(
            node_ids(&body),
            [".", "packages", "packages/a", "src", "src/main.ts"]
        );
        assert_eq!(folder_namespace(&body, "."), Value::Null);
        assert_eq!(
            body["folderMemberships"],
            json!([
                { "nodeId": "packages", "namespace": "all" },
                { "nodeId": "src", "namespace": "all" },
            ])
        );
    }

    /// Only the outermost nested projects are nodes, as leaves; their ids
    /// are relative to the analysed project and `projectId` to the server's directory.
    #[tokio::test]
    async fn nested_projects_are_leaf_project_nodes() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        write_config(root, ".", "{}");
        write_config(root, "packages/a", "{}");
        write_config(root, "packages/a/inner", "{}");
        write(root, "packages/a/src/x.ts", "");
        write(root, "packages/a/inner/y.ts", "");
        write(root, "src/main.ts", "");

        let outer = analysis(root, &[], "?project=.").await;

        assert_eq!(
            node_ids(&outer),
            [".", "packages", "packages/a", "src", "src/main.ts"]
        );
        assert_eq!(
            node(&outer, "packages/a"),
            &json!({
                "kind": "project",
                "id": "packages/a",
                "name": "a",
                "parentId": "packages",
                "projectId": "packages/a",
            })
        );

        let nested = analysis(root, &[], "?project=packages%2Fa").await;

        assert_eq!(nested["projectId"], "packages/a");
        assert_eq!(node_ids(&nested), [".", "inner", "src", "src/x.ts"]);
        assert_eq!(nested["nodes"][0]["name"], "a");
        assert_eq!(
            node(&nested, "inner"),
            &json!({
                "kind": "project",
                "id": "inner",
                "name": "inner",
                "parentId": ".",
                "projectId": "packages/a/inner",
            })
        );
    }

    /// Edges follow the node order, then the position in the file, and are
    /// numbered in that order. An unresolved import is an edge without a
    /// target.
    #[tokio::test]
    async fn edges_are_ordered_and_numbered() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        write_config(root, ".", "{}");
        write(
            root,
            "src/main.ts",
            concat!(
                "import { b } from './b';\n",
                "import { m } from './missing';\n",
                "export const main = 1;\n",
            ),
        );
        write(root, "src/b.ts", "import { c } from './c';\n");
        write(root, "src/c.ts", "");

        let body = analysis(root, &[], "?project=.").await;
        let edges: Vec<_> = body["edges"]
            .as_array()
            .unwrap()
            .iter()
            .map(|edge| {
                (
                    edge["id"].as_str(),
                    edge["sourceId"].as_str(),
                    edge["targetId"].as_str(),
                )
            })
            .collect();

        assert_eq!(
            edges,
            [
                (Some("e1"), Some("src/b.ts"), Some("src/c.ts")),
                (Some("e2"), Some("src/main.ts"), Some("src/b.ts")),
                (Some("e3"), Some("src/main.ts"), None),
            ]
        );
        assert_eq!(
            body["edges"][2],
            json!({
                "id": "e3",
                "targetId": null,
                "sourceId": "src/main.ts",
                "specifier": "./missing",
                "location": {
                    "start": { "line": 2, "column": 19 },
                    "end": { "line": 2, "column": 30 },
                },
                "excerpt": {
                    "before": "import { b } from './b';",
                    "line": "import { m } from './missing';",
                    "after": "export const main = 1;",
                },
            })
        );
    }

    #[tokio::test]
    async fn violations_name_their_edge() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        write_config(
            root,
            ".",
            r#"{
                "folders": [
                    { "namespace": "ui", "patterns": ["src/ui/**"] },
                    { "namespace": "db", "patterns": ["src/db/**"] }
                ]
            }"#,
        );
        write(root, "src/main.ts", "import { v } from './ui/view';\n");
        write(
            root,
            "src/ui/view.ts",
            "import { db } from '../db/client';\n",
        );
        write(root, "src/db/client.ts", "");

        let body = analysis(root, &[], "?project=.").await;

        assert_eq!(body["edges"][0]["sourceId"], "src/ui/view.ts");
        assert_eq!(body["edges"][1]["sourceId"], "src/main.ts");
        assert_eq!(
            body["violations"],
            json!([
                { "edgeId": "e1", "kind": "disallowed-import" },
                { "edgeId": "e2", "kind": "undefined-source-namespace" },
            ])
        );
    }

    #[tokio::test]
    async fn specifier_warnings_name_their_edge() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        write_config(root, ".", r#"{ "specifierPolicy": "explicit" }"#);
        write(
            root,
            "src/main.ts",
            "import { c } from './c.ts';\nimport { b } from './b';\n",
        );
        write(root, "src/b.ts", "");
        write(root, "src/c.ts", "");

        let body = analysis(root, &[], "?project=.").await;

        assert_eq!(body["edges"][1]["specifier"], "./b");
        assert_eq!(
            body["specifierWarnings"],
            json!([{ "edgeId": "e2", "form": "inferred" }])
        );
    }

    /// The target is the outermost nested project, the node visible in the
    /// analysed project's tree, even when the import goes deeper.
    #[tokio::test]
    async fn an_import_into_a_nested_project_targets_the_outermost_one() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        write_config(root, ".", "{}");
        write_config(root, "packages/a", "{}");
        write_config(root, "packages/a/inner", "{}");
        write(root, "packages/a/inner/x.ts", "");
        write(
            root,
            "src/main.ts",
            "import { x } from '../packages/a/inner/x';\n",
        );

        let body = analysis(root, &[], "?project=.").await;

        assert_eq!(body["edges"], json!([]));
        assert_eq!(
            body["scopeWarnings"],
            json!([{
                "sourceId": "src/main.ts",
                "specifier": "../packages/a/inner/x",
                "location": {
                    "start": { "line": 1, "column": 19 },
                    "end": { "line": 1, "column": 42 },
                },
                "excerpt": {
                    "before": null,
                    "line": "import { x } from '../packages/a/inner/x';",
                    "after": null,
                },
                "reason": "nested-project",
                "targetId": "packages/a",
            }])
        );
    }

    #[tokio::test]
    async fn an_import_out_of_the_root_has_no_target() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        write_config(root, ".", "{}");
        write(root, "src/main.ts", "import { x } from '../../outside';\n");

        let body = analysis(root, &[], "?project=.").await;

        assert_eq!(body["edges"], json!([]));
        assert_eq!(body["scopeWarnings"][0]["reason"], "outside-root");
        assert_eq!(body["scopeWarnings"][0]["targetId"], Value::Null);
        assert_eq!(body["scopeWarnings"][0]["sourceId"], "src/main.ts");
    }

    #[tokio::test]
    async fn excluded_files_are_neither_nodes_nor_edges() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        write_config(root, ".", "{}");
        write(
            root,
            "src/main.ts",
            "import { a } from './generated/api';\n",
        );
        write(root, "src/generated/api.ts", "");

        let body = analysis(root, &["generated"], "?project=.").await;

        assert_eq!(node_ids(&body), [".", "src", "src/main.ts"]);
        assert_eq!(body["edges"], json!([]));
        assert_eq!(body["scopeWarnings"], json!([]));
    }

    #[tokio::test]
    async fn other_methods_are_not_allowed() {
        let temp = tempfile::tempdir().unwrap();
        let state = Arc::new(ApiState {
            root: temp.path().to_path_buf(),
            exclusions: Vec::new(),
        });

        let response = request(api_router(state), "POST", "/analysis?project=.").await;

        assert_eq!(response.status, 405);
    }

    /// Directory names that differ only in bytes that aren't valid UTF-8 get
    /// distinct, percent-encoded ids (`docs/doc.config-server-api.md`, *Paths in ids*), and
    /// edges name their source by the same id.
    #[cfg(unix)]
    #[tokio::test]
    async fn non_utf8_names_get_distinct_percent_encoded_ids() {
        use std::ffi::OsStr;
        use std::os::unix::ffi::OsStrExt;

        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        write_config(root, ".", "{}");
        write(root, "src/ok/b.ts", "export const b = 1;\n");
        for name in [&b"bad\xff"[..], b"bad\xfe"] {
            let dir = root.join("src").join(OsStr::from_bytes(name));
            fs::create_dir_all(&dir).unwrap();
            fs::write(dir.join("x.ts"), "import { b } from '../ok/b';\n").unwrap();
        }

        let body = analysis(root, &[], "?project=.").await;

        let ids = node_ids(&body);
        let unique: std::collections::BTreeSet<_> = ids.iter().collect();
        assert_eq!(unique.len(), ids.len(), "duplicate node ids: {ids:?}");
        for id in [
            "src/bad%FE",
            "src/bad%FE/x.ts",
            "src/bad%FF",
            "src/bad%FF/x.ts",
        ] {
            assert!(ids.contains(&id), "{id} missing from {ids:?}");
        }

        let sources: std::collections::BTreeSet<_> = body["edges"]
            .as_array()
            .unwrap()
            .iter()
            .map(|edge| edge["sourceId"].as_str().unwrap())
            .collect();
        assert!(sources.contains("src/bad%FE/x.ts"), "{sources:?}");
        assert!(sources.contains("src/bad%FF/x.ts"), "{sources:?}");
    }

    /// Every violation kind, as a chain in which each kind names the next.
    /// The `match` is exhaustive, so adding a kind fails to compile until it
    /// is linked into the chain.
    fn every_violation_kind() -> Vec<ViolationKind> {
        fn next(kind: &ViolationKind) -> Option<ViolationKind> {
            match kind {
                ViolationKind::UndefinedBothNamespaces => {
                    Some(ViolationKind::UndefinedSourceNamespace)
                }
                ViolationKind::UndefinedSourceNamespace => {
                    Some(ViolationKind::UndefinedDependencyNamespace)
                }
                ViolationKind::UndefinedDependencyNamespace => {
                    Some(ViolationKind::DisallowedImport)
                }
                ViolationKind::DisallowedImport => None,
            }
        }
        std::iter::successors(Some(ViolationKind::UndefinedBothNamespaces), next).collect()
    }

    fn violation_of(kind: ViolationKind) -> Violation {
        let position = SourcePosition {
            offset: 0,
            line: 1,
            column: 1,
        };
        Violation {
            source: PathBuf::from("a.ts"),
            dependency: Dependency {
                specifier: "./b".to_string(),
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
            source_namespaces: None,
            dependency_namespaces: None,
            kind,
        }
    }

    /// The TypeScript type of `Violation.kind` is written by hand
    /// (`#[ts(type = …)]`); the codes come from `describe_violation`. The two
    /// sets must be equal, so a code missing from the type and a stale extra
    /// value both fail.
    #[test]
    fn violation_kind_type_lists_every_violation_code() {
        let codes: BTreeSet<&str> = every_violation_kind()
            .into_iter()
            .map(|kind| describe_violation(&violation_of(kind)).kind)
            .collect();

        let declaration = ApiViolation::decl(&ts_rs::Config::default());
        let union = declaration
            .split("kind: ")
            .nth(1)
            .and_then(|rest| rest.split([',', '}']).next())
            .unwrap_or_else(|| panic!("no `kind` field in {declaration}"));
        // The literals are the quoted parts of `"a" | "b" | …`.
        let in_type: BTreeSet<&str> = union.split('"').skip(1).step_by(2).collect();

        assert_eq!(in_type, codes, "{declaration}");
    }
}
