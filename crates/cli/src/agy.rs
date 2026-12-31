use std::path::Path;

use serde_json::Value;

use super::adapter::{CliAdapter, Model, RunOptions, YOLO};
use super::claude::{parse_stream_json, result_tokens};
use super::event::AgentEvent;
use super::process;
use super::usage::{Tokens, Window};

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
        &["accept-edits", "auto", "plan", YOLO]
    }

    fn default_permission_mode(&self) -> Option<&'static str> {
        Some("accept-edits")
    }

    fn efforts(&self) -> &'static [&'static str] {
        &["none", "low", "medium", "high", "xhigh", "max"]
    }

    fn models(&self, binary: &Path) -> Result<Vec<Model>, String> {
        let out = process::capture(binary, &["models"])?;
        Ok(out
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.ends_with("...") && !l.ends_with(':'))
            .filter_map(|l| l.split_whitespace().next())
            .map(Model::new)
            .collect())
    }

    fn tokens_of(&self, line: &str) -> Option<Tokens> {
        result_tokens(line)
    }

    fn quota(&self, binary: &Path) -> Result<Vec<Window>, String> {
        let windows = parse_quota(&process::capture(binary, &["usage"])?);
        // O agy sempre tem cota: nada lido é falha, e não pode apagar a salva.
        if windows.is_empty() {
            return Err("o `agy usage` não informou a cota".into());
        }
        Ok(windows)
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
        match opts.permission_mode() {
            _ if opts.read_only => a.extend(["--mode".into(), "plan".into()]),
            Some(YOLO) => a.push("--dangerously-skip-permissions".into()),
            Some(m) => a.extend(["--mode".into(), m.into()]),
            None => {}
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

/// `agy usage`: uma cota por linha, separada por tab: grupo, janela, quanto falta e quando renova.
fn parse_quota(out: &str) -> Vec<Window> {
    out.lines()
        .filter_map(|line| {
            let mut cols = line.split('\t').map(str::trim).filter(|c| !c.is_empty());
            let (group, window, left) = (cols.next()?, cols.next()?, cols.next()?);
            let remaining: f64 = left.strip_suffix('%')?.trim().parse().ok()?;
            let low = window.to_lowercase();
            let (name, minutes) = if low.contains("week") {
                ("7 dias", 10_080)
            } else if low.contains("day") || low.contains("daily") {
                ("24 horas", 1_440)
            } else {
                ("5 horas", 300)
            };
            Some(Window {
                label: format!("{name} · {group}"),
                minutes,
                remaining: remaining.clamp(0.0, 100.0),
                resets_at: cols.next().map(str::to_string),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_a_cota_do_agy() {
        let q = parse_quota("Gemini Models\tWeekly Limit Remaining\t80%\t2027-01-04T13:56:13Z\nlixo\n");
        assert_eq!(q.len(), 1);
        assert_eq!((q[0].minutes, q[0].remaining, q[0].label.as_str()), (10_080, 80.0, "7 dias · Gemini Models"));
    }
}
