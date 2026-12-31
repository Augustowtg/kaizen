//! Terminal do modo código: um shell por workspace, num pseudo-terminal, aberto na pasta dele.
//!
//! No Windows o shell entra num Job Object que mata tudo ao fechar: nem o que ele abriu
//! (um `cargo run`, um servidor) sobra depois de fechar o app ou remover o workspace.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};

use portable_pty::{Child, ChildKiller, CommandBuilder, MasterPty, PtySize, native_pty_system};

use crate::shared::error::{AppError, AppResult};

/// O que sai do terminal.
pub enum Output {
    Data(String),
    /// O shell terminou.
    Exit,
}

struct Session {
    /// Distingue um terminal do que o substituiu no mesmo workspace.
    id: u64,
    master: Box<dyn MasterPty + Send>,
    writer: Arc<Mutex<Box<dyn Write + Send>>>,
    killer: Box<dyn ChildKiller + Send + Sync>,
    #[cfg(windows)]
    _job: Option<job::Job>,
}

impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.killer.kill();
    }
}

#[derive(Default)]
struct State {
    next: u64,
    sessions: HashMap<i64, Session>,
}

#[derive(Default)]
pub struct Terminals {
    state: Arc<Mutex<State>>,
}

fn lock(state: &Mutex<State>) -> MutexGuard<'_, State> {
    state.lock().unwrap_or_else(|e| e.into_inner())
}

fn failed(e: impl std::fmt::Display) -> AppError {
    AppError(format!("terminal: {e}"))
}

fn size(cols: u16, rows: u16) -> PtySize {
    PtySize { cols: cols.max(2), rows: rows.max(1), pixel_width: 0, pixel_height: 0 }
}

fn shell() -> CommandBuilder {
    if cfg!(windows) {
        let mut cmd = CommandBuilder::new("powershell.exe");
        cmd.arg("-NoLogo");
        cmd
    } else {
        CommandBuilder::new(std::env::var("SHELL").unwrap_or_else(|_| "/bin/sh".into()))
    }
}

impl Terminals {
    /// Abre o terminal do workspace, se ainda não houver um. `true` = abriu agora.
    pub fn open(
        &self,
        workspace_id: i64,
        dir: &Path,
        cols: u16,
        rows: u16,
        out: impl Fn(Output) + Send + 'static,
    ) -> AppResult<bool> {
        let mut state = lock(&self.state);
        if state.sessions.contains_key(&workspace_id) {
            return Ok(false);
        }
        if !dir.is_dir() {
            return Err(failed(format!("a pasta não existe: {}", dir.display())));
        }
        let pty = native_pty_system().openpty(size(cols, rows)).map_err(failed)?;
        let mut cmd = shell();
        cmd.cwd(dir);
        let child = pty.slave.spawn_command(cmd).map_err(failed)?;
        drop(pty.slave);
        #[cfg(windows)]
        let job = job::Job::attach(child.as_ref());
        let reader = pty.master.try_clone_reader().map_err(failed)?;
        let writer = pty.master.take_writer().map_err(failed)?;
        state.next += 1;
        let id = state.next;
        state.sessions.insert(
            workspace_id,
            Session {
                id,
                master: pty.master,
                writer: Arc::new(Mutex::new(writer)),
                killer: child.clone_killer(),
                #[cfg(windows)]
                _job: job,
            },
        );
        drop(state);
        std::thread::spawn(move || pump(reader, out));
        let shared = self.state.clone();
        std::thread::spawn(move || wait(child, shared, workspace_id, id));
        Ok(true)
    }

    pub fn write(&self, workspace_id: i64, data: &str) -> AppResult<()> {
        let writer = lock(&self.state).sessions.get(&workspace_id).map(|s| s.writer.clone());
        if let Some(writer) = writer {
            let mut writer = writer.lock().unwrap_or_else(|e| e.into_inner());
            writer.write_all(data.as_bytes()).and_then(|()| writer.flush()).map_err(failed)?;
        }
        Ok(())
    }

    /// Há um programa que o shell abriu ainda rodando. Fora do Windows, não sabe e diz que não.
    pub fn busy(&self, workspace_id: i64) -> bool {
        #[cfg(windows)]
        return lock(&self.state)
            .sessions
            .get(&workspace_id)
            .and_then(|s| s._job.as_ref())
            .is_some_and(|job| job.processes() > 1);
        #[cfg(not(windows))]
        {
            let _ = workspace_id;
            false
        }
    }

