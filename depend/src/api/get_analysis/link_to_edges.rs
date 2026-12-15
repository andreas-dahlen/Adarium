//! The `edges` of an analysis, and linking diagnostics to them.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use super::build_tree::NodeIndex;
use super::{
    ApiImportSite, ApiPosition, ApiScopeTarget, ApiScopeWarning, ApiSourceExcerpt,
    ApiSourceLocation, ApiSpecifierForm,
};
use crate::api::project_id::path_to_id;
use crate::dependencies::{
    Dependency, DependencyEdge, OutOfScopeImport, OutOfScopeReason, SourcePosition, SpecifierForm,
};

/// Where an import is written: (source file, start offset of its specifier).
///
/// One import statement is exactly one edge: only statement-level imports
/// and re-exports are extracted, each with one specifier. So this key
/// identifies an edge, and violations and specifier warnings, which carry
/// their source file and a copy of the import but not the edge, are linked
/// through it. If extraction ever yields two edges per statement, this
/// breaks.
type SiteKey<'a> = (&'a Path, u32);

/// Each edge's position in the response, by `SiteKey`.
pub(super) type EdgeKeys<'a> = HashMap<SiteKey<'a>, usize>;

pub(super) fn site_key<'a>(source: &'a Path, dependency: &Dependency) -> SiteKey<'a> {
    (source, dependency.location.start.offset)
}

/// Sort key for anything written at an import site: source node in tree
/// order, then position in the file.
fn site_order(node_index: &NodeIndex, source: &Path, dependency: &Dependency) -> (usize, u32) {
    let node = node_index.get(source).copied().unwrap_or(usize::MAX);
    (node, dependency.location.start.offset)
}

/// The graph's edges in contract order. The graph itself is unordered.
pub(super) fn sorted_edges<'a>(
    edges: &'a [DependencyEdge],
    node_index: &NodeIndex,
) -> Vec<&'a DependencyEdge> {
    let mut sorted: Vec<_> = edges.iter().collect();
    sorted.sort_by_key(|edge| site_order(node_index, &edge.source, &edge.dependency));
    sorted
}

pub(super) fn edge_id(index: usize) -> String {
    format!("e{}", index + 1)
}

/// Maps each diagnostic to a DTO that names its edge, ordered by edge.
/// A diagnostic without an edge would be a bug (see `SiteKey`): it is
/// logged and left out, so every `edgeId` names an edge.
pub(super) fn link_to_edges<'t, T, D>(
    items: &'t [T],
    edge_keys: &EdgeKeys,
    site: impl Fn(&'t T) -> (&'t PathBuf, &'t Dependency),
    to_dto: impl Fn(String, &'t T) -> D,
) -> Vec<D> {
    let mut linked: Vec<(usize, D)> = items
        .iter()
        .filter_map(|item| {
            let (source, dependency) = site(item);
            let Some(&index) = edge_keys.get(&site_key(source, dependency)) else {
                log::error!(
                    "no edge for the import {:?} in {} at offset {}; its diagnostic is left out",
                    dependency.specifier,
                    source.display(),
                    dependency.location.start.offset
                );
                return None;
            };
            Some((index, to_dto(edge_id(index), item)))
        })
        .collect();

    linked.sort_by_key(|&(index, _)| index);
    linked.into_iter().map(|(_, dto)| dto).collect()
}

/// `docs/doc.config-server-api.md`'s `SpecifierForm`.
pub(super) fn api_specifier_form(form: SpecifierForm) -> ApiSpecifierForm {
    match form {
        SpecifierForm::Exact => ApiSpecifierForm::Exact,
        SpecifierForm::Substituted => ApiSpecifierForm::Substituted,
        SpecifierForm::Inferred => ApiSpecifierForm::Inferred,
        SpecifierForm::DirectoryIndex => ApiSpecifierForm::DirectoryIndex,
    }
}

/// Scope warnings aren't edges: they carry their own site and target, and
/// are ordered like edges.
pub(super) fn map_scope_warnings(
    warnings: &[OutOfScopeImport],
    node_index: &NodeIndex,
) -> Vec<ApiScopeWarning> {
    let mut sorted: Vec<_> = warnings.iter().collect();
    sorted.sort_by_key(|warning| site_order(node_index, &warning.source, &warning.dependency));

    sorted
        .into_iter()
        .map(|warning| {
            // Analysis callers pass only nested project roots as excluded
            // paths, and the first (outermost) matching root is reported.
            let target = match &warning.reason {
                OutOfScopeReason::OutsideRoot => ApiScopeTarget::OutsideRoot { target_id: () },
                OutOfScopeReason::ExcludedPath(path) => ApiScopeTarget::NestedProject {
                    target_id: path_to_id(path),
                },
            };
            ApiScopeWarning {
                site: import_site(&warning.source, &warning.dependency),
                target,
            }
        })
        .collect()
}

pub(super) fn import_site(source: &Path, dependency: &Dependency) -> ApiImportSite {
    let position = |position: SourcePosition| ApiPosition {
        line: position.line,
        column: position.column,
    };

    ApiImportSite {
        source_id: path_to_id(source),
        specifier: dependency.specifier.clone(),
        location: ApiSourceLocation {
            start: position(dependency.location.start),
            end: position(dependency.location.end),
        },
        excerpt: ApiSourceExcerpt {
            before: dependency.excerpt.before.clone(),
            line: dependency.excerpt.line.clone(),
            after: dependency.excerpt.after.clone(),
        },
    }
}
