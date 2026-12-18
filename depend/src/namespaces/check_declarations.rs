use std::fmt;

use crate::{config::NamespaceDeclaration, namespaces::resolve_memberships::compile_glob};

/// The collection a declaration belongs to in `depend.json`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Collection {
    Folders,
    Files,
}

impl fmt::Display for Collection {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Collection::Folders => "folders",
            Collection::Files => "files",
        })
    }
}

/// A pattern that isn't valid glob syntax. `declaration` is the index of its
/// declaration within `collection`.
#[derive(Debug)]
pub struct InvalidPattern {
    pub collection: Collection,
    pub declaration: usize,
    pub namespace: String,
    pub pattern: String,
    pub error: globset::Error,
}

impl fmt::Display for InvalidPattern {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "in {}, namespace \"{}\": {}",
            self.collection, self.namespace, self.error
        )
    }
}

/// Something about a declaration that deserves attention, though the
/// configuration is used exactly as written (`docs/doc.design.md`,
/// *Configuration Validity*). `declaration` is an index within `collection`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeclarationWarning {
    /// The declaration's namespace is `""`. It stays an ordinary namespace.
    EmptyNamespace {
        collection: Collection,
        declaration: usize,
    },
    /// `pattern` appears again in the later declaration `later_declaration`
    /// of the same collection, which always wins for the paths both match,
    /// so this copy never decides any path.
    DeadCopy {
        collection: Collection,
        declaration: usize,
        namespace: String,
        pattern: String,
        later_declaration: usize,
        later_namespace: String,
    },
    /// `pattern` has a form that can never match the paths depend supplies.
    NeverMatches {
        collection: Collection,
        declaration: usize,
        namespace: String,
        pattern: String,
        form: UnmatchableForm,
    },
}

/// The recognised forms of a pattern that can never match: depend's paths
/// are relative, use `/`, are never empty, and have no leading or trailing
/// `/` and no `.`, `..` or empty component.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnmatchableForm {
    Empty,
    LeadingSlash,
    DotComponent,
    DotDotComponent,
    EmptyComponent,
    TrailingSlash,
}

impl fmt::Display for DeclarationWarning {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DeclarationWarning::EmptyNamespace {
                collection,
                declaration,
            } => write!(
                formatter,
                "declaration {} in {collection} has an empty namespace name \"\"",
                declaration + 1
            ),
            DeclarationWarning::DeadCopy {
                collection,
                namespace,
                pattern,
                later_namespace,
                ..
            } => write!(
                formatter,
                "pattern \"{pattern}\" of namespace \"{namespace}\" in {collection} never decides a path: \
                 a later declaration, of namespace \"{later_namespace}\", has the same pattern"
            ),
            DeclarationWarning::NeverMatches {
                collection,
                namespace,
                pattern,
                form,
                ..
            } => {
                let why = match form {
                    UnmatchableForm::Empty => "it is empty",
                    UnmatchableForm::LeadingSlash => "it starts with `/`",
                    UnmatchableForm::DotComponent => "it has a `.` component",
                    UnmatchableForm::DotDotComponent => "it has a `..` component",
                    UnmatchableForm::EmptyComponent => "it has an empty component",
                    UnmatchableForm::TrailingSlash => "it ends with `/`",
                };
                write!(
                    formatter,
                    "pattern \"{pattern}\" of namespace \"{namespace}\" in {collection} can never match: {why}"
                )
            }
        }
    }
}

/// Checks the `folders` and `files` declarations without looking at any
/// file. Every pattern that isn't valid glob syntax is an error, and all of
/// them are returned together. Otherwise the warnings are returned, in
/// declaration order, `folders` first.
pub fn check_declarations(
    folders: &[NamespaceDeclaration],
    files: &[NamespaceDeclaration],
) -> Result<Vec<DeclarationWarning>, Vec<InvalidPattern>> {
    let collections = [(Collection::Folders, folders), (Collection::Files, files)];

    let invalid: Vec<InvalidPattern> = collections
        .iter()
        .flat_map(|&(collection, declarations)| invalid_patterns(collection, declarations))
        .collect();

    if !invalid.is_empty() {
        return Err(invalid);
    }

    Ok(collections
        .iter()
        .flat_map(|&(collection, declarations)| warnings(collection, declarations))
        .collect())
}