    /// Quantos terminais têm um programa rodando, em todos os workspaces.
    pub fn busy_count(&self) -> usize {
        let ids: Vec<i64> = lock(&self.state).sessions.keys().copied().collect();
        ids.into_iter().filter(|id| self.busy(*id)).count()
    }

    /// Digita `command` no terminal, voltando antes para `dir` (o usuário pode ter saído dela).
    pub fn run(&self, workspace_id: i64, dir: &Path, command: &str) -> AppResult<()> {
        if !lock(&self.state).sessions.contains_key(&workspace_id) {
            return Err(failed("o terminal não está aberto"));
        }
        self.write(workspace_id, &command_line(&dir.display().to_string(), command))
    }

    pub fn resize(&self, workspace_id: i64, cols: u16, rows: u16) -> AppResult<()> {
        match lock(&self.state).sessions.get(&workspace_id) {
            Some(s) => s.master.resize(size(cols, rows)).map_err(failed),
            None => Ok(()),
        }
    }

    /// Encerra o shell do workspace e tudo que ele abriu.
    pub fn close(&self, workspace_id: i64) {
        // Solta fora da trava: fechar o pseudo-terminal espera a saída ser lida.
        let session = lock(&self.state).sessions.remove(&workspace_id);
        drop(session);
    }
}

/// A linha que o shell recebe: entra em `dir` e só então roda o comando.
fn command_line(dir: &str, command: &str) -> String {
    if cfg!(windows) {
        // O PowerShell também fecha a string com aspas curvas.
        let mut quoted = String::new();
        for c in dir.chars() {
            quoted.push(c);
            if "'\u{2018}\u{2019}\u{201a}\u{201b}".contains(c) {
                quoted.push(c);
            }
        }
        format!("Set-Location -LiteralPath '{quoted}' -ErrorAction Stop; {command}\r")
    } else {
        format!("cd '{}' && {command}\r", dir.replace('\'', r"'\''"))
    }
}

/// Repassa a saída, sem cortar um caractere UTF-8 no meio.
fn pump(mut reader: Box<dyn Read + Send>, out: impl Fn(Output)) {
    let mut buf = [0u8; 8192];
    let mut pending = Vec::new();
    while let Ok(n) = reader.read(&mut buf) {
        if n == 0 {
            break;
        }
        pending.extend_from_slice(&buf[..n]);
        let text = take_utf8(&mut pending);
        if !text.is_empty() {
            out(Output::Data(text));
        }
    }
    out(Output::Exit);
}

/// Tira de `pending` o que já dá para decodificar; um caractere incompleto no fim fica.
fn take_utf8(pending: &mut Vec<u8>) -> String {
    let mut end = 0;
    loop {
        match std::str::from_utf8(&pending[end..]) {
            Ok(_) => end = pending.len(),
            Err(e) => {
                end += e.valid_up_to();
                if let Some(bad) = e.error_len() {
                    end += bad;
                    continue;
                }
            }
        }
        break;
    }
    String::from_utf8_lossy(&pending.drain(..end).collect::<Vec<_>>()).into_owned()
}

/// Quando o shell sai sozinho (`exit`), tira a sessão: fechar o pseudo-terminal encerra a leitura.
fn wait(mut child: Box<dyn Child + Send + Sync>, state: Arc<Mutex<State>>, workspace_id: i64, id: u64) {
    let _ = child.wait();
    let session = {
        let mut state = lock(&state);
        match state.sessions.get(&workspace_id) {
            Some(s) if s.id == id => state.sessions.remove(&workspace_id),
            _ => None,
        }
    };
    drop(session);
}

