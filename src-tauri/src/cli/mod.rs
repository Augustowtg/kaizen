//! Contexto `cli`: tudo sobre as CLIs de agentes (Claude Code e as próximas).
//! O Terra fica no meio: recebe o texto do usuário, roda a CLI na pasta do
//! workspace e traduz a saída dela num formato único (`AgentEvent`).
pub mod adapter;
pub mod agy;
pub mod claude;
pub mod commands;
pub mod event;
pub mod handover;
pub mod history;
pub mod lookup;
pub mod memory;
pub mod models;
pub mod opencode;
pub mod process;
pub mod questions;
pub mod runner;
pub mod splitter;
pub mod tasks;
pub mod usage;
mod usage_dirs;