fn invalid_patterns(
    collection: Collection,
    declarations: &[NamespaceDeclaration],
) -> Vec<InvalidPattern> {
    let mut invalid = Vec::new();

    for (index, declaration) in declarations.iter().enumerate() {
        for pattern in &declaration.patterns {
            if let Err(error) = compile_glob(pattern) {
                invalid.push(InvalidPattern {
                    collection,
                    declaration: index,
                    namespace: declaration.namespace.clone(),
                    pattern: pattern.clone(),
                    error,
                });
            }
        }
    }

    invalid
}

fn warnings(
    collection: Collection,
    declarations: &[NamespaceDeclaration],
) -> Vec<DeclarationWarning> {
    let mut warnings = Vec::new();

    for (index, declaration) in declarations.iter().enumerate() {
        if declaration.namespace.is_empty() {
            warnings.push(DeclarationWarning::EmptyNamespace {
                collection,
                declaration: index,
            });
        }

        for (position, pattern) in declaration.patterns.iter().enumerate() {
            if let Some(form) = unmatchable_form(pattern) {
                warnings.push(DeclarationWarning::NeverMatches {
                    collection,
                    declaration: index,
                    namespace: declaration.namespace.clone(),
                    pattern: pattern.clone(),
                    form,
                });
            }

            // A pattern repeated within its own declaration is reported once.
            if declaration.patterns[..position].contains(pattern) {
                continue;
            }

            let later = declarations
                .iter()
                .enumerate()
                .skip(index + 1)
                .find(|(_, later)| later.patterns.contains(pattern));

            if let Some((later_index, later)) = later {
                warnings.push(DeclarationWarning::DeadCopy {
                    collection,
                    declaration: index,
                    namespace: declaration.namespace.clone(),
                    pattern: pattern.clone(),
                    later_declaration: later_index,
                    later_namespace: later.namespace.clone(),
                });
            }
        }
    }

    warnings
}

