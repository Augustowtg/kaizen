use std::path::Path;

use serde_json::Value;

use super::adapter::{CliAdapter, RunOptions};
use super::claude::parse_stream_json;
use super::event::AgentEvent;
use super::process;

/// Antigravity CLI (`agy`) em modo print. A saída `stream-json` segue o formato do Claude Code.
pub struct Agy;

impl CliAdapter for Agy {
    fn id(&self) -> &'static str {
        "agy"
    }

    fn label(&self) -> &'static str {
        "Antigravity"
    }

    fn binary(&self) -> &'static str {
        "agy"
    }

    fn permission_modes(&self) -> &'static [&'static str] {
        &["accept-edits", "auto", "plan"]
    }

    fn default_permission_mode(&self) -> Option<&'static str> {
        Some("accept-edits")
    }

    fn efforts(&self) -> &'static [&'static str] {
        &["none", "low", "medium", "high", "xhigh", "max"]
    }

    fn models(&self, binary: &Path) -> Result<Vec<String>, String> {
        let out = process::capture(binary, &["models"])?;
        Ok(out
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.ends_with("...") && !l.ends_with(':'))
            .filter_map(|l| l.split_whitespace().next())
            .map(String::from)
            .collect())
    }

    /// O agy não lê o prompt do stdin: ele vai colado no `-p`.
    fn prompt_on_stdin(&self) -> bool {
        false
    }

    fn args(&self, opts: &RunOptions, resume: Option<&str>, prompt: &str) -> Vec<String> {
        let mut a: Vec<String> = vec!["--output-format".into(), "stream-json".into()];
        if let Some(id) = resume {
            a.extend(["--conversation".into(), id.into()]);
        }
        if let Some(m) = opts.permission_mode() {
            a.extend(["--mode".into(), m.into()]);
        }
        if let Some(m) = opts.model() {
            a.extend(["--model".into(), m.into()]);
        }
        if let Some(e) = opts.effort() {
            a.extend(["--effort".into(), e.into()]);
        }
        a.push(format!("-p={prompt}"));
        a
    }

    fn parse_line(&self, line: &str) -> Vec<AgentEvent> {
        let line = line.trim();
        if line.is_empty() {
            return vec![];
        }
        match serde_json::from_str::<Value>(line) {
            Ok(v) => parse_stream_json(&v),
            Err(_) => vec![AgentEvent::Text { text: line.to_string() }],
        }
    }
}
