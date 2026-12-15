//! Parsing the command line: the command and its flags (`docs/doc.design.md`,
//! *Commands*). `depend.json` is `config/`'s.

mod parse_args;

pub use parse_args::{Command, parse_args};
