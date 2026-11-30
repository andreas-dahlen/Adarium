mod load_depend_config;
mod resolve_args;
mod write_depend_config;

/// The file that marks a project root and holds its configuration.
pub const CONFIG_FILE_NAME: &str = "depend.json";

pub use resolve_args::process_args;

pub use load_depend_config::{
    DependConfig, NamespacePattern, NamespaceRules, SpecifierPolicy, load_depend_config,
};

pub use write_depend_config::write_depend_config;