/// The form that keeps `pattern` from ever matching, if it has one of the
/// recognised forms. A pattern with an alternative, a class or an escape
/// (`{`, `[`, `\`) is never judged: each can make or break a match. A
/// pattern made only of `**` components, such as `**/` or `**/**/`, matches
/// every path despite its trailing `/` (`globset`'s special case for `**`).
fn unmatchable_form(pattern: &str) -> Option<UnmatchableForm> {
    if pattern.is_empty() {
        return Some(UnmatchableForm::Empty);
    }
    if pattern.contains(['{', '[', '\\']) {
        return None;
    }
    if pattern.starts_with('/') {
        return Some(UnmatchableForm::LeadingSlash);
    }

    let components: Vec<&str> = pattern.split('/').collect();
    // A trailing `/` leaves one empty last component.
    let trailing_slash = pattern.ends_with('/');
    let inner = if trailing_slash {
        &components[..components.len() - 1]
    } else {
        &components[..]
    };

    for component in inner {
        match *component {
            "" => return Some(UnmatchableForm::EmptyComponent),
            "." => return Some(UnmatchableForm::DotComponent),
            ".." => return Some(UnmatchableForm::DotDotComponent),
            _ => {}
        }
    }

    if trailing_slash && !inner.iter().all(|component| *component == "**") {
        return Some(UnmatchableForm::TrailingSlash);
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn declaration(namespace: &str, patterns: &[&str]) -> NamespaceDeclaration {
        NamespaceDeclaration {
            namespace: namespace.to_string(),
            patterns: patterns.iter().map(|pattern| pattern.to_string()).collect(),
        }
    }

    /// `(collection, declaration, namespace, pattern)` of each invalid pattern.
    fn invalid(
        folders: &[NamespaceDeclaration],
        files: &[NamespaceDeclaration],
    ) -> Vec<(Collection, usize, String, String)> {
        check_declarations(folders, files)
            .unwrap_err()
            .into_iter()
            .map(|invalid| {
                (
                    invalid.collection,
                    invalid.declaration,
                    invalid.namespace,
                    invalid.pattern,
                )
            })
            .collect()
    }

    #[test]
    fn every_invalid_pattern_is_reported_with_its_declaration() {
        let folders = [
            declaration("app", &["src/**", "src/["]),
            declaration("ui", &["ui/{"]),
        ];
        let files = [declaration("x", &["x/["])];

        assert_eq!(
            invalid(&folders, &files),
            [
                (Collection::Folders, 0, "app".into(), "src/[".into()),
                (Collection::Folders, 1, "ui".into(), "ui/{".into()),
                (Collection::Files, 0, "x".into(), "x/[".into()),
            ]
        );
    }

    #[test]
    fn an_invalid_pattern_names_its_collection_namespace_and_pattern() {
        let message =
            check_declarations(&[], &[declaration("x", &["x/["])]).unwrap_err()[0].to_string();

        assert!(
            message.starts_with("in files, namespace \"x\": "),
            "{message}"
        );
        assert!(message.contains("x/["), "{message}");
    }

    #[test]
    fn valid_declarations_give_no_warnings() {
        let folders = [
            declaration("app", &["src/**", "**/ui", "src/*.ts", "scr/**"]),
            declaration("ui", &["src/ui/**"]),
            declaration("empty", &[]),
        ];

        assert_eq!(
            check_declarations(&folders, &folders).unwrap(),
            Vec::<DeclarationWarning>::new()
        );
    }

    fn forms(patterns: &[&str]) -> Vec<Option<UnmatchableForm>> {
        patterns
            .iter()
            .map(|pattern| unmatchable_form(pattern))
            .collect()
    }

    #[test]
    fn recognises_each_form_that_can_never_match() {
        use UnmatchableForm::*;

        assert_eq!(
            forms(&[
                "",
                "/src/**",
                "/**",
                "./src/**",
                "**/./**",
                "src/../lib/**",
                "src//a.ts",
                "src/",
                "src/**/",
                "*/",
            ]),
            [
                Some(Empty),
                Some(LeadingSlash),
                Some(LeadingSlash),
                Some(DotComponent),
                Some(DotComponent),
                Some(DotDotComponent),
                Some(EmptyComponent),
                Some(TrailingSlash),
                Some(TrailingSlash),
                Some(TrailingSlash),
            ]
        );
    }

    /// `**/` and `**/**/` match every path; alternatives, classes and
    /// escapes are never judged; dots inside a name are ordinary.
    #[test]
    fn does_not_judge_patterns_that_can_match() {
        assert_eq!(
            forms(&[
                "**/",
                "**/**/",
                "**",
                "src/**",
                "{/src/**,src/**}",
                "{src/,lib/**}",
                "src[/]a.ts",
                "src\\/a.ts",
                ".hidden/**",
                "..foo/**",
                "src/a.b.ts",
                "src/...",
            ]),
            [None; 12]
        );
    }

    #[test]
    fn a_never_matching_pattern_is_a_warning_with_its_declaration() {
        let folders = [declaration("app", &["src/**", "./src/**"])];

        assert_eq!(
            check_declarations(&folders, &[]).unwrap(),
            (vec![DeclarationWarning::NeverMatches {
                collection: Collection::Folders,
                declaration: 0,
                namespace: "app".into(),
                pattern: "./src/**".into(),
                form: UnmatchableForm::DotComponent,
            }])
        );
    }

    #[test]
    fn an_empty_namespace_name_is_a_warning_but_a_blank_one_is_not() {
        let files = [declaration(" ", &["a.ts"]), declaration("", &["b.ts"])];

        assert_eq!(
            check_declarations(&[], &files).unwrap(),
            (vec![DeclarationWarning::EmptyNamespace {
                collection: Collection::Files,
                declaration: 1,
            }])
        );
    }

    #[test]
    fn a_pattern_repeated_in_a_later_declaration_of_its_collection_is_a_dead_copy() {
        let folders = [
            declaration("a", &["src/**", "src/**", "lib/**"]),
            declaration("b", &["src/*"]),
            declaration("c", &["src/**"]),
            declaration("d", &["src/**"]),
        ];

        assert_eq!(
            check_declarations(&folders, &[]).unwrap(),
            (vec![
                DeclarationWarning::DeadCopy {
                    collection: Collection::Folders,
                    declaration: 0,
                    namespace: "a".into(),
                    pattern: "src/**".into(),
                    later_declaration: 2,
                    later_namespace: "c".into(),
                },
                DeclarationWarning::DeadCopy {
                    collection: Collection::Folders,
                    declaration: 2,
                    namespace: "c".into(),
                    pattern: "src/**".into(),
                    later_declaration: 3,
                    later_namespace: "d".into(),
                },
            ])
        );
    }

    /// Repeats within one declaration, and the same pattern in the other
    /// collection, carry no meaning of their own.
    #[test]
    fn repeats_within_a_declaration_or_across_collections_are_not_dead_copies() {
        let folders = [declaration("a", &["src/**", "src/**"])];
        let files = [declaration("b", &["src/**"])];

        assert_eq!(
            check_declarations(&folders, &files).unwrap(),
            Vec::<DeclarationWarning>::new()
        );
    }

    #[test]
    fn an_invalid_pattern_means_no_warnings() {
        let folders = [declaration("", &["src/[", "/x/**"])];

        assert!(check_declarations(&folders, &[]).is_err());
    }
}
