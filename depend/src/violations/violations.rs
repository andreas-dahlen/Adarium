mod allowed_pairs;
mod describe_violation;
mod find_violations;

pub use allowed_pairs::{AllowedPair, allowed_pairs};
pub use describe_violation::describe_violation;
pub use find_violations::{Violation, ViolationKind, find_violations};
