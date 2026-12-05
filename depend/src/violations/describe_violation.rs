use crate::{
    namespaces::NamespaceMembership,
    violations::{Violation, ViolationKind},
};

pub struct ViolationDescription {
    pub kind: &'static str,
    pub message: String,
}

pub fn describe_violation(violation: &Violation) -> ViolationDescription {
    let (kind, message) = match &violation.kind {
        ViolationKind::UndefinedBothNamespaces => (
            "undefined-both-namespaces",
            "Neither the source nor the dependency belongs to a namespace.".to_string(),
        ),
        ViolationKind::UndefinedSourceNamespace => {
            let dependency = violation
                .dependency_namespaces
                .as_ref()
                .map(format_memberships)
                .unwrap_or_else(|| "unassigned dependency".to_string());

            (
                "undefined-source-namespace",
                format!("Source has no namespace; dependency belongs to {dependency}."),
            )
        }
        ViolationKind::UndefinedDependencyNamespace => {
            let source = violation
                .source_namespaces
                .as_ref()
                .map(format_memberships)
                .unwrap_or_else(|| "unassigned source".to_string());

            (
                "undefined-dependency-namespace",
                format!("Dependency has no namespace; source belongs to {source}."),
            )
        }
        ViolationKind::DisallowedImport => {
            let source = violation
                .source_namespaces
                .as_ref()
                .map(format_memberships)
                .unwrap_or_else(|| "unassigned source".to_string());

            let dependency = violation
                .dependency_namespaces
                .as_ref()
                .map(format_memberships)
                .unwrap_or_else(|| "unassigned dependency".to_string());

            (
                "disallowed-import",
                format!("Source {source} cannot import dependency {dependency}."),
            )
        }
    };

    ViolationDescription { kind, message }
}

fn format_memberships(membership: &NamespaceMembership) -> String {
    let mut namespaces = Vec::new();

    if let Some(namespace) = membership.file() {
        namespaces.push(format!("[file: \"{namespace}\"]"));
    }

    if let Some(namespace) = membership.folder() {
        namespaces.push(format!("[folder: \"{namespace}\"]"));
    }

    namespaces.join(" or ")
}
