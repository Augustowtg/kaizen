//! Motor do Terra: execução, to-do, tokens, atualização e o restante do app.
pub mod editor_extensions;
pub mod execution;
pub mod extensions;
pub mod files;
pub mod git;
pub mod handover;
pub mod lookup;
pub mod questions;
pub mod session;
pub mod settings;
pub mod skills;
pub mod splitter;
pub mod tasks;
pub mod teams;
pub mod terminal;
pub mod todo;
pub mod update;
pub mod usage;
pub mod usage_dirs;
pub mod workspace;

pub use execution::{history, runner, task_executor};
