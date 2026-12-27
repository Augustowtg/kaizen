//! Contexto `cli`: tudo sobre as CLIs de agentes (Claude Code e as próximas).
//! O Terra fica no meio: recebe o texto do usuário, roda a CLI na pasta do
//! workspace e traduz a saída dela num formato único (`AgentEvent`).
pub mod adapter;
pub mod agy;
pub mod claude;
pub mod commands;
pub mod event;
pub mod history;
pub mod opencode;
pub mod process;
pub mod runner;
