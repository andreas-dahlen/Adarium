mod load_depend_config;
mod write_depend_config;

/// The file that marks a project root and holds its configuration.
pub const CONFIG_FILE_NAME: &str = "depend.json";

pub use load_depend_config::{
    DependConfig, LoadError, NamespaceDeclaration, NamespaceRule, SpecifierPolicy,
    load_depend_config,
};

pub use write_depend_config::write_depend_config;
