use std::collections::BTreeSet;

use crate::config::NamespaceRule;

/// One configured permission: namespace `source` may import namespace
/// `target` (`docs/doc.design.md`, *Rule Evaluation*). The derived order compares
/// `source`, then `target`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct AllowedPair {
    pub source: String,
    pub target: String,
}

/// The allowed pairs `rules` define: every name in a rule's `namespaces` with
/// every name in its `allowImports`. Unique, and sorted by `source`, then
/// `target`. Names aren't validated, so a pair can name a namespace that no
/// declaration defines.
///
/// This is the one definition of what the rules allow: `find_violations`
/// evaluates imports against it, and the config server shows it.
pub fn allowed_pairs(rules: &[NamespaceRule]) -> Vec<AllowedPair> {
    let pairs: BTreeSet<AllowedPair> = rules
        .iter()
        .flat_map(|rule| {
            rule.namespaces.iter().flat_map(|source| {
                rule.allow_imports.iter().map(|target| AllowedPair {
                    source: source.clone(),
                    target: target.clone(),
                })
            })
        })
        .collect();

    pairs.into_iter().collect()
}

/// Whether `source` may import `target`. `pairs` must be the output of
/// `allowed_pairs`: the search relies on its order, and doesn't allocate.
pub(super) fn is_allowed_pair(pairs: &[AllowedPair], source: &str, target: &str) -> bool {
    pairs
        .binary_search_by(|pair| {
            (pair.source.as_str(), pair.target.as_str()).cmp(&(source, target))
        })
        .is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(namespaces: &[&str], allow_imports: &[&str]) -> NamespaceRule {
        NamespaceRule {
            namespaces: namespaces.iter().map(|name| name.to_string()).collect(),
            allow_imports: allow_imports.iter().map(|name| name.to_string()).collect(),
        }
    }

    fn pairs_of(rules: &[NamespaceRule]) -> Vec<(String, String)> {
        allowed_pairs(rules)
            .into_iter()
            .map(|pair| (pair.source, pair.target))
            .collect()
    }

    fn expected(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
        pairs
            .iter()
            .map(|&(source, target)| (source.to_string(), target.to_string()))
            .collect()
    }

    #[test]
    fn a_grouped_rule_expands_to_every_combination() {
        let rules = [rule(&["ui", "api"], &["shared", "db"])];

        assert_eq!(
            pairs_of(&rules),
            expected(&[
                ("api", "db"),
                ("api", "shared"),
                ("ui", "db"),
                ("ui", "shared"),
            ])
        );
    }

    #[test]
    fn duplicates_collapse_within_and_across_rules() {
        let rules = [
            rule(&["a", "a"], &["b", "b"]),
            rule(&["a"], &["b", "c"]),
            rule(&["a"], &["c"]),
        ];

        assert_eq!(pairs_of(&rules), expected(&[("a", "b"), ("a", "c")]));
    }

    /// Sorted whatever the order of the rules; names are compared exactly, so
    /// `UI` and `ui` are different names, and `UI` sorts first.
    #[test]
    fn pairs_are_sorted_and_case_sensitive() {
        let rules = [
            rule(&["ui"], &["shared"]),
            rule(&["db"], &["ui"]),
            rule(&["UI"], &["shared"]),
            rule(&["ui"], &["domain"]),
        ];

        assert_eq!(
            pairs_of(&rules),
            expected(&[
                ("UI", "shared"),
                ("db", "ui"),
                ("ui", "domain"),
                ("ui", "shared"),
            ])
        );
    }

    #[test]
    fn empty_rules_allow_nothing() {
        assert!(allowed_pairs(&[]).is_empty());
        assert!(allowed_pairs(&[rule(&[], &["shared"])]).is_empty());
        assert!(allowed_pairs(&[rule(&["ui"], &[])]).is_empty());
    }

    #[test]
    fn a_namespace_may_be_paired_with_itself() {
        assert_eq!(
            pairs_of(&[rule(&["ui"], &["ui", "domain"])]),
            expected(&[("ui", "domain"), ("ui", "ui")])
        );
    }

    /// Rule names aren't validated: a misspelt name is kept as written.
    #[test]
    fn unknown_names_are_kept_as_written() {
        assert_eq!(
            pairs_of(&[rule(&["app"], &["ap"])]),
            expected(&[("app", "ap")])
        );
    }

    #[test]
    fn is_allowed_pair_finds_exactly_the_expanded_pairs() {
        let pairs = allowed_pairs(&[
            rule(&["ui", "api"], &["shared", "db"]),
            rule(&["db"], &["db"]),
        ]);

        for pair in &pairs {
            assert!(
                is_allowed_pair(&pairs, &pair.source, &pair.target),
                "{pair:?}"
            );
        }
        assert!(!is_allowed_pair(&pairs, "shared", "ui"));
        assert!(!is_allowed_pair(&pairs, "ui", "ui"));
        assert!(!is_allowed_pair(&pairs, "ui", "missing"));
        assert!(!is_allowed_pair(&[], "ui", "shared"));
    }
}
