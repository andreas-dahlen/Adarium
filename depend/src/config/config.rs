mod load_depend_config;
mod resolve_args;

pub use resolve_args::process_args;

pub use load_depend_config::{DependConfig, NamespacePattern, NamespaceRules, load_depend_config};
