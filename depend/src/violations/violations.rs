mod allowed_pairs;
mod check_rules;
mod describe_violation;
mod find_violations;

pub use allowed_pairs::{AllowedPair, allowed_pairs};
pub use check_rules::{RuleField, RuleWarning, check_rules};
pub use describe_violation::describe_violation;
pub use find_violations::{Violation, ViolationKind, find_violations};
