//! The stages' parts of an analysis: each stage's own result, as
//! `ProjectSnapshot` keeps it, mapped to the response.

use super::{
    ApiAnalysisFailure, ApiAnalysisPart, ApiConfigurationPart, ApiSourceTreeFailure,
    ApiSourceTreePart, ApiSourceTreeProblem, ApiSourceTreeProblemKind, ApiStageParts,
};
use crate::api::api_problems::{cause, config_failure, config_warnings};
use crate::api::project_id::path_to_id;
use crate::dependencies::{SourceTreeProblem, SourceTreeProblemKind};
use crate::project::ProjectSnapshot;

/// Every stage's part, whatever the analysis's outcome: a failure never
/// hides another stage's result.
pub(super) fn stage_parts(snapshot: &ProjectSnapshot) -> ApiStageParts {
    ApiStageParts {
        configuration: match &snapshot.config {
            Ok(loaded) => ApiConfigurationPart::Ok {
                warnings: config_warnings(&loaded.warnings),
            },
            Err(failure) => ApiConfigurationPart::Failed {
                failure: config_failure(failure),
            },
        },
        source_tree: match &snapshot.graph {
            Ok(graph) => ApiSourceTreePart::Ok {
                problems: graph.problems.iter().map(source_tree_problem).collect(),
            },
            Err(error) => ApiSourceTreePart::Failed {
                failure: ApiSourceTreeFailure::RootNotListed {
                    cause: cause(error),
                },
            },
        },
        analysis: snapshot.analysis.as_ref().map(|analysis| match analysis {
            Ok(_) => ApiAnalysisPart::Ok,
            Err(error) => ApiAnalysisPart::Failed {
                failure: ApiAnalysisFailure::AnalysisError {
                    message: error.to_string(),
                },
            },
        }),
    }
}

fn source_tree_problem(problem: &SourceTreeProblem) -> ApiSourceTreeProblem {
    ApiSourceTreeProblem {
        path: path_to_id(&problem.path),
        kind: match &problem.kind {
            SourceTreeProblemKind::DirectoryNotListed(error) => {
                ApiSourceTreeProblemKind::DirectoryNotListed {
                    cause: cause(error),
                }
            }
            SourceTreeProblemKind::ListingInterrupted(error) => {
                ApiSourceTreeProblemKind::ListingInterrupted {
                    cause: cause(error),
                }
            }
            SourceTreeProblemKind::EntryNotInspected(error) => {
                ApiSourceTreeProblemKind::EntryNotInspected {
                    cause: cause(error),
                }
            }
            SourceTreeProblemKind::FileNotRead(error) => ApiSourceTreeProblemKind::FileNotRead {
                cause: cause(error),
            },
            SourceTreeProblemKind::FileDisappeared(_) => ApiSourceTreeProblemKind::FileDisappeared,
            SourceTreeProblemKind::FileNotUtf8(_) => ApiSourceTreeProblemKind::FileNotUtf8,
            SourceTreeProblemKind::MissedByWalk => ApiSourceTreeProblemKind::MissedByWalk,
        },
    }
}
