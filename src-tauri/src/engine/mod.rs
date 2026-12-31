//! Contexto `engine`: rotinas que o Terra executa sozinho dentro do app.
//! Cada rotina é um módulo com o próprio estado (gerenciado pelo Tauri) e os próprios comandos.
pub mod commands;
pub mod task_executor;