#[cfg(windows)]
mod job {
    use portable_pty::Child;
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        JOBOBJECT_BASIC_ACCOUNTING_INFORMATION, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
        JobObjectBasicAccountingInformation, JobObjectExtendedLimitInformation, QueryInformationJobObject,
        SetInformationJobObject,
    };

    /// Handle como `isize` para a sessão poder ir para o estado do Tauri.
    pub struct Job(isize);

    impl Job {
        /// Processos vivos no job, contando o próprio shell.
        pub fn processes(&self) -> u32 {
            unsafe {
                let mut info: JOBOBJECT_BASIC_ACCOUNTING_INFORMATION = std::mem::zeroed();
                let ok = QueryInformationJobObject(
                    self.0 as HANDLE,
                    JobObjectBasicAccountingInformation,
                    &mut info as *mut _ as *mut _,
                    std::mem::size_of::<JOBOBJECT_BASIC_ACCOUNTING_INFORMATION>() as u32,
                    std::ptr::null_mut(),
                );
                if ok == 0 { 0 } else { info.ActiveProcesses }
            }
        }

        /// `None` se o Windows recusar: o terminal funciona, só sem a garantia sobre os netos.
        pub fn attach(child: &(dyn Child + Send + Sync)) -> Option<Job> {
            let process = child.as_raw_handle()?;
            unsafe {
                let h = CreateJobObjectW(std::ptr::null(), std::ptr::null());
                if h.is_null() {
                    return None;
                }
                let job = Job(h as isize);
                let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
                info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
                let ok = SetInformationJobObject(
                    h,
                    JobObjectExtendedLimitInformation,
                    &info as *const _ as *const _,
                    std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
                );
                (ok != 0 && AssignProcessToJobObject(h, process as HANDLE) != 0).then_some(job)
            }
        }
    }

    impl Drop for Job {
        fn drop(&mut self) {
            unsafe {
                CloseHandle(self.0 as HANDLE);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utf8_cortado_espera_o_resto() {
        let mut pending = vec![b'a', 0xc3];
        assert_eq!(take_utf8(&mut pending), "a");
        pending.push(0xa7);
        assert_eq!(take_utf8(&mut pending), "ç");
        pending.extend([0xff, b'b']);
        assert_eq!(take_utf8(&mut pending), "\u{fffd}b");
    }

    /// O shell abre na pasta, roda um comando e, ao fechar, o neto que ele abriu morre junto.
    #[cfg(windows)]
    #[test]
    fn roda_na_pasta_e_fechar_encerra_a_arvore() {
        use std::sync::mpsc;
        use std::time::{Duration, Instant};

        let dir = std::env::temp_dir().join(format!("terra-term-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let terminals = Terminals::default();
        let (tx, rx) = mpsc::channel();
        let opened = terminals.open(1, &dir, 200, 30, move |o| {
            if let Output::Data(s) = o {
                let _ = tx.send(s);
            }
        });
        assert!(opened.unwrap());
        assert!(!terminals.open(1, &dir, 80, 24, |_| {}).unwrap(), "um por workspace");

        let mut seen = String::new();
        let mut until = |mark: &str| {
            let deadline = Instant::now() + Duration::from_secs(60);
            while !seen.contains(mark) {
                assert!(Instant::now() < deadline, "sem {mark:?} em: {seen:?}");
                if let Ok(s) = rx.recv_timeout(Duration::from_millis(200)) {
                    // O ConPTY pergunta a posição do cursor antes de seguir (o xterm responde sozinho).
                    if s.contains("\x1b[6n") {
                        terminals.write(1, "\x1b[1;1R").unwrap();
                    }
                    seen.push_str(&s);
                }
            }
        };
        until("PS ");
        assert!(!terminals.busy(1), "só o shell");
        terminals.run(1, &dir, "cmd /c 'ping -n 4 127.0.0.1 >NUL & echo pronto-%OS%'").unwrap();
        let deadline = Instant::now() + Duration::from_secs(30);
        while !terminals.busy(1) {
            assert!(Instant::now() < deadline, "o programa não apareceu como ocupando o terminal");
            std::thread::sleep(Duration::from_millis(50));
        }
        until("pronto-Windows_NT");
        let deadline = Instant::now() + Duration::from_secs(30);
        while terminals.busy(1) {
            assert!(Instant::now() < deadline, "o terminal continuou ocupado");
            std::thread::sleep(Duration::from_millis(100));
        }
        let beat = dir.join("vivo.txt");
        // Neto que grava sem parar; as aspas partidas impedem o eco do comando de casar com a marca.
        terminals
            .write(
                1,
                "Start-Process powershell -WindowStyle Hidden -ArgumentList '-NoProfile','-Command',\
                 'while(1){Add-Content vivo.txt x; Start-Sleep -Milliseconds 100}'; 'feito-' + (Split-Path -Leaf $PWD)\r",
            )
            .unwrap();
        until(&format!("feito-terra-term-{}", std::process::id()));
        let len = || std::fs::metadata(&beat).map(|m| m.len()).unwrap_or(0);
        let deadline = Instant::now() + Duration::from_secs(30);
        while len() == 0 {
            assert!(Instant::now() < deadline, "o neto não começou");
            std::thread::sleep(Duration::from_millis(100));
        }

        terminals.close(1);
        std::thread::sleep(Duration::from_millis(500));
        let stopped = len();
        std::thread::sleep(Duration::from_millis(800));
        assert_eq!(len(), stopped, "o neto continuou rodando");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
